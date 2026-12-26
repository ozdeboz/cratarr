//! What the user data serves.
use super::UserData;

/// What a held name ends with: its sibling reads it too.
pub(super) const HELD: &str = " (held)";

impl UserData {
    /// The name, held: listening's.
    pub fn held(&self) -> String {
        self.name.clone() + HELD
    }
}
