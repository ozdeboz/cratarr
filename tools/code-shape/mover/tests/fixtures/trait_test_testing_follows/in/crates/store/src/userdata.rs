//! The user data.

/// The user data: a count and a name.
pub struct UserData {
    count: u32,
    pub name: String,
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new() }
    }

    /// The name's length and the count: listening's.
    pub fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count
    }

    /// The weight, doubled: listening's.
    pub fn doubled(&self) -> u32 {
        self.weight() * 2
    }
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// Two, a doubled one.
    pub const TWO: u32 = 2;

    /// Three, one more than a doubled one.
    pub(super) fn three() -> u32 {
        3
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::testing::*;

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

    /// A new user data is unnamed.
    #[test]
    fn unnamed() {
        assert_eq!(UserData::new(3).name.len() as u32 + TWO, 2);
    }
}
