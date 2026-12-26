//! The hub.

/// The hub: a count.
pub struct Hub(pub u32);

impl Hub {
    /// The count, doubled.
    pub fn doubled(&self) -> u32 {
        self.0 * 2
    }
}
