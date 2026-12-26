//! The user data.

/// The user data: a count and a name.
pub struct UserData {
    count: u32,
    pub name: String,
}

/// The weight of some user data: listening's.
pub fn weight_of(ud: &UserData) -> u32 {
    ud.weight()
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new() }
    }

    /// The name's length and the count: listening's.
    pub fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count
    }

    /// The weight, doubled: listening's.
    pub fn doubled(&self) -> u32 {
        self.weight() * 2
    }
}
