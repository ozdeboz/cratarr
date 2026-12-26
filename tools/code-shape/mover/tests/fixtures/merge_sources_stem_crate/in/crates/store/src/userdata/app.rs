//! The user data's words, named as the app crate is.
use super::{MARK, UserData};

/// A name in capitals, its spaces around it left out, marked.
fn tidy(name: &str) -> String {
    name.trim().to_uppercase() + MARK
}

impl UserData {
    /// The name, shouted with its count and its weight: listening's.
    pub fn shouted(&self) -> String {
        tidy(&self.name) + &(self.count + self.weight()).to_string() + MARK
    }

    /// The name, said loud: the app's.
    pub fn loud(&self) -> String {
        self.name.to_uppercase()
    }
}
