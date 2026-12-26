//! Crate b.

pub mod hub;
/// The hub's total.
pub fn run(hub: &fix_a::hub::Hub) -> u32 {
    crate::hub::total(hub)
}
