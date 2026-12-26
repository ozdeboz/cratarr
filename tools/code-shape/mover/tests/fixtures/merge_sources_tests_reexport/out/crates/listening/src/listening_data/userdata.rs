//! What the trait's methods from `store`'s `userdata` read of their own file, as it held it.

/// What a shout ends with.
pub(super) const MARK: &str = "!";

/// A name's length, its spaces around it left out.
pub(super) fn tidy(name: &str) -> u32 {
    name.trim().len() as u32
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use fix_store::userdata::UserData;

    /// User data of a count of one, unnamed.
    pub fn one() -> UserData {
        UserData::new(1)
    }
}

#[cfg(test)]
mod tests {
    use crate::listening_data::ListeningData;
    use super::testing::one;

    /// One's weight, doubled.
    #[test]
    fn doubles() {
        assert_eq!(one().doubled(), 2);
    }
}
