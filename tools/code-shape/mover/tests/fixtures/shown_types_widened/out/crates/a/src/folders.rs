//! The folders.

/// A moving count.
pub struct Moving(pub u32);

impl Moving {
    /// The count.
    pub fn count(&self) -> u32 {
        self.0
    }
}

/// What a merge reads.
pub struct Columns(pub Vec<String>);

/// A merge of columns.
pub type Merge = fn(&Columns);

/// A place, merged its way.
pub struct Place {
    /// Its merge.
    pub merge: Merge,
}
