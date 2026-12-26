//! Foo, moving to b, which has no feature of a's.
pub fn foo() -> u32 {
    2
}

/// Only with a's `extra`.
#[cfg(feature = "extra")]
pub fn more() -> u32 {
    3
}
