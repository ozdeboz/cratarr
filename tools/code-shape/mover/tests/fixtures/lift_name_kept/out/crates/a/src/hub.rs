//! The hub.

/// The total's step.
pub const ONE: u32 = 1;

/// The hub: a count.
pub struct Hub(pub u32);

impl Hub {
    /// The count, doubled.
    pub fn doubled(&self) -> u32 {
        self.0 * 2
    }
}
