//! The tests of listening's methods on the user data, moved with them.

#[cfg(test)]
mod notes_checks {
    use crate::listening_data::ListeningData;
    use fix_store::userdata::UserData;

    /// One's weight, doubled.
    #[test]
    fn notes_doubles() {
        assert_eq!(UserData::new(1).doubled(), 2);
    }
}

#[cfg(test)]
mod shouting {
    use crate::listening_data::ListeningData;
    use fix_store::userdata::UserData;

    /// One's shout, of no name.
    #[test]
    fn shouts() {
        assert_eq!(UserData::new(1).shouted(), "!2!");
    }
}

#[cfg(test)]
mod talk_checks {
    use crate::listening_data::ListeningData;
    use fix_store::userdata::UserData;

    /// One's weight, doubled.
    #[test]
    fn talk_doubles() {
        assert_eq!(UserData::new(1).doubled(), 2);
    }
}
