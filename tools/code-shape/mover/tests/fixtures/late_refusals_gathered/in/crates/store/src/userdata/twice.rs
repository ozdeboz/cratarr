//! The user data, doubled.
use super::UserData;

impl UserData {
    /// The name's length, doubled: listening's.
    pub fn doubled(&self) -> u32 {
        self.name.len() as u32 * 2
    }
}
