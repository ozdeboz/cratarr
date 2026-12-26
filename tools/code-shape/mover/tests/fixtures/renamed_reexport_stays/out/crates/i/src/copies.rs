//! Which copy plays, moving to i.
pub use fix_d::settings::LibraryKind as Kind;

/// A copy of a record.
pub struct Copy {
    /// Its library's kind.
    pub kind: Kind,
}
