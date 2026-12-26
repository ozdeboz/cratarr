//! The hub.

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// One: going to b.
    pub fn one() -> u32 {
        1
    }

    /// Three: staying.
    pub fn three() -> u32 {
        3
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;

    /// One's: going to b.
    #[test]
    fn ones() {
        assert_eq!(one(), 1);
    }

    /// Three's: staying.
    #[test]
    fn threes() {
        assert_eq!(three(), 3);
    }
}
