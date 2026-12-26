//! The user data's counts.
use super::UserData;

impl UserData {
    /// The count, tripled: listening's.
    pub fn tripled(&self) -> u32 {
        self.count * 3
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
}

#[cfg(test)]
mod tests {
    use super::testing::three;

    /// Three, tripled.
    #[test]
    fn triples() {
        assert_eq!(three().tripled(), 9);
    }
}
