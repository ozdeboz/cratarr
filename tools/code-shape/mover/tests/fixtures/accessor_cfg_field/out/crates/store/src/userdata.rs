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
    /// Its `count`, read by a handle's method (an accessor the move made).
    pub fn count(&self) -> u32 {
        self.count
    }

    /// Its `seen`, read by a handle's method (an accessor the move made).
    #[cfg(any(test, feature = "test-utils"))]
    pub fn seen(&self) -> u32 {
        self.seen
    }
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
}
