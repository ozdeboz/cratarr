//! Crate c.
use fix_a::steps::{self as s, Step};
use fix_a::steps::KEEP;
use fix_b::sync::OPEN as SYNC;

/// The steps, through a's names for them.
pub fn steps() -> [Step; 3] {
    [Step(fix_b::sync::OPEN), Step(s::KEEP), Step(SYNC + KEEP)]
}

/// The second choice, through a's name for it.
pub fn second() -> fix_b::sync::Choice {
    fix_b::sync::Choice::Two
}

/// The sync step alone, by its own use.
pub mod alone {
    use fix_b::sync::OPEN as SYNC;

    /// The sync step's number.
    pub fn number() -> u32 {
        SYNC
    }
}
