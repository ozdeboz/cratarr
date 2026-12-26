//! The face: two names of one use the test helpers alone read, which the compiler says unread apart, one with no fix.

#[cfg(any(test, feature = "test-utils"))]
use crate::meter::{Scale, Spins};
use crate::meter::Level;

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
