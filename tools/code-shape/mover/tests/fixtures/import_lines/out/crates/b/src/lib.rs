//! Crate b.

pub mod hub;
/// All of a hub of two.
pub fn six() -> u32 {
    fix_a::hub::all_of_hub(&fix_a::hub::Hub(2))
}
