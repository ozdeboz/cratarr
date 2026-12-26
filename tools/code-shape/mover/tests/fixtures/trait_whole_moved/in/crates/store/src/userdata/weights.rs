//! Listening's weights of the user data.

use super::UserData;

impl UserData {
    /// The name's length and the count: listening's.
    pub fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count
    }

    /// The weight, doubled: listening's.
    pub fn doubled(&self) -> u32 {
        self.weight() * 2
    }
}
