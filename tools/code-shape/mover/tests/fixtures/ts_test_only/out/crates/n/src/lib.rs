//! Crate n: a type the page's types carry, its writer behind its feature.
pub mod mode;
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
pub struct Mark {
    pub v: u32,
}
