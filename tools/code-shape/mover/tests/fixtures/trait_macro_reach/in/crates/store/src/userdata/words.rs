//! The user data's words.
use super::UserData;

impl UserData {
    /// The name's words.
    pub fn words(&self) -> usize {
        self.name.split(' ').count()
    }
}

impl UserData {
    /// The name, shouted with its count: listening's.
    pub fn shouted(&self) -> String {
        loud!(self.name) + &self.count.to_string()
    }
}
