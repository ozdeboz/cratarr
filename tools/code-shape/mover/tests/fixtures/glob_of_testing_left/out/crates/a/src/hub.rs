//! The hub.

/// Three, the hub.
pub fn hub() -> u32 {
    3
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// Three: staying.
    pub fn three() -> u32 {
        3
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;

    /// Three's: staying.
    #[test]
    fn threes() {
        assert_eq!(three(), super::hub());
    }
}
