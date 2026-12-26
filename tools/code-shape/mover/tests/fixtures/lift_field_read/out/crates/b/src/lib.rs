//! Crate b.

pub mod hub;
/// The hub's weight.
pub fn run(hub: &fix_a::hub::Hub) -> u32 {
    crate::hub::weight(hub)
}
