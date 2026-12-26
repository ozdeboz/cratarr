//! The hub.

/// The hub: a count and a name.
pub struct Hub {
    count: u32,
    pub name: String,
}

impl Hub {
    /// Its `count`, read by a handle's method (an accessor the move made).
    pub fn count(&self) -> u32 {
        self.count
    }
}

impl Hub {
    /// A hub of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new() }
    }
}
