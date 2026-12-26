//! The user data.
pub mod folders;
pub mod served;

/// The user data: a name.
pub struct UserData {
    pub name: String,
}

impl UserData {
    /// User data of a name.
    pub fn new(name: &str) -> Self {
        Self { name: name.into() }
    }
}
