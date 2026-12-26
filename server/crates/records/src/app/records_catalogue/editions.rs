//! What the trait's methods from `store`'s `catalogue::editions` read of their own file, as it held it.
use std::collections::HashMap;

use anyhow::Result;
#[cfg(test)]
use rusqlite::params;

#[cfg(test)]
use cratarr_store::catalogue::Catalogue;
use cratarr_domain::incoming::TrackFacts;
#[cfg(test)]
use cratarr_domain::ids::served as ids;
use cratarr_discography::discography_catalogue::editions::Facts;

/// Whether most tracks of the shorter of two tracklists pair with the longer's, as Replace pairs them (`incoming::pair`): more than
/// half of the shorter's. Pure.
fn paired_most(a: &[TrackFacts], b: &[TrackFacts]) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    !short.is_empty() && cratarr_domain::incoming::pair(short, long).pairs.len() * 2 > short.len()
}

/// Which of these records are editions of one album (F12.1), each group the edition shown first: one a main library holds a copy
/// of, else the fullest (most live tracks), else the oldest. Two records are one album's where both hold MusicBrainz release groups
/// and share one; else, where one artist is credited on both, their titles have one key and most tracks of the shorter pair with
/// the longer's (`paired_most`). A record joins no group holding a release group where its own differ: two release groups are two
/// albums, a name several albums share (X8) stays as many cards, and two artists of one name are two. Groups of two or more.
/// `tracks_of` is asked only of two records of one artist and one title's key.
pub(super) fn groups_of(facts: &[Facts], mut tracks_of: impl FnMut(i64) -> Result<Vec<TrackFacts>>) -> Result<Vec<Vec<i64>>> {
    let mut lists: HashMap<i64, Vec<TrackFacts>> = HashMap::new();
    let mut edition = |a: &Facts, b: &Facts| -> Result<bool> {
        if a.linked.contains(&b.id) || b.linked.contains(&a.id) {
            return Ok(true);
        }
        if !a.groups.is_empty() && !b.groups.is_empty() {
            return Ok(!a.groups.is_disjoint(&b.groups));
        }
        if a.key.is_empty() || a.key != b.key || a.artists.is_disjoint(&b.artists) {
            return Ok(false);
        }
        for r in [a.id, b.id] {
            if !lists.contains_key(&r) {
                let tracks = tracks_of(r)?;
                lists.insert(r, tracks);
            }
        }
        Ok(paired_most(&lists[&a.id], &lists[&b.id]))
    };
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, f) in facts.iter().enumerate() {
        // MATCH.13: a record with no tracks and no list (no copy either) is never an edition line, whatever groups it.
        if f.tracks == 0 && !f.listed {
            continue;
        }
        let mut joined = None;
        for (g, members) in groups.iter().enumerate() {
            let linked = members.iter().any(|&m| facts[m].linked.contains(&f.id) || f.linked.contains(&facts[m].id));
            if !linked && members.iter().any(|&m| !facts[m].groups.is_empty() && !f.groups.is_empty() && facts[m].groups.is_disjoint(&f.groups)) {
                continue;
            }
            let mut one = false;
            for &m in members {
                if edition(&facts[m], f)? {
                    one = true;
                    break;
                }
            }
            if one {
                joined = Some(g);
                break;
            }
        }
        match joined {
            Some(g) => groups[g].push(i),
            None => groups.push(vec![i]),
        }
    }
    Ok(groups
        .into_iter()
        .filter(|g| g.len() > 1)
        .map(|mut g| {
            g.sort_by_key(|&i| (!facts[i].main, std::cmp::Reverse(facts[i].tracks), facts[i].id));
            g.into_iter().map(|i| facts[i].id).collect()
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueReferences, CatalogueHoldings, CatalogueRecordRows};
    use crate::app::records_catalogue::RecordsCatalogue;

    /// A had record of `title`, credited to `artist`, its tracks `titles` in order, each a file in catalogue folder `folder` tagged
    /// with its title.
    fn with_tracks(cat: &Catalogue, artist: i64, title: &str, titles: &[&str], folder: i64) -> i64 {
        let record = cat.record_for_tests(title, titles.len());
        let db = cat.db();
        db.execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", params![record, artist]).unwrap();
        let tracks: Vec<i64> = {
            let mut st = db.prepare("SELECT id FROM tracks WHERE record = ?1 ORDER BY number").unwrap();
            st.query_map([record], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
        };
        for (track, name) in tracks.iter().zip(titles) {
            let rel = format!("{title}-{record}/{track}.flac");
            db.execute("INSERT INTO files (folder, rel, size, mtime, track) VALUES (?1, ?2, 1, 1, ?3)", params![folder, rel, track]).unwrap();
            db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (?1, ?2, 0, 'TITLE', 'title', ?3)", params![folder, rel, name]).unwrap();
        }
        record
    }

    fn records_count(cat: &Catalogue) -> i64 {
        cat.db().query_row("SELECT count(*) FROM records", [], |r| r.get(0)).unwrap()
    }

    /// F12.1 (the owner: "One card, 2 editions"): which records are editions of one album. (a) Music's untagged MP3 of ten tracks and
    /// Incoming's FLAC of the same ten and two more, holding the release group, are one album's, the main library's shown first, else
    /// the fullest; (d) a record not had of that group (a list's) is one of them, never a card of its own. (b) Two records of one
    /// release group with no track in common: one. (c) Two albums of one artist and one title with no track paired (X8): two. Two
    /// artists' albums of one title, their tracks paired: two. Two release groups that differ, their tracks paired: two. Never a join
    /// or a merge: every record answers as itself.
    #[test]
    fn editions_of_one_album_are_grouped_and_stay_two_records() {
        const G: &str = "00000000-0000-4000-8000-000000001201";
        const G2: &str = "00000000-0000-4000-8000-000000001202";
        const G3: &str = "00000000-0000-4000-8000-000000001203";
        const G4: &str = "00000000-0000-4000-8000-000000001204";
        let cat = Catalogue::open(None).unwrap();
        let [artist, namesake] = ["Kite Theory", "Glass Harbour"].map(|n| cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, n)).unwrap());
        let group = |record: i64, g: &str| {
            cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &Ref::new("musicbrainz", "release-group", g), "files")).unwrap();
        };
        let (music, incoming) = (1, 2);
        let ten: Vec<String> = (1..=10).map(|n| format!("Part {n}")).collect();
        let ten: Vec<&str> = ten.iter().map(String::as_str).collect();
        let twelve: Vec<&str> = ten.iter().copied().chain(["Part 10 (Remix)", "Reprise"]).collect();
        // (a), (d)
        let mp3 = with_tracks(&cat, artist, "Night Walks", &ten, music);
        let flac = with_tracks(&cat, artist, "Night Walks EP", &twelve, incoming);
        group(flac, G);
        let not_had = cat.record_for_tests("Night Walks", 0);
        cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'listing')", params![not_had, artist]).unwrap();
        group(not_had, G);
        // A list's record holds its list (MATCH.13: one with no tracks and no list draws no edition line).
        cat.db().execute("INSERT INTO reference_tracks (record, source, kind, value, tracks, at) VALUES (?1, 'musicbrainz', 'release', 'r-nw', '[]', 1)", [not_had]).unwrap();
        // (b)
        let undertow = [with_tracks(&cat, artist, "Undertow", &["Low", "High"], incoming), with_tracks(&cat, artist, "Undertow (Live)", &["Shore", "Sea"], music)];
        group(undertow[0], G2);
        group(undertow[1], G2);
        // (c), X8: two albums of one name; two artists of one title; two release groups that differ.
        let orbital = [with_tracks(&cat, artist, "Orbital", &["One", "Two", "Three"], music), with_tracks(&cat, artist, "Orbital", &["Four", "Five", "Six"], music)];
        let tide = [with_tracks(&cat, artist, "Tide Tables", &ten, music), with_tracks(&cat, namesake, "Tide Tables", &ten, incoming)];
        let kites = [with_tracks(&cat, artist, "Paper Kites", &ten, music), with_tracks(&cat, artist, "Paper Kites", &ten, incoming)];
        group(kites[0], G3);
        group(kites[1], G4);
        let all: Vec<i64> = [mp3, flac, not_had].into_iter().chain(undertow).chain(orbital).chain(tide).chain(kites).collect();
        let before = records_count(&cat);
        assert_eq!(cat.edition_groups(&all, &[music], &[]).unwrap(), [vec![mp3, flac, not_had], vec![undertow[1], undertow[0]]], "the main library's first");
        assert_eq!(cat.edition_groups(&all, &[], &[]).unwrap(), [vec![flac, mp3, not_had], vec![undertow[0], undertow[1]]], "else the fullest, then the oldest");
        assert_eq!(cat.editions_near(mp3).unwrap(), [flac, not_had], "of its artist and its title's key");
        assert_eq!(cat.editions_near(not_had).unwrap(), [mp3, flac], "and of its release group");
        assert_eq!(records_count(&cat), before, "nothing made");
        for r in all {
            assert_eq!(cat.record(r).unwrap().unwrap().id, r, "al-{r} answers as itself: no merge");
        }
    }

    /// MATCH.13 (the owner, 2026-11-22: production's "Moving Images" showed an edition of "0 tracks"): an edition line is never drawn for
    /// a record with no tracks and no copy, whatever groups it. The had "Moving Images", an empty record of its release group (no
    /// track, no copy, no list) and a listed edition of it (its tracks known from a list): one group of the had record and the listed
    /// edition; the had record and the empty one alone: no edition at all. Red first: the empty record is grouped, an edition line.
    #[test]
    fn an_empty_record_is_never_an_edition_line() {
        const G: &str = "00000000-0000-4000-8000-000000001301";
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Maston")).unwrap();
        let group = |record: i64| {
            cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &Ref::new("musicbrainz", "release-group", G), "link")).unwrap();
        };
        let ten: Vec<String> = (1..=10).map(|n| format!("Part {n}")).collect();
        let ten: Vec<&str> = ten.iter().map(String::as_str).collect();
        let had = with_tracks(&cat, artist, "Moving Images", &ten, 1);
        group(had);
        let [empty, listed] = ["Moving Images", "Moving Images (Deluxe)"].map(|t| {
            let r = cat.record_for_tests(t, 0);
            cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'listing')", params![r, artist]).unwrap();
            group(r);
            r
        });
        cat.db()
            .execute("INSERT INTO reference_tracks (record, source, kind, value, tracks, at) VALUES (?1, 'musicbrainz', 'release', 'r-deluxe', '[]', 1)", [listed])
            .unwrap();
        assert_eq!(cat.edition_groups(&[had, empty, listed], &[1], &[]).unwrap(), [vec![had, listed]], "the empty record draws no line");
        assert!(cat.edition_groups(&[had, empty], &[1], &[]).unwrap().is_empty(), "the had record and the empty one: no edition");
    }

    /// RG6 (PA6, the libraries switched on): the editions grouped are those the viewer has a library on for. Music's "Night Walks",
    /// Incoming's and bob's own copy of it, each a record of its own of one release group: one group of three for a viewer with every
    /// library on; with bob's own music off, the two others; with Incoming off too, none (one edition left).
    #[test]
    fn editions_follow_the_libraries_the_viewer_has_on() {
        const G: &str = "00000000-0000-4000-8000-000000001261";
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let (music, incoming, bobs) = (1, 2, 3);
        let ten: Vec<String> = (1..=10).map(|n| format!("Part {n}")).collect();
        let ten: Vec<&str> = ten.iter().map(String::as_str).collect();
        let records = [music, incoming, bobs].map(|folder| with_tracks(&cat, artist, "Night Walks", &ten, folder));
        for r in records {
            cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(r), &Ref::new("musicbrainz", "release-group", G), "files")).unwrap();
        }
        assert_eq!(cat.edition_groups(&records, &[music], &[]).unwrap(), [records.to_vec()], "every library on: three");
        assert_eq!(cat.edition_groups(&records, &[music], &[bobs]).unwrap(), [records[..2].to_vec()], "bob's own music off: his copy is no edition shown");
        assert_eq!(cat.edition_groups(&records, &[music], &[bobs, incoming]).unwrap(), Vec::<Vec<i64>>::new(), "one edition left: no group");
    }
}
