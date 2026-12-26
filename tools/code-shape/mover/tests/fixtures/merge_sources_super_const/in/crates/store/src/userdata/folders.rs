//! The user data's folders.
use super::UserData;
use super::served::HELD;

impl UserData {
    /// The name's length, held: listening's.
    pub fn weight(&self) -> usize {
        self.name.len() + HELD.len()
    }
}

impl UserData {
    /// The name, held and cheered: playing's.
    pub fn cheered(&self) -> String {
        format!("{}{HELD}!", self.name)
    }
}
