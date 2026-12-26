//! a's songs.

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
