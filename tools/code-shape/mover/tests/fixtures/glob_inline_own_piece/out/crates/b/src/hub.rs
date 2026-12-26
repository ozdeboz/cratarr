//! The hub.

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use fix_a::hub::Hub;

    /// A hub of one.
    pub fn one() -> Hub {
        Hub(1)
    }
}
