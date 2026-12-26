//! Lossless audio above a quality limit to FLAC at it: CD format, 16 bit at 44.1 kHz (decision 0013), or 24 bit at
//! 96 or 48 kHz (decision 0096's amendment). Pure Rust, so the image stays small: decode (symphonia), resample
//! (rubato), TPDF dither to the output's bit depth, encode (flacenc). Tags and pictures are copied (lofty).
//!
//! Memory is bounded and small, whatever the length of the track: audio streams through in chunks of a few thousand
//! frames and the FLAC frames go straight to disk. Only the source's tags and pictures are held whole.
//!
//! Blocking file operations; run on a blocking thread.
//!
//! The shape follows decision 0011: the decisions (what needs converting, to what rate, how long the output is, how
//! a sample is quantised) are pure functions; `to_flac_told` is the shell that reads and writes around them.
use serde::{Deserialize, Serialize};

/// The CD sample rate.
pub const CD_RATE: u32 = 44_100;
/// The CD bit depth.
pub const CD_BITS: u32 = 16;

/// A quality limit (decision 0096's amendment, the owner, 2026-11-02): the most bits and the highest sample rate a
/// lossless file keeps; one above it in either is converted down to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limit {
    pub bits: u32,
    pub rate: u32,
}

/// CD format: decision 0013's Keep, and an export's FLAC.
pub const CD: Limit = Limit { bits: CD_BITS, rate: CD_RATE };

// ---- The functional core ----

impl Limit {
    /// Above it: more in either sample rate or bit depth.
    pub fn exceeded_by(self, sample_rate: u32, bits_per_sample: u32) -> bool {
        sample_rate > self.rate || bits_per_sample > self.bits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HR96: Limit = Limit { bits: 24, rate: 96_000 };
    const HR48: Limit = Limit { bits: 24, rate: 48_000 };

    #[test]
    fn a_file_is_above_the_limit_by_its_rate_or_its_bits_never_at_it() {
        assert!(!HR96.exceeded_by(96_000, 24));
        assert!(HR96.exceeded_by(192_000, 24));
        assert!(HR96.exceeded_by(96_000, 32));
        assert!(HR48.exceeded_by(88_200, 16));
        assert!(!HR48.exceeded_by(48_000, 16));
    }
}
