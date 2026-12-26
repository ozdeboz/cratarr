//! The hub.
use fix_a::hub::Hub;

#[cfg(test)]
#[path = "hub_tests.rs"]
mod tests;
/// The hub's count, doubled: going to b.
pub fn doubled(hub: &Hub) -> u32 {
    hub.0 * 2
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use fix_a::hub::Hub;

    /// A hub of one.
    pub fn one() -> Hub {
        Hub(1)
    }
}
