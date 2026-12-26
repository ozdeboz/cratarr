//! The user data's counts.
use super::UserData;

/// What a count is tripled by.
const BASE: u32 = 3;

/// A count by the base.
fn by_base(n: u32) -> u32 {
    n * BASE
}

impl UserData {
    /// The count, tripled: listening's.
    pub fn tripled(&self) -> u32 {
        by_base(self.count)
    }

    /// The count, halved: the store's.
    pub fn halved(&self) -> u32 {
        self.count / 2
    }
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::UserData;

    /// User data of a count of three, unnamed.
    pub fn three() -> UserData {
        UserData::new(3)
    }

    /// User data of a count of four, unnamed: the store's tests'.
    pub fn four() -> UserData {
        UserData::new(4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::testing::{four, three};

    /// Three, tripled by the base, which a format string alone names here.
    #[test]
    fn triples() {
        assert_eq!(UserData::new(3).tripled(), by_base(3));
        assert_eq!(format!("{BASE}"), "3");
    }

    /// Four, halved: staying in the store.
    #[test]
    fn halves() {
        assert_eq!(four().halved(), 2);
    }
}
