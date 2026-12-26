//! What the user data serves.
use crate::userdata::UserData;

/// A name held.
#[derive(Debug, PartialEq)]
pub struct Held {
    pub name: String,
}

/// A name, held.
pub fn held_of(name: &str) -> String {
    format!("{name} (held)")
}

impl UserData {
    /// The name, held: listening's.
    pub fn held(&self) -> String {
        held_of(&self.name)
    }

    /// The name, as held: listening's.
    pub fn as_held(&self) -> Held {
        Held { name: self.name.clone() }
    }
}
