//! The user data.

/// The user data: a count and a name.
pub struct UserData {
    pub count: u32,
    pub name: String,
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new() }
    }
}
