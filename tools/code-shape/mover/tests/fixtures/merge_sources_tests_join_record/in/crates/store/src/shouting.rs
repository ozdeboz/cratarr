//! Shouting, as the store has it.
use crate::level::{Level, Tone};
/// The store's ceiling, as its shouting reads it.
pub(crate) use crate::level::loudest;

/// Whether the store shouts.
pub fn loud() -> bool {
    true
}

/// The store's shouting level.
pub fn level() -> Level {
    Level { db: 3 }
}

/// Whether a level is under the store's ceiling.
pub fn bearable(l: &Level) -> bool {
    l.db <= loudest()
}

/// The store's tone.
pub fn tone() -> Tone {
    Tone::Up
}

/// Test support: the store's level, as its tests read it.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// The level the shouting test expects.
    pub fn expected() -> Level {
        level()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::testing::*;
    use crate::userdata::UserData;

    /// One's shout, of no name.
    #[test]
    fn shouts() {
        assert_eq!(UserData::new(1).shouted(), "!2!");
        assert_eq!(crate::userdata::words::testing::named().shouted(), "A B!7!");
        let _up: Tone = Tone::Up;
        assert_eq!(Level { db: 3 }.db, expected().db);
        assert!(bearable(&Level { db: loudest() }));
    }

    /// A tone named in a test's own body: its use binds there alone.
    #[test]
    fn tones() {
        use crate::level::Tone;
        assert!(matches!(tone(), Tone::Up));
    }
}
