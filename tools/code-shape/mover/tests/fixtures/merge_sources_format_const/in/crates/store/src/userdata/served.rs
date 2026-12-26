//! What the user data serves.
use super::UserData;

/// What a held name ends with.
const HELD: &str = " (held)";

impl UserData {
    /// The name, held: listening's.
    pub fn held(&self) -> String {
        format!("{}{HELD}", self.name)
    }
}
