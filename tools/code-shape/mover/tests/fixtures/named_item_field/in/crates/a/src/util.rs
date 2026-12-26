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

/// The changes, going to b.
pub struct Changes(pub u32);

impl Changes {
    /// Reads the kept file's length into the changes.
    pub fn apply(&self) -> std::io::Result<u64> {
        Ok(std::fs::File::open("kept")?.metadata()?.len() + u64::from(self.0))
    }

    /// Opens the credits.
    pub fn credit(&self) -> std::io::Result<std::fs::File> {
        std::fs::File::open("credit")
    }

    /// Opens the changes' sizes.
    pub fn size(&self) -> std::io::Result<std::fs::File> {
        std::fs::File::open("sizes")
    }
}

/// Opens the song going to b.
pub fn song() -> std::io::Result<std::fs::File> {
    std::fs::File::open("song")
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
