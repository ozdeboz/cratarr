//! Crate c.
use fix_a::steps::{self as s, Step};
use fix_a::steps::{KEEP, SYNC};

/// The steps, through a's names for them.
pub fn steps() -> [Step; 3] {
    [Step(s::SYNC), Step(s::KEEP), Step(SYNC + KEEP)]
}

/// The second choice, through a's name for it.
pub fn second() -> fix_a::steps::Pick {
    fix_a::steps::Pick::Two
}

/// The sync step alone, by its own use.
pub mod alone {
    use fix_a::steps::SYNC;

    /// The sync step's number.
    pub fn number() -> u32 {
        SYNC
    }
}
