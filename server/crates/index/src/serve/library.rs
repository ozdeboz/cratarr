//! The OpenSubsonic library (decision 0030): songs, albums and artists as the API shows them, derived from the
//! catalogue into their own SQLite file (deleting it costs a rebuild). Patterns from Navidrome
//! (https://github.com/navidrome/navidrome, GPL-3.0-or-later, Copyright the Navidrome authors), translated:
//!
//! - an album's aggregates live on its row (songs, length, size, years, discs, genres, added = its oldest song);
//! - search through contentless FTS5 tables (`unicode61 remove_diacritics 2`), each word as `(word OR word*)`, ranked
//!   by bm25 with column weights (`persistence/sql_search_fts.go`); beside them (0.12: one matcher, search in general)
//!   trigram tables over each name's letters run together (`TRIGRAMS`), for the candidates the matcher judges;
//! - paging in two phases, the page's row ids first and their details after, over covering indexes
//!   (`persistence/sql_search.go`);
//! - WAL, `synchronous=NORMAL`, a busy timeout, and `ANALYZE` after a rebuild (`db/optimize.go`).
//!
//! Changed from Navidrome: the library is rebuilt whole when the catalogue's files change (24,000 songs take seconds),
//! where Navidrome refreshes the albums a scan touched; one library; no tag tables (the catalogue keeps the tags).

use cratarr_domain::ids::FolderKey;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{Context, Result};
use rusqlite::{OptionalExtension, params};

use cratarr_domain::settings::LibraryKind as Kind;
use cratarr_domain::identity::type_named;
use cratarr_domain::ids::served as ids;
// SE2: the library's tables are the served's, made in its library crate.
use crate::schema::{LAYOUT, SCHEMA, add_trigrams, register_letters, register_various};
// The trigram tables by name: read by the tests and their helpers alone.
#[cfg(any(test, feature = "test-utils"))]
use crate::schema::TRIGRAMS;

/// The secondary types kept (MusicBrainz's names, lower case; 0.13: the ones a record can be set to).
pub const SECONDARY: [&str; 12] =
    ["compilation", "soundtrack", "spokenword", "interview", "audiobook", "audio drama", "live", "remix", "dj-mix", "mixtape/street", "demo", "field recording"];

/// A release type as the axes and OpenSubsonic show it ("EP", "DJ-mix", "Compilation").
pub fn type_label(word: &str) -> String {
    match word {
        "ep" => "EP".into(),
        "dj-mix" => "DJ-mix".into(),
        w => {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
        }
    }
}

/// A release's types as kept (user data `release_types`): its primary type and its secondary ones.
pub type Kept = (Option<String>, Vec<String>);

/// An album as the type rule reads it: its tracks, their length and its longest (ms), its name, whether its album
/// artist is Various Artists. Its tracks are the library's, or the whole release's where tracks were found missing
/// (`Whole`).
pub struct Shape<'a> {
    pub tracks: usize,
    pub duration_ms: u64,
    pub longest_ms: u64,
    pub name: &'a str,
    pub various: bool,
    /// Each track's title, in order, where the caller has them (VERSIONS: one song in versions); none for another server's album.
    pub titles: &'a [&'a str],
}

/// The whole release of an album found missing tracks (`app::incomplete`, user data `album_complete`): how many tracks
/// it has, and their length and the longest (ms) where every one's is known. The type rule reads an incomplete album
/// as this (0.13, the owner, 2026-10-31: incomplete is a fact, not a type).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Whole {
    pub tracks: usize,
    pub duration_ms: Option<u64>,
    pub longest_ms: Option<u64>,
}

impl Shape<'_> {
    /// The album as its whole release has it, where tracks were found missing: never fewer tracks or shorter than the
    /// library's.
    pub fn whole(self, whole: Option<&Whole>) -> Self {
        let Some(w) = whole else { return self };
        Shape {
            tracks: self.tracks.max(w.tracks),
            duration_ms: self.duration_ms.max(w.duration_ms.unwrap_or(0)),
            longest_ms: self.longest_ms.max(w.longest_ms.unwrap_or(0)),
            ..self
        }
    }
}

const MINUTE_MS: u64 = 60_000;

/// An album's release type by the owner's rule (0.13, 2026-10-31; decision 0081's second amendment), from its files alone (the
/// owner, 2026-11-21, "Files only": no service's type goes in; MusicBrainz's or Discogs' is its own version in the facts layer, and
/// a Broadcast or Other is set by hand). In order:
/// 1. The name wins: "… EP" an EP, "… LP" an album.
/// 2. One song in versions (VERSIONS, the owner 2026-11-20: every track's title one base title once its version parts are set
///    aside, at least two tracks): a single up to 30 minutes, else an EP.
/// 3. Seven tracks or more, or over 45 minutes: an album (the owner's EPs reach 44 minutes, their albums start at 47).
/// 4. Four to six tracks: an EP.
/// 5. One to three: an EP where over 15 minutes or a track is 10 minutes or longer, else a single.
///
/// An album found missing tracks is read as its whole release (`Whole`; 0.13, the owner: incomplete is no type), whose missing
/// tracks give no titles, so it is never read as one song (T-VER-1). (type, which rule: "name", "versions", "tracks", "length").
/// Its secondaries are `secondaries_of`'s.
pub fn release_type_of(album: &Shape) -> (Option<String>, Option<&'static str>) {
    if album.tracks == 0 {
        return (None, None);
    }
    let (kind, why) = if let Some(kind) = type_named(album.name) {
        (kind, "name")
    } else if album.titles.len() == album.tracks && one_song_in_versions(album.titles) {
        // VERSIONS: one song in versions, every track's title read (an incomplete record's missing tracks give none, T-VER-1).
        (if album.duration_ms <= 30 * MINUTE_MS { "single" } else { "ep" }, "versions")
    } else {
        let (kind, why) = if album.tracks >= 7 {
            ("album", "tracks")
        } else if album.duration_ms > 45 * MINUTE_MS {
            ("album", "length")
        } else if album.tracks >= 4 {
            ("ep", "tracks")
        } else if album.duration_ms > 15 * MINUTE_MS || album.longest_ms >= 10 * MINUTE_MS {
            ("ep", "length")
        } else {
            ("single", "tracks")
        };
        (kind, why)
    };
    (Some(kind.into()), Some(why))
}

/// A record's secondary types where no hand set them (rule 8; 2026-11-21): a set, so a union with none ranked:
/// MusicBrainz's and Discogs', in the order first heard, each once, and the rule's "compilation" for a Various Artists album last.
/// Which source said each is the facts layer's (the entity's secondaries as `Said`s).
/// The domain's one rule (`facts::secondaries`, VR49), which the record's view reads with the sources named: the same words, in the same
/// order. `various`: the rule's compilation applies (rule 8 as SPLIT narrowed it, `facts::rule_secondaries`).
pub fn secondaries_of(musicbrainz: Option<&Kept>, discogs: Option<&Kept>, various: bool) -> Vec<String> {
    use cratarr_domain::facts::{Said, secondaries};
    let said = |source: &str, k: Option<&Kept>| k.map(|k| Said { reference: None, source: source.to_string(), value: Some(k.1.clone()), guessed: false });
    let heard: Vec<Said<Vec<String>>> = said("musicbrainz", musicbrainz).into_iter().chain(said("discogs", discogs)).collect();
    let rule: Vec<String> = if various { vec!["compilation".to_string()] } else { Vec::new() };
    secondaries(None, &heard, &rule).into_iter().map(|s| s.word).collect()
}

/// The words that make a bracketed part a version of the song (VERSIONS, the owner 2026-11-20; "original", T-VER-5), whole words.
const VERSION_WORDS: [&str; 12] = ["mix", "remix", "edit", "version", "dub", "instrumental", "extended", "radio", "vip", "rework", "live", "original"];

/// Whether a record's tracks are one song in versions (VERSIONS, the owner 2026-11-20): at least two tracks, one of them a version
/// (a bracketed part: two bare titles alike are one title twice); each title's bracketed parts (round or square) set aside where
/// each holds a version word as a whole word; the rest one base title, case-folded and its spaces as one, never empty (a title not
/// read). A title with no bracket is the base version; a dash-joined part is no bracket (T-VER-2).
pub(crate) fn one_song_in_versions(titles: &[&str]) -> bool {
    if titles.len() < 2 || !titles.iter().any(|t| t.contains(['(', '['])) {
        return false;
    }
    let mut bases = titles.iter().map(|t| base_title(t));
    let Some(Some(first)) = bases.next() else { return false };
    bases.all(|b| b.as_deref() == Some(first.as_str()))
}

/// A title with its version parts set aside, folded; none where a bracketed part holds no version word, or a bracket isn't closed.
fn base_title(title: &str) -> Option<String> {
    let (mut base, mut rest) = (String::new(), title);
    while let Some(open) = rest.find(['(', '[']) {
        let close = if rest[open..].starts_with('(') { ')' } else { ']' };
        let inside_at = open + 1;
        let end = inside_at + rest[inside_at..].find(close)?;
        let part = &rest[inside_at..end];
        if !part.split(|c: char| !c.is_alphanumeric()).any(|w| VERSION_WORDS.contains(&w.to_lowercase().as_str())) {
            return None;
        }
        base.push_str(&rest[..open]);
        rest = &rest[end + 1..];
    }
    base.push_str(rest);
    let base = base.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    // A title not read (empty) is no title: nothing to compare.
    (!base.is_empty()).then_some(base)
}

#[cfg(test)]
mod release_type_tests {
    use super::*;
    use super::testing::{typed, titled};
    use cratarr_store::serve::library::testing::DEEP;

    fn shape(name: &str, tracks: usize, minutes: f64, longest: f64) -> Shape<'_> {
        let ms = |m: f64| (m * MINUTE_MS as f64) as u64;
        Shape { tracks, duration_ms: ms(minutes), longest_ms: ms(longest), name, various: false, titles: &[] }
    }

    fn said(kind: &str) -> Kept {
        (Some(kind.into()), Vec::new())
    }

    /// N titles, one song in versions.
    fn versions_of(n: usize) -> Vec<String> {
        (0..n).map(|i| if i == 0 { "Pier".to_string() } else { format!("Pier (Mix {i})") }).collect()
    }

    /// VER.1: one song in versions by its titles alone (the owner, 2026-11-20; T-VER-2, T-VER-5).
    #[test]
    fn one_song_in_versions_by_its_titles() {
        let rows: [(&[&str], bool, &str); 11] = [
            (&DEEP, true, "(a)"),
            (&["Deep Harbour", "deep harbour (Radio Edit)", "DEEP HARBOUR (Dub)"], true, "(b) case-folded; no bracket is the base"),
            (&["Pier (Anz Remix) [Extended]", "Pier (VIP)", "Pier (Instrumental)"], true, "(c) two brackets"),
            (&["Pier (Live)", "Pier (Rework)", "Pier (Version 2)"], true, "(d)"),
            (&["Pier (feat. Anz)", "Pier"], false, "(e) feat. is no version part"),
            (&["Intro", "Pier", "Low Water", "Intro (Reprise)"], false, "(f) Reprise is no version word"),
            (&["Symphony No. 5 (I. Allegro)", "Symphony No. 5 (II. Andante)", "Symphony No. 5 (III. Scherzo)"], false, "(g) movements"),
            (&["Pier - Anz Remix", "Pier - Radio Edit"], false, "(h) brackets only (T-VER-2)"),
            (&["Deep Harbour (Anz Remix)"], false, "(i) one track"),
            (&["Pier (Remix)", "Low Water (Remix)"], false, "(j) two base titles"),
            (&["Deep Harbour (Original)", "Deep Harbour (Misty Bay Mix)"], true, "(k) original is a version word (T-VER-5)"),
        ];
        for (titles, want, row) in rows {
            assert_eq!(one_song_in_versions(titles), want, "{row}");
        }
        // Never: a version word inside another word.
        assert!(!one_song_in_versions(&["Pier (Remixed Memories)", "Pier"]), "Remixed is no remix");
        assert!(!one_song_in_versions(&["Pier (Dubai)", "Pier"]), "Dubai is no dub");
        // Titles not read (empty), and one title twice with no version part, are no versions.
        assert!(!one_song_in_versions(&["", "", "", ""]), "titles not read");
        assert!(!one_song_in_versions(&["A", "A"]), "the same title twice, no version");
    }

    /// VER.2: one song in versions is a single up to 30 minutes (30:00 included, T-VER-3), an EP over, before the track count and
    /// the length; its `why` "versions" (T-VER-4). (e) and (g), a service's said type beside it, wait on the owner's word.
    #[test]
    fn one_song_in_versions_is_a_single_up_to_30_minutes() {
        assert_eq!(typed(None, titled("Deep Harbour", &DEEP, 16.0 + 44.0 / 60.0)), ("single".into(), Some("versions")), "(a) Deep Harbour, 16:44");
        let (seven, five, four) = (versions_of(7), versions_of(5), versions_of(4));
        let seven: Vec<&str> = seven.iter().map(String::as_str).collect();
        let five: Vec<&str> = five.iter().map(String::as_str).collect();
        let four: Vec<&str> = four.iter().map(String::as_str).collect();
        assert_eq!(typed(None, titled("Pier", &seven, 28.0)), ("single".into(), Some("versions")), "(b) 7 versions, 28:00");
        assert_eq!(typed(None, titled("Pier", &five, 40.0)), ("ep".into(), Some("versions")), "(c) 5 versions, 40:00");
        assert_eq!(typed(None, titled("Pier", &seven, 40.0)), ("ep".into(), Some("versions")), "(d) 7 versions, 40:00");
        assert_eq!(typed(None, titled("Pier", &four, 30.0)), ("single".into(), Some("versions")), "(f) 30:00 included");
        assert_eq!(typed(None, titled("Pier", &four, 30.0 + 1.0 / 60.0)), ("ep".into(), Some("versions")), "(f) 30:01");
        // (e), (g): no service's type goes in for a record you have (the owner, 2026-11-21 17:28, "Files only").
        let (six, twin) = (versions_of(6), ["A", "B", "C", "D", "E", "F"]);
        let six: Vec<&str> = six.iter().map(String::as_str).collect();
        assert_eq!(typed(Some(&said("single")), titled("Kime Ne", &six, 56.0)), ("ep".into(), Some("versions")), "(e) Kime Ne: EP by versions, over 30 min");
        assert_eq!(typed(Some(&said("single")), titled("Kime Ne", &twin, 56.0)), ("album".into(), Some("length")), "(e) its twin: album by length");
        assert_eq!(typed(Some(&said("ep")), titled("Deep Harbour", &DEEP, 16.0 + 44.0 / 60.0)), ("single".into(), Some("versions")), "(g) MB's EP is its version, not the answer");
    }

    /// VER.3 (a guard): the title first; an incomplete record not read as one song from the titles of only some of its tracks
    /// (T-VER-1); a Broadcast said stays; a type set by hand wins at the build, after the rule.
    #[test]
    fn the_versions_rule_comes_after_the_title_and_incomplete() {
        assert_eq!(typed(None, titled("Deep Harbour EP", &DEEP, 16.0 + 44.0 / 60.0)), ("ep".into(), Some("name")), "(a) the title wins");
        let whole = Whole { tracks: 4, duration_ms: Some(1_004_000), longest_ms: Some(260_000) };
        assert_eq!(typed(None, titled("Deep Harbour", &DEEP[..2], 8.0).whole(Some(&whole))), ("ep".into(), Some("tracks")), "(b) incomplete: the whole release");
        // (c) The hand's type replaces the rule's at the build, after `release_type_of`.
        let src = cratarr_test_utils::code::production(include_str!("../../../discography/src/serve/served_library.rs"));
        // The build's call as it is (its old shape, `release_type_of(release.and_then(`, was found only in this test's own text
        // while the whole file was read: code-reads, 2026-12-02).
        let at = src.find("let (mut kind, mut type_why) = release_type_of(&shape);").expect("the build's rule");
        assert!(src[at..at + 400].contains("if let Some(k) = set.and_then(|o| o.kind.clone())"), "the hand after the rule");
    }

    /// VER.3 (d), revised 17:29 (the owner, "Files only"): a service's type never decides a record you have: a said Broadcast or
    /// Other is that service's version, the rule types the files; a Broadcast set by hand stays (the build's `set`, after the rule).
    #[test]
    fn a_service_type_never_decides_a_record_you_have() {
        assert_eq!(typed(Some(&said("broadcast")), titled("Deep Harbour", &DEEP, 16.0 + 44.0 / 60.0)), ("single".into(), Some("versions")), "(d) a said Broadcast");
        assert_eq!(typed(Some(&said("broadcast")), shape("Essential Mix", 1, 120.0, 120.0)), ("album".into(), Some("length")), "a said Broadcast, by its files");
        assert_eq!(typed(Some(&said("other")), shape("Odd", 12, 60.0, 6.0)), ("album".into(), Some("tracks")), "a said Other, by its files");
        // The build's own function, wherever it stands (a move changes its file, never it).
        let found = cratarr_test_utils::code::functions(concat!(env!("CARGO_MANIFEST_DIR"), "/.."), "fn write_albums(").unwrap();
        assert_eq!(found.len(), 1, "the build's write_albums");
        let src = &found[0].1;
        let at = src.find("let (mut kind, mut type_why) = release_type_of(&shape);").expect("the build types by the files alone");
        assert!(src[at..at + 400].contains("if let Some(k) = set.and_then(|o| o.kind.clone())"), "a Broadcast set by hand stays");
    }

    /// VER.4 (guards and pins): what is not one song keeps its type; no `why` "versions".
    #[test]
    fn what_is_not_one_song_keeps_its_type() {
        assert_eq!(typed(None, titled("Four", &["A", "B", "C", "D"], 18.0)), ("ep".into(), Some("tracks")), "(a)");
        let symphony = ["Symphony No. 5 (I. Allegro)", "Symphony No. 5 (II. Andante)", "Symphony No. 5 (III. Scherzo)"];
        assert_eq!(typed(None, titled("Symphony No. 5", &symphony, 38.0)), ("ep".into(), Some("length")), "(b)");
        let nine = ["Intro", "B", "C", "D", "E", "F", "G", "H", "Intro (Reprise)"];
        assert_eq!(typed(None, titled("Nine", &nine, 46.0)), ("album".into(), Some("tracks")), "(c)");
        assert_eq!(typed(None, titled("Deep Harbour", &["Deep Harbour (Extended Mix)"], 9.0)), ("single".into(), Some("tracks")), "(d)");
        assert_eq!(typed(None, titled("Intro", &["Intro", "Intro (Reprise)"], 5.0)), ("single".into(), Some("tracks")), "(e)");
    }

    /// The owner's verdicts on the Library's Singles and EPs (2026-10-31).
    #[test]
    fn the_owner_s_rule_types_by_tracks_and_length_on_top_of_what_is_said() {
        let (single, ep) = (said("single"), said("ep"));
        // MusicBrainz's Singles that are EPs: long, four tracks, or named so.
        assert_eq!(typed(Some(&single), shape("Passiflora", 1, 21.7, 21.7)), ("ep".into(), Some("length")));
        assert_eq!(typed(Some(&single), shape("Take California", 4, 18.0, 6.0)), ("ep".into(), Some("tracks")));
        assert_eq!(typed(Some(&single), shape("Let's Get Down EP", 2, 9.0, 5.0)), ("ep".into(), Some("name")));
        assert_eq!(typed(Some(&single), shape("Melbourne Bolero", 2, 14.0, 10.0)), ("ep".into(), Some("length")), "a track of 10 minutes");
        // One song in versions stays an EP, however long: by its titles now (VERSIONS; 2026-11-21, keeping the
        // owner's verdict with files only), no longer by the Single MusicBrainz says.
        let (kime6, kime8) = (versions_of(6), versions_of(8));
        let kime6: Vec<&str> = kime6.iter().map(String::as_str).collect();
        let kime8: Vec<&str> = kime8.iter().map(String::as_str).collect();
        assert_eq!(typed(Some(&single), titled("Kime Ne", &kime6, 56.6)), ("ep".into(), Some("versions")));
        assert_eq!(typed(Some(&single), titled("Kime Ne", &kime8, 56.6)), ("ep".into(), Some("versions")));
        // Short ones stay singles, now by the rule's own why.
        assert_eq!(typed(Some(&single), shape("Nautiluss", 2, 11.0, 6.0)), ("single".into(), Some("tracks")));
        // EPs that are albums: seven tracks or more, however short, or over 45 minutes.
        assert_eq!(typed(Some(&ep), shape("Plantation", 10, 63.0, 8.0)), ("album".into(), Some("tracks")));
        assert_eq!(typed(Some(&ep), shape("Just Piano", 8, 20.0, 3.0)), ("album".into(), Some("tracks")));
        assert_eq!(typed(Some(&ep), shape("Flowery Rave Tales", 6, 47.1, 9.0)), ("album".into(), Some("length")));
        // The owner's longest EPs stay EPs.
        assert_eq!(typed(Some(&ep), shape("Afro Damba", 6, 43.6, 9.0)), ("ep".into(), Some("tracks")));
        assert_eq!(typed(Some(&ep), shape("Awake Into Life", 4, 42.4, 12.0)), ("ep".into(), Some("tracks")));
        // An EP of a few short tracks is a single.
        assert_eq!(typed(Some(&ep), shape("Islets In Pink Polypropylene", 2, 8.0, 4.5)), ("single".into(), Some("tracks")));
        // The name wins over the length both ways.
        assert_eq!(typed(Some(&ep), shape("Long Player LP", 3, 12.0, 4.0)), ("album".into(), Some("name")));
        assert_eq!(type_named("Epoch"), None);
        assert_eq!(type_named("Night Walks (EP)"), Some("ep"));
    }

    #[test]
    fn an_album_found_missing_tracks_is_typed_as_its_whole_release() {
        let whole = |tracks, minutes: f64, longest: f64| Whole { tracks, duration_ms: Some((minutes * MINUTE_MS as f64) as u64), longest_ms: Some((longest * MINUTE_MS as f64) as u64) };
        // Two of an eleven-track album: an album, not a single.
        assert_eq!(typed(Some(&said("album")), shape("Västertorp", 2, 9.0, 5.0).whole(Some(&whole(11, 50.0, 6.0)))), ("album".into(), Some("tracks")));
        assert_eq!(typed(None, shape("Escape Reality", 2, 9.0, 5.0).whole(Some(&whole(5, 24.0, 6.0)))), ("ep".into(), Some("tracks")));
        // The name still wins.
        assert_eq!(typed(Some(&said("ep")), shape("Outsider Music EP", 1, 7.0, 7.0).whole(Some(&whole(9, 40.0, 7.0)))), ("ep".into(), Some("name")));
        // Lengths not known: its tracks count, the library's length at least.
        let counted = Whole { tracks: 8, duration_ms: None, longest_ms: None };
        assert_eq!(typed(None, shape("Odd", 3, 12.0, 4.0).whole(Some(&counted))), ("album".into(), Some("tracks")));
        assert_eq!(typed(Some(&said("ep")), shape("Speed Dembow Vol.II", 1, 4.0, 4.0)).0, "single", "not found missing: as it is");
    }

    #[test]
    fn where_nothing_is_said_the_same_rule_and_other_stays() {
        assert_eq!(release_type_of(&shape("Odd", 5, 22.0, 6.0)), (Some("ep".into()), Some("tracks")));
        assert_eq!(release_type_of(&shape("Odd", 2, 7.0, 4.0)), (Some("single".into()), Some("tracks")));
        // Changed by design (the owner, 2026-11-21 17:28, "Files only"): a service's type decides nothing of a record you have, and
        // names no `from`; its secondaries are a union with the rule's "compilation", none ranked (the reading).
        let dc = said("ep");
        assert_eq!((typed(None, shape("Odd", 4, 20.0, 6.0)), secondaries_of(None, Some(&dc), false)), (("ep".into(), Some("tracks")), Vec::new()));
        let mb = (Some("album".to_string()), vec!["live".to_string()]);
        assert_eq!((typed(Some(&mb), shape("Odd", 12, 50.0, 6.0)), secondaries_of(Some(&mb), Some(&dc), false)), (("album".into(), Some("tracks")), vec!["live".into()]));
        let broadcast = said("other");
        assert_eq!(typed(Some(&broadcast), shape("Radio Show", 1, 120.0, 120.0)).0, "album", "by its files, over 45 minutes");
        // MusicBrainz and Discogs giving different secondaries: both, in the order first heard.
        let dc_soundtrack = (Some("album".to_string()), vec!["soundtrack".to_string()]);
        assert_eq!(secondaries_of(Some(&mb), Some(&dc_soundtrack), false), vec!["live".to_string(), "soundtrack".to_string()], "a union, none ranked");
    }

    #[test]
    fn a_various_artists_album_is_a_compilation_besides() {
        let album = Shape { various: true, ..shape("COD3 QR 015", 9, 59.0, 8.0) };
        assert_eq!((release_type_of(&album), secondaries_of(None, None, album.various)), ((Some("album".into()), Some("tracks")), vec!["compilation".into()]));
        let soundtrack = (Some("album".to_string()), vec!["soundtrack".to_string(), "compilation".to_string()]);
        assert_eq!(secondaries_of(Some(&soundtrack), None, album.various), vec!["soundtrack".to_string(), "compilation".to_string()], "once");
    }
}

/// The meta key of the catalogue state the library was built from.
const BUILT_FROM: &str = "built_from";

/// The meta key of the catalogue's marks the library was last built from (S4.14): its `seq`; none, built before the marks began.
pub const BUILT_MARKS: &str = "built_marks";

/// The meta key of the words store's genres as last handed (FINDINGS-SF), as JSON.
pub const STORE_GENRES: &str = "store_genres";

/// What changed since the library was built: nothing, only the analyses (their gains and tempi are the songs'), or the
/// songs themselves (files, tags, the rules, the added dates).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    None,
    Analyses,
    Songs,
}

/// The parts of a print (`Library::change`'s), each by the words it begins with and its name in the log: the catalogue with its
/// folders, the added dates and the original years first, then each of the rest.
pub const PRINT_PARTS: [(&str, &str); 10] = [
    ("", "catalogue, folders, added or originals"),
    (" words ", GENRES_PART),
    (" kinds ", "kinds"),
    (" rules ", "rules"),
    (" files ", "files"),
    (" covers ", "covers"),
    (" credits ", "credits"),
    (" names ", "names"),
    (" ids ", "ids"),
    (" | analysis ", "analysis"),
];

/// The part of the print that is the words store's genres (`Library::set_store_genres`).
pub const GENRES_PART: &str = "the words' genres";

/// A print's parts, by name, each its text. Each found by its last occurrence: a folder's path, early in the print, may hold any word,
/// the parts after it numbers and digests alone.
pub fn print_parts(print: &str) -> Vec<(&'static str, &str)> {
    let mut at: Vec<(usize, &'static str)> = PRINT_PARTS.iter().filter_map(|(m, name)| if m.is_empty() { Some((0, *name)) } else { print.rfind(m).map(|i| (i, *name)) }).collect();
    at.sort_by_key(|(i, _)| *i);
    at.iter().enumerate().map(|(k, (i, name))| (*name, &print[*i..at.get(k + 1).map_or(print.len(), |n| n.0)])).collect()
}

/// A build from the marks that failed (S4.14), logged: why its marks were not trusted, every row compared instead. Its own
/// function, so the builds that call it stay short.
pub fn marks_failed(e: &anyhow::Error) -> &'static str {
    tracing::warn!(target: "library", reason = %format!("{e:#}"), "the build from the marks failed: every row compared");
    "the build from the marks failed"
}

/// The change from what the library was built from (`was`) to now, and the print to note: the songs' part and the
/// analyses' part, apart. A print from before they were apart reads as the songs changed: built once more.
pub fn change_between(was: Option<&str>, songs: &str, analyses: &str) -> (Change, String) {
    let print = format!("{songs} | analysis {analyses}");
    let change = match was {
        Some(w) if w == print => Change::None,
        Some(w) if w.split_once(" | analysis ").is_some_and(|(s, _)| s == songs) => Change::Analyses,
        _ => Change::Songs,
    };
    (change, print)
}

/// The words store's genres as every door shows them (FINDINGS-SF, Q-SF-c: the store the only answer): each album's and its
/// songs', by id, handed by the store's build (`base::app::words::build`). None until its first build; kept in the library's
/// own meta from then on, so a start builds with the last handed.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StoreGenres {
    pub albums: HashMap<String, AlbumGenres>,
}

/// One album's genres in the words store: its own, and each of its songs' by song id.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AlbumGenres {
    pub genres: Vec<String>,
    pub songs: BTreeMap<String, Vec<String>>,
}

impl StoreGenres {
    /// A print of them, part of what the library was built from.
    pub fn print(&self) -> String {
        use md5::Digest;
        let mut lines: Vec<String> = self.albums.iter().map(|(id, a)| format!("{id}\u{1f}{a:?}")).collect();
        lines.sort_unstable();
        format!("{:x}", md5::Md5::digest(lines.join("\n").as_bytes()))
    }

    /// A song's genres: its own, else its album's.
    pub fn of_song(&self, album: &str, song: &str) -> Option<&Vec<String>> {
        self.albums.get(album).map(|a| a.songs.get(song).unwrap_or(&a.genres))
    }
}

/// A record's facts set by hand as the build reads them (0.13; OWN-1 S7: the index's own shape, Records fills it from the facts
/// it keeps): its type, title, secondary types, year and genres, each winning over its files', and the names of every fact it has
/// set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HandFacts {
    pub kind: Option<String>,
    pub title: Option<String>,
    pub secondary: Option<Vec<String>>,
    pub year: Option<u32>,
    pub genres: Option<Vec<String>>,
    /// The names of every fact set by hand, the ones the build does not read among them: the album shows them set
    /// (`albums.set_fields`).
    pub set: Vec<&'static str>,
}

/// What a record's credit prints beside its main artists, as the build reads it (OWN-1 S7: the index's own shape, Records fills
/// it into `Credits` from `record_credit_extra`): its own featuring, or the text a placeholder keeps whole, each after the main
/// artist at position `after`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreditExtra {
    pub after: i64,
    pub role: String,
    pub artist: Option<cratarr_domain::ids::ArtistId>,
    pub name: String,
    pub reference: Option<String>,
    pub phrase: Option<String>,
}

pub struct Library {
    /// Its writer and its kept readers (SCENARIOS-ST1.1).
    library_file: cratarr_core::db::Store,
    /// When albums were added, where known better than the catalogue's first sight of their files (imported from a
    /// media server): an album's `created` is the earlier of the two.
    added: Mutex<HashMap<String, i64>>,
    /// Albums' original years from MusicBrainz (0.9.5), by their MusicBrainz release: for an album whose files carry no
    /// original date.
    originals: Mutex<HashMap<String, u32>>,
    /// The release types found (0.9.6), by `mb:<release>` and `dc:<album id>` (user data `release_types`).
    release_types: Mutex<HashMap<String, Kept>>,
    /// The albums found missing tracks, by album id, with their whole release (user data `album_complete`; 0.13: typed
    /// as it).
    incomplete: Mutex<HashMap<String, Whole>>,
    /// A record's facts set by hand as the build reads them (0.13), by its id: Records fills them (OWN-1 S7).
    hand: Mutex<HashMap<String, HandFacts>>,
    /// A print of each record's other facts set by hand, by its id: the build reads none of them, yet a change to them builds
    /// it again, as when it kept them whole (OWN-1 S7).
    hand_others: Mutex<HashMap<String, String>>,
    /// Every artist's id for life, by `ids::artist_key`: the catalogue's, as `credit` last read them.
    artists: Mutex<HashMap<String, i64>>,
    /// The records' credits by id and the MusicBrainz artist ids' holders (NAMES.25), as `credit` last read them.
    credits: Mutex<crate::catalogue::artists::Credits>,
    /// What each catalogue folder's library is, in the libraries' order (`set_kinds`).
    kinds: Mutex<Vec<(i64, Kind)>>,
    /// Whether a build since it opened judged every search hit (SCENARIOS-RV AC1-AC11: 0.19.9's first start among them).
    hits_judged: std::sync::atomic::AtomicBool,
    /// The tracks a work names, song → title (decision 0110; user data `work_titles`, the work-titles job's).
    work_titles: Mutex<HashMap<String, String>>,
    /// Discogs' genres and styles for albums whose files carry none (0.9.5), by album id.
    extra_genres: Mutex<HashMap<String, Vec<String>>>,
    store_genres: Mutex<Option<StoreGenres>>,
    /// One build at a time (0.9.8): a check's build reads every row first, and must not write over the albums Cratarr's
    /// own write has just built again from newer rows.
    building: Mutex<()>,
    /// Of the builds, those made from the catalogue's marks (S4.14: their folders' rows read alone), since it opened.
    marked: std::sync::atomic::AtomicU64,
    /// Why its last build did not trust the marks, if it did not (S4.14).
    declined: Mutex<Option<&'static str>>,
    /// How many builds, whole or of some albums, it has ended since it opened (`builds`).
    builds: std::sync::atomic::AtomicU64,
    /// Of `builds`, those a request did (a person's own change, not a lookup's job): the facts rebuild for them at once.
    builds_by_hand: std::sync::atomic::AtomicU64,
    /// Whether its first check since it opened has ended, built or not (`checked_now`): the crates' facts wait for it.
    checked: std::sync::atomic::AtomicBool,
    /// Woken when the words store hands genres other than the library's (FINDINGS-SF): its check looks at once.
    genres_handed: tokio::sync::Notify,
    /// When it was built, and what the last look at it was made from.
    build: super::build::Build,
    /// Its covers: their stamps, the small ones, and who is told when one changes.
    covers: super::covers::Covers,
    /// Who is told what the change log took of it.
    changes: super::changes::Changes,
    /// One device's index of it made at a time, and what its log was last brought up to.
    device: Mutex<super::device::Settled>,
}

impl Library {
    /// Its `added`, read by a handle's method (an accessor the move made).
    pub fn added(&self) -> &Mutex<HashMap<String, i64>> {
        &self.added
    }

    /// Its `artists`, read by a handle's method (an accessor the move made).
    pub fn artists(&self) -> &Mutex<HashMap<String, i64>> {
        &self.artists
    }

    /// Its `building`, read by a handle's method (an accessor the move made).
    pub fn building(&self) -> &Mutex<()> {
        &self.building
    }

    /// Its `builds_by_hand`, read by a handle's method (an accessor the move made).
    pub fn builds_by_hand_field(&self) -> &std::sync::atomic::AtomicU64 {
        &self.builds_by_hand
    }

    /// Its `checked`, read by a handle's method (an accessor the move made).
    pub fn checked(&self) -> &std::sync::atomic::AtomicBool {
        &self.checked
    }

    /// Its `credits`, read by a handle's method (an accessor the move made).
    pub fn credits(&self) -> &Mutex<crate::catalogue::artists::Credits> {
        &self.credits
    }

    /// Its `declined`, read by a handle's method (an accessor the move made).
    pub fn declined(&self) -> &Mutex<Option<&'static str>> {
        &self.declined
    }

    /// Its `extra_genres`, read by a handle's method (an accessor the move made).
    pub fn extra_genres(&self) -> &Mutex<HashMap<String, Vec<String>>> {
        &self.extra_genres
    }

    /// Its `genres_handed`, read by a handle's method (an accessor the move made).
    pub fn genres_handed_field(&self) -> &tokio::sync::Notify {
        &self.genres_handed
    }

    /// Its `hand`, read by a handle's method (an accessor the move made).
    pub fn hand(&self) -> &Mutex<HashMap<String, HandFacts>> {
        &self.hand
    }

    /// Its `hand_others`, read by a handle's method (an accessor the move made).
    pub fn hand_others(&self) -> &Mutex<HashMap<String, String>> {
        &self.hand_others
    }

    /// Its `hits_judged`, read by a handle's method (an accessor the move made).
    pub fn hits_judged(&self) -> &std::sync::atomic::AtomicBool {
        &self.hits_judged
    }

    /// Its `incomplete`, read by a handle's method (an accessor the move made).
    pub fn incomplete(&self) -> &Mutex<HashMap<String, Whole>> {
        &self.incomplete
    }

    /// Its `library_file`, read by a handle's method (an accessor the move made).
    pub fn library_file(&self) -> &cratarr_core::db::Store {
        &self.library_file
    }

    /// Its `marked`, read by a handle's method (an accessor the move made).
    pub fn marked(&self) -> &std::sync::atomic::AtomicU64 {
        &self.marked
    }

    /// Its `originals`, read by a handle's method (an accessor the move made).
    pub fn originals(&self) -> &Mutex<HashMap<String, u32>> {
        &self.originals
    }

    /// Its `release_types`, read by a handle's method (an accessor the move made).
    pub fn release_types(&self) -> &Mutex<HashMap<String, Kept>> {
        &self.release_types
    }

    /// Its `store_genres`, read by a handle's method (an accessor the move made).
    pub fn store_genres(&self) -> &Mutex<Option<StoreGenres>> {
        &self.store_genres
    }

    /// Its `work_titles`, read by a handle's method (an accessor the move made).
    pub fn work_titles(&self) -> &Mutex<HashMap<String, String>> {
        &self.work_titles
    }
}

pub fn leading_number(v: &str) -> Option<u32> {
    let digits: String = v.trim().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok().filter(|n| *n > 0)
}

/// The year in a date tag ("1997-05-12", "1997").
/// A song as a file of a folder knows it ([`Library::songs_by_rel`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RelSong {
    pub song: String,
    pub album: String,
    pub duration_ms: Option<i64>,
    /// When it came (epoch seconds).
    pub created: Option<i64>,
    /// Its genres, as its tags have them: what a playlist's top genres count.
    pub genres: Vec<String>,
}

/// A date's year as the pure core reads it (`hygiene::year`). `0001-01-01` is a tagger's placeholder, not a year (12 albums on
/// the real library): as a real date it would beat the original year, and a copy with it would give its record the year 1.
pub fn year_of(v: &str) -> Option<u32> {
    cratarr_rules::hygiene::year(v)
}

/// The album artist of a file that credits none, not even an artist of its own.
pub const UNKNOWN_ARTIST: &str = "[Unknown Artist]";

impl Library {
    /// `file`: the database; `None` keeps it in memory.
    pub fn open(file: Option<&Path>) -> Result<Self> {
        let conn = cratarr_core::db::open(file)?;
        conn.busy_timeout(Duration::from_secs(15))?;
        register_letters(&conn)?;
        register_various(&conn)?;
        // Derived data: a library from an older layout is simply built again.
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version != LAYOUT {
            let tables: Vec<String> = conn
                .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE '%_fts_%'")?
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for t in tables {
                conn.execute_batch(&format!("DROP TABLE IF EXISTS \"{t}\""))?;
            }
        }
        conn.execute_batch(SCHEMA).context("creating the library tables")?;
        add_trigrams(&conn)?;
        conn.execute_batch(&format!("PRAGMA user_version = {LAYOUT}"))?;
        // The words store's genres as last handed (FINDINGS-SF): a start builds with them until the store's next build.
        let kept_genres: Option<StoreGenres> = conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [STORE_GENRES], |r| r.get::<_, String>(0))
            .optional()?
            .and_then(|v| serde_json::from_str(&v).ok());
        Ok(Self {
            // Its readers read as the writer does (S4.5): search's letters, the index's compilations.
            library_file: cratarr_core::db::Store::new(cratarr_domain::store::StoreName::Library, file, conn)?.with_reader_setup(|c| {
                register_letters(c)?;
                register_various(c)
            }),
            added: Mutex::default(),
            originals: Mutex::default(),
            work_titles: Mutex::default(),
            extra_genres: Mutex::default(),
            store_genres: Mutex::new(kept_genres),
            release_types: Mutex::default(),
            incomplete: Mutex::default(),
            hand: Mutex::default(),
            hand_others: Mutex::default(),
            artists: Mutex::default(),
            credits: Mutex::default(),
            kinds: Mutex::default(),
            hits_judged: std::sync::atomic::AtomicBool::new(false),
            building: Mutex::new(()),
            marked: Default::default(),
            declined: Mutex::default(),
            builds: Default::default(),
            builds_by_hand: Default::default(),
            checked: Default::default(),
            genres_handed: tokio::sync::Notify::new(),
            build: super::build::Build::opened(cratarr_core::now()),
            covers: super::covers::Covers::opened(file.and_then(Path::parent).map(|d| d.join("cover-cache"))),
            changes: super::changes::Changes::opened(),
            device: Mutex::default(),
        })
    }

    /// Its covers, for what makes one small and what tells of a change; a stamp is `cover_stamps`'.
    pub fn covers(&self) -> &super::covers::Covers {
        &self.covers
    }

    /// What the change log takes of it, for who writes the log and for who tells the pages.
    pub fn changes(&self) -> &super::changes::Changes {
        &self.changes
    }

    /// A device's index being made: until this goes, another waits, as two would hold twice what one does. Blocking.
    pub fn device_turn(&self) -> std::sync::MutexGuard<'_, super::device::Settled> {
        self.device.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Its builds, for the top that builds it; a reader asks `built_at`, `facts_changed_at` or `subscribe_built`.
    pub fn build(&self) -> &super::build::Build {
        &self.build
    }

    /// When it was last built ([`super::build::Build::ended`]).
    pub fn built_at(&self) -> i64 {
        self.build.ended()
    }

    /// When a build last changed what the crates' facts and the words read ([`super::build::Build::facts_changed`]).
    pub fn facts_changed_at(&self) -> i64 {
        self.build.facts_changed()
    }

    /// Of its builds, those for the words store's genres alone ([`super::build::Build::for_genres`]).
    pub fn builds_for_genres(&self) -> u64 {
        self.build.for_genres()
    }

    /// Changes each time it is built, to its time ([`super::build::Build::subscribe`]).
    pub fn subscribe_built(&self) -> tokio::sync::watch::Receiver<i64> {
        self.build.subscribe()
    }

    /// How many builds it has ended since it opened: what tells a reader of its credits (the crates' facts) that they changed.
    pub fn builds(&self) -> u64 {
        self.builds.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Its server's check ended (`Serve::refresh`), built or not.
    pub fn checked_now(&self) {
        self.checked.store(true, std::sync::atomic::Ordering::Release);
    }

    /// Tests elsewhere: a build ended, counted as one is, with nothing built.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn built_for_tests(&self) {
        self.built_one();
    }

    /// Tests elsewhere: the time of the last build moved on, as a build's end moves it.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn build_passed_for_tests(&self) {
        self.build.end(true, 0, false);
    }

    /// A build ended: counted, and as a person's own where a request did it. A build is a check ended too.
    pub fn built_one(&self) {
        self.checked_now();
        self.builds.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if cratarr_core::run::cost::current().is_some() {
            self.builds_by_hand.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// The release types found on MusicBrainz and Discogs (0.9.6); a change builds the library again.
    /// The release types kept for `key` (`mb:<release>`, `dc:<album id>`), as the build reads them (VR49's sources).
    pub fn release_types_of(&self, key: &str) -> Option<Kept> {
        self.release_types.lock().unwrap_or_else(|p| p.into_inner()).get(key).cloned()
    }

    /// Whether MusicBrainz said a type of this release, as the facts keep it (Discogs' types pass, `albums_to_type`).
    pub(crate) fn musicbrainz_typed(&self, release: &str) -> bool {
        !release.is_empty() && self.release_types.lock().unwrap_or_else(|p| p.into_inner()).get(&format!("mb:{release}")).is_some_and(|k| k.0.is_some())
    }

    /// A print of the words store's genres as last handed; none before its first build.
    pub fn store_genres_print(&self) -> String {
        self.store_genres.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map_or_else(String::new, StoreGenres::print)
    }

    /// What each catalogue folder's library is, in the libraries' order: what a copy is judged by, so it is set before
    /// the first build (`main`) and again at each check. A change builds the whole library.
    pub fn set_kinds(&self, kinds: Vec<(i64, Kind)>) {
        *self.kinds.lock().unwrap_or_else(|p| p.into_inner()) = kinds;
    }

    pub fn kinds(&self) -> Vec<(i64, Kind)> {
        self.kinds.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    /// What a folder's library is, and its place in the libraries' order. With no word from the app (a test without one;
    /// `main` sets them before anything is served): the first folder is the Music folder, the others wait in Incoming.
    pub fn kind_of(&self, folder: FolderKey) -> (Kind, usize) {
        kind_in(&self.kinds.lock().unwrap_or_else(|p| p.into_inner()), folder)
    }

    /// A summary of the original years, part of what the library was built from.
    pub fn originals_print(&self) -> String {
        let o = self.originals.lock().unwrap_or_else(|p| p.into_inner());
        let g = self.extra_genres.lock().unwrap_or_else(|p| p.into_inner());
        // The release types too (0.9.6): without them here, types that came after a build never built the library
        // again (seen on the sim, 2026-10-26: 21 kept, none shown).
        let t = self.release_types.lock().unwrap_or_else(|p| p.into_inner());
        // The albums found missing tracks too (0.13): they are typed as their whole release.
        use md5::Digest;
        let mut i: Vec<String> = self.incomplete.lock().unwrap_or_else(|p| p.into_inner()).iter().map(|(a, w)| format!("{a} {w:?}")).collect();
        i.sort_unstable();
        // And the tracks a work names (decision 0110): none, nothing added, so a library without them reads as before.
        let titles = {
            let w = self.work_titles.lock().unwrap_or_else(|p| p.into_inner());
            let mut v: Vec<String> = w.iter().map(|(s, t)| format!("{s}\u{1f}{t}")).collect();
            v.sort_unstable();
            if v.is_empty() { String::new() } else { format!(" titles {:x}", md5::Md5::digest(v.join("\n").as_bytes())) }
        };
        // And the facts set by hand (0.13): the ones the build reads, and the print of each record's others (OWN-1 S7).
        let set = format!(
            "{:?}|{:?}",
            self.hand.lock().unwrap_or_else(|p| p.into_inner()).iter().collect::<BTreeMap<_, _>>(),
            self.hand_others.lock().unwrap_or_else(|p| p.into_inner()).iter().collect::<BTreeMap<_, _>>()
        );
        format!(
            "{}/{} genres {}/{} types {}/{} incomplete {:x} set {:x}{}",
            o.len(),
            o.values().fold(0u64, |a, v| a.wrapping_add(u64::from(*v))),
            g.len(),
            g.values().map(Vec::len).sum::<usize>(),
            t.len(),
            t.values().map(|v| usize::from(v.0.is_some()) + v.1.len()).sum::<usize>(),
            md5::Md5::digest(i.join("\n").as_bytes()),
            md5::Md5::digest(set.as_bytes()),
            titles
        ) + &format!(" words {}", self.store_genres_print())
    }

    /// A summary of the added dates, part of what the library was built from.
    pub fn added_print(&self) -> String {
        let added = self.added.lock().unwrap_or_else(|p| p.into_inner());
        format!("{}/{}", added.len(), added.values().fold(0i64, |a, v| a.wrapping_add(*v)))
    }

    /// One of its kept readers (SCENARIOS-ST1.2), for a long read beside the writer.
    ///
    /// The library's bare writer isn't reachable outside the store (SE1, SCENARIOS-S3: the writer the store's own, its writes
    /// `write_blocking(|tx| …)`; RED until then):
    ///
    /// ```compile_fail
    /// fn bare(l: &cratarr_index::serve::library::Library) {
    ///     let _w = l.db();
    /// }
    /// ```
    ///
    /// Its twin compiles today and after (the path is right): a reader.
    ///
    /// ```no_run
    /// fn read(l: &cratarr_index::serve::library::Library) {
    ///     let _r = l.reader();
    /// }
    /// ```
    #[track_caller]
    pub fn reader(&self) -> Result<cratarr_core::db::Reading<'_>> {
        self.library_file.reader_blocking("library")
    }

    /// Where its file is; none in memory.
    pub fn file(&self) -> Option<&Path> {
        self.library_file.file()
    }

    /// A reader apart from the kept ones, for a read of the whole library (`Store::reader_apart`): what matches by name, Radio.
    #[track_caller]
    pub fn reader_apart(&self) -> Result<cratarr_core::db::Reading<'_>> {
        self.library_file.reader_apart("library")
    }

    /// A reader for a read that answers a plain value (S4.5: `roots`), none if it cannot open, said in the log: such reads answer
    /// none on any failure, as they did on the writer.
    #[track_caller]
    pub fn plain_reader(&self) -> Option<cratarr_core::db::Reading<'_>> {
        self.reader().inspect_err(|e| tracing::warn!(target: "store", "the library's reader: {e:#}")).ok()
    }

    /// Each served record's artist ids, its album artists' and its songs' together (NAMES.25's change).
    pub fn served_artists_by_record(&self) -> Result<BTreeMap<i64, BTreeSet<String>>> {
        let db = self.reader()?;
        let mut st = db.prepare(
            "SELECT al.record, x.artist_id FROM (SELECT album_id, artist_id FROM album_artists
               UNION SELECT s.album_id, sa.artist_id FROM song_artists sa JOIN songs s ON s.id = sa.song_id) x
             JOIN albums al ON al.id = x.album_id WHERE al.record IS NOT NULL",
        )?;
        let mut out: BTreeMap<i64, BTreeSet<String>> = BTreeMap::new();
        for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (record, artist) = row?;
            out.entry(record).or_default().insert(artist);
        }
        Ok(out)
    }

    /// The print the library was last built from (`change`'s, with its own writes); none before its first build.
    pub fn built_from(&self) -> Option<String> {
        self.plain_reader().and_then(|db| db.query_row("SELECT value FROM meta WHERE key = ?1", [BUILT_FROM], |r| r.get(0)).optional().ok().flatten())
    }

    /// The `sizes` binary's S4.19 measurement (the gate's catch-up built 20-57 folders at a time): the first `most` album folders'
    /// files marked as built from something else, so a build comparing every row finds them changed; which (folder, dir) they were.
    /// One transaction. Measurement only.
    pub fn mark_first_folders_changed(&self, most: usize) -> Result<Vec<(FolderKey, String)>> {
        let most = i64::try_from(most)?;
        self.library_file.owned::<cratarr_core::db::marks::Served>().write_blocking(|tx| {
            let picked = tx
                .prepare("SELECT DISTINCT folder, dir FROM copy_files ORDER BY folder, dir LIMIT ?1")?
                .query_map([most], |r| Ok((FolderKey::of_row(r.get(0)?), r.get(1)?)))?
                .collect::<rusqlite::Result<Vec<(FolderKey, String)>>>()?;
            tx.execute(
                "UPDATE copy_files SET src = '' WHERE (folder, dir) IN (SELECT DISTINCT folder, dir FROM copy_files ORDER BY folder, dir LIMIT ?1)",
                [most],
            )?;
            Ok(picked)
        })
    }

    /// Of its builds since it opened, how many were made from the catalogue's marks (S4.14).
    pub fn marked_builds(&self) -> u64 {
        self.marked.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Why its last build did not trust the catalogue's marks (S4.14), if it did not.
    pub fn declined_marks(&self) -> Option<&'static str> {
        *self.declined.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn set_built_from(&self, print: &str) -> Result<bool> {
        self.library_file.owned::<cratarr_core::db::marks::Served>().write_blocking(|tx| Ok(tx.execute("INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)", params![BUILT_FROM, print])?))?;
        Ok(true)
    }

    /// The albums whose songs or album artists credit an artist served with another MusicBrainz id than its own first-held one
    /// (`first`, the catalogue's). Blocking.
    pub fn albums_crediting_moved_ids(&self, first: &HashMap<i64, String>) -> Result<BTreeSet<String>> {
        let db = self.reader()?;
        let mut moved: BTreeSet<String> = BTreeSet::new();
        {
            let mut st = db.prepare("SELECT id, mbid FROM artists")?;
            for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))? {
                let (id, mbid) = row?;
                if let Some(own) = ids::artist_number(&id).and_then(|a| first.get(&a))
                    && mbid.as_deref() != Some(own.as_str())
                {
                    moved.insert(id);
                }
            }
        }
        if moved.is_empty() {
            return Ok(BTreeSet::new());
        }
        let mut st = db.prepare("SELECT s.album_id, sa.artist_id FROM song_artists sa JOIN songs s ON s.id = sa.song_id UNION SELECT album_id, artist_id FROM album_artists")?;
        let mut out = BTreeSet::new();
        for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (album, artist) = row?;
            if moved.contains(&artist) {
                out.insert(album);
            }
        }
        Ok(out)
    }

    /// The albums whose songs or album artists credit a served artist whose aliases (`aliases`, the catalogue's) are not those its
    /// search row was written with (`artist_aliases`). Blocking.
    pub fn albums_crediting_aliased(&self, aliases: &HashMap<i64, Vec<String>>) -> Result<BTreeSet<String>> {
        let db = self.reader()?;
        let written: HashMap<String, String> = db.prepare("SELECT artist, aliases FROM artist_aliases")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        let mut changed: BTreeSet<String> = BTreeSet::new();
        for id in db.prepare("SELECT id FROM artists")?.query_map([], |r| r.get::<_, String>(0))? {
            let id = id?;
            let now = ids::artist_number(&id).and_then(|a| aliases.get(&a)).map(|a| a.join("\u{1f}"));
            if now.as_ref() != written.get(&id) {
                changed.insert(id);
            }
        }
        if changed.is_empty() {
            return Ok(BTreeSet::new());
        }
        let mut st = db.prepare("SELECT s.album_id, sa.artist_id FROM song_artists sa JOIN songs s ON s.id = sa.song_id UNION SELECT album_id, artist_id FROM album_artists")?;
        let mut out = BTreeSet::new();
        for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (album, artist) = row?;
            if changed.contains(&artist) {
                out.insert(album);
            }
        }
        Ok(out)
    }

    /// The albums whose songs or album artists are credited to an artist by an id `live` (the catalogue's live artists) does not
    /// hold, no artist's (`ar-0`) aside. Blocking.
    pub fn albums_crediting_gone(&self, live: &HashMap<i64, String>) -> Result<BTreeSet<String>> {
        let db = self.reader()?;
        let mut st = db.prepare("SELECT s.album_id, sa.artist_id FROM song_artists sa JOIN songs s ON s.id = sa.song_id UNION SELECT album_id, artist_id FROM album_artists")?;
        let mut out = BTreeSet::new();
        for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (album, artist) = row?;
            if ids::artist_number(&artist).is_some_and(|a| a != 0 && !live.contains_key(&a)) {
                out.insert(album);
            }
        }
        Ok(out)
    }

    /// The albums with files in these folders, as built.
    pub fn built_albums_in(&self, dirs: &BTreeSet<(FolderKey, String)>) -> Result<BTreeSet<String>> {
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT DISTINCT album FROM copy_files WHERE folder = ?1 AND dir = ?2")?;
        let mut out = BTreeSet::new();
        for (folder, dir) in dirs {
            for a in st.query_map(params![folder.number(), dir], |r| r.get::<_, String>(0))? {
                out.insert(a?);
            }
        }
        Ok(out)
    }

    /// The folders the files of these albums are in, as built, with those of every file of these `tracks` and of the
    /// albums' tracks: a file gone from one album still has its track in another.
    pub fn dirs_of(&self, albums: &BTreeSet<String>, tracks: &BTreeSet<String>) -> Result<BTreeSet<(FolderKey, String)>> {
        let db = self.reader()?;
        let mut by_album = db.prepare_cached(
            "SELECT DISTINCT folder, dir FROM copy_files WHERE album = ?1 OR song IN (SELECT song FROM copy_files WHERE album = ?1)",
        )?;
        let mut by_track = db.prepare_cached("SELECT DISTINCT folder, dir FROM copy_files WHERE song = ?1")?;
        let mut out = BTreeSet::new();
        for a in albums {
            for d in by_album.query_map([a], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
                out.insert(d.map(|(f, d)| (FolderKey::of_row(f), d))?);
            }
        }
        for t in tracks {
            for d in by_track.query_map([t], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
                out.insert(d.map(|(f, d)| (FolderKey::of_row(f), d))?);
            }
        }
        Ok(out)
    }

    /// What the library was built from besides its files (the catalogue's generation, its folders, the rules): when it
    /// changes, the whole library is built again.
    pub fn built_context(&self) -> Option<String> {
        self.plain_reader().and_then(|db| db.query_row("SELECT value FROM meta WHERE key = 'built_context'", [], |r| r.get(0)).optional().ok().flatten())
    }

    pub fn set_built_context(&self, context: &str) -> Result<()> {
        self.library_file.owned::<cratarr_core::db::marks::Served>().write_blocking(|tx| Ok(tx.execute("INSERT OR REPLACE INTO meta (key, value) VALUES ('built_context', ?1)", [context])?))?;
        Ok(())
    }

    /// Where each catalogue folder was at the last build: (folder, path).
    /// The songs of one folder by their file: their id, album, length and when they came (the crates' cards). When a
    /// song came is its album's when that is earlier: an album's date can be imported from a media server.
    pub fn songs_by_rel(&self, folder: FolderKey) -> Result<HashMap<String, RelSong>> {
        let db = self.reader()?;
        let mut st = db.prepare(
            "SELECT c.rel, c.song, c.album, c.duration_ms, MIN(COALESCE(s.created, a.created), COALESCE(a.created, s.created)), s.genres
             FROM copy_files c JOIN songs s ON s.id = c.song LEFT JOIN albums a ON a.id = c.album WHERE c.folder = ?1",
        )?;
        let rows = st.query_map(rusqlite::params![folder.number()], |r| {
            let genres: Option<String> = r.get(5)?;
            Ok((
                r.get::<_, String>(0)?,
                RelSong {
                    song: r.get(1)?,
                    album: r.get(2)?,
                    duration_ms: r.get(3)?,
                    created: r.get(4)?,
                    genres: genres.map(|g| g.split('\u{1f}').filter(|x| !x.is_empty()).map(str::to_string).collect()).unwrap_or_default(),
                },
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn roots(&self) -> Vec<(FolderKey, String)> {
        // On a reader (S4.5); one that cannot open says so and answers none, as a failed ask here always has.
        let v: Option<String> = self.plain_reader().and_then(|db| db.query_row("SELECT value FROM meta WHERE key = 'roots'", [], |r| r.get(0)).optional().ok().flatten());
        v.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default()
    }

    /// Counts, for the log and tests: (songs, albums, artists).
    /// Every copy's album, catalogue folder and when the album came (`created`), and every file's song, album, catalogue
    /// folder and place in it: Insights' overview and its period.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    pub fn album_arrivals(&self) -> Result<(Vec<(String, i64, Option<i64>)>, Vec<(String, String, i64, String)>)> {
        let db = self.reader()?;
        let mut st = db.prepare("SELECT c.album, c.folder, a.created FROM copies c JOIN albums a ON a.id = c.album")?;
        let albums = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        let mut st = db.prepare("SELECT song, album, folder, rel FROM copy_files")?;
        let songs = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok((albums, songs))
    }

    /// Every artist with an album, the most albums first, with their MusicBrainz id where known: the artist store's
    /// builder works through them in this order.
    pub fn artist_names(&self) -> Result<Vec<(String, Option<String>)>> {
        let db = self.reader()?;
        let mut st = db.prepare("SELECT name, mbid FROM artists WHERE album_count > 0 ORDER BY album_count DESC, order_name")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// Each of these songs' catalogue folder and place in it (its file), those the library has.
    pub fn song_places(&self, ids: &[String]) -> Result<std::collections::HashMap<String, (i64, String)>> {
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT folder, rel FROM songs WHERE id = ?1")?;
        let mut out = std::collections::HashMap::new();
        for id in ids {
            if let Some(p) = st.query_row([id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).optional()? {
                out.insert(id.clone(), p);
            }
        }
        Ok(out)
    }

    /// An artist's name by their id (a Subsonic app's star or rating, logged by name: decision 0087).
    pub fn artist_name(&self, id: &str) -> Result<Option<String>> {
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT name FROM artists WHERE id = ?1 LIMIT 1")?;
        Ok(st.query_row([id], |r| r.get(0)).optional()?)
    }

    /// The names of library ids (0.13, decision 0088: what a crate's conditions name), by id: an artist's (`ar-`) name,
    /// an album's (`al-`) or a track's (`tr-`) title. Ids it does not have, or of no such kind, are left out.
    pub fn names_of(&self, wanted: &[String]) -> Result<HashMap<String, String>> {
        let db = self.reader()?;
        let mut artist = db.prepare_cached("SELECT name FROM artists WHERE id = ?1 LIMIT 1")?;
        let mut album = db.prepare_cached("SELECT name FROM albums WHERE id = ?1 LIMIT 1")?;
        let mut song = db.prepare_cached("SELECT title FROM songs WHERE id = ?1 LIMIT 1")?;
        let mut out = HashMap::new();
        for id in wanted {
            let st = if id.starts_with(cratarr_rules::ids::ARTIST) {
                &mut artist
            } else if id.starts_with(cratarr_rules::ids::ALBUM) {
                &mut album
            } else if id.starts_with(cratarr_rules::ids::SONG) {
                &mut song
            } else {
                continue;
            };
            if let Some(name) = st.query_row([id], |r| r.get::<_, String>(0)).optional()? {
                out.insert(id.clone(), name);
            }
        }
        Ok(out)
    }

    /// Every album artist's albums: (artist id, name, MusicBrainz id, album id, its copies' catalogue folders, its
    /// tracks). Home's Artists to explore.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    pub fn artist_albums(&self) -> Result<Vec<(String, String, Option<String>, String, Vec<i64>, i64)>> {
        let db = self.reader()?;
        let mut st = db.prepare(
            "SELECT ar.id, ar.name, ar.mbid, al.id, (SELECT group_concat(c.folder) FROM copies c WHERE c.album = al.id), al.song_count FROM album_artists aa
             JOIN albums al ON al.id = aa.album_id JOIN artists ar ON ar.id = aa.artist_id",
        )?;
        let rows = st
            .query_map([], |r| {
                let folders = r.get::<_, Option<String>>(4)?.unwrap_or_default().split(',').filter_map(|f| f.parse().ok()).collect();
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, folders, r.get(5)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn lacks_where(&self, filter: &str, album: Option<&str>, sourced: &std::collections::HashSet<String>) -> Result<Vec<Lacks>> {
        let db = self.reader()?;
        let mut st = db.prepare(&format!(
            "SELECT al.id, al.name, al.artist,
                    al.cover IS NULL,
                    al.year IS NULL OR al.year = 0,
                    al.genres = '',
                    EXISTS (SELECT 1 FROM songs s WHERE s.album_id = al.id AND (s.album_artist IS NULL OR s.album_artist = '')),
                    EXISTS (SELECT 1 FROM songs s WHERE s.album_id = al.id AND (s.track_no IS NULL OR s.track_no = 0)),
                    al.mbid IS NULL OR al.mbid = ''
             FROM albums al{filter}"
        ))?;
        let params: Vec<&str> = album.into_iter().collect();
        let rows = st
            .query_map(rusqlite::params_from_iter(params), |r| {
                let id: String = r.get(0)?;
                Ok(Lacks {
                    source: !sourced.contains(&id),
                    id,
                    name: r.get(1)?,
                    artist: r.get(2)?,
                    cover: r.get(3)?,
                    year: r.get(4)?,
                    genre: r.get(5)?,
                    album_artist: r.get(6)?,
                    track_no: r.get(7)?,
                    musicbrainz: r.get(8)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows.into_iter().filter(Lacks::any).collect())
    }

    /// Every artist a track credits (on compilations and as guests too): Discover's "New to you" is for none of them.
    pub fn track_artist_names(&self) -> Result<Vec<String>> {
        let db = self.reader()?;
        let mut st = db.prepare("SELECT DISTINCT name FROM song_artists")?;
        let names = st.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(names)
    }

    /// The albums without a cover (Home leaves them out: the owner, 2026-10-24), or `only` where it has none.
    pub fn coverless(&self, only: Option<&str>) -> Result<std::collections::HashSet<String>> {
        let db = self.reader()?;
        let mut st = db.prepare(if only.is_some() { "SELECT id FROM albums WHERE cover IS NULL AND id = ?1" } else { "SELECT id FROM albums WHERE cover IS NULL" })?;
        let ids = st.query_map(rusqlite::params_from_iter(only), |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(ids)
    }

    /// Each of these songs' catalogue folders, one for each of its files (those the library has).
    pub fn song_folders(&self, ids: &[String]) -> Result<std::collections::HashMap<String, Vec<i64>>> {
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT folder FROM copy_files WHERE song = ?1")?;
        let mut out = std::collections::HashMap::new();
        for id in ids {
            let folders = st.query_map([id], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            if !folders.is_empty() {
                out.insert(id.clone(), folders);
            }
        }
        Ok(out)
    }

    pub fn counts(&self) -> Result<(u64, u64, u64)> {
        let db = self.reader()?;
        let n = |t: &str| -> Result<u64> { Ok(db.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get::<_, i64>(0))? as u64) };
        Ok((n("songs")?, n("albums")?, n("artists")?))
    }
}

/// A cover's kept time at or past this is nanoseconds (0.18's walk); below it, seconds (before): 10^12 s lies some 30,000 years
/// ahead, 10^12 ns in 1970.
pub const KEPT_IN_NANOS: i64 = 1_000_000_000_000;

pub fn majority<T: PartialEq + Clone>(values: impl Iterator<Item = T>) -> Option<T> {
    let mut counted: Vec<(T, usize)> = Vec::new();
    for v in values {
        match counted.iter_mut().find(|(c, _)| *c == v) {
            Some(c) => c.1 += 1,
            None => counted.push((v, 1)),
        }
    }
    let most = counted.iter().map(|(_, n)| *n).max()?;
    counted.into_iter().find(|(_, n)| *n == most).map(|(v, _)| v)
}

#[cfg(test)]
// SE2: the build's parts on the served's own tables, in its library crate.
use crate::build::order_name;
use cratarr_domain::serve::library::kind_in;

/// An FTS5 query from what a user typed: each word as `(word OR word*)`, as Navidrome's; quotes and FTS operators
/// cannot leak in. `None` when nothing is left to search for.
pub fn fts_query(typed: &str) -> Option<String> {
    let words: Vec<String> = typed
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| format!("(\"{w}\" OR \"{w}\"*)"))
        .collect();
    (!words.is_empty()).then(|| words.join(" AND "))
}

/// Test helpers, for this module's tests and those moved up to the crates above (SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// Every table as rows of text, without the row numbers (a build of some folders numbers its rows anew), sorted; and
    /// what each search index finds for a few words, as ids.
    pub fn dump(lib: &Library) -> Vec<String> {
        let db = lib.writer_for_tests();
        let mut out = Vec::new();
        for (table, skip_n) in
            [("songs", true), ("song_artists", false), ("albums", true), ("album_artists", false), ("artists", true), ("genres", false), ("copies", false), ("copy_files", false)]
        {
            let mut st = db.prepare(&format!("SELECT * FROM {table}")).unwrap();
            let cols = st.column_count();
            let mut rows: Vec<String> = st
                .query_map([], |r| {
                    let mut line = format!("{table}:");
                    for i in usize::from(skip_n)..cols {
                        let v: rusqlite::types::Value = r.get(i)?;
                        line.push_str(&format!(" {v:?}"));
                    }
                    Ok(line)
                })
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            rows.sort();
            out.extend(rows);
        }
        for word in ["björk", "orb", "hunter", "clouds", "homogenic", "new", "move"] {
            for (fts, table) in [("songs_fts", "songs"), ("albums_fts", "albums"), ("artists_fts", "artists")] {
                let mut st = db.prepare(&format!("SELECT t.id FROM {fts} f JOIN {table} t ON t.n = f.rowid WHERE {fts} MATCH ?1")).unwrap();
                let mut ids: Vec<String> = st.query_map([format!("\"{word}\"*")], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
                ids.sort();
                out.push(format!("{fts} {word}: {ids:?}"));
            }
        }
        // The trigram tables (0.12) as well: what each finds by letters, and how many rows in all it finds (a row left
        // behind would count where the join hides it).
        for letters in ["bjork", "orb", "hunter", "fluffyclouds", "homogenic", "orbital", "joga", "triphop"] {
            for (tri, table, _) in TRIGRAMS {
                let q = format!("\"{letters}\"");
                let mut st = db.prepare(&format!("SELECT t.id FROM {tri} f JOIN {table} t ON t.n = f.rowid WHERE {tri} MATCH ?1")).unwrap();
                let mut ids: Vec<String> = st.query_map([&q], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
                ids.sort();
                let all: i64 = db.query_row(&format!("SELECT count(*) FROM {tri} WHERE {tri} MATCH ?1"), [&q], |r| r.get(0)).unwrap();
                out.push(format!("{tri} {letters}: {ids:?} of {all}"));
            }
        }
        out
    }

    pub fn one_number(lib: &Library, sql: &str) -> i64 {
        lib.writer_for_tests().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    impl Library {
        /// The library's bare writer, for the tests alone (SE1: every write of the store's goes through `write_blocking`; `reader()`
        /// says what can't compile outside it).
        #[track_caller]
        pub fn writer_for_tests(&self) -> cratarr_core::db::Writing<'_> {
            self.library_file.writer_for_tests()
        }

    }

    /// (type, rule) for an album whatever a service says of it (`_said`: the owner's "Files only", 2026-11-21: it goes in nowhere).
    pub fn typed(_said: Option<&Kept>, album: Shape) -> (String, Option<&'static str>) {
        let (kind, why) = release_type_of(&album);
        (kind.unwrap_or_default(), why)
    }

    /// A record of these titles, each track as long (minutes in all), as the build's shape has it.
    pub fn titled<'a>(name: &'a str, titles: &'a [&'a str], minutes: f64) -> Shape<'a> {
        let ms = |m: f64| (m * MINUTE_MS as f64) as u64;
        Shape { tracks: titles.len(), duration_ms: ms(minutes), longest_ms: ms(minutes / titles.len().max(1) as f64), name, various: false, titles }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_analyses_alone_are_told_apart_from_changed_songs() {
        let (first, print) = change_between(None, "catalogue 1 2 a rules f files 10/5", "3/99");
        assert_eq!(first, Change::Songs, "never built");
        assert_eq!(change_between(Some(&print), "catalogue 1 2 a rules f files 10/5", "3/99").0, Change::None);
        assert_eq!(change_between(Some(&print), "catalogue 1 2 a rules f files 10/5", "4/120").0, Change::Analyses);
        assert_eq!(change_between(Some(&print), "catalogue 1 2 a rules f files 11/6", "4/120").0, Change::Songs);
        assert_eq!(change_between(Some("catalogue 1 2 a rules f added 10/5 analysis 3/99"), "catalogue 1 2 a rules f files 10/5", "3/99").0, Change::Songs, "a print from before");
    }

    #[test]
    fn cratarr_letters_is_the_matchers_letters() {
        let lib = Library::open(None).unwrap();
        let db = lib.writer_for_tests();
        for t in ["Hip-Hop", "Björk", "Sigur Rós", "ﬁre Ⅳ", "ＡＢＣ", "Lo-Fi Beats", "AC/DC", "Motörhead", "", "  "] {
            let got: String = db.query_row("SELECT cratarr_letters(?1)", [t], |r| r.get(0)).unwrap();
            assert_eq!(got, cratarr_rules::matcher::letters(t), "{t:?}");
        }
        let hip: String = db.query_row("SELECT cratarr_letters('Hip-Hop')", [], |r| r.get(0)).unwrap();
        assert_eq!(hip, "hiphop");
        let none: Option<String> = db.query_row("SELECT cratarr_letters(NULL)", [], |r| r.get(0)).unwrap();
        assert_eq!(none, None);
    }

    #[test]
    fn articles_do_not_decide_the_order() {
        assert_eq!(order_name("The Beatles"), "beatles");
        assert_eq!(order_name("A Tribe Called Quest"), "tribe called quest");
        assert_eq!(order_name("Theatre"), "theatre");
        assert_eq!(year_of("1997-09-22"), Some(1997));
        assert_eq!(leading_number("03/12"), Some(3));
    }
}

/// What an album lacks of what the library requires (`Library::lacking`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lacks {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub cover: bool,
    pub year: bool,
    pub genre: bool,
    pub album_artist: bool,
    pub track_no: bool,
    /// Its files name no MusicBrainz release: what the MusicBrainz match is offered for, no word of its own (issue #3).
    pub musicbrainz: bool,
    /// Its record holds no reference of its own at any source, a search's included (issue #3: the word is "source", the card's
    /// "No source", lib/lacksLine).
    pub source: bool,
}

impl Lacks {
    pub fn any(&self) -> bool {
        self.cover || self.year || self.genre || self.album_artist || self.track_no || self.musicbrainz || self.source
    }
}
