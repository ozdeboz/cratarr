//! WM's layer 2 in the record pass (SCENARIOS-WM WM.8-WM.13, WM.17, WM.23; SCENARIOS-COUPLING COU.17, COU.18): an arrival Cratarr
//! placed joins the record its placement names, by the domain's one judgement (`identity::judge`), read from the catalogue's rows:
//! the placement (the strongest evidence, kept for good), its files as the pairing reads them, the record's judging lists and copies.

use cratarr_domain::ids::FolderKey;
use std::collections::HashMap;

use anyhow::Result;
use cratarr_domain::facts::{Present, RefTrack, pairs_with};
use cratarr_domain::identity::{Arrival, Candidate, Verdict, judge};
use rusqlite::{Connection, OptionalExtension};

use cratarr_domain::ids::served as ids;
use cratarr_catalogue::catalogue::provenance::HELD_F;
use cratarr_catalogue::catalogue::provenance::Placed;
use cratarr_catalogue::catalogue::provenance::present_in;

/// The record an arrival of these files was placed for, where a placement names one above them (`expected_of`'s walk up the
/// folders, over `placed_in`'s copies).
pub fn placed_for(placed: &HashMap<(i64, String), i64>, files: &[(i64, String)]) -> Option<i64> {
    crate::discography_catalogue::records::expected_of(placed, files).map(|(_, record)| record)
}

/// The judgement of an arrival of `files` (an album's, in its order) placed for `record` (WM.8): its copy, each file to the record's
/// track it pairs with; or its edition; none where the record is gone, or retired (C50: a retired record is never joined, OQ16).
/// In the record pass's transaction.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
pub fn judged_in(tx: &Connection, files: &[(i64, String)], release: Option<&str>, artist: &str, record: i64) -> Result<Option<Placed>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let Some((title, credit)): Option<(String, String)> =
        tx.prepare_cached("SELECT COALESCE(title, ''), COALESCE(artist, '') FROM records WHERE id = ?1 AND merged_into IS NULL AND retired_at IS NULL")?.query_row([record], |r| Ok((r.get(0)?, r.get(1)?))).optional()?
    else {
        return Ok(None);
    };
    let arrival: Vec<Present> = files.iter().map(|(folder, rel)| present_in(tx, FolderKey::of_row(*folder), rel)).collect::<Result<_>>()?;
    // The lists that judge (no guess: VR8), and the record's own copies, each a folder's files of its live tracks, neither gone nor
    // in a trash: a parked library's too, as a record whose copy is parked has files (P3), so a download placed for it keeps WM.12.
    let lists: Vec<Vec<RefTrack>> = crate::discography_catalogue::lists::lists_in(tx, record)?.into_iter().filter(|l| !l.guessed && !l.tracks.is_empty()).map(|l| l.tracks).collect();
    let held: Vec<(i64, String, i64, Option<u32>, Option<u32>)> = tx
        .prepare_cached(&format!(
            "SELECT f.folder, f.rel, t.id, t.disc, t.number FROM files f JOIN tracks t ON t.id = f.track
             WHERE t.record = ?1 AND t.retired_at IS NULL AND {HELD_F} ORDER BY f.folder, f.rel"
        ))?
        .query_map([record], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let ours: std::collections::HashSet<(i64, &str)> = files.iter().map(|(f, r)| (*f, r.as_str())).collect();
    let mut copies: std::collections::BTreeMap<i64, Vec<Present>> = std::collections::BTreeMap::new();
    // The record's tracks as a list to pair the arrival's files with: each live track once, by its first file.
    let mut tracks: Vec<(i64, RefTrack)> = Vec::new();
    for (folder, rel, track, disc, number) in held.iter().filter(|(f, r, ..)| !ours.contains(&(*f, r.as_str()))) {
        let p = present_in(tx, FolderKey::of_row(*folder), rel)?;
        if !tracks.iter().any(|(t, _)| t == track) {
            let title = if p.title.is_empty() { p.named.first().cloned().unwrap_or_default() } else { p.title.clone() };
            let place = (disc.or(p.disc).unwrap_or(1), number.or(p.number).unwrap_or(u32::try_from(tracks.len() + 1).unwrap_or(u32::MAX)));
            tracks.push((*track, RefTrack { side: None, disc: place.0, position: place.1, title, length_ms: p.ms, recording: None }));
        }
        copies.entry(*folder).or_default().push(p);
    }
    let copies: Vec<Vec<Present>> = copies.into_values().collect();
    let releases: Vec<String> = tx
        .prepare_cached("SELECT lower(value) FROM \"references\" WHERE subject = ?1 AND source = 'musicbrainz' AND kind = 'release'")?
        .query_map([ids::record(record)], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let folded = cratarr_domain::identity::fold(&credit);
    let candidate = Candidate { id: record, releases: &releases, artist: &folded, lists: &lists, copies: &copies };
    let verdict = judge(&Arrival { placed_for: Some(record), release, artist, files: &arrival }, &candidate);
    Ok(Some(match verdict {
        Verdict::Same(_) => {
            let list: Vec<RefTrack> = tracks.iter().map(|(_, t)| t.clone()).collect();
            let takes = pairs_with(&list, &arrival).into_iter().map(|(t, f)| (f, tracks[t].0)).collect();
            Placed::Copy { record, takes }
        }
        Verdict::Edition(_) | Verdict::Apart(_) => Placed::Edition { of: record, title, artist: credit },
    }))
}
