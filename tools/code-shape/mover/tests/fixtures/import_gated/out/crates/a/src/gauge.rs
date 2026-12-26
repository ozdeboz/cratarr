//! The gauge.

#[cfg(test)]
use crate::meter::Reads;
#[cfg(test)]
use crate::meter::Meter;
#[cfg(any(test, feature = "test-utils"))]
use crate::meter::Scale;
use crate::meter::Level;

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
