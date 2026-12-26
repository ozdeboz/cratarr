//! A record's facts set by hand (0.13, the owner: "a coherent and unified way to modify type, alongside other attributes
//! of records"; decision 0089): its type, secondary types, year, genres and whether it is classical,
//! each winning over its files, MusicBrainz, Discogs and the rules until it is reset. Household-wide and by the record, so a
//! setting holds whichever copies it has. The classical marks (0.10) are its
//! `classical`. Its title too (SCENARIOS-COUPLING COU.13 (d), OQ-COU-2 (a)): a hand fact with Reset, shown on every surface, the files'
//! ALBUM left as it is. Its artists and track numbers are its files' and its pairing's.

use anyhow::Result;
use rusqlite::Connection;

pub const SCHEMA: &str = "
-- A record's fact set by hand (0.13): by the record and the fact's name, its value as JSON, and when.
CREATE TABLE IF NOT EXISTS record_overrides (album TEXT NOT NULL, field TEXT NOT NULL, value TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (album, field)) WITHOUT ROWID;
";

/// A record's facts set by hand (0.13), the classical marks moved among them: their start on the user data file
/// (`open_steps`).
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::db::step::Step { name: "creating the records' facts set by hand", run: start };

fn start(conn: &Connection) -> Result<()> {
    conn.execute_batch(SCHEMA)?;
    anyhow::Context::context(move_classical_marks(conn), "moving the classical marks to the facts set by hand")
}

/// The classical marks (0.10) moved in as `classical` (a mark of `classical`: yes; `not`: no), and their table emptied.
/// Safe to repeat.
pub fn move_classical_marks(conn: &Connection) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    conn.execute_batch(
        "INSERT OR IGNORE INTO record_overrides (album, field, value, at)
           SELECT album, 'classical', CASE mark WHEN 'classical' THEN 'true' ELSE 'false' END, at FROM classical_marks;
         DELETE FROM classical_marks;",
    )?;
    Ok(())
}
