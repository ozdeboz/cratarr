//! Crate b.

pub mod glue;
/// A turn settled.
pub fn run() -> u32 {
    crate::glue::settle(&fix_a::Turn(2))
}
