//! The app.
pub mod room;

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// One: going to b.
    pub fn helper() -> u32 {
        1
    }

    /// Three: staying.
    pub fn stay() -> u32 {
        3
    }
}
