//! Crate a.
pub mod keep;
pub mod near;

/// a's number.
pub fn base() -> u32 {
    1
}

/// A test helper, for the tests of the crates above.
#[cfg(any(test, feature = "test-utils"))]
pub fn helper() -> u32 {
    7
}
