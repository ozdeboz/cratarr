//! The user data's words.
use super::UserData;

impl UserData {
    /// The name's words.
    pub fn words(&self) -> usize {
        self.name.split(' ').count()
    }

    /// The name, shouted with its count: listening's.
    pub fn shouted(&self) -> String {
        self.name.to_uppercase() + &self.count.to_string() + super::marks::MARK
    }
}
