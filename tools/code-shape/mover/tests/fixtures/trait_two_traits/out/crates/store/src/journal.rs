//! The journal.

/// The journal: a count and a name.
pub struct Journal {
    count: u32,
    pub name: String,
}

impl Journal {
    /// Its `count`, read by a handle's method (an accessor the move made).
    pub fn count(&self) -> u32 {
        self.count
    }
}

/// A name's rows, read on one borrow.
pub struct Rows<'a> {
    pub name: &'a str,
}

impl Journal {
    /// A journal of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new() }
    }
}
