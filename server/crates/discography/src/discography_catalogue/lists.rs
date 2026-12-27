//! What the trait's methods from `store`'s `catalogue::lists` read of their own file, as it held it.
use anyhow::Result;
use cratarr_domain::{facts::List, facts::Reference};
use rusqlite::{Connection, OptionalExtension, params};

use cratarr_domain::facts::RefTrack;
use cratarr_domain::ids::served as ids;

/// A pick's kind and value in `records.counting_ref`, apart by U+001F (a Bandcamp page holds every other character).
pub(super) const APART: char = '\u{1f}';

/// A record's kept lists, each with its reference and whether that reference is a guess (VR8). In the caller's transaction.
pub fn lists_in(db: &Connection, record: i64) -> Result<Vec<List>> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut st = db.prepare_cached(
        "SELECT k.source, k.kind, k.value, k.tracks, k.at,
                EXISTS (SELECT 1 FROM \"references\" r WHERE r.subject = ?2 AND r.source = k.source AND r.kind = k.kind AND r.value = k.value
                          AND r.how = 'search' AND r.confirmed = 0)
           FROM reference_tracks k WHERE k.record = ?1 ORDER BY k.source, k.kind, k.value",
    )?;
    let rows: Vec<(String, String, String, String, i64, bool)> =
        st.query_map(params![record, ids::record(record)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(source, kind, value, tracks, at, guessed)| {
            let tracks: Vec<RefTrack> = serde_json::from_str(&tracks).ok()?;
            Some(List { reference: Reference { source, kind, value }, tracks, at, guessed })
        })
        .collect())
}

/// A record's pick, named by its reference (VR5): the hand's alone. In the caller's transaction.
pub fn pick_in(db: &Connection, record: i64) -> Result<Option<Reference>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let row: Option<(Option<String>, Option<String>, bool)> = db
        .prepare_cached("SELECT counting, counting_ref, counted_by_hand FROM records WHERE id = ?1")?
        .query_row([record], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?;
    Ok(row.and_then(|(source, of, by_hand)| {
        let source = source.filter(|_| by_hand)?;
        let (kind, value) = of.as_deref().and_then(|o| o.split_once(APART)).unwrap_or(("", ""));
        Some(Reference { source, kind: kind.to_string(), value: value.to_string() })
    }))
}

/// A list kept for a record under its reference, in place of what that reference gave before (one row a reference, VR6 (c)),
/// on the record it is now (F1.10). In the caller's transaction.
pub fn keep_list_in(db: &Connection, record: i64, r: &Reference, tracks: &[RefTrack], at: i64) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let record = crate::records::merged_end(db, record)?.unwrap_or(record);
    db.prepare_cached("INSERT OR REPLACE INTO reference_tracks (record, source, kind, value, tracks, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?
        .execute(params![record, r.source, r.kind, r.value, serde_json::to_string(tracks)?, at])?;
    Ok(())
}

/// The list found by a record's `names` (DSC-4), and what it was read from; none kept, or one of names it had before. In the caller's
/// transaction.
pub fn by_name_in(db: &Connection, record: i64, names: &str) -> Result<Option<(Reference, Vec<RefTrack>)>> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let row: Option<(String, String, String, String)> = db
        .prepare_cached("SELECT source, kind, value, tracks FROM lists_by_name WHERE record = ?1 AND names = ?2")?
        .query_row(params![record, names], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .optional()?;
    row.map(|(source, kind, value, tracks)| Ok((Reference { source, kind, value }, serde_json::from_str(&tracks)?))).transpose()
}

/// A list found by a record's `names` kept, in place of one found before, on the record it is now (F1.10). In the caller's
/// transaction.
pub fn keep_by_name_in(db: &Connection, record: i64, names: &str, from: &Reference, tracks: &[RefTrack], at: i64) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let record = crate::records::merged_end(db, record)?.unwrap_or(record);
    db.prepare_cached("INSERT OR REPLACE INTO lists_by_name (record, names, source, kind, value, tracks, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")?
        .execute(params![record, names, from.source, from.kind, from.value, serde_json::to_string(tracks)?, at])?;
    Ok(())
}
