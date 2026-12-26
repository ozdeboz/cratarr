//! The user data.

/// The user data: a count and a name.
pub struct UserData {
    count: crate::tally::Tally,
    pub name: String,
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count: crate::tally::Tally(count), name: String::new() }
    }

    /// The name's length and the count: listening's.
    pub fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count.0
    }

    /// The weight, doubled: listening's.
    pub fn doubled(&self) -> crate::tally::Tally {
        crate::tally::Tally(self.weight() * 2)
    }
}
