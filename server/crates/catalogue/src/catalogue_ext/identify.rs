//! What the trait's methods from `store`'s `catalogue::parts::identify` read of their own file, as it held it.
use cratarr_domain::ids::FolderKey;
use std::collections::HashMap;
use std::path::Path;
use anyhow::Result;
use rusqlite::{Connection, params};
use cratarr_store::catalogue::PRESENT;
use crate::catalogue::identity;
use crate::catalogue::provenance;
use super::folders::Held;
use cratarr_store::catalogue::parts::identify::GONE_KEEP_SECS;
use cratarr_store::catalogue::parts::identify::Identified;
use cratarr_store::catalogue::parts::identify::SAMPLE;

/// Files Cratarr handed a track to (`Catalogue::identify`; a better copy in its old one's place, or its Undo): theirs before any
/// rule, the gone file it replaces letting go. That file only: any other gone row of the track is another copy, in this folder or
/// elsewhere, away for a moment, that comes back to the same track. Unclaimed for a day: forgotten. Each handed file is claimed,
/// and leaves `new`; how many were handed. In the caller's transaction.
pub(super) fn handed_over_in(tx: &Connection, new: &mut Vec<Identified>, claimed: &mut std::collections::HashSet<(i64, String)>, now: i64) -> Result<usize> {
    let mut moved = 0;
    let mut st = tx.prepare("SELECT folder, rel, track, replaces FROM handovers")?;
    let handed: Vec<(i64, String, i64, Option<String>)> =
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
    drop(st);
    for (folder, rel, track, replaces) in handed {
        if !new.iter().any(|f| f.folder == FolderKey::of_row(folder) && f.rel == rel) {
            continue;
        }
        // Handed on before a take, it is the record's track now (CR4).
        let track = crate::files::taken_by(tx, track)?;
        let mut st = tx.prepare("SELECT rel FROM files WHERE track = ?1 AND folder = ?2 AND rel = ?3 AND gone_at IS NOT NULL")?;
        let old: Vec<String> = st.query_map(params![track, folder, replaces], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        drop(st);
        for r in old {
            carry_came(tx, (folder, &rel), (folder, &r))?;
            for table in ["files", "tags"] {
                // SE2 (Q1): each table's rows written as its owner's.
                let _owner = cratarr_core::db::owned::acting_for(table);
                tx.execute(&format!("DELETE FROM {table} WHERE folder = ?1 AND rel = ?2"), params![folder, r])?;
            }
        }
        tx.execute("UPDATE files SET track = ?3 WHERE folder = ?1 AND rel = ?2", params![folder, rel, track])?;
        tx.execute("UPDATE tracks SET retired_at = NULL WHERE id = ?1", [track])?;
        tx.execute("DELETE FROM handovers WHERE folder = ?1 AND rel = ?2", params![folder, rel])?;
        claimed.insert((folder, rel));
        moved += 1;
    }
    tx.execute("DELETE FROM handovers WHERE at < ?1", [now - GONE_KEEP_SECS])?;
    new.retain(|f| !claimed.contains(&(f.folder.number(), f.rel.clone())));
    // A placed file as placed (T-COU-17): its size and time as first read.
    tx.execute(
        &format!(
            "UPDATE placements SET size = (SELECT f.size FROM files f WHERE f.folder = placements.folder AND f.rel = placements.path),
                           mtime = (SELECT f.mtime FROM files f WHERE f.folder = placements.folder AND f.rel = placements.path), heard = {}
                         WHERE size IS NULL AND number IS NOT NULL AND EXISTS (SELECT 1 FROM files f WHERE f.folder = placements.folder AND f.rel = placements.path)",
            provenance::HEARD
        ),
        [],
    )?;
    Ok(moved)
}

/// "The same files" (`set_folders`' rule): more than half of a sample spread over folder `id`'s present rows are files at `at`.
pub(crate) fn files_alike(db: &Connection, id: i64, at: &str) -> Result<bool> {
    let mut st = db.prepare(
        "SELECT rel FROM (SELECT rel, row_number() OVER (ORDER BY rel) - 1 AS n, count(*) OVER () AS total
                          FROM files WHERE folder = ?1 AND gone_at IS NULL AND trashed IS NULL)
         WHERE n % ((total + ?2 - 1) / ?2) = 0",
    )?;
    let rels: Vec<String> = st.query_map(params![id, SAMPLE], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let there = rels.iter().filter(|rel| Path::new(at).join(rel).is_file()).count();
    Ok(there * 2 > rels.len())
}

/// A pass's take (docs/explanation/records-and-copies.md: a copy takes the record's track ids, track by track): the tracks found to be
/// one, each to the one that stays. Read through `now`, as what took a track can itself be taken by a third copy.
#[derive(Clone, Default)]
pub struct Take {
    pub to: HashMap<i64, i64>,
}

impl Take {
    pub fn now(&self, mut track: i64) -> i64 {
        while let Some(to) = self.to.get(&track) {
            track = *to;
        }
        track
    }

    pub fn all(&self, tracks: &[i64]) -> std::collections::BTreeSet<i64> {
        tracks.iter().map(|t| self.now(*t)).collect()
    }

    /// `ours` and `theirs` are one track of `record`. The one holding the record stays, the older of two that do, as what is
    /// known by an id should stay known by it. Of two that do not, `theirs`: the album it is held against came first. A track
    /// of another record with a file elsewhere stays out of it: its name says nothing of that file, and a take cannot be undone.
    pub fn pair(&mut self, held: &Held, record: i64, ours: i64, theirs: i64) {
        let (ours, theirs) = (self.now(ours), self.now(theirs));
        let kept_elsewhere = |t: i64| held.shared.contains(&t) && held.record.get(&t).is_some_and(|r| *r != record);
        if ours == theirs || kept_elsewhere(ours) || kept_elsewhere(theirs) {
            return;
        }
        let holds = |t: i64| held.record.get(&t) == Some(&record);
        let (stays, goes) = match (holds(ours), holds(theirs)) {
            (true, true) => (ours.min(theirs), ours.max(theirs)),
            (true, false) => (ours, theirs),
            _ => (theirs, ours),
        };
        self.to.insert(goes, stays);
    }

    /// Two albums that are the same tracks, place by place, `same_tracks`' order. A track either side holds at another place
    /// stays out of it: pairing it would make two tracks of the record one.
    pub fn place_by_place(&mut self, held: &Held, record: i64, ours: &[i64], theirs: &[i64]) {
        let (mine, other) = (self.all(ours), self.all(theirs));
        for (ours, theirs) in ours.iter().zip(theirs) {
            let (ours, theirs) = (self.now(*ours), self.now(*theirs));
            if !other.contains(&ours) && !mine.contains(&theirs) {
                self.pair(held, record, ours, theirs);
            }
        }
    }

    /// N3: of two albums not the same tracks as they stand, a file replaced outside Cratarr in one has a fresh id, while its
    /// track has no file there. By name and length, whatever the order, and only where each fits the other alone.
    pub fn by_name(&mut self, held: &Held, record: i64, ours: (&[i64], &[identity::Listed]), theirs: (&[i64], &[identity::Listed])) {
        let (mine, other) = (self.all(ours.0), self.all(theirs.0));
        let fresh: Vec<(i64, &identity::Listed)> = ours.0.iter().zip(ours.1).map(|(t, l)| (self.now(*t), l)).filter(|(t, _)| !other.contains(t) && !held.shared.contains(t)).collect();
        let lacking: Vec<(i64, &identity::Listed)> = theirs.0.iter().zip(theirs.1).map(|(t, l)| (self.now(*t), l)).filter(|(t, _)| !mine.contains(t)).collect();
        for (ours, name) in &fresh {
            let fits: Vec<i64> = lacking.iter().filter(|(_, l)| name.same_track(l)).map(|(t, _)| *t).collect();
            if let [theirs] = fits[..]
                && fresh.iter().filter(|(_, l)| lacking.iter().any(|(t, other)| *t == theirs && l.same_track(other))).count() == 1
            {
                self.pair(held, record, *ours, theirs);
            }
        }
    }
}

/// A file taking the place of `from` (moved outside Cratarr, or a better copy handed its track) came when that one did:
/// to the copy it is the same file. It keeps its own date where `from` has none.
pub(super) fn carry_came(db: &Connection, to: (i64, &str), from: (i64, &str)) -> rusqlite::Result<usize> {
    // SE2: the catalogue's tables written here, made as the catalogue.
    let _catalogue = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
    db.execute(
        "UPDATE files SET came = COALESCE((SELECT came FROM files WHERE folder = ?3 AND rel = ?4), came) WHERE folder = ?1 AND rel = ?2",
        params![to.0, to.1, from.0, from.1],
    )
}

/// The retired tracks that share a MusicBrainz recording, a file name, or a title and artist with any of `new`, with
/// what they were as identity's facts (folded).
pub(super) fn retired_like(db: &Connection, new: &[identity::FileFacts]) -> Result<Vec<(i64, identity::FileFacts)>> {
    let recordings: std::collections::HashSet<&str> = new.iter().filter_map(|f| f.recording.as_deref()).collect();
    let names: std::collections::HashSet<&str> = new.iter().map(|f| f.name.as_str()).filter(|n| !n.is_empty()).collect();
    let titled: std::collections::HashSet<(&str, &str)> =
        new.iter().filter_map(|f| Some((f.title.as_deref()?, f.artist.as_deref()?))).collect();
    // A track taken is the record's track now: back, it would split what the take made one (N2).
    let mut st = db.prepare("SELECT id, was_rel, was_ms, was_recording, was_title, was_artist FROM tracks WHERE retired_at IS NOT NULL AND id NOT IN (SELECT old FROM track_moved)")?;
    let rows = st.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<i64>>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, Option<String>>(5)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, rel, duration_ms, recording, title, artist) = row?;
        let fold = |v: Option<String>| v.map(|v| identity::fold(&v)).filter(|v| !v.is_empty());
        let f = identity::FileFacts {
            name: rel.as_deref().map(identity::name_of).unwrap_or_default(),
            duration_ms,
            recording: fold(recording),
            title: fold(title),
            artist: fold(artist),
            ..Default::default()
        };
        let shares = f.recording.as_deref().is_some_and(|r| recordings.contains(r))
            || (!f.name.is_empty() && names.contains(f.name.as_str()))
            || matches!((f.title.as_deref(), f.artist.as_deref()), (Some(t), Some(a)) if titled.contains(&(t, a)));
        if shares {
            out.push((id, f));
        }
    }
    Ok(out)
}

/// The tracks with more than one file present: a record's copies. Few, so reading them first costs next to nothing.
pub fn tracks_of_several(db: &Connection) -> Result<Vec<i64>> {
    let mut st = db.prepare(&format!("SELECT track FROM files WHERE track IS NOT NULL AND {PRESENT} GROUP BY track HAVING count(*) > 1"))?;
    let tracks = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(tracks)
}
