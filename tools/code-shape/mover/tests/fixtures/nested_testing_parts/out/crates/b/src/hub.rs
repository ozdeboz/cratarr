//! The hub.

/// The hub's steps.
pub mod steps {
    /// Test support, for the tests here and the crates' above.
    #[cfg(any(test, feature = "test-utils"))]
    pub mod testing {
        use fix_a::hub::steps::paced;

        /// A step's round: going to b, reading what stays by `super::*`.
        pub fn round() -> u32 {
            paced().0 + 1
        }
    }
}
