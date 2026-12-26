//! The hub.
use fix_a::hub::Hub;

#[cfg(test)]
#[path = "hub_tests.rs"]
mod tests;
/// The hub's count, doubled: going to b.
pub fn doubled(hub: &Hub) -> u32 {
    hub.n * 2
}
