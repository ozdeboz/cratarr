//! The user data.

/// The user data: a count and a name.
pub struct UserData {
    count: u32,
    pub name: String,
}

impl UserData {
    /// Its `count`, read by a handle's method (an accessor the move made).
    pub fn count(&self) -> u32 {
        self.count
    }
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new() }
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

        /// A step of one, staying.
        pub fn one() -> Step {
            Step(1)
        }
    }
}
