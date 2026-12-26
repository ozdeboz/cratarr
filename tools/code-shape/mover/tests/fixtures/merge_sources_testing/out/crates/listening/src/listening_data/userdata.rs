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

    /// User data counting a name's letters: listening's tests'.
    pub fn tidied(name: &str) -> UserData {
        UserData::new(name.trim().len() as u32)
    }
}
