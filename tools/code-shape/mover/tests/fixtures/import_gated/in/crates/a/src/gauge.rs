//! The gauge.

use crate::meter::Reads;
use crate::meter::{Level, Mark, Meter, Scale};

/// The level of a meter on a scale, past a mark: going to b.
pub fn level_of(meter: &Meter, scale: &Scale, mark: &Mark) -> Level {
    Level(meter.count() * scale.0 + mark.0)
}

/// Whether a level is full: staying.
pub fn full(level: &Level) -> bool {
    level.0 >= 10
}

/// What the tests above build on.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// A scale of two.
    pub fn doubled() -> Scale {
        Scale(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_of_ten_is_full() {
        assert!(full(&Level(Meter(5).count() * testing::doubled().0)));
    }
}
