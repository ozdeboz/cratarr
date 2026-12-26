//! The hub.

/// The hub: a count.
pub struct Hub(pub u32);

impl Hub {
    /// A fresh hub, attached: lifted to b.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn fresh() -> Hub {
        testing::attached(Hub(0))
    }
}

/// What the tests attach.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// The hub, attached.
    pub fn attached(hub: super::Hub) -> super::Hub {
        hub
    }
}
