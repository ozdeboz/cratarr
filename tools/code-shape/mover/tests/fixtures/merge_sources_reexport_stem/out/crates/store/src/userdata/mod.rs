//! The user data.
mod parts;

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

#[cfg(test)]
mod tests {
    use super::*;

    /// A user data's name, as given: the store's own.
    #[test]
    fn named() {
        assert_eq!(UserData::new("c").name, "c");
    }
}
