//! WM's layer 2 in the record pass (SCENARIOS-WM WM.8-WM.13, WM.17, WM.23; SCENARIOS-COUPLING COU.17, COU.18): an arrival Cratarr
//! placed joins the record its placement names, by the domain's one judgement (`identity::judge`), read from the catalogue's rows:
//! the placement (the strongest evidence, kept for good), its files as the pairing reads them, the record's judging lists and copies.

use cratarr_domain::ids::FolderKey;
use std::collections::HashMap;

use anyhow::Result;
use cratarr_domain::facts::Present;
use rusqlite::{Connection, OptionalExtension, params};

/// What the record pass does with an arrival its placement names a record for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placed {
    /// It is the record's copy: each of its files, by its place in the album, takes the record's track it pairs with (none: a track
    /// the record had no file of, given the record as a new one).
    Copy { record: i64, takes: Vec<(usize, i64)> },
    /// Another record, linked to `of` as its edition, named by `of`'s names (OQ-WM-3 (a): "fetched for …").
    Edition { of: i64, title: String, artist: String },
}

/// A placed file's tags as a read leaves them, in their order: what `placements.heard` keeps of its first read (T-COU-17). For a query
/// over `placements`.
pub(crate) const HEARD: &str = "(SELECT group_concat(g.name || '=' || g.value, char(31)) FROM (SELECT name, value FROM tags t
     WHERE t.folder = placements.folder AND t.rel = placements.path AND t.name IS NOT NULL ORDER BY t.n) g)";

/// A placement's file still holds the tags first read (none read yet: as placed). For a query over `placements`.
pub(crate) const SAME_TAGS: &str = "(placements.heard IS NULL OR placements.heard IS (SELECT group_concat(g.name || '=' || g.value, char(31)) FROM
     (SELECT name, value FROM tags t WHERE t.folder = placements.folder AND t.rel = placements.path AND t.name IS NOT NULL ORDER BY t.n) g))";

/// A placed file's told place while it is as placed (T-COU-17): its place on its record's list, where its size, time and tags are the
/// ones first read (none read yet: as placed).
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
pub(super) fn told_of(db: &Connection, folder: FolderKey, rel: &str, size: i64, mtime: i64) -> Result<Option<(u32, u32)>> {
    let row: Option<(Option<u32>, Option<u32>, Option<i64>, Option<i64>)> = db
        .prepare_cached(&format!("SELECT disc, number, size, mtime FROM placements WHERE folder = ?1 AND path = ?2 AND number IS NOT NULL AND {SAME_TAGS}"))?
        .query_row(params![folder.number(), rel], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .optional()?;
    Ok(row.and_then(|(disc, number, s, m)| {
        let as_placed = s.is_none_or(|s| s == size) && m.is_none_or(|m| m == mtime);
        as_placed.then_some((disc.unwrap_or(1), number?))
    }))
}

/// One file as the pairing reads it, from the catalogue's rows: its tags through `TrackFacts::of` (its name where it has no title,
/// WM.25), its length as the library serves it, its told place while as placed.
pub fn present_in(db: &Connection, folder: FolderKey, rel: &str) -> Result<Present> {
    let read: Vec<(String, String)> =
        db.prepare_cached("SELECT name, value FROM tags WHERE folder = ?1 AND rel = ?2 AND name IS NOT NULL ORDER BY n")?.query_map(params![folder.number(), rel], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let (ms, size, mtime): (Option<i64>, i64, i64) =
        db.prepare_cached("SELECT duration_ms, size, mtime FROM files WHERE folder = ?1 AND rel = ?2")?.query_row(params![folder.number(), rel], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?.unwrap_or((None, 0, 0));
    let mut p = cratarr_domain::incoming::TrackFacts::of(&cratarr_domain::naming::Tags(read), rel, None).side(rel.to_string(), ms.filter(|m| *m > 0));
    p.told = told_of(db, folder, rel, size, mtime)?;
    Ok(p)
}

/// A record's file that makes it a record with files for a placement's judgement (P3): neither gone nor in a trash, in a folder in
/// use or a parked one (`PRESENT_F` without its folder in use).
pub const HELD_F: &str = "f.gone_at IS NULL AND f.trashed IS NULL";

/// A placed file's told place (disc, number) and its size and time as first read.
pub type Told = (u32, u32, Option<i64>, Option<i64>);

/// The files placed for `record` (COU.18), by (catalogue folder, path): each its told place and its size and time as first read.
pub fn told_files_in(db: &Connection, record: i64) -> Result<HashMap<(i64, String), Told>> {
    let mut st = db.prepare_cached(&format!("SELECT folder, path, disc, number, size, mtime FROM placements WHERE record = ?1 AND number IS NOT NULL AND {SAME_TAGS}"))?;
    let rows = st.query_map([record], |r| {
        Ok(((r.get::<_, i64>(0)?, r.get::<_, String>(1)?), (r.get::<_, Option<u32>>(2)?.unwrap_or(1), r.get::<_, u32>(3)?, r.get::<_, Option<i64>>(4)?, r.get::<_, Option<i64>>(5)?)))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Its told place while the file is as placed: its size and time the ones first read (none read yet: as placed). Changed outside
/// Cratarr and read again, it pairs as any file.
pub fn as_placed(t: &Told, size: i64, mtime: i64) -> Option<(u32, u32)> {
    (t.2.is_none_or(|s| s == size) && t.3.is_none_or(|m| m == mtime)).then_some((t.0, t.1))
}
