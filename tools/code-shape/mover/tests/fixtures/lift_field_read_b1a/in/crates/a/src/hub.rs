//! The hub.

/// The hub: a count and a name.
pub struct Hub {
    count: u32,
    pub name: String,
}

impl Hub {
    /// A hub of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new() }
    }

    /// The name's length and the count: lifted to b.
    pub fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count
    }
}
