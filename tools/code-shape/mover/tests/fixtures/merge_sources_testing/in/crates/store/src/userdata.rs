//! The user data.
pub mod words;

/// What a shout ends with.
const MARK: &str = "!";

/// A name's length, its spaces around it left out.
fn tidy(name: &str) -> u32 {
    name.trim().len() as u32
}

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
        tidy(&self.name) + self.count
    }

    /// The weight, doubled: listening's.
    pub fn doubled(&self) -> u32 {
        self.weight() * 2
    }
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::UserData;

    /// User data counting a name's letters: listening's tests'.
    pub fn tidied(name: &str) -> UserData {
        UserData::new(name.trim().len() as u32)
    }
}
