//! The user data.

/// The user data: a count and a name.
pub struct UserData {
    count: fix_base::tally::Tally,
    pub name: String,
}

impl UserData {
    /// Its `count`, read by a handle's method (an accessor the move made).
    pub fn count(&self) -> &fix_base::tally::Tally {
        &self.count
    }
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count: fix_base::tally::Tally(count), name: String::new() }
    }
}
