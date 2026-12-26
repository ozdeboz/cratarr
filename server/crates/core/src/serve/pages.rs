//! Bandcamp's album pages as kept (CN4): how many of a page's tracks its last read let be heard. The catalogue keeps them;
//! outside's Bandcamp reads write and ask them through this (OWN-1, code shape's cut "Bandcamp's pages"), naming no catalogue.

use std::collections::HashSet;

/// Where Bandcamp's album pages are kept.
pub trait BandcampPages: Send + Sync {
    /// Each of `pages` with how many of its tracks its read just let be heard, at `at`. A page that is no album's keeps nothing.
    /// Blocking.
    fn keep_pages(&self, pages: &[(String, usize)], at: i64) -> anyhow::Result<()>;
    /// Of `pages`, those whose last read let none of their tracks be heard, as given. Blocking.
    fn silent_pages(&self, pages: &[&str]) -> anyhow::Result<HashSet<String>>;
}
