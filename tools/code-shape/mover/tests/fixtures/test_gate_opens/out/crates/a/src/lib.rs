//! Crate a.
pub mod hub;

/// Waits, read by the tests.
#[cfg(any(test, feature = "test-utils"))]
pub mod busy_reads;

/// Four.
pub fn four() -> u32 {
    4
}
