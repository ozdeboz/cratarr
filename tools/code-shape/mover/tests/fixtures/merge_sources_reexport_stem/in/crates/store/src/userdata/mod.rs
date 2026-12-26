//! The user data.
mod parts;
pub use self::parts::served::{Held, held_of};

/// The user data: a name.
pub struct UserData {
    pub name: String,
}

impl UserData {
    /// User data of a name.
    pub fn new(name: &str) -> Self {
        Self { name: name.into() }
    }

    /// The name's length: listening's.
    pub fn name_len(&self) -> usize {
        self.name.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A name, held, as the user data holds its own.
    #[test]
    fn holds() {
        assert_eq!(UserData::new("a").name_len(), 1);
        assert_eq!(UserData::new("a").held(), held_of("a"));
        assert_eq!(UserData::new("a").as_held(), Held { name: "a".into() });
    }

    /// A user data's name, as given: the store's own.
    #[test]
    fn named() {
        assert_eq!(UserData::new("c").name, "c");
    }

    /// The name as held, served's alone.
    #[test]
    fn as_held_alone() {
        assert_eq!(UserData::new("b").as_held(), Held { name: "b".into() });
    }
}
