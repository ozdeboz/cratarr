//! How loud a file's sound is, a window at a time (`cratarr_rules::length` judges a length by it), heard in the one decode the gate
//! makes already (`acoustid::print`). Every channel counts: a mix to mono would lose what two channels hold against each other.

use cratarr_rules::length::{NOTHING_DB, WINDOW_MS};

/// Hears a file's sound a packet at a time ([`Levels::hear`]), then tells each window's level ([`Levels::finish`]).
pub struct Levels {
    /// A window's frames.
    window: usize,
    /// The window under way: its squares summed over every channel, and its frames.
    squares: f64,
    frames: usize,
    channels: usize,
    levels: Vec<f32>,
}

impl Levels {
    pub fn new(rate: u32) -> Self {
        Levels { window: (rate as usize * WINDOW_MS as usize / 1000).max(1), squares: 0.0, frames: 0, channels: 1, levels: Vec::new() }
    }

    /// One packet's sound, planar, -1..1.
    pub fn hear(&mut self, planes: &[Vec<f32>]) {
        self.channels = planes.len().max(1);
        for i in 0..planes.first().map_or(0, Vec::len) {
            self.squares += planes.iter().map(|p| f64::from(p[i]) * f64::from(p[i])).sum::<f64>();
            self.frames += 1;
            if self.frames == self.window {
                self.close();
            }
        }
    }

    fn close(&mut self) {
        let mean = std::mem::take(&mut self.squares) / (std::mem::take(&mut self.frames) * self.channels) as f64;
        self.levels.push((10.0 * mean.log10()).max(f64::from(NOTHING_DB)) as f32);
    }

    /// Each window's level (dBFS), the last one as long as what was left.
    pub fn finish(mut self) -> Vec<f32> {
        if self.frames > 0 {
            self.close();
        }
        self.levels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A full-scale square wave is 0 dBFS, half of it 6 dB less; digital silence is the floor, never minus infinity; a rest shorter
    /// than a window has its own level; and two channels against each other are heard, though their sum is nothing.
    #[test]
    fn each_window_has_the_level_of_every_channel() {
        let window = 800;
        let mut l = Levels::new(8_000);
        let stretch = |v: f32, n: usize| vec![vec![v; n], vec![-v; n]];
        l.hear(&stretch(1.0, window / 2));
        l.hear(&stretch(1.0, window / 2));
        l.hear(&stretch(0.5, window));
        l.hear(&stretch(0.0, window));
        l.hear(&stretch(0.5, 10));
        let got = l.finish();
        let want = [0.0, -6.02, NOTHING_DB, -6.02];
        assert_eq!(got.len(), want.len(), "{got:?}");
        assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.01), "{got:?}");
        assert!(Levels::new(44_100).finish().is_empty(), "nothing heard, no level");
    }
}
