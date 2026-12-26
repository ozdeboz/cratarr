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

    /// The count, doubled, plus one: lifted to b, its step named by its module's path.
    pub fn total(&self) -> u32 {
        self.doubled() + crate::hub::ONE
    }

    /// `n` plus one, its local named as the type: lifted to b, taking no receiver.
    pub fn plus_one(n: u32) -> u32 {
        let hub = n;
        hub + 1
    }
}
