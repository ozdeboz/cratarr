//! SCENARIOS-WM's catalogue half: a file's title from its name and the pairing without tags (WM.25), a stamp naming no record,
//! artist or label (WM.5), and the arrival's identity by stronger evidence (WM.8-WM.17, WM.23), on the catalogue's own rows.
use rusqlite::params;

use cratarr_store::catalogue::Catalogue;
use crate::discography_catalogue::holding::Copies;
use cratarr_store::catalogue::testing::IN;
use cratarr_store::catalogue::testing::IN2;
use crate::discography_catalogue::testing::keep;
use cratarr_store::catalogue::testing::library;
use cratarr_store::catalogue::testing::list;
use cratarr_store::catalogue::testing::record;
use cratarr_store::catalogue::testing::{MUMIA, MUSIC};
use crate::discography_catalogue::DiscographyCatalogue;

fn catalogue() -> Catalogue {
    Catalogue::open(None).unwrap()
}

/// The record's tracks, one at each place of its list.
fn tracks(cat: &Catalogue, record: i64, n: u32) -> Vec<i64> {
    let db = cat.db();
    (1..=n)
        .map(|place| {
            db.execute("INSERT INTO tracks (born, record, disc, number) VALUES (1, ?1, 1, ?2)", params![record, place]).unwrap();
            db.last_insert_rowid()
        })
        .collect()
}

/// A file of track `track` at `rel` in `folder`: its length in ms where read, its tags.
fn file(cat: &Catalogue, folder: i64, rel: &str, track: i64, ms: Option<i64>, tags: &[(&str, &str)]) {
    let db = cat.db();
    db.execute("INSERT INTO files (folder, rel, size, mtime, track, duration_ms) VALUES (?1, ?2, 1, 1, ?3, ?4)", params![folder, rel, track, ms]).unwrap();
    for (i, (name, value)) in tags.iter().enumerate() {
        db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (?1, ?2, ?3, ?4, ?4, ?5)", params![folder, rel, i as i64, name, value]).unwrap();
    }
}

fn of(cat: &Catalogue, record: i64) -> Copies {
    cat.copies_of(&[record], &library).unwrap().remove(&record).unwrap_or_default()
}

/// A copy's pairs: its folder's `paired`.
fn paired(c: &Copies, folder: i64) -> u16 {
    c.copies.iter().find(|c| c.folder == folder).map_or(0, |c| c.paired)
}

/// Mumia `al-3211` with its list kept and MUSIC's copy, tagged; its tracks.
fn mumia(cat: &Catalogue) -> (i64, Vec<i64>) {
    let r = record(cat, "Mumia", "Polo & Pan");
    keep(cat, r, "R3211", &list(&MUMIA));
    let t = tracks(cat, r, 4);
    for ((title, ms), (track, n)) in MUMIA.iter().zip(t.iter().zip(1..)) {
        file(cat, MUSIC, &format!("Polo & Pan/Mumia/0{n} {title}.mp3"), *track, Some(*ms), &[("title", title), ("tracknumber", &n.to_string()), ("album", "Mumia")]);
    }
    (r, t)
}

/// WM.25 (b)-(d), (f) (T-WM-7): a file with no TITLE pairs by its name's titles, else by its length alone within the slack, at its
/// place where its place is known; a file whose TITLE differs never by its length; one with no title and no length nowhere. Red
/// first: `copies_of` read TITLE alone: (b) Partly (T2 "T2 www." and the untitled fourth unpaired), (c) and (d) nothing paired.
#[test]
fn a_file_without_a_title_pairs_by_its_name_or_its_length() {
    let cat = catalogue();
    // (b) the IN2 copy on al-3211: "T1", "T2 www.", "T3", and the fourth untitled, named by the site.
    let (r, t) = mumia(&cat);
    let in2 = [("b.mp3", Some("T1")), ("c.mp3", Some("T2 www.")), ("a.mp3", Some("T3")), ("T4 - www.electronicfresh.com.mp3", None)];
    for ((name, title), (track, (_, ms))) in in2.iter().zip(t.iter().zip(MUMIA)) {
        let tags: Vec<(&str, &str)> = title.iter().map(|t| ("title", *t)).chain([("album", "www.electronicfresh.com")]).collect();
        file(&cat, IN2, &format!("soulseek/Polo & Pan/Mumia (2023) 2/{name}"), *track, Some(ms + 500), &tags);
    }
    let c = of(&cat, r);
    assert_eq!(paired(&c, IN2), 4, "(b) the fourth by its name's title, T2 cleaned: whole");
    assert_eq!(paired(&c, MUSIC), 4);

    // (c) every tag stripped: T4 by its name, T1-T3 by their lengths alone (no title, no place), each the one track within the slack.
    let cat = catalogue();
    let (r, t) = mumia(&cat);
    for (name, (track, (_, ms))) in ["b.mp3", "c.mp3", "a.mp3", "T4 - www.electronicfresh.com.mp3"].iter().zip(t.iter().zip(MUMIA)) {
        file(&cat, IN2, &format!("soulseek/Polo & Pan/Mumia (2023) 2/{name}"), *track, Some(ms - 800), &[]);
    }
    assert_eq!(paired(&of(&cat, r), IN2), 4, "(c) the same pairs as with tags");

    // (d) Tidewater's IN2 copy, every tag stripped: W1-W10 by their names' titles and places.
    let cat = catalogue();
    let tide: Vec<(String, i64)> = (1..=10).map(|n| (format!("W{n}"), 150_000 + n * 9_000)).collect();
    let tide_list: Vec<(&str, i64)> = tide.iter().map(|(t, ms)| (t.as_str(), *ms)).collect();
    let r = record(&cat, "Tidewater", "Kite Theory");
    keep(&cat, r, "R151", &list(&tide_list));
    let t = tracks(&cat, r, 10);
    for ((title, ms), (track, n)) in tide.iter().zip(t.iter().zip(1..)) {
        file(&cat, IN2, &format!("soulseek/Kite Theory/Tidewater/{n:02} {title}.mp3"), *track, Some(*ms), &[]);
    }
    assert_eq!(paired(&of(&cat, r), IN2), 10, "(d) as tagged");

    // (f) on Deep Water's list: a file titled "Breakwater" at track 3's length; "x.flac", no title and no length; "07 x.flac", no
    // title, within track 3's slack but at place 7, which the list has none of. Each alone in its copy: none pairs.
    let cat = catalogue();
    let deep = [("Breakwater", 200_000), ("Sea Wall", 230_000), ("Night Pier", 260_000), ("Harbour Bell", 290_000)];
    let r = record(&cat, "Deep Water", "Glass Harbour");
    keep(&cat, r, "R157", &list(&deep));
    let t = tracks(&cat, r, 4);
    file(&cat, MUSIC, "Glass Harbour/Deep Water/x1.flac", t[2], Some(260_500), &[("title", "Breakwater")]);
    file(&cat, IN, "Glass Harbour/Deep Water/x.flac", t[2], None, &[]);
    file(&cat, IN2, "Glass Harbour/Deep Water/07 x.flac", t[2], Some(260_500), &[]);
    let c = of(&cat, r);
    assert_eq!((paired(&c, MUSIC), paired(&c, IN), paired(&c, IN2)), (0, 0, 0), "a title that differs refuses; no title and no length pairs nowhere; never away from its place");
}
