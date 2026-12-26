//! The user data's words.
use super::{MARK, UserData};

/// A name in capitals, its spaces around it left out, marked.
fn tidy(name: &str) -> String {
    name.trim().to_uppercase() + MARK
}

impl UserData {
    /// The name's words.
    pub fn words(&self) -> usize {
        self.name.split(' ').count()
    }

    /// The name, shouted with its count and its weight: listening's.
    pub fn shouted(&self) -> String {
        tidy(&self.name) + &(self.count + self.weight()).to_string() + TWICE
    }
}

impl UserData {
    /// The name, cheered: playing's.
    pub fn cheered(&self) -> String {
        self.name.clone() + TWICE
    }
}

/// A shout's end, twice.
pub(crate) const TWICE: &str = "!!";
