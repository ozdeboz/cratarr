//! The hub.
use crate::rules::Rule;
use std::{cmp::max, matches};

/// The hub: a count.
pub struct Hub(pub u32);

/// The hub's count, doubled: going to b.
pub fn doubled(hub: &Hub) -> u32 {
    hub.0 * 2
}

/// The hub's count, weighed by a rule: staying.
pub fn ruled(hub: &Hub, rule: &Rule) -> u32 {
    if matches!(rule.0, 0) { 0 } else { max(hub.0, 1) * rule.0 }
}

#[cfg(test)]
#[path = "hub_tests.rs"]
mod tests;
