//! The tally.

/// A tally of plays.
pub struct Tally {
    pub plays: u32,
}

impl Tally {
    /// The plays, doubled: listening's.
    pub fn twice(&self) -> u32 {
        self.plays * 2
    }
}
