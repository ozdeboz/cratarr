//! The user data.

/// The user data: a count, a name and a tally.
pub struct UserData {
    count: u32,
    pub name: String,
    tally: u32,
}

impl UserData {
    /// Its `count`, read by a handle's method (an accessor the move made).
    pub fn count(&self) -> u32 {
        self.count
    }

    /// Its `tally`, read by a handle's method (an accessor the move made).
    pub fn tally(&self) -> u32 {
        self.tally
    }
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new(), tally: 0 }
    }
}
