//! The user data's words.
use super::{MARK, UserData};

impl UserData {
    /// The name's words.
    pub fn words(&self) -> usize {
        self.name.split(' ').count()
    }

    /// The name, shouted with its count and its weight: listening's.
    pub fn shouted(&self) -> String {
        self.name.trim().to_uppercase() + MARK + &(self.count + self.weight()).to_string() + MARK
    }
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::UserData;

    /// User data of a count of two, named with two words: its crate's alone.
    pub(crate) fn named() -> UserData {
        let mut ud = UserData::new(2);
        ud.name = "a b".to_string();
        ud
    }
}

#[cfg(test)]
mod tests {
    use super::testing::named;

    /// Its shout: the name in capitals, marked, then its count and weight.
    #[test]
    fn shouts() {
        assert_eq!(named().shouted(), "A B!7!");
    }
}
