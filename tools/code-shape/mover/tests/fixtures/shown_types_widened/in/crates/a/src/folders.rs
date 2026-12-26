//! The folders.

/// A moving count.
pub struct Moving(pub(crate) u32);

impl Moving {
    /// The count.
    pub fn count(&self) -> u32 {
        self.0
    }
}

/// What a merge reads.
pub(crate) struct Columns(Vec<String>);

/// A merge of columns.
pub(crate) type Merge = fn(&Columns);

/// A place, merged its way.
pub(crate) struct Place {
    /// Its merge.
    pub merge: Merge,
}
