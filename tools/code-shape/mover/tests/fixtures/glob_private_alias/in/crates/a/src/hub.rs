//! The hub.
use crate::weights::Weight;

/// The hub: a count.
pub struct Hub(pub u32);

/// The hub's count, doubled: going to b.
pub fn doubled(hub: &Hub) -> u32 {
    hub.0 * 2
}

/// The hub's count, weighed by a rule: staying.
pub fn ruled(hub: &Hub, rule: &Weight) -> u32 {
    hub.0 * rule.0
}

#[cfg(test)]
#[path = "hub_tests.rs"]
mod tests;
