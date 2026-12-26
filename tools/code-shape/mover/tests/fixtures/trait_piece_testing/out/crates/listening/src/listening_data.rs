//! Listening's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;

/// What listening asks of the user data.
pub trait ListeningData {
    /// The name's length and the count: listening's.
    fn weight(&self) -> u32;

    /// The weight, doubled: listening's.
    fn doubled(&self) -> u32;
}

impl ListeningData for UserData {
    fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count()
    }

    fn doubled(&self) -> u32 {
        self.weight() * 2
    }
}

/// The user data's steps.
pub mod steps {
    /// Test support, for the tests here and the crates' above.
    #[cfg(any(test, feature = "test-utils"))]
    pub mod testing {
        use fix_store::userdata::steps::Step;

        /// A step of two: listening's.
        pub fn two() -> Step {
            Step(2)
        }
    }
}
