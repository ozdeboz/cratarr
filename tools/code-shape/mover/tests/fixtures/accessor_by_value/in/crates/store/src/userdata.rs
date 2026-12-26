//! The user data.

/// The user data: a count and a name.
pub struct UserData {
    count: u32,
    pub name: String,
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new() }
    }

    /// The name's length and the count: listening's.
    pub fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count.min(9)
    }

    /// The weight, doubled: listening's.
    pub fn doubled(&self) -> u32 {
        let other: &UserData = self;
        other.weight() + other.count
    }
}

/// The count and one more, through a shared hold: listening's.
pub fn counted(ud: &std::sync::Arc<UserData>) -> u32 {
    ud.count + 1
}
