//! The hub.

/// The hub: a count.
pub struct Hub(pub u32);

/// The pace: staying, read by the round going.
const PACE: u32 = 3;

/// A hub of the pace: staying, read by the round going.
pub fn paced() -> Hub {
    Hub(PACE)
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// A hub's round: going to b, reading what stays by `super::*`.
    pub fn round() -> u32 {
        paced().0 + PACE
    }

    /// A hub of one, staying.
    pub fn one() -> Hub {
        Hub(1)
    }
}
