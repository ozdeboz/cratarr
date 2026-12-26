//! The hub.

/// The hub: a count.
pub struct Hub(pub u32);

/// The hub's count, doubled: going to b.
pub fn doubled(hub: &Hub) -> u32 {
    hub.0 * 2
}

/// The hub's count, as written: staying.
pub fn written(hub: &Hub) -> String {
    plain(&hub.0.to_string())
}

/// A word as it is: its capture is its own parameter, not the tests' `word` below.
fn plain(word: &str) -> String {
    format!("{word}")
}

/// The fixture's words, its tests' alone.
#[cfg(test)]
const FIXTURE: &str = "two";

/// What the fixture's words are joined with, read by a format string alone.
#[cfg(test)]
const SEP: &str = ":";

/// The fixture, read once: the tests', here and above.
#[cfg(test)]
pub(crate) fn fixture() -> String {
    format!("{SEP}{}", plain(FIXTURE))
}

/// A word's tests, a name of theirs the parameter's.
#[cfg(test)]
mod words {
    /// A word.
    pub(super) fn word() -> &'static str {
        "w"
    }

    #[test]
    fn a_word_is_as_it_is() {
        assert_eq!(super::plain(word()), "w");
    }
}

#[cfg(test)]
#[path = "hub_tests.rs"]
mod tests;
