//! Crate a: a pace, production's and the tests', and a test helper.

/// The pace, in production.
#[cfg(not(any(test, feature = "test-utils")))]
pub static PACE: u32 = 10;

/// The pace, in tests: none.
#[cfg(any(test, feature = "test-utils"))]
pub static PACE: u32 = 0;

/// A test helper.
#[cfg(any(test, feature = "test-utils"))]
pub fn helper() -> u32 {
    7
}
