//! Crate a.

/// A word's kind, its writer behind the feature.
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
pub enum Kind {
    Genre,
    Mood,
}
