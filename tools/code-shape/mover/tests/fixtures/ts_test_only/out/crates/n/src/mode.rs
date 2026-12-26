//! The moving file: a type the page shows, its writer its crate's tests' alone.

/// A mode the page shows.
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
pub enum Mode {
    On,
}
