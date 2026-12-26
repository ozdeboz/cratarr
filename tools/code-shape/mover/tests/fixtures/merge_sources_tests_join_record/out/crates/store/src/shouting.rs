//! Shouting, as the store has it.
use crate::level::{Level, Tone};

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
    l.db <= crate::level::loudest()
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
