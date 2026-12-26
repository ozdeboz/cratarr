//! The user data.

/// The user data: a count and a name.
pub struct UserData {
    count: u32,
    pub name: String,
}

impl UserData {
    /// Its `count`, read by a handle's method (an accessor the move made).
    pub fn count(&self) -> u32 {
        self.count
    }
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new() }
    }
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// Two, a doubled one.
    pub const TWO: u32 = 2;
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::testing::*;

    /// A new user data is unnamed.
    #[test]
    fn unnamed() {
        assert_eq!(UserData::new(3).name.len() as u32 + TWO, 2);
    }
}
