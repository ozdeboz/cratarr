//! The records' own rows as the records (SE2): where a record ends after its merges; its mains changed.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};

/// A chain of merges longer than this is a loop: the record it began at answers none.
const MERGES: usize = 32;

/// The record `id` is now, its merges followed. None: no such id, or merges that go round.
pub fn merged_end(db: &Connection, mut id: i64) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    for _ in 0..MERGES {
        let into: Option<Option<i64>> = db.prepare_cached("SELECT merged_into FROM records WHERE id = ?1")?.query_row([id], |r| r.get(0)).optional()?;
        match into {
            None => return Ok(None),
            Some(Some(next)) if next != id => id = next,
            Some(_) => return Ok(Some(id)),
        }
    }
    Ok(None)
}

/// The rule every writer of a record's mains but the pass keeps: a write that inserts, deletes, re-keys or reorders a record's main
/// artists takes its extras away in the same transaction, as they are the pass's output and would print after the wrong artist; the
/// next pass writes them again. A missing featuring until then is safe, a misplaced one isn't.
pub fn mains_changed(tx: &Connection, record: i64) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    tx.prepare_cached("DELETE FROM record_credit_extra WHERE record = ?1")?.execute([record])?;
    Ok(())
}

/// A record lives while a track of it does (one that never had tracks is a record not had): wherever tracks retire or come back
/// (a pass's files gone, a folder forgotten, the record pass), their records follow in the same transaction, retired with their
/// last track and back with their first. Every record is read again, so a write missed before is caught up too.
pub fn follow_tracks(tx: &Connection, now: i64) -> rusqlite::Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    tx.execute_batch(
        "UPDATE records SET retired_at = NULL WHERE retired_at IS NOT NULL
           AND EXISTS (SELECT 1 FROM tracks t WHERE t.record = records.id AND t.retired_at IS NULL);",
    )?;
    tx.execute(
        "UPDATE records SET retired_at = ?1 WHERE retired_at IS NULL AND EXISTS (SELECT 1 FROM tracks t WHERE t.record = records.id)
           AND NOT EXISTS (SELECT 1 FROM tracks t WHERE t.record = records.id AND t.retired_at IS NULL)",
        [now],
    )?;
    Ok(())
}

/// `record` retired at `at` where no track names it any more: it lost its last to another record, and `follow_tracks` reads
/// one with no track at all as a record not had.
pub fn retire_left(tx: &Connection, record: Option<i64>, at: i64) -> Result<()> {
    // SE2: the records' table written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    tx.execute("UPDATE records SET retired_at = ?2 WHERE id = ?1 AND retired_at IS NULL AND NOT EXISTS (SELECT 1 FROM tracks t WHERE t.record = records.id)", rusqlite::params![record, at])?;
    Ok(())
}

/// Records following the catalogue's tracks (`follow_tracks`), as the top attaches it to the catalogue (`cratarr_core::serve::notices::TracksFollowed`).
pub struct Follow;

impl cratarr_core::serve::notices::TracksFollowed for Follow {
    fn tracks_changed(&self, tx: &Connection, now: i64) -> rusqlite::Result<()> {
        follow_tracks(tx, now)
    }
}
