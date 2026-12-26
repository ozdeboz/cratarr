//! The user data.

/// The user data: a count, a name and a tally.
pub struct UserData {
    count: u32,
    pub name: String,
    tally: u32,
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new(), tally: 0 }
    }

    /// The name's length and the count: listening's.
    pub fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count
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

/// The tally and one more: listening's, read by no method the move makes.
pub fn tallied(ud: &UserData) -> u32 {
    ud.tally + 1
}
