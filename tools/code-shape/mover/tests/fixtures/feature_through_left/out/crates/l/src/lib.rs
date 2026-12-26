//! Crate l.

pub mod heard;
/// What was heard, by kind, as the page reads it.
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
pub struct Heard {
    pub kind: fix_a::Kind,
}

/// A count, and one.
pub fn count(n: u32) -> u32 {
    n + 1
}
