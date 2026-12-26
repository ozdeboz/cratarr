//! The hub.

/// The hub: a count.
pub struct Hub(pub u32);

/// What the tests attach.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// The hub, attached.
    pub fn attached(hub: super::Hub) -> super::Hub {
        hub
    }
}
