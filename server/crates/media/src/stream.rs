//! Local playback's audio (decision 0022): a track's file as the browser's continuous stream (MSE) takes it.
//!
//! - **FLAC** is repackaged, never re-encoded, into fragmented MP4 (browsers take FLAC in MSE only that way): an init
//!   segment (`ftyp`, `moov` with an `fLaC` sample entry carrying the file's STREAMINFO in `dfLa`), then fragments of
//!   about a second (`moof` + `mdat`), each holding the FLAC frames exactly as they are in the file. symphonia reads
//!   the frames one at a time, so memory stays at about one fragment (production runs within 64 MB).
//! - **MP3** goes to the stream as it is; the page trims it by its LAME header. Asked to start later (`mp3_from`), it
//!   starts at a frame boundary near that moment and says that frame's time.
//!
//! The FLAC-in-ISOBMFF layout follows the "Encapsulation of FLAC in ISO Base Media File Format" specification
//! (xiph.org); the boxes follow ISO/IEC 14496-12.
use std::fs::File;
use std::path::Path;

use crate::tags::mp3_info;
use crate::tags::mp3_frame;

/// An MP3's sound as its frames run (0.9.14, Health's fixes): where its first sound frame is (after the info frame
/// where there is one), how many whole frames follow one another to where they stop (its end, or where the file is
/// cut), and where that is. Reads the whole file's headers once.
pub fn mp3_walk(path: &Path) -> Option<(u64, u64, u64)> {
    use std::io::{BufReader, Read, Seek, SeekFrom};
    let info = mp3_info(path)?;
    let size = std::fs::metadata(path).ok()?.len();
    let first = if info.has_info { info.start + info.first_len } else { info.start };
    let mut f = BufReader::with_capacity(64 * 1024, File::open(path).ok()?);
    f.seek(SeekFrom::Start(first)).ok()?;
    let (mut at, mut frames) = (first, 0u64);
    loop {
        let mut h = [0u8; 4];
        if f.read_exact(&mut h).is_err() {
            break;
        }
        let Some((len, ..)) = mp3_frame(h) else { break };
        if at + len > size {
            break;
        }
        frames += 1;
        at += len;
        if f.seek_relative(i64::try_from(len).ok()? - 4).is_err() {
            break;
        }
    }
    Some((first, frames, at))
}
