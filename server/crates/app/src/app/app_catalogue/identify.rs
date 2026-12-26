//! One track taken by another for good: the catalogue's rows and the analyses', in one transaction (OWN-3).
use anyhow::Result;
use rusqlite::Connection;

/// `goes` is `stays` for good, every file of it and all that follows it (`track_moved`). In the caller's transaction, which has
/// retired `goes`.
pub fn taken_for_good(tx: &Connection, goes: i64, stays: i64) -> Result<()> {
    cratarr_catalogue::files::files_follow(tx, goes, stays)?;
    cratarr_analyses::analyses_catalogue::analyses::audiomuse_follows(tx, goes, stays)
}
