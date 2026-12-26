//! The hub.
use crate::rules::{Rule, RULE_NAME};

/// The hub: a count.
pub struct Hub(pub u32);

/// The hub's count, doubled: going to b.
pub fn doubled(hub: &Hub) -> u32 {
    hub.0 * 2
}

/// The hub's count, weighed by a rule: staying.
pub fn ruled(hub: &Hub, rule: &Rule) -> u32 {
    hub.0 * rule.0
}

/// What weighs the hub: staying.
pub fn weighed_by() -> &'static str {
    RULE_NAME
}

#[cfg(test)]
#[path = "hub_tests.rs"]
mod tests;
