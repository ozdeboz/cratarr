//! The user data's folders.
use super::UserData;

impl UserData {
    /// The name's length: listening's.
    pub fn weight(&self) -> usize {
        self.name.len()
    }
}
