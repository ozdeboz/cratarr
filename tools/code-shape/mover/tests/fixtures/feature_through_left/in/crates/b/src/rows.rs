//! The rows the page reads.

/// A row, by its kind.
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
pub struct Row {
    pub kind: fix_a::Kind,
}
