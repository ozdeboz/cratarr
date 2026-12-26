//! The hub.
use fix_a::hub::Hub;

/// The count, doubled, plus one: lifted to b, its step named by its module's path.
pub fn total(hub: &Hub) -> u32 {
    hub.doubled() + fix_a::hub::ONE
}

/// `n` plus one, its local named as the type: lifted to b, taking no receiver.
pub fn plus_one(n: u32) -> u32 {
    let hub = n;
    hub + 1
}
