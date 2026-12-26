//! a's extensions.

/// A value or one.
pub trait Or<T> {
    /// The value, else one.
    fn or_one(self) -> T;
}

impl Or<u32> for Option<u32> {
    fn or_one(self) -> u32 {
        self.unwrap_or(1)
    }
}
