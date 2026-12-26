//! The user data.
mod parts;
use crate::request::{Lidarr, On};

/// The user data: a name.
pub struct UserData {
    pub name: String,
}

impl UserData {
    /// User data of a name.
    pub fn new(name: &str) -> Self {
        Self { name: name.into() }
    }

    /// What Lidarr says of the name, if it is kept: the store's own.
    pub fn heard(&self) -> Option<Lidarr> {
        crate::request::kept(&self.name).then_some(Lidarr::Unknown)
    }

    /// Which fetchers are on for the name: the store's own.
    pub fn on(&self) -> On {
        On { lidarr: crate::request::kept(&self.name) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A user data's name, as given: the store's own.
    #[test]
    fn named() {
        assert_eq!(UserData::new("c").name, "c");
        assert_eq!(UserData::new("c").heard(), Some(Lidarr::Unknown));
        assert_eq!(UserData::new("c").on(), On { lidarr: true });
    }
}
