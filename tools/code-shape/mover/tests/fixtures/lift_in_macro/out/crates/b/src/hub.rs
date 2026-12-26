//! The hub.
use fix_a::hub::Hub;

/// The count, doubled, plus one: lifted to b.
pub fn total(hub: &Hub) -> u32 {
    hub.doubled() + 1
}
