//! The tests of listening's methods on the user data, moved with them.

#[cfg(test)]
mod tests {
    use super::super::*;
    use std::collections::BTreeSet;
    use fix_store::userdata::UserData;

    /// User data of one.
    fn one() -> UserData {
        UserData::new(1)
    }

    /// One's weight, doubled.
    #[test]
    fn doubles() {
        let doubled: BTreeSet<u32> = BTreeSet::from([one().doubled()]);
        assert!(doubled.contains(&2));
    }
}
