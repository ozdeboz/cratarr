//! The tests of listening's methods on the user data, moved with them.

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
    use super::counts_testing::three;

    /// Three, tripled.
    #[test]
    fn triples() {
        assert_eq!(three().tripled(), 9);
    }
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod words_testing {
    // Shared with the crates above (test-utils): idle where no test calls it.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]
    use fix_store::userdata as data;
    use data::UserData as Data;
    pub use crate::marks::{LOUD, quiet};

    /// User data of a count of two, named with two words.
    pub fn named() -> Data {
        let mut ud = Data::new(2);
        ud.name = format!("a b{}", crate::marks::quiet());
        ud
    }
}

#[cfg(test)]
mod words_tests {
    use crate::listening_data::ListeningData;
    use super::words_testing::*;

    /// Its shout: the name in capitals, marked, then its count and weight.
    #[test]
    fn shouts() {
        assert_eq!(named().shouted(), "A B!7!");
        assert!(named().shouted().ends_with(LOUD));
    }
}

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
