//! Shouting, as the store has it.

/// Whether the store shouts.
pub fn loud() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use crate::userdata::UserData;

    /// One's shout, of no name.
    #[test]
    fn shouts() {
        assert_eq!(UserData::new(1).shouted(), "!2!");
        assert_eq!(crate::userdata::words::testing::named().shouted(), "A B!7!");
    }
}
