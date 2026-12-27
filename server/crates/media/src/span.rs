//! The part of a music file its decoder is given: from a start (past an ID3v2 tag) to the end of its sound.
//!
//! symphonia's FLAC reader checks the last frame's checksum over everything up to the file's end. Bytes behind that frame that are
//! not zeros (a tag, or the end of a longer file this one was written over) make it fail, and the whole last block is dropped without a
//! word: a tenth of a second, and a gap in a record that plays through. So a FLAC ends here where its last frame ends.

use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom};

use symphonia::core::checksum::{Crc8Ccitt, Crc16Ansi};
use symphonia::core::codecs::audio::well_known::CODEC_ID_FLAC;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoderOptions};
use symphonia::core::io::{MediaSource, Monitor};
use symphonia::core::packet::Packet;
use symphonia::core::units::{Duration, Timestamp};

/// How much may lie behind the last frame and still be looked past: a tag or leftover sound first, then a tag with a cover in it.
const BEHIND: [u64; 2] = [1 << 18, 1 << 21];

/// A file from `start` on, as if that were its beginning, to the end of its sound.
pub struct Span<F> {
    file: F,
    start: u64,
    len: u64,
    at: u64,
}

impl<F: Read + Seek> Span<F> {
    pub fn new(mut file: F, start: u64) -> Result<Self> {
        let size = file.seek(SeekFrom::End(0))?;
        let start = start.min(size);
        let end = sound_end(&mut file, start, size)?;
        file.seek(SeekFrom::Start(start))?;
        Ok(Span { file, start, len: end - start, at: 0 })
    }
}

impl<F: Read> Read for Span<F> {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let most = buf.len().min(usize::try_from(self.len.saturating_sub(self.at)).unwrap_or(usize::MAX));
        let n = self.file.read(&mut buf[..most])?;
        self.at += n as u64;
        Ok(n)
    }
}

impl<F: Seek> Seek for Span<F> {
    fn seek(&mut self, pos: SeekFrom) -> Result<u64> {
        let to = match pos {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(d) => self.at.checked_add_signed(d),
            SeekFrom::End(d) => self.len.checked_add_signed(d),
        };
        let to = to.ok_or_else(|| Error::new(ErrorKind::InvalidInput, "a seek before the start"))?;
        self.file.seek(SeekFrom::Start(self.start + to))?;
        self.at = to;
        Ok(to)
    }
}

impl<F: Read + Seek + Send + Sync> MediaSource for Span<F> {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.len)
    }
}

/// How long the ID3v2 tag is that `head` begins (its syncsafe size, and a footer when flagged); 0 without one.
pub fn id3_len(head: [u8; 10]) -> u64 {
    if &head[..3] != b"ID3" {
        return 0;
    }
    let size = head[6..10].iter().fold(0u64, |a, &b| (a << 7) | u64::from(b & 0x7f));
    10 + size + if head[5] & 0x10 != 0 { 10 } else { 0 }
}

/// What a FLAC's STREAMINFO says of its frames.
struct Stream {
    info: [u8; 34],
    block: u64,
    samples: u64,
    /// The most bytes a frame of it takes: its samples as they are, a bit more for a difference channel, and its header.
    frame_most: u64,
}

impl Stream {
    /// From a file's first 42 bytes: the marker, the first block's header, STREAMINFO. None for another kind, or an unknown length.
    fn of(head: &[u8; 42]) -> Option<Stream> {
        let info: [u8; 34] = head[8..].try_into().ok()?;
        let block = u64::from(u16::from_be_bytes([info[2], info[3]]));
        let channels = u64::from((info[12] >> 1) & 7) + 1;
        let bits = u64::from(((info[12] & 1) << 4) | (info[13] >> 4)) + 1;
        let samples = info[14..18].iter().fold(u64::from(info[13] & 15), |a, &b| (a << 8) | u64::from(b));
        let flac = &head[..4] == b"fLaC" && head[4] & 0x7f == 0;
        (flac && block > 0 && samples > 0).then_some(Stream { info, block, samples, frame_most: block * channels * (bits + 1) / 8 + 64 })
    }

    /// Whether `frame` decodes to its end.
    fn decodes(&self, frame: &[u8]) -> bool {
        let mut params = AudioCodecParameters::new();
        params.for_codec(CODEC_ID_FLAC).with_extra_data(self.info.into());
        let Ok(mut decoder) = symphonia::default::get_codecs().make_audio_decoder(&params, &AudioDecoderOptions::default()) else { return false };
        decoder.decode(&Packet::new(0, Timestamp::from(0i64), Duration::from(self.block), frame)).is_ok()
    }
}

/// Where the sound of the file's part from `start` to `size` ends: a FLAC's at its last frame's end; the end of anything else, and
/// of a FLAC whose last frame is not found whole (cut short).
fn sound_end(file: &mut (impl Read + Seek), start: u64, size: u64) -> Result<u64> {
    let mut id3 = [0; 10];
    let mut head = [0; 42];
    if size - start < head.len() as u64 {
        return Ok(size);
    }
    file.seek(SeekFrom::Start(start))?;
    file.read_exact(&mut id3)?;
    let flac = start + id3_len(id3);
    if size.saturating_sub(flac) < head.len() as u64 {
        return Ok(size);
    }
    file.seek(SeekFrom::Start(flac))?;
    file.read_exact(&mut head)?;
    let Some(stream) = Stream::of(&head) else { return Ok(size) };
    for behind in BEHIND {
        let from = size.saturating_sub(stream.frame_most + behind).max(flac + head.len() as u64);
        file.seek(SeekFrom::Start(from))?;
        let mut tail = Vec::new();
        file.by_ref().take(size - from).read_to_end(&mut tail)?;
        if let Some(at) = last_frame(&tail, &stream) {
            let len = frame_len(&tail[at..], |frame| stream.decodes(frame));
            return Ok(len.map_or(size, |n| from + (at + n) as u64));
        }
    }
    Ok(size)
}

/// Where in `tail` the stream's last frame begins: the first header, its checksum right, whose samples end where the stream says it
/// ends. Leftovers behind it can hold the same frame again, never one before it.
fn last_frame(tail: &[u8], stream: &Stream) -> Option<usize> {
    (0..tail.len()).find(|&at| match frame_header(&tail[at..]) {
        Some((true, first, samples)) => first + samples == stream.samples,
        Some((false, number, samples)) => number * stream.block + samples == stream.samples,
        None => false,
    })
}

/// A frame's header at the start of `b`: whether it counts by samples (else by frames), its number, how many samples it holds.
fn frame_header(b: &[u8]) -> Option<(bool, u64, u64)> {
    let &[0xff, sync, sizes, _, first, ..] = b else { return None };
    if sync & 0xfe != 0xf8 {
        return None;
    }
    // Its number, coded as UTF-8 codes a character, up to 36 bits.
    let more = match first.leading_ones() {
        0 => 0,
        n @ 2..=7 => n as usize - 1,
        _ => return None,
    };
    let lead = u64::from(first) & if more == 0 { 0x7f } else { 0x3f >> more };
    let mut at = 5 + more;
    let number = b.get(5..at)?.iter().fold(lead, |a, &x| (a << 6) | u64::from(x & 0x3f));
    let samples = match sizes >> 4 {
        0 => return None,
        1 => 192,
        n @ 2..=5 => 576 << (n - 2),
        6 => u64::from(*b.get(at)?) + 1,
        7 => u64::from(u16::from_be_bytes([*b.get(at)?, *b.get(at + 1)?])) + 1,
        n => 256 << (n - 8),
    };
    at += match sizes >> 4 {
        6 => 1,
        7 => 2,
        _ => 0,
    };
    at += match sizes & 15 {
        12 => 1,
        13 | 14 => 2,
        _ => 0,
    };
    let mut crc = Crc8Ccitt::new(0);
    crc.process_buf_bytes(b.get(..at)?);
    (crc.crc() == *b.get(at)?).then_some((sync & 1 == 1, number, samples))
}

/// How long the frame at the start of `b` is, whatever follows it: its checksum, over the frame with its own two bytes, comes to
/// nothing where it ends. It comes to nothing inside it by chance too, so the first such end that `decodes` is taken; none where the
/// frame is cut short.
fn frame_len(b: &[u8], decodes: impl Fn(&[u8]) -> bool) -> Option<usize> {
    let mut crc = Crc16Ansi::new(0);
    b.iter().enumerate().find_map(|(i, &x)| {
        crc.process_byte(x);
        (crc.crc() == 0 && decodes(&b[..=i])).then_some(i + 1)
    })
}
