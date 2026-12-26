//! The user data's words.

/// A name to shout.
pub struct Shout {
    pub name: String,
}

impl Shout {
    /// The name, shouted: listening's.
    pub fn shouted(&self) -> String {
        self.name.to_uppercase()
    }
}
