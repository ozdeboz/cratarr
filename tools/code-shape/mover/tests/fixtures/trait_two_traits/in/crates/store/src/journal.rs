//! The journal.

/// The journal: a count and a name.
pub struct Journal {
    count: u32,
    pub name: String,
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

    /// The count, doubled, and its name's length: listening's.
    pub fn weight(&self) -> u32 {
        self.count * 2 + Rows { name: &self.name }.length()
    }
}

impl Rows<'_> {
    /// The name's length: listening's.
    pub fn length(&self) -> u32 {
        self.name.len() as u32
    }
}
