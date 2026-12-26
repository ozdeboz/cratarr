//! The tests of listening's methods on the user data, moved with them.

#[cfg(test)]
mod tests {
    use super::super::*;
    use fix_store::userdata::UserData;

    /// A name, held, as the user data holds its own.
    #[test]
    fn holds() {
        assert_eq!(UserData::new("a").name_len(), 1);
        assert_eq!(UserData::new("a").held(), crate::listening_data::served::held_of("a"));
        assert_eq!(UserData::new("a").as_held(), crate::listening_data::served::Held { name: "a".into() });
    }

    /// The name as held, served's alone.
    #[test]
    fn as_held_alone() {
        assert_eq!(UserData::new("b").as_held(), crate::listening_data::served::Held { name: "b".into() });
        assert_eq!(On { lidarr: fix_store::request::kept("b") }, On { lidarr: true });
    }
}
