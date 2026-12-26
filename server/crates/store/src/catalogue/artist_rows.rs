//! An artist's list rows (SCENARIOS-DC3 ENT.14 (e), run 3a-5): the rows of an artist's lists at MusicBrainz, Discogs and Bandcamp kept
//! as list rows, as a label's `label_rows` are (C56, Q33), never as records. A list read (the artist's open's job, retention's paced
//! re-read, the Discogs typing pass) writes here alone: no `listing` record, no credit, no `references` row. The id a list was found
//! by now is kept beside its rows (`artist_list_ids`), and when each list was read (`artist_list_reads`). A record is made of a row only
//! by an open of it (C56), a request, a hand or a copy; a record a row names is seen by each read of it (RT01).
//!
//! "Not in your library" ([`Catalogue::not_had_of`]) and Insights' Missing albums ([`Catalogue::missing_everywhere`]) read the records
//! not had credited to the artist and these rows, one album one row (`cratarr_domain::artist_rows::one_list`); a row a record holds is
//! that record's, a row the house has by its names is had.

use anyhow::Result;
use rusqlite::Connection;

pub(super) const SCHEMA: &str = "
-- ENT.14 (e): an artist's list rows as its lists name them, a cache and not records: no record is made of one until it is opened.
-- `source`, `ref_kind`, `ref_value`: the row's reference at its list's source (a release group; a master or a release; an album
-- page); `also` its other references and what its source says it is elsewhere (JSON [[source, kind, value], ...]). `at`: when its
-- list last named it. Let go of by RT01's daily pass six months on, and with its artist.
CREATE TABLE IF NOT EXISTS artist_rows (
  artist INTEGER NOT NULL, source TEXT NOT NULL, ref_kind TEXT NOT NULL, ref_value TEXT NOT NULL,
  title TEXT NOT NULL, year INTEGER, kind TEXT, released TEXT, genres TEXT, cover TEXT, also TEXT NOT NULL DEFAULT '', at INTEGER NOT NULL,
  PRIMARY KEY (artist, source, ref_kind, ref_value)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS artist_rows_by_ref ON artist_rows (source, ref_kind, ref_value);
-- ENT.14: the id each of an artist's lists was found by now (a search, MusicBrainz's link), kept with its rows, not as a reference.
CREATE TABLE IF NOT EXISTS artist_list_ids (
  artist INTEGER NOT NULL, source TEXT NOT NULL, kind TEXT NOT NULL, value TEXT NOT NULL, how TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (artist, source, kind, value)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS artist_list_ids_by_value ON artist_list_ids (source, kind, value);
-- C53a: when an artist's list at a source was last read, so it is read again only once old.
CREATE TABLE IF NOT EXISTS artist_list_reads (artist INTEGER NOT NULL, source TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (artist, source)) WITHOUT ROWID;
";

/// The triggers that owe an artist's view its rows' changes (LVA.1), as `artists::triggers` owe the rest.
fn triggers() -> String {
    let owed = |at: &str| {
        format!(
            "DELETE FROM artist_owed WHERE artist = {at}.artist; INSERT INTO artist_owed (artist) VALUES ({at}.artist);"
        )
    };
    [("rows_insert", "INSERT", owed("NEW")), ("rows_delete", "DELETE", owed("OLD"))]
        .iter()
        .map(|(name, when, body)| format!("DROP TRIGGER IF EXISTS artist_owed_{name}; CREATE TRIGGER artist_owed_{name} AFTER {when} ON artist_rows BEGIN {body} END;"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The rows' tables and their triggers, as the catalogue opens, after the artists' (`artist_owed`).
pub(super) fn start(conn: &Connection) -> Result<()> {
    conn.execute_batch(SCHEMA)?;
    conn.execute_batch(&format!("BEGIN; {} COMMIT;", triggers()))?;
    Ok(())
}
/// ENT.14 (e): an artist's list rows, the ids their lists were found by and their reads, and the triggers owing the artist; as the
/// catalogue file's open steps list it.
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::db::step::Step { name: "creating the artists' list rows", run: start };
