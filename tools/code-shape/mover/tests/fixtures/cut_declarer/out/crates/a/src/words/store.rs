//! The store of words.

/// A word's kind: stays in a.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A genre.
    Genre,
    /// A style.
    Style,
}
