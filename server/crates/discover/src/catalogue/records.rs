//! A record's references (decision 0100, step 7 of docs/explanation/records-and-copies.md): its id at each source that knows it, and the
//! tracklist each gives, beside the record's own row. A record had or not, one a discography names, the same rows.
//!
//! - **A link finds its subject.** A source's release, album page, artist or label is one subject's alone, so the record a pasted
//!   link or a file's tag names is found by it. A release group or a master is not: a deluxe edition and the standard one are one
//!   group and one master, and two records by the same-record rule, so every record of one is found (G1).
//! - **Kept as found, the hand first.** A reference is kept with when it was first found and how (`files`, `link`, `search`,
//!   `hand`): found again it stays as it was, but for a surer way, and a hand never gives way to a guess. A reference one subject
//!   holds alone goes to another by hand, or to a certain match where no hand holds it; a retired record holds none.
//! - **The tracklist that counts** is the record's `counting`: worked out from the lists and the files (`identity::counting`)
//!   until one is chosen by hand (0.14's "Use this"), which a worked-out one never replaces.
//!
//! The table is `"references"`, quoted in every statement: REFERENCES is SQLite's keyword, with no fallback to a name.
#[cfg(test)]
use cratarr_domain::ids::ArtistId;
#[cfg(test)]
use cratarr_store::catalogue::Catalogue;

pub use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_discography::discography_catalogue::records::LISTLESS_MBIDS;

/// Whether an artist has no list of their own (Z1, 0.16's rule carried: Discover never read one): a compilation's album artist,
/// "Various Artists", by their name (`crates::various`) or by the id MusicBrainz knows them by (`refs`), and MusicBrainz's
/// "[unknown]". Their list is never read, and their records not had are listed nowhere.
pub fn listless<'r>(name: &str, refs: impl IntoIterator<Item = &'r cratarr_catalogue::catalogue::identity::Ref>) -> bool {
    cratarr_rules::crates::various(name) || refs.into_iter().any(|r| r.source == "musicbrainz" && r.kind == "artist" && LISTLESS_MBIDS.contains(&r.value.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_discography::discography_catalogue::testing::listed_not_had;
    use cratarr_discography::discography_catalogue::records::Listing;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueArtistLists, CatalogueReferences, CatalogueTracklists};
    use cratarr_domain::facts::{RefTrack, Reference};
    use crate::discover_catalogue::DiscoverCatalogue;

    /// A had record of three tracks: its artist line, the artists it credits and its references. Its id.
    fn had(cat: &Catalogue, title: &str, credit: &str, artists: &[i64], refs: &[(&str, &str, &str)]) -> i64 {
        let record = cat.record_for_tests(title, 3);
        cat.db().execute("UPDATE records SET artist = ?2 WHERE id = ?1", rusqlite::params![record, credit]).unwrap();
        for (position, artist) in artists.iter().enumerate() {
            cat.db().execute("INSERT INTO record_artists (record, artist, position) VALUES (?1, ?2, ?3)", rusqlite::params![record, artist, position as i64]).unwrap();
        }
        for (source, kind, value) in refs {
            let subject = cratarr_domain::ids::served::record(record);
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &subject, &Ref::new(source, kind, value), "files")).unwrap());
        }
        record
    }

    /// An artist's whole list as one source gives it: albums, each a title and the source's reference of it.
    fn list(cat: &Catalogue, artist: i64, source: &str, rows: &[(&str, &str, &str)]) {
        let rows: Vec<Listing> = rows.iter().map(|(title, kind, value)| Listing { title: title.to_string(), kind: Some("album".into()), refs: vec![Ref::new(source, kind, value)], ..Listing::default() }).collect();
        cat.file().write_blocking(|cat_tx| cat.keep_artist_rows(cat_tx, ArtistId::from_raw(artist), source, &rows, true)).unwrap();
    }

    /// The titles an artist's page lists as not in the library, sorted.
    fn shown(cat: &Catalogue, artist: i64) -> Vec<String> {
        let mut titles: Vec<String> = cat.not_had_of(ArtistId::from_raw(artist)).unwrap().iter().map(|n| n.title().to_string()).collect();
        titles.sort();
        titles
    }

    /// SCENARIOS-CI CI.6: a list row goes to the record holding its release group, credited or not, before any record of its title.
    /// Garden City Movement's two "Entertainment" rows: the digital edition's group held by a record nobody is credited on; the CD a
    /// Discogs release, credited. Both show; the EP's row joins the CD by its title, as before.
    #[test]
    fn a_row_goes_to_its_groups_holder_before_a_namesake() {
        let (digital_group, ep_group) = ("6f1c8b03-1576-4f27-bd9d-cb209328895d", "2fc2fe97-597c-45f4-99c6-87261b00d4ee");
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Garden City Movement")).unwrap();
        let digital = listed_not_had(&cat, "Entertainment", Some("ep"), &[("musicbrainz", "release-group", digital_group)]);
        let cd = listed_not_had(&cat, "Entertainment", Some("ep"), &[("discogs", "release", "5316677")]);
        assert!(cat.file().write_blocking(|cat_tx| cat.credit_listed(cat_tx, cd, ArtistId::from_raw(artist))).unwrap());
        let row = |g: &str| Listing {
            title: "Entertainment".into(),
            artist: "Garden City Movement".into(),
            kind: Some("ep".into()),
            refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", g)],
            ..Listing::default()
        };
        cat.file().write_blocking(|cat_tx| cat.keep_artist_rows(cat_tx, ArtistId::from_raw(artist), "musicbrainz", &[row(digital_group), row(ep_group)], true)).unwrap();
        let shown: Vec<Option<i64>> = cat
            .not_had_of(ArtistId::from_raw(artist))
            .unwrap()
            .iter()
            .map(|n| match n {
                cratarr_discography::discography_catalogue::artist_rows::NotHad::Record(q) => Some(q.row.id),
                cratarr_discography::discography_catalogue::artist_rows::NotHad::Row(_) => None,
            })
            .collect();
        assert!(shown.contains(&Some(digital)), "the group's holder shows, credited or not: {shown:?}");
        assert!(shown.contains(&Some(cd)), "{shown:?}");
        assert_eq!(shown.len(), 2, "the EP's row joins the CD by its title: {shown:?}");
    }

    /// A list's row is had by the record of its title that credits the artist beside another ("A & B" on B's page), as by one of the
    /// artist's name alone: never shown as not in the library. Still shown: one whose ids say another album, one of a title two had
    /// records of theirs hold, and one of a title that only another artist's record holds.
    #[test]
    fn a_record_credited_beside_another_artist_holds_its_row() {
        let cat = Catalogue::open(None).unwrap();
        let [glass, kite] = ["Glass Harbour", "Kite Theory"].map(|n| cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, n)).unwrap());
        let both = "Glass Harbour & Kite Theory";
        had(&cat, "Night Ferry", both, &[glass, kite], &[]);
        had(&cat, "Tide Tables", both, &[glass, kite], &[("musicbrainz", "release-group", "g1")]);
        had(&cat, "Shore", both, &[glass, kite], &[]);
        had(&cat, "Shore", "Kite Theory & Glass Harbour", &[kite, glass], &[]);
        had(&cat, "Undertow", "Glass Harbour", &[glass], &[]);
        list(&cat, kite, "musicbrainz", &[("Night Ferry", "release-group", "g7"), ("Tide Tables", "release-group", "g2"), ("Shore", "release-group", "g3"), ("Undertow", "release-group", "g4")]);
        assert_eq!(shown(&cat, kite), ["Shore", "Tide Tables", "Undertow"], "Night Ferry is had, by the record of the two");
    }

    /// Two releases of one source are two issues of one album, so another pressing of a had album is no album missing (the owner,
    /// 2026-12-25). Still shown: another master's or another release group's, whatever release comes with it.
    #[test]
    fn another_pressing_of_a_had_album_is_not_missing() {
        let cat = Catalogue::open(None).unwrap();
        let kite = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let theirs = |title: &str, refs: &[(&str, &str, &str)]| had(&cat, title, "Kite Theory", &[kite], refs);
        theirs("Night Ferry", &[("discogs", "release", "11")]);
        theirs("Tide Tables", &[("discogs", "release", "12"), ("discogs", "master", "1")]);
        theirs("Undertow", &[("musicbrainz", "release", "r1")]);
        theirs("Lamplight", &[("musicbrainz", "release", "r2"), ("musicbrainz", "release-group", "g1")]);
        list(&cat, kite, "discogs", &[("Night Ferry", "release", "21"), ("Tide Tables", "master", "2")]);
        list(&cat, kite, "musicbrainz", &[("Undertow", "release", "r3"), ("Lamplight", "release-group", "g2")]);
        assert_eq!(shown(&cat, kite), ["Lamplight", "Tide Tables"], "Night Ferry and Undertow are had, in another pressing");
    }

    /// A row is judged by every reference it names, not its own source's alone: another master beside its release group says another
    /// album, though the had record holds no group to differ from.
    #[test]
    fn a_row_is_another_album_by_any_reference_it_names() {
        let cat = Catalogue::open(None).unwrap();
        let kite = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        for title in ["Night Ferry", "Tide Tables"] {
            had(&cat, title, "Kite Theory", &[kite], &[("discogs", "master", if title == "Night Ferry" { "1" } else { "2" })]);
        }
        let row = |title: &str, group: &str, master: &str| Listing {
            title: title.into(),
            kind: Some("album".into()),
            refs: vec![Ref::new("musicbrainz", "release-group", group), Ref::new("discogs", "master", master)],
            ..Listing::default()
        };
        let rows = [row("Night Ferry", "g1", "9"), row("Tide Tables", "g2", "2")];
        cat.file().write_blocking(|cat_tx| cat.keep_artist_rows(cat_tx, ArtistId::from_raw(kite), "musicbrainz", &rows, true)).unwrap();
        assert_eq!(shown(&cat, kite), ["Night Ferry"], "its master is another's; Tide Tables' is the same");
    }

    /// Two Bandcamp pages of one artist and title are one album, an artist's page and a label's say (the owner, 2026-12-25): a had album
    /// of one is not missing for the other. A row keeps no tracks, so none can differ here. Nothing is tied: the had record holds its own
    /// page alone after. Another title stays shown.
    #[test]
    fn a_had_album_is_not_missing_for_its_second_bandcamp_page() {
        let cat = Catalogue::open(None).unwrap();
        let kite = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let page = "https://kitetheory.bandcamp.com/album/shore";
        had(&cat, "Shore", "Kite Theory", &[kite], &[("bandcamp", "album", page)]);
        list(&cat, kite, "bandcamp", &[("Shore", "album", "https://tidesrecords.bandcamp.com/album/shore"), ("Shore Live", "album", "https://tidesrecords.bandcamp.com/album/shore-live")]);
        assert_eq!(shown(&cat, kite), ["Shore Live"], "Shore is had, on the other page");
        let pages: Vec<String> = cat.db().prepare("SELECT value FROM \"references\" WHERE source = 'bandcamp'").unwrap().query_map([], |r| r.get(0)).unwrap().map(|v| v.unwrap()).collect();
        assert_eq!(pages, [page], "the second page is not made the record's");
    }

    /// A record not had is judged as a row is: another pressing of a had album is no album missing (the owner, 2026-12-25). Two Bandcamp
    /// pages are one album unless their tracks differ, where the lists of both are kept. Still shown: a record of another master, and one
    /// whose list row names another release group than the had album's.
    #[test]
    fn a_record_not_had_is_had_in_another_pressing() {
        let cat = Catalogue::open(None).unwrap();
        let kite = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let pages = |title: &str| [("bandcamp", format!("https://kitetheory.bandcamp.com/album/{title}")), ("bandcamp", format!("https://tidesrecords.bandcamp.com/album/{title}"))];
        // An album had by one reference and listed by another, as a record of its own; each one's tracks, where its page was read.
        let two = |title: &str, [had_by, listed_by]: [(&str, &str, &str); 2], tracks: Option<[&[&str]; 2]>| {
            let ours = had(&cat, title, "Kite Theory", &[kite], &[had_by]);
            let theirs = listed_not_had(&cat, title, Some("album"), &[listed_by]);
            assert!(cat.file().write_blocking(|cat_tx| cat.credit_listed(cat_tx, theirs, ArtistId::from_raw(kite))).unwrap());
            for (record, (source, kind, value), titles) in tracks.into_iter().flat_map(|[a, b]| [(ours, had_by, a), (theirs, listed_by, b)]) {
                let page = Reference { source: source.into(), kind: kind.into(), value: value.into() };
                let list: Vec<RefTrack> = titles.iter().zip(1..).map(|(t, position)| RefTrack { side: None, disc: 1, position, title: t.to_string(), length_ms: None, recording: None }).collect();
                cat.file().write_blocking(|cat_tx| cat.keep_list(cat_tx, record, &page, &list, 1)).unwrap();
            }
        };
        two("Night Ferry", [("discogs", "release", "11"), ("discogs", "release", "21")], None);
        two("Tide Tables", [("discogs", "master", "1"), ("discogs", "master", "2")], None);
        two("Outbound", [("musicbrainz", "release-group", "g1"), ("discogs", "release", "22")], None);
        for (title, tracks) in [("Shore", Some([&["Low", "High"][..], &["Low", "High"][..]])), ("Undertow", Some([&["Low", "High"][..], &["Low", "High", "Slack"][..]])), ("Lamplight", None)] {
            let [(source, ours), (_, theirs)] = pages(title);
            two(title, [(source, "album", &ours), (source, "album", &theirs)], tracks);
        }
        list(&cat, kite, "musicbrainz", &[("Outbound", "release-group", "g2")]);
        assert_eq!(shown(&cat, kite), ["Outbound", "Tide Tables", "Undertow"], "Night Ferry, Shore and Lamplight are had");
    }

    /// A had album of theirs whose title a list spells otherwise is not missing (the owner, 2026-12-21): "&" as "and", an accent or none,
    /// a leading "The" or none. Still shown: one so spelled whose ids say another album, and a title they have in no spelling.
    #[test]
    fn a_had_album_spelled_otherwise_is_not_missing() {
        let cat = Catalogue::open(None).unwrap();
        let kite = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        for title in ["Tide and Tables", "Café", "The Undertow"] {
            had(&cat, title, "Kite Theory", &[kite], &[]);
        }
        had(&cat, "Night Ferry", "Kite Theory", &[kite], &[("musicbrainz", "release-group", "g1")]);
        let rows = [("Tide & Tables", "g2"), ("Cafe", "g3"), ("Undertow", "g4"), ("The Night Ferry", "g5"), ("Shore & Sea", "g6")];
        list(&cat, kite, "musicbrainz", &rows.map(|(title, group)| (title, "release-group", group)));
        assert_eq!(shown(&cat, kite), ["Shore & Sea", "The Night Ferry"], "the first three are had, spelled otherwise");
    }

    /// Two pressings the house has of one album are one album of that name, so a list's third is had too (the owner, 2026-12-25: another
    /// pressing says nothing). Still shown: a title two had albums share, by their masters, and one two copies share that no source knows
    /// (which album the name means, nothing says).
    #[test]
    fn two_had_pressings_of_an_album_hold_a_third() {
        let cat = Catalogue::open(None).unwrap();
        let kite = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        for (title, kind, value) in [("Night Ferry", "release", "11"), ("Night Ferry", "release", "12"), ("Tide Tables", "master", "2"), ("Tide Tables", "master", "3")] {
            had(&cat, title, "Kite Theory", &[kite], &[("discogs", kind, value)]);
        }
        for _ in 0..2 {
            had(&cat, "Shore", "Kite Theory", &[kite], &[]);
        }
        list(&cat, kite, "discogs", &[("Night Ferry", "release", "21"), ("Tide Tables", "release", "22"), ("Shore", "release", "23")]);
        assert_eq!(shown(&cat, kite), ["Shore", "Tide Tables"], "Night Ferry is had, in two other pressings");
    }

    /// A deluxe or expanded edition is had where its regular one is, and the regular where such an edition is, whatever their tracks (the
    /// owner, 2026-12-21). Still shown: a live or remixed one, though it calls itself deluxe, and one whose ids say another album.
    #[test]
    fn a_deluxe_edition_is_had_where_its_regular_one_is() {
        let cat = Catalogue::open(None).unwrap();
        let kite = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        for title in ["Undertow", "Night Ferry (Deluxe Edition)", "Outbound", "Shore"] {
            had(&cat, title, "Kite Theory", &[kite], &[]);
        }
        had(&cat, "Tide Tables", "Kite Theory", &[kite], &[("musicbrainz", "release-group", "g1")]);
        let rows = [
            ("Undertow [Expanded]", "g2"),
            ("Night Ferry", "g3"),
            ("Outbound: 20th Anniversary Super Deluxe Edition", "g4"),
            ("Shore (Remixes)", "g5"),
            ("Shore (Live Deluxe Edition)", "g6"),
            ("Tide Tables (Deluxe)", "g7"),
        ];
        list(&cat, kite, "musicbrainz", &rows.map(|(title, group)| (title, "release-group", group)));
        assert_eq!(shown(&cat, kite), ["Shore (Live Deluxe Edition)", "Shore (Remixes)", "Tide Tables (Deluxe)"], "the first three are had, in another edition");
    }
}
