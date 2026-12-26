//! The app.
pub mod room;

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// Three: staying.
    pub fn stay() -> u32 {
        3
    }
}
