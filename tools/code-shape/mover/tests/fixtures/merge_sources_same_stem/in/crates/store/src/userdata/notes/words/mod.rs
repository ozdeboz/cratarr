//! The user data's noted words.
use crate::userdata::UserData;

/// A name's first letter, its spaces around it left out.
fn tidy(name: &str) -> String {
    name.trim().chars().take(1).collect()
}

impl UserData {
    /// The name's first letter, noted: listening's.
    pub fn noted(&self) -> String {
        tidy(&self.name)
    }
}
