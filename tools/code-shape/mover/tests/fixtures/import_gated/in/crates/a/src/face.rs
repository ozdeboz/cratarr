//! The face: two names of one use the test helpers alone read, which the compiler says unread apart, one with no fix.

use crate::meter::{Level, Scale, Spins};

/// What a meter spins on a scale: going to b.
pub fn spun(meter: &crate::meter::Meter, scale: &Scale) -> u32 {
    meter.spins() * scale.0
}

/// Whether a level is still, by its own spins: staying.
pub fn still(level: &Level) -> bool {
    level.spins() == 0
}

/// What the tests above build on.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// What an empty meter spins, on a scale of two.
    pub fn spun_on_two() -> u32 {
        crate::meter::Meter(0).spins() * Scale(2).0
    }
}
