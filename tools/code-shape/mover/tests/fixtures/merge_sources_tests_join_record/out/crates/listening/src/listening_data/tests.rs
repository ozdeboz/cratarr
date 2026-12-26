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
    use fix_store::level::Level;
    use fix_store::level::Tone;
    use super::super::*;
    use fix_store::userdata::UserData;
    use fix_store::shouting::bearable;
    use fix_store::shouting::testing::expected;
    use fix_store::shouting::tone;

    /// One's shout, of no name.
    #[test]
    fn shouts() {
        assert_eq!(UserData::new(1).shouted(), "!2!");
        assert_eq!(crate::listening_data::testing::named().shouted(), "A B!7!");
        let _up: Tone = Tone::Up;
        assert_eq!(Level { db: 3 }.db, expected().db);
        assert!(bearable(&Level { db: fix_store::level::loudest() }));
    }

    /// A tone named in a test's own body: its use binds there alone.
    #[test]
    fn tones() {
        use fix_store::level::Tone;
        assert!(matches!(tone(), Tone::Up));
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

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod counts_testing {
    use fix_store::userdata::UserData;

    /// User data of a count of three, unnamed.
    pub fn three() -> UserData {
        UserData::new(3)
    }
}

#[cfg(test)]
mod counts_tests {
    use crate::listening_data::ListeningData;
    use crate::listening_data::testing::three;

    /// Three, tripled.
    #[test]
    fn triples() {
        assert_eq!(three().tripled(), 9);
    }
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod words_testing {
    use fix_store::userdata::UserData;

    /// User data of a count of two, named with two words: its crate's alone.
    pub(crate) fn named() -> UserData {
        let mut ud = UserData::new(2);
        ud.name = "a b".to_string();
        ud
    }
}

#[cfg(test)]
mod words_tests {
    use crate::listening_data::ListeningData;
    use crate::listening_data::testing::named;

    /// Its shout: the name in capitals, marked, then its count and weight.
    #[test]
    fn shouts() {
        assert_eq!(named().shouted(), "A B!7!");
    }
}
