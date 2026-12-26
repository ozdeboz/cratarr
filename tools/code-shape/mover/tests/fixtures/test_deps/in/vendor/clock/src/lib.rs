//! An outside clock: its switch for tests is behind a feature.
pub fn now() -> u64 {
    1
}

#[cfg(feature = "test-util")]
pub fn pause() {}
