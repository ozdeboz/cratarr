//! The user data's words.
use super::UserData;

impl UserData {
    /// The name's words.
    pub fn words(&self) -> usize {
        self.name.split(' ').count()
    }
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    // Shared with the crates above (test-utils): idle where no test calls it.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]
    use super::UserData;

    /// User data of a count of two, named with three words: the store's tests'.
    pub fn three_words() -> UserData {
        let mut ud = UserData::new(2);
        ud.name = "a b c".to_string();
        ud
    }
}

#[cfg(test)]
mod tests {
    use super::testing::three_words;

    /// Its words: three, staying in the store.
    #[test]
    fn counts_words() {
        assert_eq!(three_words().words(), 3);
    }
}
