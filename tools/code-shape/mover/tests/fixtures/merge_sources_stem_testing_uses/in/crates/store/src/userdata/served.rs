//! What the user data serves.
use super::UserData;

/// What a held name ends with.
const HELD: &str = " (held)";

impl UserData {
    /// The name, held: listening's.
    pub fn held(&self) -> String {
        self.name.clone() + HELD
    }
}

#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// User data of a test's name.
    pub fn named() -> UserData {
        UserData::new("Ash")
    }
}
