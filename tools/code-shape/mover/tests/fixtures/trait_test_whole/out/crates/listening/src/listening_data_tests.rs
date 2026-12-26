//! The tests of listening's methods on the user data, moved with them.

#[cfg(test)]
mod tally {
    use super::super::*;
    use fix_store::userdata::UserData;

    /// One's weight, doubled.
    #[test]
    fn doubles() {
        assert_eq!(UserData::new(1).doubled(), 2);
    }
}
