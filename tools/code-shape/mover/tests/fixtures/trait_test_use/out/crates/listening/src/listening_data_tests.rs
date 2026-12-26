//! The tests of listening's methods on the user data, moved with them.

#[cfg(test)]
mod tests {
    use fix_store::userdata::UserData;
    use crate::listening_data::ListeningData;

    /// User data of one.
    fn one() -> UserData {
        UserData::new(1)
    }

    /// One's weight, doubled.
    #[test]
    fn doubles() {
        assert_eq!(one().doubled(), 2);
    }
}
