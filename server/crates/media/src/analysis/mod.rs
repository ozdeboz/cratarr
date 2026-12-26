//! A track's analysis (decision 0035): worked out once from its sound, kept by the pass (a PC's first pass,
//! then the NAS for new files) and served from there. One decode gives everything:
//! - **Loudness**: EBU R128 integrated loudness, ReplayGain 2.0's track gain (-18 LUFS reference) and the sample peak;
//!   the gating blocks (400 ms every 100 ms) kept as a histogram, so an album's gain is worked out exactly from its
//!   tracks' without decoding them again (`album_gain`).
//! - **Waveform**: 512 bins along the track, each its RMS, 0..=255 of the track's loudest bin (the seekbar's bars).
//! - **Tempo**: taktus over the mono sound, kept only when it is sure enough (the owner: no tempo is better than a
//!   wrong one; beatless and ambient music gets none). Reggae, dub, roots and dancehall get the slow count (the owner):
//!   an estimate above 110 is halved. Dance music is counted between 90 and 180 (the owner): an estimate outside is
//!   halved or doubled into it (on GiantSteps the exact tempo goes from 82 % to 88 % of the sure answers).
//! - **Beats** (decision 0046): where there is a tempo, every beat's time and strength, by taktus's beat tracker at
//!   that tempo; the visuals pulse on them.
//! - **Signals** (decision 0046, amended), only when the visuals ask: the sound in six bands and over the whole track,
//!   every signal the show can be steered by (`signals`).
//! Blocking and single-threaded: the pass runs several at once.

pub mod flaws;
pub mod reads;

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};
use symphonia::core::codecs::audio::{AudioCodecId, AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Timestamp;

/// The file from `start` on, as if that were its beginning: an MP3 whose ID3v2 tag (a large cover, say) keeps the probe
/// from finding its audio (decision 0035's spike: 13 % of the library's MP3s).
struct After {
    file: reads::File,
    start: u64,
    len: u64,
}

impl Read for After {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.file.read(buf)
    }
}

impl Seek for After {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        let to = match pos {
            SeekFrom::Start(n) => SeekFrom::Start(self.start + n),
            other => other,
        };
        Ok(self.file.seek(to)?.saturating_sub(self.start))
    }
}

impl MediaSource for After {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.len)
    }
}

/// Where the audio starts after an ID3v2 tag (its header's syncsafe size, and a footer when flagged); 0 without one.
pub fn after_id3(path: &Path) -> u64 {
    let mut h = [0u8; 10];
    // Through the counted reader, as the decode after it: a background read's every page is let go (AN1.1).
    let Ok(mut f) = reads::File::open_for_parts(path) else { return 0 };
    if f.read_exact(&mut h).is_err() || &h[..3] != b"ID3" {
        return 0;
    }
    let size = h[6..10].iter().fold(0u64, |a, &b| (a << 7) | u64::from(b & 0x7f));
    10 + size + if h[5] & 0x10 != 0 { 10 } else { 0 }
}

pub struct Opened {
    pub reader: Box<dyn FormatReader>,
    pub decoder: Box<dyn AudioDecoder>,
    pub track: u32,
    /// What the sound is coded in (FLAC, MP3, …).
    codec: AudioCodecId,
    pub rate: u32,
    pub channels: usize,
    /// The track's time base (numerator, denominator), which packets' times are in.
    pub time_base: Option<(u32, u32)>,
}

fn open_from(path: &Path, start: u64) -> Result<Opened> {
    // Every decode reads through here: a background one's bytes are counted, and its pages let go as it closes (AN1.1, AN1.3).
    let mut file = reads::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let len = file.metadata()?.len().saturating_sub(start);
    file.seek(SeekFrom::Start(start))?;
    let mss = MediaSourceStream::new(Box::new(After { file, start, len }), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let reader = symphonia::default::get_probe().probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())?;
    let track = reader.default_track(TrackType::Audio).context("no audio track")?;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).cloned().context("no audio parameters")?;
    let id = track.id;
    let time_base = track.time_base.map(|tb| (tb.numer.get(), tb.denom.get()));
    let decoder = symphonia::default::get_codecs().make_audio_decoder(&params, &AudioDecoderOptions::default())?;
    let rate = params.sample_rate.context("the sample rate is unknown")?;
    let channels = params.channels.as_ref().map(|c| c.count()).context("the channels are unknown")?;
    if channels == 0 || rate < 8_000 {
        bail!("{channels} channels at {rate} Hz");
    }
    Ok(Opened { reader, decoder, track: id, codec: params.codec, rate, channels, time_base })
}

/// Opens the file at its sound: after an ID3v2 tag where it has one, else from its start, and from its start where
/// the sound cannot be opened after the tag. The tag holds nothing the decoder needs (the tags are read elsewhere), and
/// some it cannot get past: a large ID3v2.4 tag let the probe succeed and every frame then decode to nothing, so a
/// whole album was reported without sound while it played (Roll the Dice, 2026-11-02; the same file with its tag
/// taken off was analysed).
pub fn open(path: &Path) -> Result<Opened> {
    let start = after_id3(path);
    if start == 0 {
        return open_from(path, 0);
    }
    match open_from(path, start) {
        Ok(o) => Ok(o),
        Err(e) => open_from(path, 0).map_err(|e2| anyhow!("after the ID3 tag: {e:#}; from the start too: {e2:#}")),
    }
}

/// A file's sound decoded whole, as a gate looks at it (0.9.8, single-track replacement): its rate, channels and
/// length, how many frames would not decode, what it is coded in and how many bytes its sound is (for its bitrate).
pub struct Walked {
    pub rate: u32,
    pub channels: usize,
    pub frames: u64,
    pub damaged: u32,
    pub codec: AudioCodecId,
    pub bytes: u64,
}

/// Decodes every packet of the file, handing each one's sound (planar, -1..1) to `each`; a damaged frame is counted
/// and skipped, as the analysis skips it.
pub fn walk(path: &Path, mut each: impl FnMut(&[Vec<f32>], u32, usize)) -> Result<Walked> {
    let mut o = open(path)?;
    let mut w = Walked { rate: o.rate, channels: o.channels, frames: 0, damaged: 0, codec: o.codec, bytes: 0 };
    let mut scratch: Vec<Vec<f32>> = Vec::new();
    loop {
        let packet = match o.reader.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(SymphoniaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(anyhow!("reading {}: {e}", path.display())),
        };
        if packet.track_id != o.track {
            continue;
        }
        w.bytes += packet.data.len() as u64;
        let decoded = match o.decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymphoniaError::DecodeError(_)) => {
                w.damaged += 1;
                continue;
            }
            Err(e) => return Err(anyhow!("decoding {}: {e}", path.display())),
        };
        let n = decoded.frames();
        if n == 0 {
            continue;
        }
        decoded.copy_to_vecs_planar::<f32>(&mut scratch);
        if scratch.len() != w.channels {
            bail!("the channel count changed mid-stream");
        }
        for p in scratch.iter_mut() {
            p.truncate(n);
        }
        each(&scratch, w.rate, w.channels);
        w.frames += n as u64;
    }
    if w.frames == 0 {
        bail!("no sound in {}", path.display());
    }
    Ok(w)
}

/// A file's sound read from any frame (0.9.9, Tape rewind): opened as the analysis opens it (an MP3 behind a large
/// ID3v2 tag too), moved to a frame, then decoded a packet at a time.
pub struct Reading(Opened);

impl Reading {
    pub fn open(path: &Path) -> Result<Self> {
        open(path).map(Self)
    }

    pub fn rate(&self) -> u32 {
        self.0.rate
    }

    pub fn channels(&self) -> usize {
        self.0.channels
    }

    /// Moves to the packet holding `frame`; returns the frame that packet starts at, where decoding continues.
    pub fn seek(&mut self, frame: u64) -> Result<u64> {
        let o = &mut self.0;
        // Packets' times are in the track's time base; most are 1 / the rate.
        let (numer, denom) = o.time_base.map_or((1, u64::from(o.rate)), |(n, d)| (u64::from(n), u64::from(d)));
        let ts = frame * denom / (numer * u64::from(o.rate));
        let to = o.reader.seek(SeekMode::Accurate, SeekTo::Timestamp { ts: Timestamp::from(ts as i64), track_id: o.track })?;
        o.decoder.reset();
        Ok(u64::try_from(to.actual_ts.get()).unwrap_or(0) * numer * u64::from(o.rate) / denom)
    }

    /// The next packet's sound (planar, -1..1) in `planes`; false at the end. A damaged packet is skipped, as the
    /// analysis skips it.
    pub fn next(&mut self, planes: &mut Vec<Vec<f32>>) -> Result<bool> {
        let o = &mut self.0;
        loop {
            let packet = match o.reader.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => return Ok(false),
                Err(SymphoniaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(false),
                Err(e) => return Err(anyhow!("reading: {e}")),
            };
            if packet.track_id != o.track {
                continue;
            }
            let decoded = match o.decoder.decode(&packet) {
                Ok(d) => d,
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(e) => return Err(anyhow!("decoding: {e}")),
            };
            let n = decoded.frames();
            if n == 0 {
                continue;
            }
            decoded.copy_to_vecs_planar::<f32>(planes);
            if planes.len() != o.channels {
                bail!("the channel count changed mid-stream");
            }
            for p in planes.iter_mut() {
                p.truncate(n);
            }
            return Ok(true);
        }
    }
}

/// A file's sound in mono, a packet at a time (Beat this!'s spectrogram, `app::beat_this`).
pub struct Mono {
    o: Opened,
    scratch: Vec<Vec<f32>>,
}

impl Mono {
    pub fn open(path: &Path) -> Result<Self> {
        Ok(Mono { o: open(path)?, scratch: Vec::new() })
    }

    pub fn rate(&self) -> u32 {
        self.o.rate
    }

    /// The next packet's frames appended to `out`, the channels' mean; false at the end.
    pub fn read(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        loop {
            let packet = match self.o.reader.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => return Ok(false),
                Err(SymphoniaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(false),
                Err(e) => return Err(anyhow!("reading: {e}")),
            };
            if packet.track_id != self.o.track {
                continue;
            }
            let decoded = match self.o.decoder.decode(&packet) {
                Ok(d) => d,
                // A damaged frame: silence as long as it, so what follows keeps its time (as ffmpeg conceals it).
                Err(SymphoniaError::DecodeError(_)) => {
                    let (numer, denom) = self.o.time_base.unwrap_or((1, self.o.rate));
                    let frames = packet.dur.get().saturating_mul(u64::from(numer)).saturating_mul(u64::from(self.o.rate)) / u64::from(denom.max(1));
                    if frames == 0 || frames > u64::from(self.o.rate) {
                        continue;
                    }
                    out.extend(std::iter::repeat_n(0.0, frames as usize));
                    return Ok(true);
                }
                Err(e) => return Err(anyhow!("decoding: {e}")),
            };
            let n = decoded.frames();
            if n == 0 {
                continue;
            }
            decoded.copy_to_vecs_planar::<f32>(&mut self.scratch);
            let ch = self.scratch.len().max(1);
            out.extend((0..n).map(|i| self.scratch.iter().map(|p| p.get(i).copied().unwrap_or(0.0)).sum::<f32>() / ch as f32));
            return Ok(true);
        }
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    // Shared with the tests of the crates above (test-utils): the helpers only its own tests call are idle there.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]

    /// A 16-bit stereo WAV of `secs` seconds at 44.1 kHz, each sample from `f(t)`.
    pub fn wav(name: &str, secs: f64, f: impl Fn(f64) -> f32) -> std::path::PathBuf {
        let rate = 44_100u32;
        let n = (secs * f64::from(rate)) as usize;
        let mut data = Vec::with_capacity(n * 4);
        for i in 0..n {
            let s = (f(i as f64 / f64::from(rate)).clamp(-1.0, 1.0) * 32767.0) as i16;
            data.extend_from_slice(&s.to_le_bytes());
            data.extend_from_slice(&s.to_le_bytes());
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * 4).to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&data);
        let path = std::env::temp_dir().join(format!("cratarr-analysis-{}-{name}.wav", std::process::id()));
        std::fs::write(&path, out).unwrap();
        path
    }

    /// Short noise bursts at `clicks` (seconds), each `loud(k)` (0..=1), over `secs` seconds.
    pub fn click_track(name: &str, secs: f64, clicks: &[f64], loud: impl Fn(usize) -> f32) -> std::path::PathBuf {
        let clicks = clicks.to_vec();
        wav(name, secs, move |t| {
            let k = clicks.partition_point(|c| *c <= t);
            if k == 0 {
                return 0.0;
            }
            let into = t - clicks[k - 1];
            if into >= 0.02 {
                return 0.0;
            }
            (((t * 12_345.678).sin() * 43_758.545).fract() as f32 - 0.5) * 1.6 * (1.0 - into as f32 / 0.02) * loud(k - 1)
        })
    }
}
