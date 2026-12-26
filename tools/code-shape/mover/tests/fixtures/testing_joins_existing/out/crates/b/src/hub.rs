//! b's hub.

/// Another: b's own.
pub fn other() -> u32 {
    2
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// One: going to b.
    pub fn helper() -> u32 {
        1
    }
}
