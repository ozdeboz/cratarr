//! a's hub.

/// Kept: a's own.
pub fn kept() -> u32 {
    4
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// Two: going to b with its test.
    pub fn two() -> u32 {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::testing::two;

    /// Two, doubled: going to b.
    #[test]
    fn doubles() {
        assert_eq!(crate::calc::doubled(two()), 4);
    }
}
