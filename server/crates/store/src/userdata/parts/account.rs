use cratarr_core::db::file::UserdataTx;
use anyhow::Result;
use rusqlite::{OptionalExtension, params};
use super::super::UserData;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppQueue {
    /// The app that saved it (Subsonic's `c`); every install of an app shares its name.
    pub client: String,
    pub songs: Vec<String>,
    /// The place of the song that plays (0-based): a song can be in the queue twice.
    pub current: Option<usize>,
    pub position_ms: u64,
    /// Epoch seconds.
    pub changed: i64,
}

/// A position kept in a song (OpenSubsonic `createBookmark`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmark {
    pub item: String,
    pub position_ms: u64,
    pub comment: String,
    /// Epoch seconds.
    pub created: i64,
    pub changed: i64,
    pub changed_by: Option<String>,
}

impl UserData {
    pub fn import_choice(&self, source: &str) -> Result<Option<String>> {
        // SE2: listening's import_choices read here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        Ok(self.reader()?.query_row("SELECT choice FROM import_choices WHERE source = ?1", [source], |r| r.get(0)).optional()?)
    }

    pub fn set_import_choice(&self, tx: &UserdataTx, source: &str, choice: &str) -> Result<()> {
        // SE2: listening's import_choices written here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        tx.execute("INSERT OR REPLACE INTO import_choices (source, choice) VALUES (?1, ?2)", params![source, choice])?;
        Ok(())
    }
}
