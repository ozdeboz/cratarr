//! The user data.
mod parts;
use crate::request::{Lidarr, On};
pub(crate) use crate::request::kept;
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

    /// What Lidarr says of the name, if it is kept: the store's own.
    pub fn heard(&self) -> Option<Lidarr> {
        kept(&self.name).then_some(Lidarr::Unknown)
    }

    /// Which fetchers are on for the name: the store's own.
    pub fn on(&self) -> On {
        On { lidarr: kept(&self.name) }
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
        assert_eq!(UserData::new("c").heard(), Some(Lidarr::Unknown));
        assert_eq!(UserData::new("c").on(), On { lidarr: true });
    }

    /// The name as held, served's alone.
    #[test]
    fn as_held_alone() {
        assert_eq!(UserData::new("b").as_held(), Held { name: "b".into() });
        assert_eq!(On { lidarr: kept("b") }, On { lidarr: true });
    }
}
