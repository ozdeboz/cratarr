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
    // Shared with the crates above (test-utils): idle where no test calls it.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]
    use super::UserData;
    use crate::userdata as data;
    use data::UserData as Data;
    pub use crate::marks::{LOUD, quiet};

    /// User data of a count of two, named with two words.
    pub fn named() -> Data {
        let mut ud = Data::new(2);
        ud.name = format!("a b{}", quiet());
        ud
    }

    /// User data of a count of two, named with three words: the store's tests'.
    pub fn three_words() -> UserData {
        let mut ud = UserData::new(2);
        ud.name = "a b c".to_string();
        ud
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;

    /// Its shout: the name in capitals, marked, then its count and weight.
    #[test]
    fn shouts() {
        assert_eq!(named().shouted(), "A B!7!");
        assert!(named().shouted().ends_with(LOUD));
    }

    /// Its words: three, staying in the store.
    #[test]
    fn counts_words() {
        assert_eq!(three_words().words(), 3);
    }
}
