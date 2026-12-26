//! a's songs.

/// A row as kept: its fields and one kind named as the functions below.
pub struct Row {
    pub song: String,
    pub apply: u32,
}

impl Row {
    /// Opens the row's size, a method named as one of the changes'.
    pub fn size(&self) -> std::io::Result<std::fs::File> {
        std::fs::File::open("size")
    }
}

/// What a row is of.
#[allow(non_camel_case_types)]
pub enum Kind {
    song,
}

/// What the tests share.
#[cfg(test)]
mod testing {
    /// A credit for a test, named as the changes' method.
    pub fn credit() -> u32 {
        1
    }

    #[test]
    fn a_credit_is_one() {
        assert_eq!(credit(), 1);
    }
}
