//! The hub.
use crate::rules::Rule;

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

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::Hub;

    /// A hub of one.
    pub fn one() -> Hub {
        Hub(1)
    }

    /// A hub of two: staying.
    pub fn two() -> Hub {
        Hub(2)
    }
}

#[cfg(test)]
#[path = "hub_tests.rs"]
mod tests;
