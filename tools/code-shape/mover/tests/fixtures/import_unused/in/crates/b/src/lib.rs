//! Crate b.
use fix_a::hub::Hub;

/// The hub's total.
pub fn run(hub: &fix_a::hub::Hub) -> u32 {
    Hub::total(hub)
}
