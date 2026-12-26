//! Crate b.
pub mod source;
use fix_a::shape::Shape;

/// Four's area, by a's shape, an eighth of it.
pub fn two() -> u32 {
    4u32.area() / 8
}
