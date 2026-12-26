//! What the trait's methods from `store`'s `catalogue::records` read of their own file, as it held it.
use cratarr_domain::ids::FolderKey;
use anyhow::Result;
use rusqlite::{Connection, params};

/// Whether a track holds the record: one had.
pub fn had(tx: &Connection, record: i64) -> Result<bool> {
    Ok(tx.prepare_cached("SELECT EXISTS (SELECT 1 FROM tracks WHERE record = ?1 AND retired_at IS NULL)")?.query_row([record], |r| r.get(0))?)
}

/// The one live artist of a name (X8: exactly one has it; none where none, or several, do).
pub fn one_live_artist_in(tx: &Connection, name: &str) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let of_name: Vec<i64> = tx
        .prepare_cached("SELECT a.id FROM artists a WHERE a.key = ?1 AND NOT EXISTS (SELECT 1 FROM forgotten g WHERE g.subject = 'ar-' || a.id) ORDER BY a.id LIMIT 2")?
        .query_map([cratarr_domain::identity::artist_key(name.trim())], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(match of_name[..] {
        [one] => Some(one),
        _ => None,
    })
}

/// RG2 (one rule for two copies, at the upgrade's fold as when a copy arrives), RG2-wide (FA18, F40: one tracklist is one record):
/// which of two had records `a` and `b` stays where they may be one record's two copies: any pair of copies in main or Incoming
/// libraries (MUSIC and MORE, IN and IN2, MUSIC and IN, and a main library with itself), never one with a copy in an account's own
/// music (a user's facts set by hand on their own record never come onto the house's). The record with a copy in a main library
/// stays; where both or neither have one, the older (the lower id). Each catalogue folder's library as `kinds` has it
/// (`library::kind_in`). None where they may not. In the caller's transaction.
pub fn two_copies_in(tx: &Connection, a: i64, b: i64, kinds: &[(i64, cratarr_domain::settings::LibraryKind)]) -> Result<Option<i64>> {
    use cratarr_domain::settings::LibraryKind;
    let kinds_of = |record: i64| -> Result<Vec<LibraryKind>> {
        let folders: Vec<FolderKey> = tx
            .prepare_cached(
                "SELECT DISTINCT f.folder FROM files f JOIN tracks t ON t.id = f.track
                 WHERE t.record = ?1 AND t.retired_at IS NULL AND f.folder >= 0 AND f.gone_at IS NULL AND f.trashed IS NULL",
            )?
            .query_map([record], |r| r.get(0).map(FolderKey::of_row))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(folders.into_iter().map(|f| cratarr_domain::serve::library::kind_in(kinds, f).0).collect())
    };
    let (of_a, of_b) = (kinds_of(a)?, kinds_of(b)?);
    let main = |k: &[LibraryKind]| k.contains(&LibraryKind::Main);
    if of_a.is_empty() || of_b.is_empty() || of_a.contains(&LibraryKind::Own) || of_b.contains(&LibraryKind::Own) {
        return Ok(None);
    }
    Ok(Some(match (main(&of_a), main(&of_b)) {
        (true, false) => a,
        (false, true) => b,
        _ => a.min(b),
    }))
}

/// A had record's first copy as Replace reads one (RF2), in the catalogue folders `only` takes: the present files of its live tracks in
/// the first folder and directory they lie in, in path order, each its track and what its tags and length say (`TrackFacts::of`). None
/// where that copy does not hold every live track of the record, each once. In the caller's transaction.
pub fn first_copy_in(tx: &Connection, record: i64, only: &dyn Fn(FolderKey) -> bool) -> Result<Option<Vec<(i64, cratarr_domain::incoming::TrackFacts)>>> {
    let files: Vec<(i64, String, i64, Option<i64>)> = tx
        .prepare_cached(
            "SELECT f.folder, f.rel, f.track, f.duration_ms FROM files f JOIN tracks t ON t.id = f.track
             WHERE t.record = ?1 AND t.retired_at IS NULL AND f.folder >= 0 AND f.gone_at IS NULL AND f.trashed IS NULL ORDER BY f.folder, f.rel",
        )?
        .query_map([record], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let files: Vec<(i64, String, i64, Option<i64>)> = files.into_iter().filter(|(folder, ..)| only(FolderKey::of_row(*folder))).collect();
    let Some((folder, dir)) = files.first().map(|(folder, rel, ..)| (*folder, cratarr_domain::dir_of(rel).to_string())) else { return Ok(None) };
    let copy: Vec<(i64, String, i64, Option<i64>)> = files.into_iter().filter(|(f, rel, ..)| *f == folder && cratarr_domain::dir_of(rel) == dir).collect();
    let tracks: std::collections::BTreeSet<i64> = copy.iter().map(|(_, _, track, _)| *track).collect();
    let live: i64 = tx.prepare_cached("SELECT count(*) FROM tracks WHERE record = ?1 AND retired_at IS NULL")?.query_row([record], |r| r.get(0))?;
    if tracks.len() != copy.len() || tracks.len() as i64 != live {
        return Ok(None);
    }
    let mut tags = tx.prepare_cached("SELECT name, value FROM tags WHERE folder = ?1 AND rel = ?2 AND name IS NOT NULL ORDER BY n")?;
    let mut out = Vec::with_capacity(copy.len());
    for (folder, rel, track, ms) in copy {
        let read: Vec<(String, String)> = tags.query_map(params![folder, rel], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        out.push((track, cratarr_domain::incoming::TrackFacts::of(&cratarr_domain::naming::Tags(read), &rel, ms.and_then(|ms| u64::try_from(ms).ok()).filter(|ms| *ms > 0))));
    }
    Ok(Some(out))
}
