//! The hub.

/// The hub: a count.
pub struct Hub(pub u32);

impl Hub {
    /// The base every total starts from.
    pub fn base() -> u32 {
        1
    }

    /// A count, scaled by the base: lifted to b.
    pub fn scaled(n: u32) -> u32 {
        n * Self::base()
    }

    /// The count, scaled, plus one: lifted to b.
    pub fn total(&self) -> u32 {
        Self::scaled(self.0) + 1
    }
}
