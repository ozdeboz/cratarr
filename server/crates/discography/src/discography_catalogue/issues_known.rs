//! What the trait's methods from `store`'s `catalogue::issues_known` read of their own file, as it held it.
use std::collections::{HashMap, HashSet};

use anyhow::Result;
use cratarr_domain::facts::{Present, Reference, Said};
use cratarr_domain::issues::{Copy, References};
use rusqlite::{Connection, params};

#[cfg(test)]
use cratarr_store::catalogue::Catalogue;
use cratarr_domain::ids::served as ids;

/// One live record (neither retired nor merged) as the catalogue keeps it, for its issues.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecordKept {
    pub record: i64,
    pub title: String,
    /// Its list artist (the order Health lists records in: artist, then title).
    pub artist: String,
    /// A present copy in any library, switched off and own music included (T-HS01-21).
    pub had: bool,
    /// Its references as RI.1 reads them; Last.fm's words are the user data's, set by the caller.
    pub references: References,
    /// The year it was made with (its files'), and each source's year with its reference, a guess's marked; the hand's pick.
    pub made: Option<i32>,
    pub years: Vec<Said<i32>>,
    pub pick: Option<Reference>,
    /// The names it credits as the record's (`record_artists`: its files' ARTIST and ALBUMARTIST, a reference's credit).
    pub credited: Vec<String>,
    /// Its kept cover, if any: how it was chosen and its source (`record_covers`).
    pub cover: Option<(String, String)>,
}

/// A record's copies as the pairing reads them, one per catalogue folder holding its present files: whether the copy is sure, and its
/// files in their numbers' order, each as its tags and name place it (`TrackFacts::side`). In the caller's transaction.
pub fn copies_in(db: &Connection, record: i64, sure: &dyn Fn(i64) -> bool) -> Result<Vec<Copy>> {
    let files: Vec<(i64, String, Option<i64>)> = db
        .prepare_cached(&format!(
            "SELECT f.folder, f.rel, f.duration_ms FROM files f JOIN tracks t ON t.id = f.track WHERE t.record = ?1 AND t.retired_at IS NULL AND {} ORDER BY f.folder, f.rel",
            cratarr_store::catalogue::PRESENT_F
        ))?
        .query_map([record], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut tags = db.prepare_cached("SELECT name, value FROM tags WHERE folder = ?1 AND rel = ?2 AND name IS NOT NULL ORDER BY n")?;
    let mut copies: std::collections::BTreeMap<i64, Vec<Present>> = std::collections::BTreeMap::new();
    for (folder, rel, ms) in files {
        let read: Vec<(String, String)> = tags.query_map(params![folder, rel], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        let facts = cratarr_domain::incoming::TrackFacts::of(&cratarr_domain::naming::Tags(read), &rel, None);
        copies.entry(folder).or_default().push(facts.side(rel, ms.filter(|m| *m > 0)));
    }
    Ok(copies.into_iter().map(|(folder, files)| Copy { sure: sure(folder), files }).collect())
}

pub(super) fn known_in(db: &Connection, only: Option<i64>, sure: &dyn Fn(i64) -> bool) -> Result<Vec<RecordKept>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    // One record's rows found by their key; asked as `?1 IS NULL OR …`, one record's cost a walk through every table.
    let of = |column: &str| if only.is_some() { format!("{column} = ?1") } else { "?1 IS NULL".to_string() };
    let mut out: Vec<RecordKept> = db
        .prepare_cached(&format!(
            "SELECT id, COALESCE(title, ''), COALESCE(artist, ''), year, checked_by_hand FROM records
              WHERE retired_at IS NULL AND merged_into IS NULL AND {} ORDER BY id",
            of("id")
        ))?
        .query_map([only], |r| {
            let mut k = RecordKept { record: r.get(0)?, title: r.get(1)?, artist: r.get(2)?, made: r.get::<_, Option<i64>>(3)?.map(|y| y as i32), ..RecordKept::default() };
            k.references.checked_by_hand = r.get(4)?;
            Ok(k)
        })?
        .collect::<rusqlite::Result<_>>()?;
    let had: HashSet<i64> = db
        .prepare_cached(&format!(
            "SELECT DISTINCT t.record FROM files f JOIN tracks t ON t.id = f.track WHERE t.record IS NOT NULL AND t.retired_at IS NULL AND {} AND {}",
            cratarr_store::catalogue::PRESENT_F,
            of("t.record")
        ))?
        .query_map([only], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    // Each record's references: those that are no guess counted, a guess's kept for its facts, and its files' MusicBrainz release.
    let mut guesses: HashMap<i64, Vec<Reference>> = HashMap::new();
    let mut counted: HashMap<i64, usize> = HashMap::new();
    let mut named: HashSet<i64> = HashSet::new();
    let subject = only.map(ids::record);
    let mut st = db.prepare_cached(&format!("SELECT subject, source, kind, value, how, confirmed FROM \"references\" WHERE {}", of("subject")))?;
    let rows = st.query_map([&subject], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?, r.get::<_, bool>(5)?)))?;
    for row in rows {
        let (subject, source, kind, value, how, confirmed) = row?;
        let Some(record) = ids::record_number(&subject) else { continue };
        if how == "files" && source == "musicbrainz" && kind == "release" {
            named.insert(record);
        }
        if is_guess(&how, confirmed) {
            guesses.entry(record).or_default().push(Reference::new(&source, &kind, &value));
        } else {
            *counted.entry(record).or_default() += 1;
        }
    }
    let listed: HashSet<i64> = db.prepare_cached(&format!("SELECT DISTINCT record FROM reference_tracks WHERE {}", of("record")))?.query_map([only], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let mut years: HashMap<i64, Vec<(String, String, Option<String>)>> = HashMap::new();
    let mut st = db.prepare_cached(&format!("SELECT record, source, ref, value FROM facts WHERE fact = 'year' AND {} ORDER BY record, source, ref", of("record")))?;
    for row in st.query_map([only], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?)))? {
        let (record, source, of, value) = row?;
        years.entry(record).or_default().push((source, of, value));
    }
    let mut credited: HashMap<i64, Vec<String>> = HashMap::new();
    let mut st = db.prepare_cached(&format!("SELECT r.record, a.name FROM record_artists r JOIN artists a ON a.id = r.artist WHERE {} ORDER BY r.record, r.position, a.id", of("r.record")))?;
    for row in st.query_map([only], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (record, name) = row?;
        credited.entry(record).or_default().push(name);
    }
    let mut covers: HashMap<i64, (String, String)> = HashMap::new();
    let mut st = db.prepare_cached(&format!("SELECT record, how, COALESCE(source, '') FROM record_covers WHERE {}", of("record")))?;
    for row in st.query_map([only], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
        let (record, how, source) = row?;
        covers.insert(record, (how, source));
    }
    for k in &mut out {
        k.had = had.contains(&k.record);
        if !k.had {
            continue;
        }
        let guessed = guesses.remove(&k.record).unwrap_or_default();
        k.references.references = counted.get(&k.record).copied().unwrap_or(0);
        k.references.files_name_release = named.contains(&k.record);
        if listed.contains(&k.record) {
            k.references.lists = super::lists::lists_in(db, k.record)?;
            k.references.copies = copies_in(db, k.record, sure)?;
        }
        k.years = years
            .remove(&k.record)
            .unwrap_or_default()
            .into_iter()
            .map(|(source, of, value)| {
                let reference = of.split_once(':').map(|(kind, value)| Reference::new(&source, kind, value));
                let guessed = reference.as_ref().is_some_and(|r| guessed.contains(r));
                Said { reference, source, value: value.as_deref().and_then(|v| v.parse().ok()), guessed }
            })
            .collect();
        k.pick = super::lists::pick_in(db, k.record)?;
        k.credited = credited.remove(&k.record).unwrap_or_default();
        k.cover = covers.remove(&k.record);
    }
    Ok(out)
}

/// A reference that is a guess (RI.1): a search's, not confirmed. Every other counts, whichever source gave it.
fn is_guess(how: &str, confirmed: bool) -> bool {
    how == "search" && !confirmed
}

#[cfg(test)]
mod sourced_tests {
    use super::*;
    use crate::discography_catalogue::CatalogueReferences;

    /// Issue #3, as the owner ruled it (0.19.8: "No source, only when none at all"; 2026-12-20, by question: a search hit is a
    /// source the record page shows): a record is sourced by any reference of its own at any source, its files', a link's, a
    /// hand's, a search's confirmed or not; an artist's reference sources none. Red first: an unconfirmed search alone sourced
    /// none, so Amnesiac's card said "Missing source" while its page listed Discogs.
    #[test]
    fn a_record_is_sourced_by_any_reference_of_its_own() {
        let cat = Catalogue::open(None).unwrap();
        {
            // The writer let go before the read asks for its reader.
            let db = cat.db();
            let put = |subject: String, source: &str, kind: &str, value: &str, how: &str, confirmed: bool| {
                db.execute(
                    "INSERT INTO \"references\" (subject, source, kind, value, at, how, confirmed) VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6)",
                    params![subject, source, kind, value, how, confirmed],
                )
                .unwrap();
            };
            put(ids::record(1), "discogs", "release", "d1", "link", false);
            put(ids::record(2), "bandcamp", "album", "https://a.bandcamp.com/album/b", "hand", false);
            put(ids::record(3), "musicbrainz", "release", "m3", "search", false);
            put(ids::record(4), "musicbrainz", "release", "m4", "search", true);
            put(ids::record(5), "musicbrainz", "release", "m5", "files", false);
            put(ids::artist(6), "musicbrainz", "artist", "a6", "files", false);
        }
        let all = cat.sourced_records(None).unwrap();
        let want: HashSet<String> = [1, 2, 3, 4, 5].into_iter().map(ids::record).collect();
        assert_eq!(all, want, "a search's reference sources its record, confirmed or not; an artist's reference is no record's");
        assert_eq!(cat.sourced_records(Some(&ids::record(2))).unwrap(), HashSet::from([ids::record(2)]), "one alone");
        assert_eq!(cat.sourced_records(Some(&ids::record(3))).unwrap(), HashSet::from([ids::record(3)]), "a search's alone");
        assert!(cat.sourced_records(Some(&ids::record(7))).unwrap().is_empty(), "none at all");
    }
}

#[cfg(test)]
mod listed_unsettled_tests {
    use super::*;
    use crate::discography_catalogue::CatalogueArtists;

    /// The owner, 2026-12-08: an artist with a list's MusicBrainz id and no reference of one is unsettled; one a reference speaks for
    /// is settled, whatever its lists say; a list's other ids (Discogs) are not this.
    #[test]
    fn an_artist_known_only_by_a_lists_id_is_unsettled() {
        let cat = Catalogue::open(None).unwrap();
        {
            // The writer let go before the read asks for its reader.
            let db = cat.db();
            let list = |artist: i64, source: &str, value: &str| {
                db.execute("INSERT INTO artist_list_ids (artist, source, kind, value, how, at) VALUES (?1, ?2, 'artist', ?3, 'search', 1)", params![artist, source, value]).unwrap();
            };
            list(1672, "musicbrainz", "24f1766e");
            list(7, "musicbrainz", "m7");
            list(9, "discogs", "d9");
            db.execute("INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, 'musicbrainz', 'artist', 'm7', 1, 'files')", params![ids::artist(7)]).unwrap();
        }
        assert_eq!(cat.artists_listed_unsettled().unwrap(), vec![(1672, "24f1766e".to_string())]);
    }
}
