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
use serde::{Deserialize, Serialize};

/// The loudness histogram's range and step (LUFS): blocks below the bottom are R128's absolute gate.
pub const LOWEST: f64 = -70.0;
const HIGHEST: f64 = 5.0;
pub const STEP: f64 = 0.1;
pub const BINS: usize = ((HIGHEST - LOWEST) / STEP) as usize;

/// Gating blocks by loudness: (bin, count), bin `i` covering LOWEST + i * 0.1 LUFS; only bins that hold any.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Loudness(pub Vec<(u16, u32)>);

impl Loudness {
    pub fn of(bins: &[u32]) -> Self {
        Loudness(bins.iter().enumerate().filter(|(_, n)| **n > 0).map(|(i, n)| (i as u16, *n)).collect())
    }

    /// R128's integrated loudness over these blocks: the absolute gate (-70) is the histogram's bottom; the relative
    /// gate is 10 LU under the mean of what passed it. None without any block.
    pub fn integrated(merged: &[u32]) -> Option<f64> {
        let energy = |i: usize| 10f64.powf((LOWEST + (i as f64 + 0.5) * STEP + 0.691) / 10.0);
        let mean = |from: usize| {
            let (sum, n) = merged.iter().enumerate().skip(from).fold((0.0, 0u64), |(s, n), (i, c)| (s + energy(i) * f64::from(*c), n + u64::from(*c)));
            (n > 0).then(|| sum / n as f64)
        };
        let ungated = mean(0)?;
        let relative = -0.691 + 10.0 * ungated.log10() - 10.0;
        let from = (((relative - LOWEST) / STEP).floor().max(0.0) as usize).min(BINS);
        mean(from).map(|m| -0.691 + 10.0 * m.log10())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A histogram with these blocks: (bin, count).
    fn histogram(blocks: &[(usize, u32)]) -> Vec<u32> {
        let mut bins = vec![0; BINS];
        for (i, n) in blocks {
            bins[*i] = *n;
        }
        bins
    }

    #[test]
    fn the_histogram_runs_from_70_under_to_5_over_in_tenths() {
        assert_eq!(BINS, 750);
    }

    #[test]
    fn the_bins_that_hold_a_block_are_kept() {
        assert_eq!(Loudness::of(&[0, 3, 0, 1]), Loudness(vec![(1, 3), (3, 1)]));
    }

    /// Bin 520 is -18.0 to -17.9 LUFS, its blocks taken at its middle. By hand: 100 of them and one near 10 LU lower come to
    /// -17.9889, so the gate stands at -27.9889, in bin 420.
    #[test]
    fn the_loudness_is_the_mean_of_the_blocks_down_to_10_lu_under_it() {
        let is = |blocks: &[(usize, u32)], lufs: f64| {
            let got = Loudness::integrated(&histogram(blocks)).unwrap();
            assert!((got - lufs).abs() < 1e-6, "{blocks:?}: {got}, not {lufs}");
        };
        is(&[(520, 7)], -17.95);
        is(&[(520, 3), (470, 1)], -18.764156);
        is(&[(520, 100), (420, 1)], -17.988873);
        is(&[(520, 100), (419, 1)], -17.95);
        assert_eq!(Loudness::integrated(&histogram(&[])), None, "no block, no loudness");
    }
}
