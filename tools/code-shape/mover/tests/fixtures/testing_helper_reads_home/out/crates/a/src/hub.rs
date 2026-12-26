//! The hub.

/// The hub: a count.
pub struct Hub(pub u32);

/// The pace: staying, read by the round going.
pub const PACE: u32 = 3;

/// A hub of the pace: staying, read by the round going.
pub fn paced() -> Hub {
    Hub(PACE)
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// A hub of one, staying.
    pub fn one() -> Hub {
        Hub(1)
    }
}
