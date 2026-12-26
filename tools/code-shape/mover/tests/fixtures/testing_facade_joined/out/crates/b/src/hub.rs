//! b's hub.

/// Another: b's own.
pub fn other() -> u32 {
    fix_a::hub::kept() - 1
}

/// Test support, for the tests here.
#[cfg(any(test, feature = "test-utils"))]
pub mod b_hub_testing {
    /// One.
    pub fn one() -> u32 {
        1
    }
}

#[cfg(test)]
mod b_hub_tests {
    use super::b_hub_testing::one;

    /// One and another.
    #[test]
    fn ones() {
        assert_eq!(one() + super::other(), 4);
    }
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod a_hub_testing {
    /// Two: going to b with its test.
    pub fn two() -> u32 {
        2
    }
}

#[cfg(test)]
mod a_hub_tests {
    use super::a_hub_testing::two;

    /// Two, doubled: going to b.
    #[test]
    fn doubles() {
        assert_eq!(crate::calc::doubled(two()), 4);
    }
}

/// Test support: each source's, as it was named.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    pub use super::b_hub_testing::*;
    pub use super::a_hub_testing::*;
}
