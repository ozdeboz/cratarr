//! What the user data serves.
use super::UserData;

/// What a held name ends with.
const HELD: &str = " (held)";

impl UserData {
    /// The name, held: listening's.
    pub fn held(&self) -> String {
        self.name.clone() + HELD
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_name_ends_held() {
        assert_eq!(UserData::new("Noor").held(), format!("Noor{HELD}"));
    }
}
