//! b's hub.

/// Another: b's own.
pub fn other() -> u32 {
    fix_a::hub::kept() - 1
}

/// Test support, for the tests here.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// One.
    pub fn one() -> u32 {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::testing::one;

    /// One and another.
    #[test]
    fn ones() {
        assert_eq!(one() + super::other(), 4);
    }
}
