//! Crate b.

pub mod hub;
/// A fresh hub's count.
#[cfg(any(test, feature = "test-utils"))]
pub fn run() -> u32 {
    crate::hub::fresh().0
}

/// A hub's count.
pub fn count(hub: &fix_a::hub::Hub) -> u32 {
    hub.0
}
