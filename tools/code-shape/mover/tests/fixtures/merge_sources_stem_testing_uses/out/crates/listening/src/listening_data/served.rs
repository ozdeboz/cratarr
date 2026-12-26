//! What the trait's methods from `store`'s `userdata::served` read of their own file, as it held it.

#[cfg(any(test, feature = "test-utils"))]
use fix_store::userdata::UserData;

/// What a held name ends with.
pub(super) const HELD: &str = " (held)";

#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// User data of a test's name.
    pub fn named() -> UserData {
        UserData::new("Ash")
    }
}
