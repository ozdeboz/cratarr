//! The user data.

/// A name, loud.
macro_rules! loud {
    ($s:expr) => {
        $s.to_uppercase()
    };
}

pub mod words;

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

    /// The name's length and the count.
    pub fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count
    }

    /// The weight, doubled.
    pub fn doubled(&self) -> u32 {
        self.weight() * 2
    }
}

/// A name, quiet: listening's.
pub fn quiet(name: &str) -> String {
    name.to_lowercase()
}
