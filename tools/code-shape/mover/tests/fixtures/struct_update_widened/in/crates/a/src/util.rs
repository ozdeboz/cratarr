//! a's utilities.

/// A thing: what it shows, and what a keeps of it.
pub struct Item {
    pub shown: u32,
    pub(crate) kept: u32,
}

/// The first thing, kept in a.
pub fn base() -> Item {
    Item { shown: 1, kept: 1 }
}

/// What a thing keeps, read in a.
pub fn kept(i: &Item) -> u32 {
    i.kept
}

/// The first thing showing two, going to b.
pub fn go() -> Item {
    Item { shown: 2, ..base() }
}
