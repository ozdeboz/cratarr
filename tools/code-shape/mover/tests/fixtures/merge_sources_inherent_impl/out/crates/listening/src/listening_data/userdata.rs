//! What the trait's methods from `store`'s `userdata` read of their own file, as it held it.

/// What a shout ends with.
pub(super) const MARK: &str = "!";

/// A name's length, its spaces around it left out.
pub(super) fn tidy(name: &str) -> u32 {
    name.trim().len() as u32
}

/// A tally of a name's letters and a count.
pub(super) struct Tally(pub(super) u32);

impl Tally {
    /// The tally's total.
    pub(super) fn total(&self) -> u32 {
        self.0
    }
}
