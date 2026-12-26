//! Rhythm (0.15, the owner, 2026-11-02): four on the floor as a score, and the time signature.
//!
//! - **Four on the floor:** a kick on every beat and few between. The kicks are the low band's hits (below about
//!   120 Hz: two low-pass filters, 24 dB an octave), picked from its loudness in hundredths of a second where it rises
//!   sharply against what came before. The score is the share of beats a kick lands on, within the stretches that have
//!   kicks at all (a breakdown does not count against it), times the share of kicks that land on a beat, times how much
//!   of the track has kicks (half or more counts whole). 0 to 1; `FOUR_ON_THE_FLOOR` and over is four on the floor.
//! - **The time signature:** from Beat this!'s downbeats (decision 0049, amended): the beats in each bar, the most
//!   common count, sure as the share of bars that have it. 4/4 and 3/4 come out sure; odd meters less so.
/// At least this many bars for a time signature, and this share agreeing.
const FEWEST_BARS: usize = 8;
pub const AGREEING: f32 = 0.6;

/// The time signature from Beat this!'s beats and downbeats (s, in order): beats a bar and how sure (the share of bars
/// with that many). None with too few bars, or none agreeing enough.
pub fn meter(beats: &[f64], downbeats: &[f64]) -> Option<(u8, f32)> {
    let mut counts = std::collections::BTreeMap::<usize, usize>::new();
    let mut bars = 0;
    for w in downbeats.windows(2) {
        let n = beats.partition_point(|b| *b < w[1] - 0.015) - beats.partition_point(|b| *b < w[0] - 0.015);
        if (2..=12).contains(&n) {
            *counts.entry(n).or_default() += 1;
            bars += 1;
        }
    }
    if bars < FEWEST_BARS {
        return None;
    }
    let (n, c) = counts.into_iter().max_by_key(|(n, c)| (*c, std::cmp::Reverse(*n)))?;
    let sure = c as f32 / bars as f32;
    (sure >= AGREEING).then_some((n as u8, sure))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every(from: f64, step: f64, n: usize) -> Vec<f64> {
        (0..n).map(|i| from + step * i as f64).collect()
    }

    #[test]
    fn the_time_signature_is_the_beats_a_bar_most_bars_have() {
        let beats = every(0.0, 0.5, 64);
        let four: Vec<f64> = beats.iter().step_by(4).copied().collect();
        assert_eq!(meter(&beats, &four), Some((4, 1.0)));
        let three: Vec<f64> = beats.iter().step_by(3).copied().collect();
        assert_eq!(meter(&beats, &three), Some((3, 1.0)));
        // Mostly four, a bar of two now and then: still 4/4, a little less sure.
        let mut mixed: Vec<f64> = Vec::new();
        let mut i = 0;
        for bar in 0..15 {
            mixed.push(beats[i]);
            i += if bar % 5 == 4 { 2 } else { 4 };
        }
        let (n, sure) = meter(&beats, &mixed).unwrap();
        assert!(n == 4 && (AGREEING..1.0).contains(&sure), "{n} {sure}");
        assert_eq!(meter(&beats, &four[..9]), Some((4, 1.0)), "eight bars are enough");
        assert_eq!(meter(&beats, &four[..8]), None, "seven are too few");
    }

    /// A bar's first beat may be heard a little before its downbeat: up to 15 ms, the edge itself too, it is the new bar's.
    #[test]
    fn a_beat_up_to_15_ms_before_a_downbeat_is_its_bars_first() {
        let downbeats = every(1.0, 2.0, 10);
        let beats: Vec<f64> = downbeats.iter().flat_map(|d| [d - 0.015, d + 0.5, d + 1.0, d + 1.5]).collect();
        assert_eq!(meter(&beats, &downbeats), Some((4, 1.0)));
    }
}
