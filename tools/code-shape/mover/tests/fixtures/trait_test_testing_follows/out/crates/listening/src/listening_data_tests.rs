//! The tests of listening's methods on the user data, moved with them.

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// Three, one more than a doubled one.
    pub(super) fn three() -> u32 {
        3
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::testing::*;
    use fix_store::userdata::testing::TWO;
    use fix_store::userdata::UserData;

    /// User data of one.
    fn one() -> UserData {
        UserData::new(1)
    }

    /// One's weight, doubled.
    #[test]
    fn doubles() {
        assert_eq!(one().doubled(), TWO);
        assert_eq!(one().doubled() + 1, three());
    }
}
