//! What the user data serves.
use super::UserData;

/// A name, held.
pub fn held_of(name: &str) -> String {
    format!("{name} (held)")
}

impl UserData {
    /// The name, held: listening's.
    pub fn held(&self) -> String {
        held_of(&self.name)
    }
}
