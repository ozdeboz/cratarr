//! The hub.
use fix_a::hub::Hub;

/// The name's length and the count: lifted to b.
pub fn weight(hub: &Hub) -> u32 {
    hub.name.len() as u32 + hub.count()
}
