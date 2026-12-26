//! The tests of listening's methods on the user data, moved with them.

#[cfg(test)]
mod tests {
    use super::super::twice;
    use super::super::*;
    use fix_store::userdata::UserData;

    /// User data of one.
    fn one() -> UserData {
        UserData::new(1)
    }

    /// One's weight, doubled.
    #[test]
    fn doubles() {
        assert_eq!(one().doubled(), twice(1));
    }

    /// A count past the most weighs the most, doubled.
    #[test]
    fn most_doubled() {
        let most = super::super::LIMIT;
        assert!(UserData::new(99).doubled() <= twice(most), "under {}", super::super::LIMIT);
    }
}
