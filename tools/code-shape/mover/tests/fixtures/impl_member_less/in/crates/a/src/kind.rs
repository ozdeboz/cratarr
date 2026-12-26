//! A kind, staying in a.

/// A note in an impl, which makes nothing.
#[macro_export]
macro_rules! note {
    ($($t:tt)*) => {};
}

/// A kind.
pub struct Kind(pub u32);
