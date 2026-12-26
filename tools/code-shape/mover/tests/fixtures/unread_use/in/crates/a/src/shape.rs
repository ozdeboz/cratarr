//! A shape, read by its methods alone.

/// What has an area.
pub trait Shape {
    /// Its area.
    fn area(&self) -> u32;
}

impl Shape for u32 {
    fn area(&self) -> u32 {
        self * self
    }
}
