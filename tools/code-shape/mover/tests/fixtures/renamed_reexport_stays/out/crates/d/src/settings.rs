//! The settings: a library's kind moving to d, the rest staying.

/// Which library a copy is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryKind {
    /// The main one.
    Main,
    /// What comes in.
    Incoming,
}
