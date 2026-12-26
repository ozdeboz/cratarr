//! The user data.

/// The user data: a count and a name.
pub struct UserData {
    count: u32,
    pub name: String,
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new() }
    }

    /// The name's length and the count: listening's.
    pub fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count
    }

    /// The weight, doubled: listening's.
    pub fn doubled(&self) -> u32 {
        self.weight() * 2
    }
}

/// The user data's steps.
pub mod steps {
    /// A step: a count, staying.
    pub struct Step(pub u32);

    /// Test support, for the tests here and the crates' above.
    #[cfg(any(test, feature = "test-utils"))]
    pub mod testing {
        use super::*;

        /// A step of two: listening's.
        pub fn two() -> Step {
            Step(2)
        }

        /// A step of one, staying.
        pub fn one() -> Step {
            Step(1)
        }
    }
}
