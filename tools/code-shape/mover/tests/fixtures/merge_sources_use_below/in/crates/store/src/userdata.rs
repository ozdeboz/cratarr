//! The user data.
pub mod words;

/// What a shout ends with.
const MARK: &str = "!";

/// A name's length, its spaces around it left out.
fn tidy(name: &str) -> u32 {
    identity(name.trim().len() as u32)
}

use std::convert::identity;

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
