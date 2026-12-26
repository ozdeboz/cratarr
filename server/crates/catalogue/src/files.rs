//! The catalogue's file rows as a pass writes them (SCENARIOS-S3 SE2): each statement a function on the caller's transaction,
//! made as the catalogue.

use std::collections::HashMap;

use anyhow::Result;
use cratarr_core::db::owned::acting;
use cratarr_domain::ids::{FolderId, FolderKey};
use rusqlite::{Connection, OptionalExtension, params};

use crate::{tags, walk};
use cratarr_core::now;
use cratarr_store::catalogue::parts::identify::REMEMBER;
use cratarr_store::files::FAILED;
use cratarr_store::files::READ;

/// A file read for its tags, and what came of it.
pub type TagsRead = (i64, String, Result<(tags::FileTags, Option<(tags::Issue, String)>)>);

/// The folder's cover files as the walk found them, written only where they differ from what was kept: `Break` where they were
/// as kept, and nothing was written.
pub fn covers_found(tx: &Connection, folder: FolderId, found: &[walk::Found]) -> Result<std::ops::ControlFlow<()>> {
    // A folder in use: its rows lie under its id (SCENARIOS-S3 I4).
    let folder = FolderKey::in_use(folder).number();
    let _catalogue = acting::<cratarr_core::db::marks::Catalogue>();
    let kept: HashMap<String, (i64, i64)> = {
        let mut st = tx.prepare_cached("SELECT rel, size, mtime FROM cover_files WHERE folder = ?1")?;
        st.query_map([folder], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?))))?.collect::<rusqlite::Result<_>>()?
    };
    let now: HashMap<&str, (i64, i64)> = found.iter().map(|f| (f.rel.as_str(), (f.size as i64, f.mtime))).collect();
    if now.len() == kept.len() && now.iter().all(|(rel, v)| kept.get(*rel) == Some(v)) {
        return Ok(std::ops::ControlFlow::Break(()));
    }
    for rel in kept.keys().filter(|rel| !now.contains_key(rel.as_str())) {
        tx.execute("DELETE FROM cover_files WHERE folder = ?1 AND rel = ?2", params![folder, rel])?;
    }
    for (rel, (size, mtime)) in now.iter().filter(|(rel, v)| kept.get(**rel) != Some(*v)) {
        tx.execute("INSERT OR REPLACE INTO cover_files (folder, rel, size, mtime) VALUES (?1, ?2, ?3, ?4)", params![folder, rel, size, mtime])?;
    }
    Ok(std::ops::ControlFlow::Continue(()))
}

/// These files' tags as read, kept: how many read otherwise than kept. A file whose named tags read as they are kept keeps its
/// rows (T-CRED-26: it owes no change-log row), and is due no re-read now.
pub fn tags_read(tx: &Connection, results: &[TagsRead]) -> Result<usize> {
    let _catalogue = acting::<cratarr_core::db::marks::Catalogue>();
    let mut changed = 0usize;
    for (folder, rel, r) in results {
        tx.execute("DELETE FROM tags_due WHERE folder = ?1 AND rel = ?2", params![folder, rel])?;
        // Its named tags as kept, and as read now: the same set owes nothing (T-CRED-26).
        let kept: Vec<(i64, String, Option<String>, String)> = tx
            .prepare_cached("SELECT n, raw, name, value FROM tags WHERE folder = ?1 AND rel = ?2 ORDER BY n")?
            .query_map(params![folder, rel], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let now: Vec<(i64, String, Option<String>, String)> = match r {
            Ok((t, _)) => t
                .items
                .iter()
                .enumerate()
                .filter(|(_, (_, name, _))| name.is_some())
                .map(|(i, (raw, name, value))| (i as i64, raw.clone(), name.map(str::to_string), value.clone()))
                .collect(),
            Err(_) => Vec::new(),
        };
        let same = kept == now;
        if !same {
            changed += 1;
            tx.execute("DELETE FROM tags WHERE folder = ?1 AND rel = ?2", params![folder, rel])?;
        }
        match r {
            Ok((t, issue)) => {
                tx.execute(
                    "UPDATE files SET state = ?3, format = ?4, bitrate = ?5, duration_ms = ?6, error = NULL, issue = ?7, issue_detail = ?8, bits = ?9, rate = ?10
                     WHERE folder = ?1 AND rel = ?2",
                    params![
                        folder,
                        rel,
                        READ,
                        t.format,
                        t.bitrate_kbps.map(i64::from),
                        t.duration_ms.map(|d| d as i64),
                        issue.as_ref().map(|(i, _)| i.code()),
                        issue.as_ref().map(|(_, d)| d.as_str()),
                        t.bit_depth.map(i64::from),
                        t.sample_rate_hz.map(i64::from)
                    ],
                )?;
                let mut ins = tx.prepare_cached("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?;
                // Only the tags Cratarr knows by name: no query reads the others.
                for (i, raw, name, value) in now.iter().filter(|_| !same) {
                    ins.execute(params![folder, rel, i, raw, name, value])?;
                }
            }
            Err(e) => {
                tx.execute(
                    "UPDATE files SET state = ?3, error = ?4, issue = 'broken', issue_detail = ?4 WHERE folder = ?1 AND rel = ?2",
                    params![folder, rel, FAILED, tags::field_problem(&format!("{e:#}"))],
                )?;
            }
        }
    }
    Ok(changed)
}

/// A server's tracks linked to files, `stamp` marking them seen in this pass.
pub fn links_seen(tx: &Connection, source: &str, library: &str, links: &[(String, i64, String)], stamp: i64) -> Result<()> {
    let _catalogue = acting::<cratarr_core::db::marks::Catalogue>();
    {
        let mut st = tx.prepare_cached(
            "INSERT OR REPLACE INTO source_ids (source, track_id, library, folder, rel, seen) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for (id, folder, rel) in links {
            st.execute(params![source, id, library, folder, rel, stamp])?;
        }
    }
    Ok(())
}

/// What `tracks_to_follow` gave, followed. One taken again meanwhile has another row now, and waits.
pub fn tracks_followed(tx: &Connection, moved: &[(i64, i64)]) -> Result<()> {
    let _catalogue = acting::<cratarr_core::db::marks::Catalogue>();
    for (old, id) in moved {
        tx.execute("UPDATE track_moved SET followed = 1 WHERE old = ?1 AND id = ?2", params![old, id])?;
    }
    Ok(())
}

/// What a track id is now: the track that took it (`track_moved`), else itself. An Undo from before a take, an export or a
/// queue names ids that went, and each must reach the record's track, or the record splits again.
pub fn taken_by(db: &Connection, track: i64) -> rusqlite::Result<i64> {
    Ok(db.prepare_cached("SELECT id FROM track_moved WHERE old = ?1")?.query_row([track], |r| r.get(0)).optional()?.unwrap_or(track))
}

/// These files given these track ids (`None` lets go), each id as it is now (`taken_by`).
pub fn tracks_set(tx: &Connection, files: &[((i64, String), Option<i64>)]) -> Result<()> {
    let _catalogue = acting::<cratarr_core::db::marks::Catalogue>();
    for ((folder, rel), track) in files {
        let track = track.map(|t| taken_by(tx, t)).transpose()?;
        tx.execute("UPDATE files SET track = ?3 WHERE folder = ?1 AND rel = ?2", params![folder, rel, track])?;
    }
    Ok(())
}

/// The file arriving at `rel` in `folder` takes `track` when it is identified; `replaces`, the file that held it there, lets go
/// once gone (`Catalogue::hand_over`).
pub fn handed_over(tx: &Connection, folder: FolderId, rel: &str, track: i64, replaces: Option<&str>) -> Result<()> {
    // A folder in use: its rows lie under its id (SCENARIOS-S3 I4).
    let folder = FolderKey::in_use(folder).number();
    let _catalogue = acting::<cratarr_core::db::marks::Catalogue>();
    tx.execute(
        "INSERT OR REPLACE INTO handovers (folder, rel, track, at, replaces) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![folder, rel, track, now(), replaces],
    )?;
    Ok(())
}

/// After a full listing: this library's links not seen in it forgotten; how many.
pub fn links_unseen(tx: &Connection, source: &str, library: &str, stamp: i64) -> Result<usize> {
    let _catalogue = acting::<cratarr_core::db::marks::Catalogue>();
    Ok(tx.execute("DELETE FROM source_ids WHERE source = ?1 AND library = ?2 AND seen < ?3", params![source, library, stamp])?)
}

/// Track `goes` retired at `at` as another takes it for good: of no record any more, with what it was remembered
/// (`REMEMBER`). One retired before (`retired`) keeps what it was then: its files are gone, it would be read from nothing.
pub fn track_taken(tx: &Connection, goes: i64, retired: bool, at: i64) -> Result<()> {
    let _catalogue = acting::<cratarr_core::db::marks::Catalogue>();
    if retired {
        tx.execute("UPDATE tracks SET record = NULL, back = NULL WHERE id = ?1", [goes])?;
    } else {
        tx.execute(&format!("UPDATE tracks SET retired_at = ?2, record = NULL, back = NULL, {REMEMBER} WHERE id = ?1"), params![goes, at])?;
    }
    Ok(())
}

/// Every file of track `goes` is `stays`'s, and what names `goes` leads there (`track_moved`).
pub fn files_follow(tx: &Connection, goes: i64, stays: i64) -> Result<()> {
    let _catalogue = acting::<cratarr_core::db::marks::Catalogue>();
    tx.execute("UPDATE files SET track = ?2 WHERE track = ?1", params![goes, stays])?;
    tx.execute("UPDATE track_moved SET id = ?2 WHERE id = ?1", params![goes, stays])?;
    tx.execute("INSERT OR REPLACE INTO track_moved (old, id, followed) VALUES (?1, ?2, 0)", params![goes, stays])?;
    // A link names one file a track: the next pass makes the one that stays its own.
    tx.execute("DELETE FROM source_ids WHERE source = ?1 AND track_id = ?2", params![cratarr_core::source::CRATARR, cratarr_rules::ids::song(goes)])?;
    Ok(())
}

/// Record `from`'s tracks are `into`'s, their ids as they were.
pub fn tracks_to_record(tx: &Connection, from: i64, into: i64) -> Result<()> {
    let _catalogue = acting::<cratarr_core::db::marks::Catalogue>();
    tx.execute("UPDATE tracks SET record = ?2 WHERE record = ?1", params![from, into])?;
    Ok(())
}

/// A living track's place in its record, written where it differs: how many rows did.
pub fn track_placed(tx: &Connection, track: i64, disc: u32, number: Option<u32>) -> Result<usize> {
    let _catalogue = acting::<cratarr_core::db::marks::Catalogue>();
    let mut set = tx.prepare_cached("UPDATE tracks SET disc = ?2, number = ?3 WHERE id = ?1 AND retired_at IS NULL AND (disc IS NOT ?2 OR number IS NOT ?3)")?;
    Ok(set.execute(params![track, disc, number])?)
}
