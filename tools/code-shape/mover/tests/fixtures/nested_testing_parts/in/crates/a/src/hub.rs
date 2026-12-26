//! The hub.

/// The hub's steps.
pub mod steps {
    /// A step: a count, staying.
    pub struct Step(pub u32);

    /// A step of the pace: staying, read by the round going.
    pub fn paced() -> Step {
        Step(3)
    }

    /// Test support, for the tests here and the crates' above.
    #[cfg(any(test, feature = "test-utils"))]
    pub mod testing {
        use super::*;

        /// A step's round: going to b, reading what stays by `super::*`.
        pub fn round() -> u32 {
            paced().0 + 1
        }

        /// A step of one, staying.
        pub fn one() -> Step {
            Step(1)
        }
    }
}
