//! Crate b, in the middle.
pub mod count;

/// Test helpers, for the crates above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// The base count, as the tests above expect it.
    pub fn expected() -> u32 {
        fix_a::base()
    }
}

#[cfg(test)]
mod tests {
    /// Its helper reads the base.
    #[test]
    fn expects_the_base() {
        assert_eq!(super::testing::expected(), 1);
    }
}
