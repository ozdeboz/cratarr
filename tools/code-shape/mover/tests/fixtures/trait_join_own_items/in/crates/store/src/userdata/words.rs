//! The user data's words.
use super::{MARK, UserData};

impl UserData {
    /// The name's words.
    pub fn words(&self) -> usize {
        self.name.split(' ').count()
    }

    /// The name, shouted with its count and its weight: listening's.
    pub fn shouted(&self) -> String {
        self.name.to_uppercase() + &(self.count + self.weight()).to_string() + MARK
    }
}
