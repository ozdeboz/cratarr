//! The user data.

/// The user data: a count and a name.
pub struct UserData {
    count: u32,
    pub name: String,
    /// How often it was seen, for tests.
    #[cfg(any(test, feature = "test-utils"))]
    seen: u32,
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self {
            count,
            name: String::new(),
            #[cfg(any(test, feature = "test-utils"))]
            seen: 0,
        }
    }

    /// The name's length and the count: listening's.
    pub fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count
    }

    /// The weight, doubled: listening's.
    pub fn doubled(&self) -> u32 {
        self.weight() * 2
    }

    /// The weight and how often it was seen, for tests: listening's.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn tested(&self) -> u32 {
        self.weight() + self.seen
    }
}
