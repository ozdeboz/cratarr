//! The user data's words.
use super::UserData;

/// A name, shouted: staying with its file.
pub struct Shout(pub String);

impl UserData {
    /// The name's words.
    pub fn words(&self) -> usize {
        self.name.split(' ').count()
    }

    /// The name, shouted with its count: listening's.
    pub fn shouted(&self) -> Shout {
        Shout(self.name.to_uppercase() + &self.count.to_string())
    }
}
