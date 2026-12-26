//! Crate d: a function, and a test helper behind its feature.
pub fn base() -> u32 {
    1
}

#[cfg(any(test, feature = "test-utils"))]
pub fn helper() -> u32 {
    2
}
