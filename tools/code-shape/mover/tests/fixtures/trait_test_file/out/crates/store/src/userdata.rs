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

/// The doubling's tests.
#[cfg(test)]
mod doubled_tests;
