//! The hub.

/// The hub: a count.
pub struct Hub(pub u32);

impl Hub {
    /// The base every total starts from.
    pub fn base() -> u32 {
        1
    }
}
