//! Crate b.

/// A turn settled.
pub fn run() -> u32 {
    fix_a::settle(&fix_a::Turn(2))
}
