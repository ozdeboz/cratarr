//! SCENARIOS-WM's catalogue half: a file's title from its name and the pairing without tags (WM.25), a stamp naming no record,
//! artist or label (WM.5), and the arrival's identity by stronger evidence (WM.8-WM.17, WM.23), on the catalogue's own rows.

use cratarr_domain::facts::Reference;
use rusqlite::params;

use cratarr_store::catalogue::Catalogue;
use cratarr_domain::facts::RefTrack;
use cratarr_domain::ids::served as ids;
use crate::app::app_catalogue::testing::Folders;
use cratarr_store::catalogue::testing::IN;
use cratarr_discography::discography_catalogue::testing::keep;
use cratarr_store::catalogue::testing::library;
use cratarr_store::catalogue::testing::list;
use cratarr_store::catalogue::testing::record;
use cratarr_store::catalogue::testing::MUMIA;
use crate::app::app_catalogue::testing::MUMIA_DIR;
use cratarr_store::catalogue::testing::MUSIC;
use crate::app::app_catalogue::testing::STAMP;
use cratarr_store::catalogue::testing::fresh_roots;
use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueCredits, CatalogueLabels, CatalogueReferences, CatalogueTracklists, CatalogueHoldings, CataloguePlacing, CatalogueRecordRows};
use cratarr_catalogue::catalogue_ext::CatalogueTracks;
use crate::app::app_catalogue::AppCatalogue;
use cratarr_records::app::records_catalogue::RecordsCatalogue;
use cratarr_requests::app::requests_catalogue::RequestsCatalogue;

/// A download's folder `dir` in IN, placed for `record` (WM.12's placement).
fn place_in(cat: &Catalogue, dir: &str, record: i64) {
    cat.file().write_blocking(|cat_tx| cat.place_copy(cat_tx, cratarr_domain::ids::FolderKey::of_row(IN), dir, record)).unwrap();
}

/// Long Pier by Kite Theory, its twelve tracks as Discogs lists them (title, length); MusicBrainz's list, `R152`, its first ten.
fn long_pier(f: &Folders) -> (i64, Vec<(String, i64)>) {
    let pier: Vec<(String, i64)> = (1..=12).map(|n| (format!("P{n}"), 150_000 + n * 9_000)).collect();
    let r = record(&f.cat, "Long Pier", "Kite Theory");
    let ten: Vec<(&str, i64)> = pier[..10].iter().map(|(t, ms)| (t.as_str(), *ms)).collect();
    keep(&f.cat, r, "R152", &list(&ten));
    (r, pier)
}

/// `ss-152`'s twelve placed for Long Pier `r` in IN and passed, every ALBUM the site, each 300 ms longer than its track in
/// `pier`: their paths.
fn twelve_placed(f: &Folders, r: i64, pier: &[(String, i64)]) -> Vec<String> {
    let dir = "soulseek/Kite Theory/Long Pier";
    place_in(&f.cat, dir, r);
    let arrived: Vec<String> = (1..=12).map(|n| format!("{dir}/{n:02} P{n}.flac")).collect();
    for rel in &arrived {
        f.add(IN, &[(rel.as_str(), vec![("album", STAMP), ("artist", "Kite Theory")])]);
    }
    f.lengths(IN, &arrived.iter().zip(pier).map(|(rel, (_, ms))| (rel.as_str(), ms + 300)).collect::<Vec<_>>());
    f.pass();
    arrived
}

/// WM.5: a stamp never names a record, an artist or a label. (a) a folder alone, every ALBUM the site: its record is titled as a
/// file with no ALBUM titles it, never the site; (b) a record of two copies whose first-ranked copy's ALBUM is the site stays
/// "Mumia", the next copy that names it speaking (FA2); (c) an ALBUMARTIST "flacsite.net" beside ARTIST "Kite Theory": the album's
/// artist is Kite Theory, and no artist "flacsite.net" is born; (d) a LABEL that is the site: no label. Red first: each named by
/// the stamp (production's `al-3215`, "www.electronicfresh.com").
#[test]
fn a_stamp_names_no_record_artist_or_label() {
    // (a), against its twin with no ALBUM at all.
    let titled = |album: Option<&str>| -> String {
        let f = Folders::new(if album.is_some() { "wm5a" } else { "wm5a-twin" });
        let tags: Vec<(&str, &str)> = album.map(|a| ("album", a)).into_iter().chain([("artist", "Red Axes, Polo & Pan"), ("title", "T1")]).collect();
        f.add(1, &[("soulseek/Polo & Pan/Mumia (2023) 2/b.mp3", tags)]);
        f.pass();
        let r = f.record_of(1, "soulseek/Polo & Pan/Mumia (2023) 2/b.mp3").expect("a record");
        f.cat.record(r).unwrap().unwrap().title
    };
    let (stamped, twin) = (titled(Some(STAMP)), titled(None));
    assert_eq!(stamped, twin, "(a) titled as a file with no ALBUM");
    assert!(!stamped.contains("electronicfresh"));

    // (b) MUSIC's "Mumia", then the stamped IN copy holding its tracks, ranked first.
    let f = Folders::new("wm5b");
    let music: Vec<(String, Vec<(&str, String)>)> = (1..=2).map(|n| (format!("Polo & Pan/Mumia/0{n} T{n}.mp3"), vec![("album", "Mumia".to_string()), ("albumartist", "Polo & Pan".to_string()), ("title", format!("T{n}")), ("tracknumber", n.to_string())])).collect();
    for (rel, tags) in &music {
        let tags: Vec<(&str, &str)> = tags.iter().map(|(n, v)| (*n, v.as_str())).collect();
        f.add(0, &[(rel.as_str(), tags)]);
    }
    f.pass();
    let r = f.record_of(0, "Polo & Pan/Mumia/01 T1.mp3").unwrap();
    f.add(1, &[("soulseek/Mumia/b.mp3", vec![("album", STAMP), ("artist", "Polo & Pan"), ("title", "T1")]), ("soulseek/Mumia/c.mp3", vec![("album", STAMP), ("artist", "Polo & Pan"), ("title", "T2")])]);
    for (n, rel) in ["soulseek/Mumia/b.mp3", "soulseek/Mumia/c.mp3"].iter().enumerate() {
        let track = f.cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), &music[n].0).unwrap();
        f.cat.give_track_for_tests(cratarr_domain::ids::FolderKey::of_row(1), rel, track);
    }
    let mut albums = f.albums();
    albums.iter_mut().filter(|a| a.folder == cratarr_domain::ids::FolderKey::of_row(1)).for_each(|a| a.rank = 9);
    f.cat.keep_files_names(&albums).unwrap();
    assert_eq!(f.cat.record(r).unwrap().unwrap().title, "Mumia", "(b) a copy that names nothing gives way");

    // (c) and (d).
    let f = Folders::new("wm5c");
    f.add(1, &[("Kite Theory/Tidewater/01 W1.flac", vec![("album", "Tidewater"), ("albumartist", "flacsite.net"), ("artist", "Kite Theory"), ("title", "W1"), ("label", STAMP)])]);
    f.pass();
    let r = f.record_of(1, "Kite Theory/Tidewater/01 W1.flac").unwrap();
    let kite = f.cat.artist_of("Kite Theory").unwrap().expect("(c) Kite Theory credited");
    assert_eq!(f.cat.record_artists(r).unwrap(), [kite], "(c) the album's artist from the credit");
    assert_eq!(f.cat.artist_of("flacsite.net").unwrap(), None, "(c) no artist born of a stamp");
    assert!(f.cat.record_labels(r).unwrap().is_empty(), "(d) no label");
}

/// WM.4, a guard: the catalogue's `tags` rows hold every value as read, the stamps among them, through a pass and a build; the
/// facts are worked out from those rows at each read, never stored in their place, and the file is never opened for writing.
#[test]
fn the_raw_tag_stays_and_the_facts_follow_the_rule() {
    let f = Folders::new("wm4");
    let rel = "Kelpe/Drome/01 Drome.flac";
    let tags = vec![("album", STAMP), ("albumartist", STAMP), ("title", "Drome www."), ("label", STAMP), ("comment", "Visit https://kelpe.bandcamp.com")];
    f.add(1, &[(rel, tags.clone())]);
    let rows = || -> Vec<(String, String)> {
        f.cat.db().prepare("SELECT name, value FROM tags WHERE folder = 1 AND rel = ?1 ORDER BY n").unwrap().query_map([rel], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect()
    };
    let before = rows();
    let bytes = std::fs::read(f.roots[1].join(rel)).unwrap();
    f.pass();
    let lib = cratarr_index::serve::library::Library::open(None).unwrap();
    crate::app::app_library::testing::build_now(&lib, &f.cat);
    assert_eq!(rows(), before, "every raw value as read, the stamps among them");
    assert_eq!(before.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect::<Vec<_>>(), tags, "nothing cleaned in place");
    assert_eq!(std::fs::read(f.roots[1].join(rel)).unwrap(), bytes, "the file as it was");
    let albums = f.albums();
    assert_eq!((albums[0].tracks.len(), albums[0].facts.title.as_str()), (1, ""), "the facts follow the rule at each read");
    let title: String = lib.writer_for_tests().query_row("SELECT title FROM songs", [], |r| r.get(0)).unwrap();
    assert_eq!(title, "Drome");
}

/// Mumia `al-3211` in MUSIC (folder 0): T1-T4 tagged, its list kept (`G135`, "asked"). The record.
pub(super) fn mumia_in_music(f: &Folders) -> i64 {
    let files: Vec<(String, Vec<(&str, String)>)> = MUMIA
        .iter()
        .zip(1..)
        .map(|((title, _), n)| (format!("Polo & Pan/Mumia/0{n} {title}.mp3"), vec![("album", "Mumia".to_string()), ("albumartist", "Polo & Pan".to_string()), ("title", title.to_string()), ("tracknumber", n.to_string())]))
        .collect();
    for (rel, tags) in &files {
        f.add(MUSIC, &[(rel.as_str(), tags.iter().map(|(n, v)| (*n, v.as_str())).collect())]);
    }
    f.lengths(MUSIC, &files.iter().zip(MUMIA).map(|((rel, _), (_, ms))| (rel.as_str(), ms)).collect::<Vec<_>>());
    f.pass();
    let r = f.record_of(MUSIC, &files[0].0).unwrap();
    keep(&f.cat, r, "R3211", &list(&MUMIA));
    r
}

/// `ss-140`'s folder in folder 1 (IN2 here), as the real case has it, or every tag stripped: `b.mp3` T1, `c.mp3` "T2 www.", `a.mp3`
/// T3, and the fourth untitled, named by the site, each within a second of its track.
pub(super) fn electronicfresh(f: &Folders, stripped: bool) -> Vec<String> {
    let files = [("b.mp3", Some("T1")), ("c.mp3", Some("T2 www.")), ("a.mp3", Some("T3")), ("T4 - www.electronicfresh.com.mp3", None)];
    let rels: Vec<String> = files.iter().map(|(name, _)| format!("{MUMIA_DIR}/{name}")).collect();
    for (rel, (_, title)) in rels.iter().zip(files) {
        let mut tags = vec![("album", STAMP), ("artist", "Red Axes, Polo & Pan")];
        tags.extend(title.map(|t| ("title", t)));
        f.add(1, &[(rel.as_str(), if stripped { Vec::new() } else { tags })]);
    }
    f.lengths(1, &rels.iter().zip(MUMIA).map(|(rel, (_, ms))| (rel.as_str(), ms + 600)).collect::<Vec<_>>());
    rels
}

/// WM.10 (a), live (T-WM-3): the real case. Mumia's MUSIC copy holds T1-T4; `ss-140`'s placement names `al-3211`; the pass reads the
/// stamped folder: one record, two copies, each IN2 file the track it pairs with (the fourth by its name's title), titled "Mumia";
/// and the same verdict with every tag stripped from the IN2 files. Red first: two records, the second titled by the site (the
/// expectation counted only for a record with no track: `open`).
#[test]
fn a_second_copy_joins_its_items_record() {
    for stripped in [false, true] {
        let f = Folders::new(if stripped { "wm10-stripped" } else { "wm10" });
        let r = mumia_in_music(&f);
        f.cat.file().write_blocking(|cat_tx| f.cat.expect_record(cat_tx, cratarr_domain::ids::FolderKey::of_row(1), MUMIA_DIR, r)).unwrap();
        let before = f.records();
        let rels = electronicfresh(&f, stripped);
        f.pass();
        for (rel, n) in rels.iter().zip(1..) {
            let music = format!("Polo & Pan/Mumia/0{n} T{n}.mp3");
            assert_eq!(f.cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), rel), f.cat.track_of(cratarr_domain::ids::FolderKey::of_row(MUSIC), &music), "stripped {stripped}: {rel} is T{n}");
        }
        assert_eq!(f.record_of(1, &rels[0]), Some(r));
        assert_eq!(f.records(), before, "no record made of it");
        assert_eq!(f.cat.record(r).unwrap().unwrap().title, "Mumia");
        let c = f.cat.copies_of(&[r], &library).unwrap().remove(&r).unwrap();
        assert_eq!(c.copies.iter().map(|c| (c.folder, c.paired)).collect::<Vec<_>>(), [(MUSIC, 4), (1, 4)], "stripped {stripped}");
    }
}

/// WM.8 (f): the placement names `al-3211`; the IN2 files' MUSICBRAINZ_ALBUMID names `R156`, `al-156`'s reference (not had), whose
/// list pairs with none of them. The pass puts the copy on `al-3211`. Red first: `open` refused the expectation (al-3211 holds tracks),
/// and the files' release joined the copy to `al-156`.
#[test]
fn provenance_outweighs_the_files_release() {
    let f = Folders::new("wm8f");
    let r = mumia_in_music(&f);
    let r156 = "00000000-0000-4000-8000-000000000156";
    let remixes = record(&f.cat, "Mumia Remixes", "Polo & Pan");
    f.cat.db()
        .execute("INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, 'musicbrainz', 'release', ?2, 1, 'asked')", params![ids::record(remixes), r156])
        .unwrap();
    f.cat.file().write_blocking(|cat_tx| f.cat.keep_list(cat_tx, remixes, &Reference::new("musicbrainz", "release", r156), &list(&[("Remix 1", 300_000), ("Remix 2", 310_000)]), 1)).unwrap();
    place_in(&f.cat, MUMIA_DIR, r);
    let rels = electronicfresh(&f, false);
    for rel in &rels {
        let mut tags: Vec<(String, String)> = f.cat.db().prepare("SELECT name, value FROM tags WHERE folder = 1 AND rel = ?1 ORDER BY n").unwrap().query_map([rel], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
        tags.push(("musicbrainz_albumid".into(), r156.into()));
        f.cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(1), rel, &tags.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect::<Vec<_>>());
    }
    f.pass();
    assert_eq!(f.record_of(1, &rels[0]), Some(r), "the placement's record");
    assert!(!f.cat.db().prepare("SELECT 1 FROM tracks WHERE record = ?1").unwrap().exists([remixes]).unwrap(), "never al-156");
}

/// WM.11 (OQ-WM-2 (a)): Tidewater keeps W1-W10 and MUSIC holds W1-W7; Y2's second item placed W1-W10 in IN2, ALBUM the site, files
/// `01 W1.mp3` … : one record, its second copy, each file the track it pairs with, MUSIC's W1-W7 its own. Red first: a record made by
/// the tags, "www.mp3site.ru".
#[test]
fn an_arrival_completes_a_record_partly_there() {
    let f = Folders::new("wm11");
    let tide: Vec<(String, i64)> = (1..=10).map(|n| (format!("W{n}"), 150_000 + n * 9_000)).collect();
    let music: Vec<String> = (1..=7).map(|n| format!("Kite Theory/Tidewater/{n:02} W{n}.flac")).collect();
    for (rel, n) in music.iter().zip(1..) {
        f.add(MUSIC, &[(rel.as_str(), vec![("album", "Tidewater"), ("albumartist", "Kite Theory"), ("title", tide[n - 1].0.as_str()), ("tracknumber", n.to_string().as_str())])]);
    }
    f.lengths(MUSIC, &music.iter().zip(&tide).map(|(rel, (_, ms))| (rel.as_str(), *ms)).collect::<Vec<_>>());
    f.pass();
    let r = f.record_of(MUSIC, &music[0]).unwrap();
    keep(&f.cat, r, "R151", &list(&tide.iter().map(|(t, ms)| (t.as_str(), *ms)).collect::<Vec<_>>()));
    let dir = "soulseek/Kite Theory/Tidewater";
    place_in(&f.cat, dir, r);
    let before = f.records();
    let arrived: Vec<String> = (1..=10).map(|n| format!("{dir}/{n:02} W{n}.mp3")).collect();
    for rel in &arrived {
        f.add(1, &[(rel.as_str(), vec![("album", "www.mp3site.ru"), ("artist", "Kite Theory")])]);
    }
    f.lengths(1, &arrived.iter().zip(&tide).map(|(rel, (_, ms))| (rel.as_str(), ms + 300)).collect::<Vec<_>>());
    f.pass();
    assert_eq!(f.records(), before, "no record, no edition made of it");
    for (n, rel) in arrived.iter().enumerate() {
        assert_eq!(f.record_of(1, rel), Some(r), "{rel}");
        if n < 7 {
            assert_eq!(f.cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), rel), f.cat.track_of(cratarr_domain::ids::FolderKey::of_row(MUSIC), &music[n]), "{rel}: MUSIC's track");
        }
    }
    let c = f.cat.copies_of(&[r], &library).unwrap().remove(&r).unwrap();
    assert_eq!(c.copies.iter().map(|c| (c.folder, c.paired)).collect::<Vec<_>>(), [(MUSIC, 7), (1, 10)]);
    assert_eq!(f.cat.record(r).unwrap().unwrap().title, "Tidewater");
}

/// WM.12 (H6, VR36, OQ-WM-3 (a)): Long Pier keeps MusicBrainz's ten and Discogs' twelve, both timed; Lidarr's ten became its copy
/// first; then `ss-152`'s twelve, placed for it, every ALBUM the site: another record, linked to Long Pier as its edition by the
/// placement, named "Long Pier" by Kite Theory by the rule, with no list of its own; the second pass, the item and the week gone,
/// changes nothing. Red first: a record titled by the site, and no card (editions need a group or a title key).
#[test]
fn a_differing_arrival_is_an_edition_by_its_item() {
    let f = Folders::new("wm12");
    let (r, pier) = long_pier(&f);
    let twelve: Vec<(&str, i64)> = pier.iter().map(|(t, ms)| (t.as_str(), *ms)).collect();
    f.cat.db().execute("INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, 'discogs', 'release', 'D152', 1, 'asked')", [ids::record(r)]).unwrap();
    f.cat.file().write_blocking(|cat_tx| f.cat.keep_list(cat_tx, r, &Reference::new("discogs", "release", "D152"), &list(&twelve), 1)).unwrap();
    // Lidarr's ten, expected for it.
    f.cat.file().write_blocking(|cat_tx| f.cat.expect_record(cat_tx, cratarr_domain::ids::FolderKey::of_row(MUSIC), "Kite Theory/Long Pier", r)).unwrap();
    let lidarr: Vec<String> = (1..=10).map(|n| format!("Kite Theory/Long Pier/{n:02} P{n}.flac")).collect();
    for (rel, n) in lidarr.iter().zip(1..) {
        f.add(MUSIC, &[(rel.as_str(), vec![("album", "Long Pier"), ("albumartist", "Kite Theory"), ("title", pier[n - 1].0.as_str()), ("tracknumber", n.to_string().as_str())])]);
    }
    f.lengths(MUSIC, &lidarr.iter().zip(&pier).map(|(rel, (_, ms))| (rel.as_str(), *ms)).collect::<Vec<_>>());
    f.pass();
    assert_eq!(f.record_of(MUSIC, &lidarr[0]), Some(r));
    let arrived = twelve_placed(&f, r, &pier);
    let edition = f.record_of(1, &arrived[0]).expect("a record");
    assert_ne!(edition, r, "never one record of the ten and the twelve");
    assert!(arrived.iter().all(|rel| f.record_of(1, rel) == Some(edition)));
    let row = f.cat.record(edition).unwrap().unwrap();
    assert_eq!((row.title.as_str(), row.artist.as_str()), ("Long Pier", "Kite Theory"), "named by the record it was fetched for");
    let link: (i64, String) = f.cat.db().query_row("SELECT of, how FROM edition_links WHERE record = ?1", [edition], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(link, (r, "placement".to_string()));
    assert!(f.cat.reference_tracks(edition).unwrap().is_empty(), "Long Pier's lists stay its own");
    assert_eq!(f.cat.reference_tracks(r).unwrap().len(), 2);
    // The item cleared, the week passed: the expectation gone, the second pass changes nothing.
    f.cat.db().execute("DELETE FROM expected", []).unwrap();
    f.pass();
    assert_eq!((f.record_of(1, &arrived[0]), f.record_of(MUSIC, &lidarr[0])), (Some(edition), Some(r)));
    assert_eq!(f.cat.db().query_row("SELECT count(*) FROM edition_links", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    // Every surface shows its record's names (WM.3, OQ-WM-3 (a)): the served album of the edition, never the site or "[Unknown Album]".
    let lib = cratarr_index::serve::library::Library::open(None).unwrap();
    crate::app::app_library::testing::build_now(&lib, &f.cat);
    let name: String = lib.writer_for_tests().query_row("SELECT name FROM albums WHERE id = ?1", [ids::record(edition)], |r| r.get(0)).unwrap();
    assert_eq!(name, "Long Pier");
    // One card: the two are editions of one album.
    let groups = f.cat.edition_groups(&[r, edition], &[MUSIC], &[]).unwrap();
    assert_eq!(groups, [vec![r, edition]], "one card, two versions");
}

/// P3, P5 (the owner's rulings by question): a record whose only copy lies in a parked library has files, so a download placed for
/// it that differs is WM.12's edition, as for a copy in use; with no copy at all it is the record's copy (P1). Red first: the parked
/// copy unseen, the twelve joined Long Pier.
#[test]
fn a_parked_copy_keeps_the_edition_rule() {
    for parked in [true, false] {
        let f = Folders::new(if parked { "p3" } else { "p1" });
        let (r, pier) = long_pier(&f);
        if parked {
            // Its ten in a parked library: a parked folder's rows are negative (`set_folders`).
            for (n, (title, ms)) in (1_i64..).zip(&pier[..10]) {
                f.cat.db().execute("INSERT INTO tracks (born, record, disc, number) VALUES (1, ?1, 1, ?2)", params![r, n]).unwrap();
                let track = f.cat.db().last_insert_rowid();
                f.cat.db()
                    .execute("INSERT INTO files (folder, rel, size, mtime, state, track, duration_ms) VALUES (-1, ?1, 1, 1, 1, ?2, ?3)", params![format!("Kite Theory/Long Pier/{n:02} {title}.flac"), track, ms])
                    .unwrap();
            }
        }
        let arrived = twelve_placed(&f, r, &pier);
        let links: i64 = f.cat.db().query_row("SELECT count(*) FROM edition_links WHERE of = ?1 AND how = 'placement'", [r], |row| row.get(0)).unwrap();
        if parked {
            assert_ne!(f.record_of(1, &arrived[0]), Some(r), "a parked copy is a copy: WM.12");
            assert_eq!(links, 1);
        } else {
            assert!(arrived.iter().all(|rel| f.record_of(1, rel) == Some(r)), "no copy: the record's (P1)");
            assert_eq!(links, 0, "no edition");
        }
    }
}

/// P23-P28 (K8; the owner's rulings by question): Long Pier, with no files, has the edition a download placed for it was made into
/// (twelve tracks against its ten, linked by the placement, a Discogs hit of its own): its tracks move to Long Pier, the edition
/// merges into it with its hit, and the link goes; Ocean Days' edition stays, as Ocean Days has a copy of its own (N14). A second run
/// and a pass after join nothing. Red first: nothing joined.
#[test]
fn placed_splits_join_their_record_once() {
    let f = Folders::new("p23");
    let pier: Vec<(String, i64)> = (1..=12).map(|n| (format!("P{n}"), 150_000 + n * 9_000)).collect();
    let r = record(&f.cat, "Long Pier", "Kite Theory");
    keep(&f.cat, r, "R152", &list(&pier[..10].iter().map(|(t, ms)| (t.as_str(), *ms)).collect::<Vec<_>>()));
    let dir = "soulseek/Kite Theory/Long Pier";
    let arrived: Vec<String> = (1..=12).map(|n| format!("{dir}/{n:02} P{n}.flac")).collect();
    for (rel, (title, _)) in arrived.iter().zip(&pier) {
        f.add(1, &[(rel.as_str(), vec![("album", "Long Pier"), ("albumartist", "Kite Theory"), ("title", title.as_str())])]);
    }
    f.lengths(1, &arrived.iter().zip(&pier).map(|(rel, (_, ms))| (rel.as_str(), ms + 300)).collect::<Vec<_>>());
    f.pass();
    // As 0.19.8 left it: the twelve a record of their own, linked to Long Pier by the placement.
    let split = f.record_of(1, &arrived[0]).expect("a record");
    assert_ne!(split, r);
    place_in(&f.cat, dir, r);
    f.cat.db().execute("INSERT INTO edition_links (record, of, how, at) VALUES (?1, ?2, 'placement', 1)", params![split, r]).unwrap();
    f.cat.db().execute("INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, 'discogs', 'master', 'M152', 1, 'search')", [ids::record(split)]).unwrap();
    // Ocean Days has a copy in MUSIC; its edition stays.
    f.add(MUSIC, &[("Polo & Pan/Ocean Days/01 O1.mp3", vec![("album", "Ocean Days"), ("albumartist", "Polo & Pan"), ("title", "O1")])]);
    f.add(1, &[("soulseek/Polo & Pan/Ocean Days/01 O1.mp3", vec![("album", "Ocean Days (Live)"), ("albumartist", "Polo & Pan"), ("title", "O1")])]);
    f.pass();
    let ocean = f.record_of(MUSIC, "Polo & Pan/Ocean Days/01 O1.mp3").expect("Ocean Days");
    let live = f.record_of(1, "soulseek/Polo & Pan/Ocean Days/01 O1.mp3").expect("its edition");
    assert_ne!(live, ocean);
    f.cat.db().execute("INSERT INTO edition_links (record, of, how, at) VALUES (?1, ?2, 'placement', 1)", params![live, ocean]).unwrap();
    assert_eq!(f.cat.join_placed_splits().unwrap(), [(split, r)]);
    assert!(arrived.iter().all(|rel| f.record_of(1, rel) == Some(r)), "the twelve are Long Pier's");
    let merged: Option<i64> = f.cat.db().query_row("SELECT merged_into FROM records WHERE id = ?1", [split], |row| row.get(0)).unwrap();
    assert_eq!(merged, Some(r), "the edition answers as Long Pier");
    let links = |of: i64| -> i64 { f.cat.db().query_row("SELECT count(*) FROM edition_links WHERE of = ?1", [of], |row| row.get(0)).unwrap() };
    assert_eq!((links(r), links(ocean)), (0, 1), "Long Pier's link gone, Ocean Days' kept");
    assert!(f.cat.references_of(&ids::record(r)).unwrap().iter().any(|(at, row)| at.value == "M152" && row.how == "search"), "its hit carried");
    assert_eq!(f.record_of(1, "soulseek/Polo & Pan/Ocean Days/01 O1.mp3"), Some(live));
    assert!(f.cat.join_placed_splits().unwrap().is_empty(), "a second run joins nothing");
    f.pass();
    assert!(arrived.iter().all(|rel| f.record_of(1, rel) == Some(r)), "a pass after keeps them");
}

/// K7 (P45): Tide Tables' one copy was placed for it, so its copies are a placement's alone; Mumia holds a copy of its own in MUSIC
/// beside the one placed for it, and Long Pier holds none: neither. Red first: none.
#[test]
fn only_placed_copies_are_a_placements_alone() {
    let f = Folders::new("k7");
    let tide = record(&f.cat, "Tide Tables", "Glass Harbour");
    let dir = "soulseek/Glass Harbour/Tide Tables";
    let rel = format!("{dir}/01 Q1.flac");
    place_in(&f.cat, dir, tide);
    f.add(1, &[(rel.as_str(), vec![("album", "Tide Tables"), ("albumartist", "Glass Harbour"), ("title", "Q1")])]);
    f.pass();
    assert_eq!(f.record_of(1, &rel), Some(tide), "its copy (P1)");
    let mumia = mumia_in_music(&f);
    place_in(&f.cat, MUMIA_DIR, mumia);
    electronicfresh(&f, false);
    f.pass();
    let pier = record(&f.cat, "Long Pier", "Kite Theory");
    let only = f.cat.only_placed_copies(&[tide, mumia, pier]).unwrap();
    assert_eq!(only, [tide].into_iter().collect(), "Tide Tables alone");
}

/// WM.13 (T-WM-3): the placement row alone (no expectation, the item gone) is the evidence, at the first read a fortnight later and
/// at every pass after; a placement whose folder holds none of its files decides nothing for them. Red first: the expectation let go
/// after its week, and nothing else kept the placing.
#[test]
fn provenance_outlives_the_expectation_and_the_item() {
    let f = Folders::new("wm13");
    let r = mumia_in_music(&f);
    place_in(&f.cat, MUMIA_DIR, r);
    let rels = electronicfresh(&f, false);
    f.pass();
    assert_eq!(f.record_of(1, &rels[0]), Some(r), "(a), (b): the row alone");
    f.pass();
    assert_eq!(f.record_of(1, &rels[3]), Some(r), "(c) a later pass");
    // (d) the files moved outside Cratarr into another IN2 folder: the placement names a folder that holds none of them.
    let g = Folders::new("wm13d");
    let r = mumia_in_music(&g);
    place_in(&g.cat, "soulseek/Polo & Pan/Elsewhere", r);
    let rels = electronicfresh(&g, false);
    g.pass();
    assert_ne!(g.record_of(1, &rels[0]), Some(r), "(d) the next evidence decides");
}

/// WM.9 (a), (b): `al-150`, not had, its list kept; `ss-150` placed its folder, ALBUM "Harbour Lights [www.flacsite.net]": the copy is
/// `al-150`'s, titled "Harbour Lights"; merged into `al-149` before the pass, it is `al-149`'s. Red first: the title read with the
/// stamp. The join is a pin (C50).
#[test]
fn an_arrival_joins_its_items_record_and_drops_the_stamp() {
    for merged in [false, true] {
        let f = Folders::new(if merged { "wm9b" } else { "wm9a" });
        let lights: Vec<(String, i64)> = (1..=8).map(|n| (format!("H{n}"), 170_000 + n * 6_000)).collect();
        let r = record(&f.cat, "Harbour Lights", "Glass Harbour");
        keep(&f.cat, r, "R150", &list(&lights.iter().map(|(t, ms)| (t.as_str(), *ms)).collect::<Vec<_>>()));
        let dir = "soulseek/Glass Harbour/Harbour Lights";
        f.cat.file().write_blocking(|cat_tx| f.cat.expect_record(cat_tx, cratarr_domain::ids::FolderKey::of_row(1), dir, r)).unwrap();
        let into = record(&f.cat, "Harbour Lights", "Glass Harbour");
        if merged {
            f.cat.file().write_blocking(|cat_tx| f.cat.merge_records(cat_tx, r, into)).unwrap();
        }
        let rels: Vec<String> = (1..=8).map(|n| format!("{dir}/{n:02} H{n}.flac")).collect();
        for (rel, (title, _)) in rels.iter().zip(&lights) {
            f.add(1, &[(rel.as_str(), vec![("album", "Harbour Lights [www.flacsite.net]"), ("albumartist", "Glass Harbour"), ("title", title)])]);
        }
        f.lengths(1, &rels.iter().zip(&lights).map(|(rel, (_, ms))| (rel.as_str(), *ms)).collect::<Vec<_>>());
        f.pass();
        let owner = if merged { into } else { r };
        assert_eq!(f.record_of(1, &rels[0]), Some(owner), "merged {merged}");
        assert_eq!(f.cat.record(owner).unwrap().unwrap().title, "Harbour Lights", "the stamp cut");
    }
}

/// Shore Notes `al-154`'s six, N1-N6 (lengths), as files of `dir`, ARTIST "Glass Harbour", every ALBUM `album`.
fn shore_notes(f: &Folders, folder: i64, dir: &str, album: Option<&str>) -> Vec<String> {
    let rels: Vec<String> = (1..=6).map(|n| format!("{dir}/{n:02} N{n}.flac")).collect();
    for (rel, n) in rels.iter().zip(1..) {
        let mut tags = vec![("artist", "Glass Harbour"), ("title", ["N1", "N2", "N3", "N4", "N5", "N6"][n - 1])];
        tags.extend(album.map(|a| ("album", a)));
        f.add(folder, &[(rel.as_str(), tags)]);
    }
    f.lengths(folder, &rels.iter().zip(1..).map(|(rel, n)| (rel.as_str(), 180_000 + n * 7_000)).collect::<Vec<_>>());
    rels
}

fn shore_list() -> Vec<RefTrack> {
    let names: Vec<(String, i64)> = (1..=6).map(|n| (format!("N{n}"), 180_000 + n * 7_000)).collect();
    list(&names.iter().map(|(t, ms)| (t.as_str(), *ms)).collect::<Vec<_>>())
}

/// WM.15 (T-WM-4): no item, no ids, the album a site's stamp: (a) the copy is `al-154`'s (not had, its list kept) by its artist and
/// its tracks; one whose album is a real title that differs ("Shore Notes II") never; (b) `al-154` had in MUSIC, a copy dropped into
/// IN: F11's join reads the stamp as no title and joins by the artist and every track paired. Red first: (a) `wanted_record` needed
/// the folded title, (b) F11 refused on the title key.
#[test]
fn titles_and_lengths_join_a_copy_whose_album_is_a_stamp() {
    let f = Folders::new("wm15a");
    let r = record(&f.cat, "Shore Notes", "Glass Harbour");
    keep(&f.cat, r, "R154", &shore_list());
    let rels = shore_notes(&f, 1, "Glass Harbour/Shore Notes", Some(STAMP));
    f.pass();
    assert_eq!(f.record_of(1, &rels[0]), Some(r), "(a) by its artist and its tracks");
    let g = Folders::new("wm15a2");
    let r = record(&g.cat, "Shore Notes", "Glass Harbour");
    keep(&g.cat, r, "R154", &shore_list());
    let rels = shore_notes(&g, 1, "Glass Harbour/Shore Notes II", Some("Shore Notes II"));
    g.pass();
    assert_ne!(g.record_of(1, &rels[0]), Some(r), "a title that differs speaks (X8)");

    // (b) had in MUSIC, its files naming no release; the stamped copy dropped into IN.
    let h = Folders::new("wm15b");
    let music = shore_notes(&h, MUSIC, "Glass Harbour/Shore Notes", Some("Shore Notes"));
    h.pass();
    let had = h.record_of(MUSIC, &music[0]).unwrap();
    let dropped = shore_notes(&h, 1, "Glass Harbour/Shore Notes (IN)", Some(STAMP));
    h.pass();
    let arrived = h.record_of(1, &dropped[0]).unwrap();
    let kinds = [(MUSIC, cratarr_domain::settings::LibraryKind::Main), (1, cratarr_domain::settings::LibraryKind::Incoming)];
    assert_eq!(h.cat.editions_of(&[arrived], &[cratarr_domain::ids::FolderKey::of_row(MUSIC)]).unwrap().get(&arrived), Some(&vec![had]), "(b) asked by its artist, its title none");
    assert_eq!(h.cat.file().write_blocking(|cat_tx| h.cat.join_copies(cat_tx, arrived, had, &kinds)).unwrap(), Some((arrived.max(had), arrived.min(had))), "(b) one record, two copies");
    assert_eq!(h.record_of(1, &dropped[0]), Some(had));
}

/// WM.17 (a) with COU.17 (T-COU-16): `ss-158` and `ss-159` placed "Ocean Days" and "Glass Garden" for `al-158` and `al-159`, every file
/// ALBUM the site (and, (b), none at all), ARTIST "Polo & Pan", no ALBUMARTIST, no DATE: two copies, two records, each gathered by
/// its placement, no editions of each other; (e) a two-disc arrival under one placing folder is one copy. Red first: IN2's folder in
/// front of the hash, never the directory: one album of both folders.
#[test]
fn placed_arrivals_with_one_stamp_are_two_records_and_no_editions() {
    for no_album in [false, true] {
        let f = Folders::new(if no_album { "cou17b" } else { "wm17a" });
        let days: Vec<(String, i64)> = (1..=8).map(|n| (format!("O{n}"), 160_000 + n * 6_000)).collect();
        let garden: Vec<(String, i64)> = (1..=9).map(|n| (format!("G{n}"), 210_000 + n * 6_000)).collect();
        let (ocean, glass) = (record(&f.cat, "Ocean Days", "Polo & Pan"), record(&f.cat, "Glass Garden", "Polo & Pan"));
        keep(&f.cat, ocean, "R158", &list(&days.iter().map(|(t, ms)| (t.as_str(), *ms)).collect::<Vec<_>>()));
        keep(&f.cat, glass, "R159", &list(&garden.iter().map(|(t, ms)| (t.as_str(), *ms)).collect::<Vec<_>>()));
        let mut firsts = Vec::new();
        for (record, dir, tracks) in [(ocean, "soulseek/Polo & Pan/Ocean Days", &days), (glass, "soulseek/Polo & Pan/Glass Garden", &garden)] {
            place_in(&f.cat, dir, record);
            let rels: Vec<String> = tracks.iter().enumerate().map(|(i, (t, _))| format!("{dir}/{:02} {t}.mp3", i + 1)).collect();
            for (rel, (title, _)) in rels.iter().zip(tracks.iter()) {
                let mut tags = vec![("artist", "Polo & Pan"), ("title", title.as_str())];
                if !no_album {
                    tags.push(("album", STAMP));
                }
                f.add(1, &[(rel.as_str(), tags)]);
            }
            f.lengths(1, &rels.iter().zip(tracks.iter()).map(|(rel, (_, ms))| (rel.as_str(), *ms)).collect::<Vec<_>>());
            firsts.push((record, rels));
        }
        assert_eq!(f.albums().iter().filter(|a| a.folder == cratarr_domain::ids::FolderKey::of_row(1)).count(), 2, "each gathered by its placement");
        f.pass();
        for (record, rels) in &firsts {
            assert!(rels.iter().all(|rel| f.record_of(1, rel) == Some(*record)), "no_album {no_album}: each its own record");
        }
        assert!(f.cat.edition_groups(&[ocean, glass], &[], &[]).unwrap().is_empty(), "no editions of each other");
    }
    // (e) two discs under one placing folder: one copy.
    let f = Folders::new("cou17e");
    let r = record(&f.cat, "Long Water", "Glass Harbour");
    let dir = "soulseek/Glass Harbour/Long Water";
    place_in(&f.cat, dir, r);
    f.add(1, &[(format!("{dir}/CD1/01 Intro.flac").as_str(), vec![("album", "Long Water"), ("discnumber", "1"), ("title", "Intro")]), (format!("{dir}/CD2/01 Tide.flac").as_str(), vec![("album", "Long Water (Disc 2)"), ("discnumber", "2"), ("title", "Tide")])]);
    assert_eq!(f.albums().iter().filter(|a| a.folder == cratarr_domain::ids::FolderKey::of_row(1)).count(), 1, "(e) one copy across its disc folders");
}

/// WM.17 (b), (c), guards: the hand stands. A copy whose tracks a record holds (as a hand's split or join left them) stays that
/// record's though a placement names another: provenance judges only an album no record holds.
#[test]
fn a_stamp_never_joins_and_the_hand_stands() {
    let f = Folders::new("wm17bc");
    let r = mumia_in_music(&f);
    let rels = electronicfresh(&f, false);
    f.pass();
    let kept = f.record_of(1, &rels[0]).expect("a record of its own, as the hand left it");
    assert_ne!(kept, r);
    place_in(&f.cat, MUMIA_DIR, r);
    f.pass();
    assert_eq!(f.record_of(1, &rels[0]), Some(kept), "provenance never over the hand");
}

/// WM.23's identity half (with WM.25 (e)): "Deep Water" `al-157` in MUSIC, its list kept, track 3 missing and track 2 worse. A fetched
/// file placed for it (its placement said before it appears, the file untouched): (a) tagged for a promo by another spelling, (b) no
/// tags at all ("a1b2c3.flac"), (d) as (a) with the copy in folder 1: the record's track 3, by its placement, its copy whole; (c) a
/// better copy for track 2: track 2's id. Red first: (b) nothing pairs an untitled file, and no placement exists.
#[test]
fn a_fetched_track_joins_its_record_untouched() {
    let deep = [("Breakwater", 200_000), ("Sea Wall", 230_000), ("Night Pier", 260_000), ("Harbour Bell", 290_000)];
    for (case, folder, placed, tags) in [
        ("a", MUSIC, "03 Night Pier.flac", vec![("album", "Deep Water (Promo)"), ("artist", "Glas Harbour")]),
        ("b", MUSIC, "a1b2c3.flac", Vec::new()),
        ("d", 1, "03 Night Pier.flac", vec![("album", "Deep Water (Promo)"), ("artist", "Glas Harbour")]),
    ] {
        let f = Folders::new(&format!("wm23{case}"));
        let dir = "Glass Harbour/Deep Water";
        let rels: Vec<(String, usize)> = [1usize, 2, 4].iter().map(|n| (format!("{dir}/0{n} {}.flac", deep[n - 1].0), *n)).collect();
        for (rel, n) in &rels {
            f.add(folder, &[(rel.as_str(), vec![("album", "Deep Water"), ("albumartist", "Glass Harbour"), ("title", deep[n - 1].0), ("tracknumber", n.to_string().as_str())])]);
        }
        f.lengths(folder, &rels.iter().map(|(rel, n)| (rel.as_str(), deep[n - 1].1)).collect::<Vec<_>>());
        f.pass();
        let r = f.record_of(folder, &rels[0].0).unwrap();
        keep(&f.cat, r, "R157", &list(&deep));
        let rel = format!("{dir}/{placed}");
        f.cat.file().write_blocking(|cat_tx| f.cat.place_file(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &rel, r, None, (1, 3))).unwrap();
        f.add(folder, &[(rel.as_str(), tags.clone())]);
        f.lengths(folder, &[(rel.as_str(), 260_400)]);
        f.pass();
        assert_eq!(f.record_of(folder, &rel), Some(r), "({case}) its record by its fetch");
        let c = f.cat.copies_of(&[r], &library).unwrap().remove(&r).unwrap();
        assert_eq!(c.copies.iter().map(|c| (c.folder, c.paired)).collect::<Vec<_>>(), [(folder, 4)], "({case}) track 3, its copy whole");
        assert_eq!(f.cat.record(r).unwrap().unwrap().artist, "Glass Harbour", "({case}) the credit as it was, never the file's spelling");
    }
    // (c) a better copy for track 2: its placement names track 2, so the file takes its id.
    let f = Folders::new("wm23c");
    let dir = "Glass Harbour/Deep Water";
    for (n, (title, _)) in deep.iter().enumerate() {
        let rel = format!("{dir}/0{} {title}.mp3", n + 1);
        f.add(MUSIC, &[(rel.as_str(), vec![("album", "Deep Water"), ("albumartist", "Glass Harbour"), ("title", title), ("tracknumber", (n + 1).to_string().as_str())])]);
    }
    f.pass();
    let old = format!("{dir}/02 Sea Wall.mp3");
    let (r, two) = (f.record_of(MUSIC, &old).unwrap(), f.cat.track_of(cratarr_domain::ids::FolderKey::of_row(MUSIC), &old).unwrap());
    let better = format!("{dir}/02 Sea Wall.flac");
    f.cat.file().write_blocking(|cat_tx| f.cat.place_file(cat_tx, cratarr_domain::ids::FolderKey::of_row(MUSIC), &better, r, Some(two), (1, 2))).unwrap();
    std::fs::remove_file(f.roots[0].join(&old)).unwrap();
    f.add(MUSIC, &[(better.as_str(), vec![("album", "Another Release"), ("title", "Sea Wall (Remastered)")])]);
    assert_eq!(f.cat.track_of(cratarr_domain::ids::FolderKey::of_row(MUSIC), &better), Some(two), "(c) track 2's id: plays and hearts stay on it");
}

const SALAMANDA_1: &str = "c18f3ccc-0000-4000-8000-000000000221";
const SALAMANDA_2: &str = "ced3fdc3-0000-4000-8000-000000000222";
const CARIBOU: &str = "00000000-0000-4000-8000-000000000321";

/// NAMES.25's fixture in MUSIC: (a) both Salamandas, each album's files naming its own id; (b) a Various Artists sampler, one track
/// "Salamanda" with `ced3fdc3…`, its twin with none; (c) Caribou's id spelled "Caribou" and "Manitoba"; (d) a "Various Artists"
/// album whose album-artist id is Caribou's; (e) "Glass Mirage", credited to the second "Mirage" by its Discogs reference, its files
/// "Mirage" with no ids. The artists, in C55's order: ar-221 (the first Salamanda) and the first Mirage before their namesakes.
fn namesakes(f: &Folders) -> (i64, i64, i64, i64) {
    let first_salamanda = f.cat.file().write_blocking(|cat_tx| f.cat.artist_for(cat_tx, "Salamanda")).unwrap();
    f.cat.file().write_blocking(|cat_tx| f.cat.set_reference(cat_tx, &ids::artist(first_salamanda), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", SALAMANDA_1), "files")).unwrap();
    let (first_mirage, second_mirage) = {
        let db = f.cat.db();
        (cratarr_discography::artists::give_artist(&db, "Mirage", 1).unwrap(), cratarr_discography::artists::give_artist(&db, "Mirage", 2).unwrap())
    };
    let mirage = record(&f.cat, "Glass Mirage", "Mirage");
    f.cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'listing')", [mirage, second_mirage]).unwrap();
    f.cat.file().write_blocking(|cat_tx| f.cat.expect_record(cat_tx, cratarr_domain::ids::FolderKey::of_row(MUSIC), "Mirage/Glass Mirage", mirage)).unwrap();
    let file = |artist: &'static str, album_artist: &'static str, album: &'static str, artist_id: Option<&'static str>, album_artist_id: Option<&'static str>, title: &'static str| {
        let mut tags = vec![("artist", artist), ("albumartist", album_artist), ("album", album), ("title", title)];
        tags.extend(artist_id.map(|id| ("musicbrainz_artistid", id)));
        tags.extend(album_artist_id.map(|id| ("musicbrainz_albumartistid", id)));
        tags
    };
    f.add(MUSIC, &[
        ("Salamanda/Our Lair/01 Lair.flac", file("Salamanda", "Salamanda", "Our Lair", Some(SALAMANDA_1), Some(SALAMANDA_1), "Lair")),
        ("Salamanda/Allez/01 Allez.flac", file("Salamanda", "Salamanda", "Allez", Some(SALAMANDA_2), Some(SALAMANDA_2), "Allez")),
        ("Salamanda/Allez/02 Sphere.flac", file("Salamanda", "Salamanda", "Allez", Some(SALAMANDA_2), Some(SALAMANDA_2), "Sphere")),
        ("Various/Sampler/01 Seeds.flac", file("Salamanda", "Various Artists", "Sampler", Some(SALAMANDA_2), None, "Seeds")),
        ("Various/Sampler/02 Twin.flac", file("Salamanda", "Various Artists", "Sampler", None, None, "Twin")),
        ("Caribou/Andorra/01 Melody Day.flac", file("Caribou", "Caribou", "Andorra", Some(CARIBOU), Some(CARIBOU), "Melody Day")),
        ("Caribou/Andorra/02 Sandy.flac", file("Caribou", "Caribou", "Andorra", Some(CARIBOU), Some(CARIBOU), "Sandy")),
        ("Manitoba/Up in Flames/01 Skunks.flac", file("Manitoba", "Manitoba", "Up in Flames", None, Some(CARIBOU), "Skunks")),
        ("Various/Caribou Mix/01 Mix.flac", file("Caribou", "Various Artists", "Caribou Mix", None, Some(CARIBOU), "Mix")),
        ("Mirage/Glass Mirage/01 Glass.flac", file("Mirage", "Mirage", "Glass Mirage", None, None, "Glass")),
    ]);
    f.pass();
    (first_salamanda, first_mirage, second_mirage, mirage)
}

/// The served library's albums, (name, artist id, artist line), by name; and its artists (id, name), by id.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
fn served(lib: &cratarr_index::serve::library::Library) -> (std::collections::BTreeMap<String, (String, String)>, Vec<(String, String)>) {
    let db = lib.writer_for_tests();
    let albums = db.prepare("SELECT name, artist_id, artist FROM albums").unwrap().query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?)))).unwrap().map(Result::unwrap).collect();
    let artists = db.prepare("SELECT id, name FROM artists ORDER BY id").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
    (albums, artists)
}

fn song_artist(lib: &cratarr_index::serve::library::Library, title: &str) -> Vec<String> {
    lib.writer_for_tests().prepare("SELECT sa.artist_id FROM songs s JOIN song_artists sa ON sa.song_id = s.id WHERE s.title = ?1 ORDER BY sa.position").unwrap().query_map([title], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
}

/// NAMES.25 (MATCH.4's track rule, T-DC3-17): artists are served by id, namesakes apart, spellings of one id together. (a) two
/// served Salamandas, each with its own albums and songs; (b) the sampler's track by its own id, its twin C55's first; (c) "Up in
/// Flames" under Caribou's id, no served row of the key "manitoba"; (d) a "Various Artists" album credited by its album-artist id;
/// (e) "Glass Mirage" under the second Mirage by its Discogs credit, never by the name; the same served ids from a whole build and a
/// restart's. DC1a changes ids, not names. Red first: every namesake served under its key's lowest id; (e) re-credited by the name.
#[test]
fn namesakes_are_served_apart() {
    let roots = fresh_roots("wm", "names25", 2);
    let f = Folders { cat: cratarr_discography::discography_catalogue::testing::open_with_owed(None, roots.clone()).unwrap(), roots };
    let (salamanda, _, second_mirage, mirage) = namesakes(&f);
    let lib = cratarr_index::serve::library::Library::open(None).unwrap();
    crate::app::app_library::testing::build_now(&lib, &f.cat);
    let (albums, artists) = served(&lib);
    let id = |a: &str| albums.get(a).unwrap_or_else(|| panic!("{a} served: {albums:?}")).0.clone();
    let salamandas: Vec<&(String, String)> = artists.iter().filter(|(_, n)| n == "Salamanda").collect();
    assert_eq!(salamandas.len(), 2, "(a) two served Salamandas: {artists:?}");
    assert_eq!(id("Our Lair"), ids::artist(salamanda), "(a) the first by its own id");
    assert_ne!(id("Allez"), id("Our Lair"), "(a) namesakes apart");
    assert_eq!(song_artist(&lib, "Sphere"), [id("Allez")]);
    assert_eq!(song_artist(&lib, "Seeds"), [id("Allez")], "(b) by its own id");
    assert_eq!(song_artist(&lib, "Twin"), [ids::artist(salamanda)], "(b) no id: C55's first");
    assert_eq!(id("Up in Flames"), id("Andorra"), "(c) one id spelled two ways");
    assert_eq!(song_artist(&lib, "Skunks"), [id("Andorra")]);
    assert!(!artists.iter().any(|(_, n)| n == "Manitoba"), "(c) no served row of the key manitoba: {artists:?}");
    assert_eq!(id("Caribou Mix"), id("Andorra"), "(d) as the catalogue credits it");
    assert_eq!(f.cat.record_artists(mirage).unwrap(), [second_mirage], "(e) the credit by id stays (T-COU-2)");
    assert_eq!(id("Glass Mirage"), ids::artist(second_mirage), "(e) by its Discogs credit, never the name");
    assert_eq!(albums["Allez"].1, "Salamanda", "DC1a changes ids, not names");
    // A restart's build (a library made afresh) serves the same ids.
    let again = cratarr_index::serve::library::Library::open(None).unwrap();
    crate::app::app_library::testing::build_now(&again, &f.cat);
    assert_eq!(served(&again), (albums, artists), "every build path, one rule");
    // A synced device learns of each record served under other ids, once (the change log's record kind, no reset): a build that
    // serves Allez's artist anew owes Allez, though no catalogue row of its credit changed.
    let allez_file = "Salamanda/Allez/01 Allez.flac";
    let allez = f.record_of(MUSIC, allez_file).unwrap();
    lib.writer_for_tests().execute("UPDATE album_artists SET artist_id = ?1 WHERE album_id = ?2", params![ids::artist(salamanda), ids::record(allez)]).unwrap();
    f.cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(MUSIC), allez_file, &[("artist", "Salamanda"), ("albumartist", "Salamanda"), ("album", "Allez"), ("title", "Allez"), ("musicbrainz_artistid", SALAMANDA_2), ("musicbrainz_albumartistid", SALAMANDA_2), ("date", "2015")]);
    f.cat.db().execute("DELETE FROM record_owed", []).unwrap();
    crate::app::app_library::testing::build_now(&lib, &f.cat);
    let owed: Vec<i64> = f.cat.db().prepare("SELECT record FROM record_owed").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    assert!(owed.contains(&allez), "served under another id: owed ({owed:?})");
}

/// NAMES.11's first half: every served reader names an artist by its id, one name each; search finds each Salamanda by its own row.
/// And NAMES.24's DC1a half: the served `albums.artist` is `credit_text` over the album's artists' served names. Red first: one
/// served artist for both Salamandas; the album line the files' ALBUMARTIST text.
#[test]
fn every_served_reader_names_an_artist_by_its_id() {
    let f = Folders::new("names11");
    namesakes(&f);
    f.add(MUSIC, &[
        ("Kite Theory/Twin Rooms/01 One.flac", vec![("albumartists", "Kite Theory"), ("albumartists", "Glass Harbour"), ("albumartist", "Kite Theory; Glass Harbour"), ("artist", "Kite Theory"), ("album", "Twin Rooms"), ("title", "One")]),
        ("Kite Theory/Three Rooms/01 Two.flac", vec![("albumartists", "Kite Theory"), ("albumartists", "Glass Harbour"), ("albumartists", "Low Tide Choir"), ("albumartist", "Kite Theory / Glass Harbour / Low Tide Choir"), ("artist", "Kite Theory"), ("album", "Three Rooms"), ("title", "Two")]),
    ]);
    f.pass();
    let lib = cratarr_index::serve::library::Library::open(None).unwrap();
    crate::app::app_library::testing::build_now(&lib, &f.cat);
    let (albums, artists) = served(&lib);
    for (aid, name) in &artists {
        assert_eq!(lib.artist_name(aid).unwrap().as_deref(), Some(name.as_str()), "one name by its id");
    }
    let db = lib.writer_for_tests();
    let found: Vec<String> = db.prepare("SELECT a.id FROM artists_fts f JOIN artists a ON a.n = f.rowid WHERE artists_fts MATCH '\"salamanda\"' ORDER BY a.id").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    assert_eq!(found.len(), 2, "search finds both, each by its own row");
    drop(db);
    assert_eq!(albums["Twin Rooms"].1, "Kite Theory & Glass Harbour", "NAMES.24: the one formatter");
    assert_eq!(albums["Three Rooms"].1, "Kite Theory, Glass Harbour & Low Tide Choir");
    assert_eq!(albums["Our Lair"].1, "Salamanda", "one artist: its name");
}

/// WM.14, a pin (green before WM's build, kept green by it): "Glass Rooms" `al-153`, had in MUSIC, its files naming release `R153`; a
/// folder dropped into IN by hand (no item, no placement) whose ten files name `R153`, their titles and lengths agreeing, every ALBUM
/// a site's stamp: one record, two copies (FA17), the IN copy its arrival, whatever its album tag.
#[test]
fn a_files_release_joins_a_had_record_whatever_its_album_tag() {
    let f = Folders::new("wm14");
    let release = "00000000-0000-4000-8000-000000000153";
    let files = |dir: &str, album: &'static str| -> Vec<(String, Vec<(&'static str, String)>)> {
        (1..=10).map(|n| (format!("{dir}/{n:02} Q{n}.flac"), vec![("album", album.to_string()), ("albumartist", "Glass Harbour".to_string()), ("title", format!("Q{n}")), ("tracknumber", n.to_string()), ("musicbrainz_albumid", release.to_string())])).collect()
    };
    let add = |folder: i64, list: &[(String, Vec<(&'static str, String)>)]| {
        for (rel, tags) in list {
            f.add(folder, &[(rel.as_str(), tags.iter().map(|(n, v)| (*n, v.as_str())).collect())]);
        }
        f.lengths(folder, &list.iter().zip(1..).map(|((rel, _), n)| (rel.as_str(), 170_000 + n * 8_000)).collect::<Vec<_>>());
    };
    let music = files("Glass Harbour/Glass Rooms", "Glass Rooms");
    add(MUSIC, &music);
    f.pass();
    let r = f.record_of(MUSIC, &music[0].0).unwrap();
    let dropped = files("Dropped/Glass Rooms", "www.flacsite.net");
    add(1, &dropped);
    f.pass();
    assert!(dropped.iter().all(|(rel, _)| f.record_of(1, rel) == Some(r)), "one record, two copies");
    assert_eq!(f.cat.record(r).unwrap().unwrap().title, "Glass Rooms");
}
