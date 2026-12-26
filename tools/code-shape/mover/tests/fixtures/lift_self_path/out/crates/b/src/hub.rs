//! The hub.
use fix_a::hub::Hub;

/// A count, scaled by the base: lifted to b.
pub fn scaled(n: u32) -> u32 {
    n * Hub::base()
}

/// The count, scaled, plus one: lifted to b.
pub fn total(hub: &Hub) -> u32 {
    crate::hub::scaled(hub.0) + 1
}
