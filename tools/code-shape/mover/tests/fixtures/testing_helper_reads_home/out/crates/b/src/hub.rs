//! The hub.

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use fix_a::hub::PACE;
    use fix_a::hub::paced;

    /// A hub's round: going to b, reading what stays by `super::*`.
    pub fn round() -> u32 {
        paced().0 + PACE
    }
}
