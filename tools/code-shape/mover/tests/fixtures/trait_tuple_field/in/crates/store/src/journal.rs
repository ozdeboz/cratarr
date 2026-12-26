//! The journal.

/// A name's rows, read on one borrow.
pub struct Rows<'a>(&'a str);

/// The rows of a name.
pub fn rows(name: &str) -> Rows<'_> {
    Rows(name)
}

impl Rows<'_> {
    /// The name's length: listening's.
    pub fn length(&self) -> u32 {
        self.0.len() as u32
    }
}
