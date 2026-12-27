//! The tests of app's methods on the catalogue, moved with them.

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::super::*;
    use cratarr_discography::discography_catalogue::records::record_credits;
    use crate::app::app_catalogue::AppCatalogue;

    /// An album of `tracks` (in `dir` of folder 0), by `artists`, its files giving these MusicBrainz artist ids (as many as the
    /// artists, or none).
    pub fn by_files(title: &str, tracks: &[i64], artists: &[&str], artist_ids: &[&str]) -> cratarr_catalogue::catalogue_ext::served::AlbumCopy {
        use cratarr_catalogue::catalogue::identity::Listed;
        use cratarr_catalogue::catalogue::identity::RecordFacts;
        use cratarr_domain::identity::fold;
        cratarr_catalogue::catalogue_ext::served::AlbumCopy {
            facts: RecordFacts { release: None, artist: fold(artists[0]), title: fold(title), tracks: tracks.iter().map(|t| Listed::of(&format!("{title} {t}"), 200_000)).collect() },
            title: title.into(),
            artist: artists[0].into(),
            tracks: tracks.iter().enumerate().map(|(i, t)| (*t, None, Some(i as u32 + 1))).collect(),
            files: tracks.iter().map(|t| (0, format!("{}/{title}/{t:02}.flac", artists[0]))).collect(),
            artists: artists.iter().map(|a| a.to_string()).collect(),
            artist_ids: artist_ids.iter().map(|a| a.to_string()).collect(),
            ..Default::default()
        }
    }

    /// A build's record pass over `albums` (`Catalogue::assign_records`), the artists it made apart (R1's list).
    pub fn pass(cat: &Catalogue, albums: &[cratarr_catalogue::catalogue_ext::served::AlbumCopy]) -> Vec<String> {
        let mut db = cat.db();
        let tx = db.transaction().unwrap();
        let now = cratarr_core::now();
        let (_, records) = cat.assign(&tx, albums, now, false).unwrap();
        cratarr_discography::discography_catalogue::records::files_references(&tx, albums, &records, now).unwrap();
        let apart = record_credits(&tx, albums, &records, now).unwrap();
        tx.commit().unwrap();
        apart
    }

    /// The record a track is, as merged now.
    pub fn record_of_track(cat: &Catalogue, track: i64) -> i64 {
        let record: i64 = cat.db().query_row("SELECT record FROM tracks WHERE id = ?1", [track], |r| r.get(0)).unwrap();
        cratarr_discography::records::merged_end(&cat.db(), record).unwrap().unwrap()
    }

    /// How many extras a record's credit holds (`record_credit_extra`).
    pub fn extras_of(cat: &Catalogue, record: i64) -> i64 {
        cat.db().query_row("SELECT count(*) FROM record_credit_extra WHERE record = ?1", [record], |r| r.get(0)).unwrap()
    }

    /// Every extra names a position its record's mains hold.
    pub fn extras_held(cat: &Catalogue, what: &str) {
        let stray: i64 = cat
            .db()
            .query_row("SELECT count(*) FROM record_credit_extra x WHERE NOT EXISTS (SELECT 1 FROM record_artists r WHERE r.record = x.record AND r.position = x.after)", [], |r| r.get(0))
            .unwrap();
        assert_eq!(stray, 0, "{what}: every extra names a main artist's position");
    }

    /// The pass after a writer that changed a record's mains: it writes the record's one extra back, and every extra holds.
    pub fn extras_back(cat: &Catalogue, album: &cratarr_catalogue::catalogue_ext::served::AlbumCopy, record: i64, what: &str) {
        pass(cat, std::slice::from_ref(album));
        assert_eq!(extras_of(cat, record), 1, "{what}: the next pass writes them back");
        extras_held(cat, what);
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use cratarr_store::catalogue::records::testing::MONTH;
    use cratarr_store::catalogue::records::testing::NOW;
    use cratarr_discography::discography_catalogue::testing::beyond_kite;
    use cratarr_discography::discography_catalogue::testing::credited;
    use cratarr_store::catalogue::records::testing::credits_of;
    use cratarr_discography::discography_catalogue::testing::end_of;
    use cratarr_discography::discography_catalogue::testing::forget;
    use cratarr_store::catalogue::records::testing::had_by;
    use cratarr_discography::discography_catalogue::testing::kept_as_theirs;
    use cratarr_discography::discography_catalogue::testing::kites;
    use cratarr_discography::discography_catalogue::testing::listed_not_had;
    use cratarr_store::catalogue::records::testing::minutes;
    use cratarr_discography::discography_catalogue::testing::refs_held;
    use cratarr_discography::discography_catalogue::testing::their_row;
    use cratarr_store::catalogue::records::testing::two_of_a_kind;
    use cratarr_store::catalogue::records::testing::unseen_for;
    use cratarr_store::catalogue::records::testing::untyped;
    use cratarr_store::catalogue::records::testing::{ID_B, ID_C};
    use super::testing::{by_files, extras_back, extras_held, extras_of, pass, record_of_track};
    use cratarr_store::catalogue::testing::tracks;
    use cratarr_discography::discography_catalogue::records::Listing;
    use cratarr_discography::discography_catalogue::records::Wanted;
    use cratarr_discography::discography_catalogue::records::credit_release_in;
    use cratarr_discography::discography_catalogue::records::give_back_where;
    use cratarr_discography::discography_catalogue::records::keep_rows_in;
    use cratarr_discography::discography_catalogue::records::merge_records_in;
    use cratarr_discography::discography_catalogue::records::put_reference;
    use cratarr_discography::discography_catalogue::records::request_record_in;
    use crate::app::app_catalogue::AppCatalogue;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueArtistJoins, CatalogueArtistLists, CatalogueCredits, CatalogueLabels, CatalogueReferences, CatalogueTracklists, CataloguePlacing, CatalogueRecordRows, CatalogueForgetting};
    use cratarr_catalogue::catalogue_ext::CatalogueTracks;

    /// As a build leaves a record's album typed (RF1, `Catalogue::keep_types`).
    fn built(cat: &Catalogue, record: i64, kind: &str) {
        cat.file().write_blocking(|cat_tx| cat.keep_types(cat_tx, &[(record, kind.to_string())])).unwrap();
    }

    /// RF1's owned single: Glass Harbour's untagged "Spiral", three tracks of 4.4 minutes, which its build typed a single; the
    /// catalogue, the artist and the record.
    fn owned_spiral() -> (Catalogue, i64, i64) {
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap();
        let owned = untyped(&cat, "Spiral", &[minutes(4.4); 3]);
        built(&cat, owned, "single");
        (cat, artist, owned)
    }

    /// RF1 (RB1's second scenario): the owner's untagged "Spiral", three tracks of 13 minutes, which its build typed a single. A record
    /// not had of no kind of its name, Bandcamp's list's and a request's made by its names before the album came, counts in either
    /// class: the owned single holds both, Bandcamp's is off the artist's missing list, Beyond's row of the name is had, and a Want by
    /// the names is the owned record. Never: the Discogs list's record of kind album held by it (only an album kind is set apart from
    /// a single by the rule).
    #[test]
    fn a_record_of_no_kind_is_held_by_an_owned_single() {
        let (cat, artist, owned) = owned_spiral();
        let listed = |kind: Option<&str>, r: cratarr_catalogue::catalogue::identity::Ref| {
            let l = Listing { title: "Spiral".into(), artist: "Glass Harbour".into(), kind: kind.map(str::to_string), refs: vec![r], ..Listing::default() };
            cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[l], "link")).unwrap()[0]
        };
        let bandcamp = listed(None, cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", "https://glassharbour.bandcamp.com/album/spiral"));
        let asked = cat.record_for_tests("Spiral", 0);
        let discogs = listed(Some("album"), cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "5101"));
        let read = cat.requested(&[bandcamp, asked, discogs]).unwrap();
        assert_eq!((read[&bandcamp].holder, read[&asked].holder), (Some(owned), Some(owned)), "of no kind: the owned single's");
        assert_eq!(read[&discogs].holder, None, "an album kind set apart from a single");
        let missing: Vec<i64> = cat.missing_of(ArtistId::from_raw(artist)).unwrap().iter().map(|q| q.row.id).collect();
        assert_eq!(missing, [discogs], "Bandcamp's off the missing list, the album on it");
        let row = (cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "5102"), "Glass Harbour", "Spiral");
        assert_eq!(cat.by_reference(&[row], &[]).unwrap().named, [Some(owned)], "Beyond's row had");
        let named = Wanted { artist: "Glass Harbour".into(), title: "Spiral".into(), ..Wanted::default() };
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &named)).unwrap(), owned, "a Want by its names: the owned record, no clash");
    }

    /// RF1 (RB1's first scenario): the same owned single, and the EP of its name MusicBrainz's discography lists (kind EP, its group).
    /// MusicBrainz's EP covers a 2-track 12": of either class, it is the owned single's. It reads had and is off the artist's missing
    /// list, and a Want of it by its group takes its record, held, so nothing is fetched of what the owner has.
    #[test]
    fn an_ep_of_its_name_is_held_by_an_owned_single() {
        let (cat, artist, owned) = owned_spiral();
        let group = "00000000-0000-4000-8000-000000001101";
        let l = Listing { title: "Spiral".into(), artist: "Glass Harbour".into(), kind: Some("ep".into()), refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", group)], ..Listing::default() };
        let ep = cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[l], "link")).unwrap()[0];
        assert_eq!(cat.requested(&[ep]).unwrap()[&ep].holder, Some(owned), "the EP had");
        assert!(cat.missing_of(ArtistId::from_raw(artist)).unwrap().is_empty(), "off the missing list");
        let wanted = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &Wanted { group: Some(group.into()), artist: "Glass Harbour".into(), title: "Spiral".into(), ..Wanted::default() })).unwrap();
        assert_eq!(wanted, ep, "a Want by its group: its record");
        assert_eq!(cat.requested(&[wanted]).unwrap()[&wanted].holder, Some(owned), "held: done, nothing fetched");
    }

    /// RF1, the rule's point 5: a Single said (one song in versions) is an EP at most, however long, so a record of kind single counts
    /// in either class. The owner's untagged five versions of "Two Rooms", built an EP (20 minutes), hold the single MusicBrainz lists
    /// of the name. Built an album, the same record never does: no album is a Single said.
    #[test]
    fn a_single_said_is_held_by_an_owned_ep_never_by_an_album() {
        let cat = Catalogue::open(None).unwrap();
        let owned = untyped(&cat, "Two Rooms", &[minutes(4.0); 5]);
        built(&cat, owned, "ep");
        let single = listed_not_had(&cat, "Two Rooms", Some("single"), &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000001111")]);
        assert_eq!(cat.requested(&[single]).unwrap()[&single].holder, Some(owned), "the EP holds the single said");
        built(&cat, owned, "album");
        assert_eq!(cat.typed_for_tests(owned).as_deref(), Some("album"));
        assert_eq!(cat.requested(&[single]).unwrap()[&single].holder, None, "an album never");
    }

    /// G3, OQ13 (a): two records found to be one; the one with copies keeps its id and all the other knew, and the other's id
    /// answers by it for good, through a chain of merges too. Two with copies are one only by their files.
    #[test]
    fn a_merged_record_answers_by_its_new_id() {
        let cat = Catalogue::open(None).unwrap();
        let (had, not_had) = (cat.record_for_tests("Tide Tables", 2), cat.record_for_tests("Tide Tables", 0));
        let (had_id, not_had_id) = (ids::record(had), ids::record(not_had));
        let (group, release) = (cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", "g1"), cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release", "r1"));
        let page = cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", "https://glassharbour.bandcamp.com/album/tide-tables");
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &had_id, &group, "files")).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &had_id, &release, "files")).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &not_had_id, &group, "link")).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &not_had_id, &page, "search")).unwrap();
        cat.file().write_blocking(|cat_tx| cat.confirm_reference(cat_tx, &not_had_id, "bandcamp")).unwrap();
        let list = [RefTrack { side: None, disc: 1, position: 1, title: "Slack Water".into(), length_ms: None, recording: None }];
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, not_had, "bandcamp", &list)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_counting(cat_tx, not_had, Some("bandcamp"), true)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_checked_by_hand(cat_tx, not_had, true)).unwrap();
        cat.db().execute("UPDATE records SET released = '2012-03-05', genres = 'ambient' WHERE id = ?1", [not_had]).unwrap();

        assert_eq!(cat.file().write_blocking(|cat_tx| cat.merge(cat_tx, not_had, had)).unwrap(), had, "the one with copies keeps its id, whichever is named first");
        let row = cat.record(not_had).unwrap().unwrap();
        assert_eq!(row.id, had, "the old id answers by the new");
        assert_eq!((row.counting.as_deref(), row.counted_by_hand, row.checked_by_hand), (Some("bandcamp"), true, true), "its choices came along");
        assert_eq!((row.released.as_deref(), row.genres.as_slice()), (Some("2012-03-05"), &["ambient".to_string()][..]), "and what the record lacked");
        assert_eq!(cat.subject_of(&page).unwrap(), [had_id.clone()]);
        assert!(cat.references_of(&not_had_id).unwrap().is_empty());
        let how = cat.references_of(&had_id).unwrap().into_iter().map(|(r, row)| (r.kind, row.how, row.confirmed)).collect::<Vec<_>>();
        let by = |kind: &str, how: &str, confirmed: bool| (kind.to_string(), how.to_string(), confirmed);
        // That's it made the page's guess a hand's (AC10): it came along as one.
        assert_eq!(how, [by("album", "hand", false), by("release", "files", false), by("release-group", "files", false)], "one group, kept the surer way");
        assert_eq!(cat.reference_tracks(had).unwrap(), [("bandcamp".to_string(), list.to_vec())]);

        let third = cat.record_for_tests("Tide Tables", 0);
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.merge(cat_tx, third, not_had)).unwrap(), had, "merged into one that was merged: into where it went");
        assert_eq!(cat.record(third).unwrap().map(|r| r.id), Some(had));
        let fourth = cat.record_for_tests("Tide Tables", 0);
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, fourth, not_had)).unwrap();
        assert_eq!(cat.record(fourth).unwrap().map(|r| r.id), Some(had), "merged by hand into a merged one: the chain is followed");
        let other = cat.record_for_tests("Other", 1);
        assert!(cat.file().write_blocking(|cat_tx| cat.merge(cat_tx, had, other)).is_err(), "two with copies");
        assert_eq!(cat.record(had).unwrap().map(|r| r.id), Some(had));
    }

    /// The rule for `record_credit_extra` (2026-11-22): `record_artists` stays the one store of a record's main artists,
    /// and what its credit prints beside them is the record pass's alone. After each of the ten writers of `record_artists`, every
    /// extra names a position its record's mains hold; and a record whose mains a writer other than the pass inserted, deleted,
    /// re-keyed or reordered has no extras until the pass runs again, which writes them back. The tenth, `join_artists`, and
    /// its Undo: the next test.
    #[test]
    fn a_records_extras_follow_its_mains_after_every_writer() {
        let cat = tracks(4);
        let mbid = |n: u32| format!("00000000-0000-4000-8000-{n:012}");
        let harbour = by_files("Harbour", &[1, 2], &["Rowan Fell feat. Tamsin Kell"], &[]);
        let other = by_files("Elsewhere", &[3, 4], &["Glass Harbour"], &[]);
        let extras = |record: i64| extras_of(&cat, record);
        let held = |what: &str| extras_held(&cat, what);
        let in_tx = |f: &dyn Fn(&Connection)| {
            let mut db = cat.db();
            let tx = db.transaction().unwrap();
            f(&tx);
            tx.commit().unwrap();
        };
        // 1. The pass: Harbour's own featuring, after Rowan Fell.
        pass(&cat, &[harbour.clone(), other.clone()]);
        let (record, elsewhere) = (record_of_track(&cat, 1), record_of_track(&cat, 3));
        assert_eq!(extras(record), 1, "the pass writes Tamsin Kell featuring");
        held("the pass");
        let again = |what: &str| extras_back(&cat, &harbour, record, what);
        // 2. `credit_opened` credits only a record nobody is credited on: Harbour's mains, and its extras, stay.
        cat.file().write_blocking(|cat_tx| cat.credit_opened(cat_tx, record, Some(&cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", &mbid(901))), "Kite Theory", false)).unwrap();
        assert_eq!(extras(record), 1, "credit_opened changed none of its mains");
        held("credit_opened");
        // 3. `credit_release_in` credits only a record nobody is credited on: Harbour's stay. On a record of none, it credits a
        // release's artists (positions from 0), and the record holds no extras to misplace.
        in_tx(&|tx| credit_release_in(tx, record, &[(cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", &mbid(902)), "Low Tide Choir".into(), false)], 1).unwrap());
        assert_eq!(extras(record), 1, "credit_release_in changed none of its mains");
        held("credit_release_in");
        // 4. `put_reference`: an id given way moves its records' listing credits (U4), re-keyed in place.
        let taker = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Low Tide Choir Two")).unwrap();
        in_tx(&|tx| {
            put_reference(tx, &ids::artist(taker), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", &mbid(902)), "files", 1, true).unwrap();
        });
        held("put_reference");
        // 5. `merge_records_in`: a record not had (a request's, credited by its names) merged into Harbour, its credits brought in.
        let asked = {
            let mut db = cat.db();
            let tx = db.transaction().unwrap();
            let w = Wanted { group: None, artist: "Kite Theory".into(), artists: vec!["Kite Theory".into()], title: "Harbour Sessions".into(), label: None, year: None, cover: None, page: None, page_link: false };
            let asked = request_record_in(&tx, &w, 1).unwrap().record;
            tx.commit().unwrap();
            asked
        };
        assert_ne!(asked, elsewhere);
        in_tx(&|tx| merge_records_in(tx, asked, record).unwrap());
        assert_eq!(extras(record), 0, "a merge changed its mains");
        held("merge_records_in");
        again("merge_records_in");
        // 6. `keep_rows_in`: a list's row of a record credited already credits nothing more; its extras stay.
        let listing = Listing { title: "Harbour".into(), kind: Some("album".into()), refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", &mbid(903))], ..Default::default() };
        in_tx(&|tx| {
            keep_rows_in(tx, Some(ArtistId::from_raw(taker)), std::slice::from_ref(&listing), "link", 1, Some(1), None).unwrap();
        });
        held("keep_rows_in");
        // 7. `give_back_where`: rows joined by their names given back.
        in_tx(&|tx| give_back_where(tx, record, 1, |_, _| true).unwrap());
        held("give_back_where");
        // 8. `discogs_own`: an artist's own Discogs rows, a listing credit taken away.
        cat.file().write_blocking(|cat_tx| cat.discogs_own(cat_tx, ArtistId::from_raw(taker), Vec::new(), 1, Some(&Default::default()))).unwrap();
        held("discogs_own");
        // 9. `request_record_in`: a request's record by its names, credited to each.
        in_tx(&|tx| {
            let w = Wanted { group: None, artist: "Kite Theory & Low Tide Choir".into(), artists: vec!["Kite Theory".into(), "Low Tide Choir".into()], title: "Sleepers".into(), label: None, year: None, cover: None, page: None, page_link: false };
            request_record_in(tx, &w, 1).unwrap();
        });
        held("request_record_in");
        // 10. `forget_quiet`: a record nobody keeps forgotten, its credits with it.
        cat.file().write_blocking(|cat_tx| cat.forget_quiet(cat_tx, i64::MAX / 2, &Default::default())).unwrap();
        held("forget_quiet");
        assert_eq!(extras(record), 1, "Harbour, had, is no quiet record: its extras stay");
    }

    /// The rule for `record_credit_extra` at the tenth writer of `record_artists`, `join_artists` (MATCH.8, 3a-3): a record whose
    /// main artist is joined into another, its credit re-keyed, has no extras, nor after the join's Undo (`unjoin_artists`); the
    /// pass after it writes them back. Every extra names a position its record's mains hold throughout.
    #[test]
    fn a_records_extras_follow_its_mains_after_a_join_and_its_undo() {
        let cat = tracks(2);
        let harbour = by_files("Harbour", &[1, 2], &["Rowan Fell feat. Tamsin Kell"], &[]);
        let extras = |record: i64| extras_of(&cat, record);
        let held = |what: &str| extras_held(&cat, what);
        // The pass: Harbour's own featuring, after Rowan Fell.
        pass(&cat, std::slice::from_ref(&harbour));
        let record = record_of_track(&cat, 1);
        assert_eq!(extras(record), 1, "the pass writes Tamsin Kell featuring");
        held("the pass");
        let again = |what: &str| extras_back(&cat, &harbour, record, what);
        // `join_artists` (MATCH.8, 3a-3): Harbour's main artist joined into another, its credit re-keyed; and the join's Undo.
        let rowan = cat.record_artists(record).unwrap()[0];
        let into = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Rowan Fell Trio")).unwrap();
        let joined = cat.file().write_blocking(|cat_tx| cat.join_artists(cat_tx, rowan, into, 1)).unwrap().expect("joined");
        assert_eq!(extras(record), 0, "a join changed its mains");
        held("join_artists");
        assert!(cat.file().write_blocking(|cat_tx| cat.unjoin_artists(cat_tx, &joined)).unwrap(), "undone");
        assert_eq!(extras(record), 0, "its Undo changed them again");
        held("unjoin_artists");
        again("join_artists");
    }

    /// SCENARIOS-DC3 MATCH.13 (the owner, 2026-11-22, from production's "Moving Images"): a record not had and the record had of one
    /// release group are one record, at once. "Moving Images", a list's record not had, holds release group G by link; another list's
    /// record holds another group. The arrival's files name release R and G: in the pass's transaction the listed record merges into
    /// the had one (`merge_records_in`), the had record keeping its id, the link's G beside the files'; the other group's record stays.
    /// A second had record of G is never merged here (F11.1's `join_had` is the files' way). Never a merge by a name alone; across two
    /// release groups; of two had records. Red first: the listed record stays a record of its own.
    #[test]
    fn a_listed_record_joins_the_had_one_of_its_release_group() {
        let cat = tracks(4);
        let mbid = |n: u32| format!("00000000-0000-4000-8000-{n:012}");
        let (group, release, other) = (mbid(8715), mbid(13189), mbid(8716));
        let listed = |title: &str, g: &str| {
            let l = Listing { title: title.into(), artist: "Maston".into(), kind: Some("album".into()), refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", g)], ..Listing::default() };
            cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, None, std::slice::from_ref(&l), "link")).unwrap()[0]
        };
        let moving = listed("Moving Images", &group);
        let elsewhere = listed("Moving Images (Live)", &other);
        // The owner's request's record (production's `al-13189`, asked by a Discogs release): its copy placed for it (COU.18), so the
        // arrival is that record's, as production's request placed it.
        let asked = cat.record_for_tests("Moving Images", 0);
        cat.db().execute("UPDATE records SET artist = 'Maston' WHERE id = ?1", [asked]).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(asked), &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", "37161693"), "link")).unwrap();
        cat.file().write_blocking(|cat_tx| cat.place_copy(cat_tx, FolderKey::of_row(0), "Maston/Moving Images", asked)).unwrap();
        let mut arrival = by_files("Moving Images", &[1, 2], &["Maston"], &[]);
        arrival.facts.release = Some(release.clone());
        arrival.group = Some(group.clone());
        pass(&cat, std::slice::from_ref(&arrival));
        let had = record_of_track(&cat, 1);
        assert_eq!(had, asked, "the fixture: the arrival is a record of its own, as production's request placed it");
        assert_eq!(cratarr_discography::records::merged_end(&cat.db(), moving).unwrap(), Some(had), "the listed record is the had one's, at once");
        let held: Vec<(String, String)> =
            cat.references_of(&ids::record(had)).unwrap().into_iter().filter(|(r, _)| r.kind == "release-group").map(|(r, row)| (r.value, row.how)).collect();
        assert_eq!(held, [(group.clone(), "files".to_string())], "one release group, the files' (the link's taken in)");
        assert_eq!(cratarr_discography::records::merged_end(&cat.db(), elsewhere).unwrap(), Some(elsewhere), "another release group's record stays");
        // The pass over the library as it is: nothing more.
        pass(&cat, std::slice::from_ref(&arrival));
        assert_eq!((record_of_track(&cat, 1), cratarr_discography::records::merged_end(&cat.db(), moving).unwrap()), (had, Some(had)), "once");
    }

    /// R9 (N10): a merge into a record merged before goes to where that one went, every reference with it; a retired record
    /// takes none, and nothing of the record is lost for it.
    #[test]
    fn merging_into_a_merged_record_keeps_every_reference() {
        let cat = Catalogue::open(None).unwrap();
        let [from, between, end] = ["Ferry Lights", "Ferry Lights (2)", "Ferry Lights (3)"].map(|t| cat.record_for_tests(t, 0));
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, between, end)).unwrap();
        let (release, page) = (cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release", "r1"), cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", "https://kitetheory.bandcamp.com/album/ferry-lights"));
        for r in [&release, &page] {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(from), r, "search")).unwrap());
        }
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, from, between)).unwrap();
        assert_eq!((cat.subject_of(&release).unwrap(), cat.subject_of(&page).unwrap()), (vec![ids::record(end)], vec![ids::record(end)]));
        assert_eq!(cat.record(from).unwrap().unwrap().id, end);

        let (kept, gone) = (cat.record_for_tests("Signal", 0), cat.record_for_tests("Signal (old)", 0));
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(kept), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release", "r7"), "search")).unwrap());
        cat.db().execute("UPDATE records SET retired_at = 5 WHERE id = ?1", [gone]).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, kept, gone)).is_err(), "a retired record takes no merge");
        assert_eq!(cat.subject_of(&cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release", "r7")).unwrap(), [ids::record(kept)], "nothing lost");
    }

    /// R9 (N8): a label a merged record brought (from a list, not the files) survives the next build: the build replaces only
    /// its own rows.
    #[test]
    fn a_merged_records_label_survives_the_next_build() {
        let cat = tracks(2);
        let copy = cratarr_catalogue::catalogue_ext::served::AlbumCopy { labels: vec![("Low Tide Records".into(), "LT-1".into())], artists: vec!["Glass Harbour".into()], ..crate::app::app_catalogue::testing::copy(None, "Glass Harbour", "Tide Tables", &[(1, "One", 200_000), (2, "Two", 200_000)]) };
        cat.assign_records(std::slice::from_ref(&copy)).unwrap();
        let had = crate::app::app_catalogue::testing::record_of(&cat, 1).unwrap();
        let listed = cat.record_for_tests("Tide Tables", 0);
        let lantern = cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Paper Lantern")).unwrap();
        cat.db().execute("INSERT INTO record_labels (record, label, catno, how) VALUES (?1, ?2, 'PL-3', 'listing')", params![listed, lantern]).unwrap();
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, listed, had)).unwrap();
        cat.keep_files_names(std::slice::from_ref(&copy)).unwrap();
        let labels: Vec<(String, String)> = cat.label_records(lantern).unwrap().into_iter().map(|(r, catno)| (cratarr_domain::ids::served::record(r), catno)).collect();
        assert_eq!(labels, [(ids::record(had), "PL-3".to_string())], "the list's label kept");
        let low_tide = cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Low Tide Records")).unwrap();
        assert_eq!(cat.label_records(low_tide).unwrap().len(), 1, "the files' own, as before");
    }

    /// RT01, G3: a merge keeps both its records: the one merged, whose id answers through the other, and the one it went into.
    #[test]
    fn a_merge_keeps_both_its_records() {
        let cat = Catalogue::open(None).unwrap();
        let [from, into, other] = ["Undertow (2)", "Undertow", "Open Water"].map(|t| unseen_for(&cat, t, Some(7)));
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, from, into)).unwrap();
        assert_eq!(forget(&cat), [other]);
        assert_eq!(cat.record(from).unwrap().map(|r| r.id), Some(into), "the merged one answers through the other");
    }

    /// Z10: an artist is forgotten a day after their last credit went, not a day after they were given their id: one a retag took
    /// their last credit from (the build), and one whose only record not had was forgotten, each born long before, are kept within
    /// the day and go a day on; the name the retag credits stays.
    #[test]
    fn an_artist_is_forgotten_a_day_after_their_last_credit_went() {
        const DAY: i64 = 86_400;
        let cat = tracks(2);
        let album = |artist: &str| cratarr_catalogue::catalogue_ext::served::AlbumCopy {
            artists: vec![artist.to_string()],
            ..crate::app::app_catalogue::testing::copy(None, artist, "Tide Tables", &[(1, "One", 200_000), (2, "Two", 180_000)])
        };
        cat.assign_records(&[album("The Grouch")]).unwrap();
        let (grouch, lonely) = (cat.artist_of("The Grouch").unwrap().unwrap(), cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Orbit Lane")).unwrap());
        let quiet = credited(&cat, lonely, "Undertow", &[]);
        cat.db().execute("UPDATE records SET seen_at = 1 WHERE id = ?1", [quiet]).unwrap();
        cat.db().execute("UPDATE artists SET born = 1", []).unwrap();
        let went = now();
        // The owner's plan retags The Grouch's album "Grouch" (0092); the forgetting takes Orbit Lane's only record.
        cat.assign_records(&[album("Grouch")]).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_quiet(cat_tx, went, &std::collections::BTreeSet::new())).unwrap(), [quiet]);
        let none = std::collections::BTreeSet::new();
        assert!(cat.file().write_blocking(|cat_tx| cat.forget_quiet_artists(cat_tx, went + DAY - 1, &none)).unwrap().is_empty(), "within the day their last credit went: kept");
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_quiet_artists(cat_tx, went + 2 * DAY, &none)).unwrap(), [grouch, lonely], "a day on, still with nothing");
        assert!(cat.artist_of("Grouch").unwrap().is_some(), "the name the retag credits stays");
    }

    /// F2.9-hand (the owner: "Your hand wins"): an untagged had "Album", built an album, holding a Discogs master by hand and a
    /// MusicBrainz release by its files, that MusicBrainz's album row and Bandcamp's page joined by their names; then its type set to
    /// Single (the hand's type, as a build keeps it, `keep_types`). The album's group, joined by names alone, leaves it: the album's row
    /// is a record of its own again, not had, credited to its artist, on their missing list, and a Want of its group asks for it. The
    /// page (of no kind), the hand's master and the files' release stay. Set back to an album, what was given back stays its own.
    /// Never a reference from the files or the hand let go; never the album read had after the hand's Single.
    #[test]
    fn a_type_set_by_hand_lets_go_of_a_join_by_names() {
        const G: &str = "00000000-0000-4000-8000-000000002801";
        const R: &str = "00000000-0000-4000-8000-000000002802";
        const P: &str = "https://kitetheory.bandcamp.com/album/album";
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let owned = had_by(&cat, artist, "Album");
        built(&cat, owned, "album");
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(owned), &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "7001"), "hand")).unwrap());
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(owned), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release", R), "files")).unwrap());
        let album = kept_as_theirs(&cat, artist, &[their_row("Album", Some("album"), &[("musicbrainz", "release-group", G)])])[0];
        let page = kept_as_theirs(&cat, artist, &[their_row("Album", None, &[("bandcamp", "album", P)])])[0];
        assert_eq!((end_of(&cat, album), end_of(&cat, page)), (owned, owned), "both joined the had album (F2.9)");
        let held = |record: i64| refs_held(&cat, record).into_iter().map(|(_, _, v)| v).collect::<Vec<_>>();
        assert_eq!(held(owned), [P, "7001", R, G], "the joined group and page on it");
        assert_eq!(cat.requested(&[album]).unwrap()[&album].holder, Some(owned), "an album: the album had");
        built(&cat, owned, "single");
        assert_eq!(end_of(&cat, album), album, "the hand's Single: the album's row a record of its own again");
        assert_eq!(end_of(&cat, page), owned, "the page, of no kind, stays joined");
        assert_eq!(held(owned), [P, "7001", R], "the group let go; the page, the hand's master and the files' release stay");
        assert_eq!(held(album), [G], "the album's record holds its group");
        assert_eq!(cat.record_artists(album).unwrap(), [artist], "credited to its list's artist");
        assert_eq!(cat.requested(&[album]).unwrap()[&album].holder, None, "the album set apart from the single: not had");
        assert!(cat.missing_of(ArtistId::from_raw(artist)).unwrap().iter().any(|q| q.row.id == album), "on the missing list");
        let wanted = Wanted { group: Some(G.into()), artist: "Kite Theory".into(), title: "Album".into(), ..Wanted::default() };
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &wanted)).unwrap(), album, "a Want of its group asks for it");
        built(&cat, owned, "album");
        assert_eq!((end_of(&cat, album), held(owned)), (album, vec![P.to_string(), "7001".to_string(), R.to_string()]), "set back: what was given back stays its own");
    }

    /// F2.12 (kind 3): the other side changed or is gone. MusicBrainz merged the record's group into another, which its list names
    /// now: two groups that differ are two (0100). The record of the names retired, merged away or forgotten (RT01): a row of its
    /// names makes a record of its own, nothing put on the gone one, the tombstone stays. A page renamed at Bandcamp: found by its
    /// page, the record keeps its title.
    #[test]
    fn a_changed_or_gone_record_is_not_joined() {
        const G1: &str = "00000000-0000-4000-8000-000000002601";
        const G2: &str = "00000000-0000-4000-8000-000000002602";
        const P: &str = "https://kitetheory.bandcamp.com/album/night-walks";
        let fresh = || {
            let cat = Catalogue::open(None).unwrap();
            let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
            (cat, artist)
        };
        let walks = |cat: &Catalogue, artist: i64, title: &str, group: &str| kept_as_theirs(cat, artist, &[their_row(title, Some("album"), &[("musicbrainz", "release-group", group)])])[0];
        let page_row = |title: &str| their_row(title, None, &[("bandcamp", "album", P)]);
        // MusicBrainz merged the old group into a new one.
        let (cat, artist) = fresh();
        let old = walks(&cat, artist, "Night Walks", G1);
        let new = walks(&cat, artist, "Night Walks", G2);
        assert_ne!(new, old, "two groups that differ are two");
        assert_eq!(refs_held(&cat, old), [("musicbrainz".to_string(), "release-group".to_string(), G1.to_string())]);
        // Retired.
        let (cat, artist) = fresh();
        let gone = walks(&cat, artist, "Night Walks", G1);
        cat.db().execute("UPDATE records SET retired_at = 5 WHERE id = ?1", [gone]).unwrap();
        let held = refs_held(&cat, gone);
        assert_ne!(kept_as_theirs(&cat, artist, &[page_row("Night Walks")])[0], gone, "retired: a record of its own");
        assert_eq!(refs_held(&cat, gone), held, "nothing put on a retired record");
        // Merged away.
        let (cat, artist) = fresh();
        let away = walks(&cat, artist, "Night Walks", G1);
        let into = walks(&cat, artist, "Night Walks (Live)", G2);
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, away, into)).unwrap();
        let held = refs_held(&cat, away);
        assert!(![away, into].contains(&kept_as_theirs(&cat, artist, &[page_row("Night Walks")])[0]), "merged away: a record of its own");
        assert_eq!(refs_held(&cat, away), held, "nothing put on a merged-away record");
        // Forgotten (RT01).
        let (cat, artist) = fresh();
        let forgotten = walks(&cat, artist, "Night Walks", G1);
        cat.db().execute("UPDATE records SET seen_at = ?2 WHERE id = ?1", params![forgotten, NOW - 7 * MONTH]).unwrap();
        assert_eq!(forget(&cat), [forgotten]);
        assert_ne!(kept_as_theirs(&cat, artist, &[page_row("Night Walks")])[0], forgotten, "forgotten: a record of its own");
        assert_eq!(cat.forgotten_at(&ids::record(forgotten)).unwrap(), Some(NOW), "its tombstone stays");
        assert!(cat.record(forgotten).unwrap().is_none(), "never brought back");
        // A page renamed at Bandcamp.
        let (cat, artist) = fresh();
        let paged = kept_as_theirs(&cat, artist, &[page_row("Night Walks")])[0];
        assert_eq!(kept_as_theirs(&cat, artist, &[page_row("Night Walks (Remastered)")]), [paged], "found by its page");
        assert_eq!(cat.record(paged).unwrap().unwrap().title, "Night Walks", "it keeps its title");
    }

    // ---- F11.2: an outside album never shows beside a record the house has (an artist's own lists: F2's join)

    /// F11.2 (the owner's word: an outside album never shows beside a record the house has), an artist's own lists: MusicBrainz's,
    /// Discogs' and Bandcamp's rows of an album the house has, untagged, each join it (its references on it), none listed missing, no
    /// live record of the name beside it. A name two had records share (X8): the row stays a record of its own, on the list. F2's
    /// join: a pin here.
    #[test]
    fn an_artists_lists_never_show_an_album_beside_the_record_the_house_has() {
        const GROUP: &str = "00000000-0000-4000-8000-000000001121";
        const PAGE: &str = "https://kitetheory.bandcamp.com/album/night-walks-ep";
        const ORBITAL: &str = "https://kitetheory.bandcamp.com/album/orbital";
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let had = had_by(&cat, artist, "Night Walks");
        // RG1 (the owner: "When the type agrees"): an EP, which Bandcamp's "Night Walks EP" names.
        built(&cat, had, "ep");
        kept_as_theirs(&cat, artist, &[their_row("Night Walks", Some("album"), &[("musicbrainz", "release-group", GROUP)])]);
        kept_as_theirs(&cat, artist, &[their_row("Night Walks", None, &[("discogs", "master", "3121")])]);
        kept_as_theirs(&cat, artist, &[their_row("Night Walks EP", None, &[("bandcamp", "album", PAGE)])]);
        let held = refs_held(&cat, had);
        for value in [GROUP, "3121", PAGE] {
            assert!(held.iter().any(|(.., v)| v == value), "{value} joins the record the house has: {held:?}");
        }
        let missing = |cat: &Catalogue| cat.missing_of(ArtistId::from_raw(artist)).unwrap().into_iter().map(|q| q.row.title).collect::<Vec<_>>();
        assert!(missing(&cat).is_empty(), "nothing listed beside it: {:?}", missing(&cat));
        let live: Vec<i64> = {
            let db = cat.db();
            let mut st = db.prepare("SELECT id, COALESCE(title, '') FROM records WHERE merged_into IS NULL AND retired_at IS NULL ORDER BY id").unwrap();
            let rows: Vec<(i64, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
            rows.into_iter().filter(|(_, t)| cratarr_domain::identity::title_key(t) == "nightwalks").map(|(id, _)| id).collect()
        };
        assert_eq!(live, [had], "one live record of the name: the one the house has");
        assert!(two_of_a_kind(&cat).is_empty());
        let orbital = [had_by(&cat, artist, "Orbital"), had_by(&cat, artist, "Orbital")];
        let own = kept_as_theirs(&cat, artist, &[their_row("Orbital", None, &[("bandcamp", "album", ORBITAL)])])[0];
        assert!(!orbital.contains(&own), "a name two had records share: a record of its own");
        assert_eq!(cat.record(own).unwrap().unwrap().id, own, "answering as itself");
        assert!(orbital.iter().all(|o| refs_held(&cat, *o).is_empty()), "neither had record holds its page");
        assert_eq!(missing(&cat), ["Orbital"], "and on the list");
    }

    // ---- RG1, RG3: the review of preview 1's fix batch

    /// RG1 (the owner, 2026-11-18: "When the type agrees"): a row's title may differ from a had record's by "EP" or "LP" only where the
    /// had record's class by the release type rule agrees, a type set by hand among it: "Kite EP" joins a had EP "Kite" (four tracks),
    /// or a ten-track "Kite" the hand set to EP; "Kite LP" a had album "Kite" (ten tracks). "Kite EP" beside an album "Kite", or "Kite LP"
    /// beside an EP or a single the hand set, stays a record of its own, the had record holding nothing of it. An artist's own list (F2)
    /// and a row of a list with no artist (F11.2, an open) alike.
    #[test]
    fn a_type_word_joins_a_had_record_only_where_its_type_agrees() {
        let cases: [(&str, usize, Option<&str>, &str, bool); 6] = [
            ("an EP's word, a had EP", 4, None, "Kite EP", true),
            ("an EP's word, a had album", 10, None, "Kite EP", false),
            ("an LP's word, a had album", 10, None, "Kite LP", true),
            ("an LP's word, a had EP", 4, None, "Kite LP", false),
            ("an EP's word, an album the hand set to EP", 10, Some("ep"), "Kite EP", true),
            ("an LP's word, a single the hand set", 10, Some("single"), "Kite LP", false),
        ];
        for (case, tracks, typed, title, joins) in cases {
            for own_list in [true, false] {
                let cat = Catalogue::open(None).unwrap();
                let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
                let kite = cat.record_for_tests("Kite", tracks);
                cat.db().execute("UPDATE records SET artist = 'Kite Theory' WHERE id = ?1", [kite]).unwrap();
                cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", params![kite, artist]).unwrap();
                if let Some(t) = typed {
                    built(&cat, kite, t);
                }
                let page = format!("https://kitetheory.bandcamp.com/album/{}", title.to_lowercase().replace(' ', "-"));
                let row = their_row(title, None, &[("bandcamp", "album", page.as_str())]);
                let made = if own_list { kept_as_theirs(&cat, artist, &[row])[0] } else { cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, None, &[row], "link")).unwrap()[0] };
                let held = refs_held(&cat, kite).iter().any(|(s, ..)| s == "bandcamp");
                let list = if own_list { "the artist's own list" } else { "an open" };
                assert_eq!((end_of(&cat, made) == kite, held), (joins, joins), "{case} ({list}): joined {joins}");
            }
        }
    }

    /// RG3 (PA3): a release group joined to a had record by its names alone is let go of where the files or the hand name another: the
    /// album's row is a record of its own again, not had, on the artist's missing list, holding its group; the had record holds the one
    /// its files or the hand name. Where the files name the joined group, it is theirs: a type set by hand later gives nothing back, and
    /// no second live record holds the group. Never two release groups on one record.
    #[test]
    fn a_join_by_names_lets_go_where_the_files_or_the_hand_name_another_group() {
        const G1: &str = "00000000-0000-4000-8000-000000002911";
        const G2: &str = "00000000-0000-4000-8000-000000002912";
        let groups = |cat: &Catalogue, record: i64| refs_held(cat, record).into_iter().filter(|(_, k, _)| k == "release-group").map(|(.., v)| v).collect::<Vec<_>>();
        let retag = |cat: &Catalogue, record: i64, group: &str| {
            let tracks: Vec<i64> = {
                let db = cat.db();
                let mut st = db.prepare("SELECT id FROM tracks WHERE record = ?1 ORDER BY number").unwrap();
                st.query_map([record], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
            };
            let copy = cratarr_catalogue::catalogue_ext::served::AlbumCopy {
                group: Some(group.into()),
                title: "Kyverdale Road".into(),
                artist: "Kite Theory".into(),
                artists: vec!["Kite Theory".into()],
                tracks: tracks.iter().zip(1..).map(|(t, n)| (*t, Some(1), Some(n))).collect(),
                ..Default::default()
            };
            cat.keep_files_names(&[copy]).unwrap();
        };
        for by_hand in [false, true] {
            let how = if by_hand { "the hand" } else { "the files" };
            let cat = Catalogue::open(None).unwrap();
            let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
            let owned = had_by(&cat, artist, "Kyverdale Road");
            let joined = kept_as_theirs(&cat, artist, &[their_row("Kyverdale Road", Some("album"), &[("musicbrainz", "release-group", G1)])])[0];
            assert_eq!(end_of(&cat, joined), owned, "{how}: joined by its names first (F2.9)");
            if by_hand {
                assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(owned), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", G2), "hand")).unwrap());
            } else {
                retag(&cat, owned, G2);
            }
            assert_eq!(groups(&cat, owned), [G2], "{how}: the had record holds the group named");
            assert_eq!(end_of(&cat, joined), joined, "{how}: the album's row a record of its own again");
            assert_eq!(groups(&cat, joined), [G1], "{how}: holding its group");
            assert_eq!(cat.requested(&[joined]).unwrap()[&joined].holder, None, "{how}: not had");
            assert!(cat.missing_of(ArtistId::from_raw(artist)).unwrap().iter().any(|q| q.row.id == joined), "{how}: on the missing list");
            assert!(two_of_a_kind(&cat).is_empty(), "{how}: never two groups on one record");
        }
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let owned = had_by(&cat, artist, "Kyverdale Road");
        built(&cat, owned, "album");
        let joined = kept_as_theirs(&cat, artist, &[their_row("Kyverdale Road", Some("album"), &[("musicbrainz", "release-group", G1)])])[0];
        retag(&cat, owned, G1);
        built(&cat, owned, "single");
        assert_eq!(end_of(&cat, joined), owned, "the files name the joined group: the join stays, the hand's Single gives nothing back");
        let holders: Vec<i64> = cat.subject_of(&cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", G1)).unwrap().iter().filter_map(|s| ids::record_number(s)).filter(|r| end_of(&cat, *r) == *r).collect();
        assert_eq!(holders, [owned], "one live record of the group");
    }

    // ---- A2.1, A2.2: R1, an album artist the files give a MusicBrainz id for is the artist who holds it

    const ID_A: &str = "00000000-0000-4000-8000-000000000a01";

    /// The MusicBrainz artist ids an artist holds, and how.
    fn mb_ids(cat: &Catalogue, artist: i64) -> Vec<(String, String)> {
        cat.references_of(&ids::artist(artist)).unwrap().into_iter().filter(|(r, _)| r.source == "musicbrainz" && r.kind == "artist").map(|(r, row)| (r.value, row.how)).collect()
    }

    /// A2.1.1 (high): Kite Theory #1 holds A with their own album; Kite Theory #2, opened from Beyond, holds B by `search` and three
    /// records their list made. An album arrives tagged "Kite Theory" with B: its record is #2's, #2 holds B as their files', #1 holds
    /// A alone, and #2's records stay theirs. Today the pass credits #1 by the name and puts B on them, and #2's records follow it.
    #[test]
    fn a_files_artist_id_credits_the_artist_who_holds_it() {
        let cat = tracks(4);
        let night = by_files("Night Walks", &[1, 2], &["Kite Theory"], &[ID_A]);
        pass(&cat, std::slice::from_ref(&night));
        let first = cat.artist_of("Kite Theory").unwrap().unwrap();
        assert_eq!(mb_ids(&cat, first), [(ID_A.to_string(), "files".to_string())]);
        let (second, listed) = beyond_kite(&cat, ID_B);
        assert_ne!(second, first);
        let rooms = by_files("Two Rooms", &[3, 4], &["Kite Theory"], &[ID_B]);
        let both = [night.clone(), rooms.clone()];
        assert!(pass(&cat, &both).is_empty(), "the id's holder: nobody made apart");
        let record = record_of_track(&cat, 3);
        assert_eq!(cat.record_artists(record).unwrap(), [second], "the album's record is the holder's");
        assert_eq!(mb_ids(&cat, second), [(ID_B.to_string(), "files".to_string())], "#2 holds B, now as their files'");
        assert_eq!(mb_ids(&cat, first), [(ID_A.to_string(), "files".to_string())], "#1 holds A alone");
        let theirs: Vec<i64> = credits_of(&cat, second).into_iter().map(|(r, _)| r).filter(|r| listed.contains(r)).collect();
        assert_eq!(theirs, listed, "#2's three records stay theirs");
        assert!(credits_of(&cat, first).iter().all(|(r, _)| !listed.contains(r) && *r != record), "#1's page lists none of them");
        // The next build (`keep_files_names`) finds nothing to change.
        cat.keep_files_names(&both).unwrap();
        assert_eq!(cat.record_artists(record_of_track(&cat, 3)).unwrap(), [second]);
        assert_eq!(mb_ids(&cat, first), [(ID_A.to_string(), "files".to_string())]);
        assert!(cat.artist_named(ArtistId::from_raw(second)).unwrap().is_some(), "#2 not forgotten");
    }

    /// A2.1.2 (OQ-A2.1 (a)), with A2.1.6: an id no artist holds goes to the one artist of the name who holds no MusicBrainz id; else to
    /// an artist of their own (the name's next number), listed: where the one of the name holds another id (a `search` guess too),
    /// and where two of the name hold none of it. Two albums with B in one pass: one artist. An id MusicBrainz merged away (the artist
    /// opened by its new id C): nobody holds B, so an artist of their own, never B on the one holding C by the name.
    #[test]
    fn a_files_id_no_artist_holds_goes_to_the_one_free_of_an_id_else_to_one_apart() {
        // (a) The one Glass Harbour, holding no id: B is theirs.
        let cat = tracks(2);
        let one = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap();
        assert!(pass(&cat, &[by_files("Tide Tables", &[1, 2], &["Glass Harbour"], &[ID_B])]).is_empty());
        assert_eq!(cat.record_artists(record_of_track(&cat, 1)).unwrap(), [one]);
        assert_eq!(mb_ids(&cat, one), [(ID_B.to_string(), "files".to_string())]);
        // (b) The one Glass Harbour holds A, by a name search: a Glass Harbour of their own (2) holds B, listed; A left as it is.
        let cat = tracks(4);
        let one = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::artist(one), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", ID_A), "search")).unwrap());
        let apart = pass(&cat, &[by_files("Tide Tables", &[1, 2], &["Glass Harbour"], &[ID_B]), by_files("Two Rooms", &[3, 4], &["Glass Harbour"], &[ID_B])]);
        let made = cat.record_artists(record_of_track(&cat, 1)).unwrap();
        assert_eq!(made.len(), 1);
        assert_ne!(made[0], one, "an artist of their own");
        assert_eq!(cat.record_artists(record_of_track(&cat, 3)).unwrap(), made, "two albums with B in one pass: one artist");
        assert_eq!(cat.artist_named(ArtistId::from_raw(made[0])).unwrap().unwrap().number, Some(2));
        assert_eq!(mb_ids(&cat, made[0]), [(ID_B.to_string(), "files".to_string())]);
        assert_eq!(mb_ids(&cat, one), [(ID_A.to_string(), "search".to_string())], "A left as it is");
        assert_eq!(apart, [format!("{} Glass Harbour: musicbrainz {ID_B}", ids::artist(made[0]))], "listed");
        // (c) Two of the name, neither holding B: a third, listed.
        let cat = tracks(2);
        let (one, two) = (cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap(), cat.file().write_blocking(|cat_tx| cat.artist_apart(cat_tx, "Glass Harbour")).unwrap());
        let apart = pass(&cat, &[by_files("Tide Tables", &[1, 2], &["Glass Harbour"], &[ID_B])]);
        let made = cat.record_artists(record_of_track(&cat, 1)).unwrap();
        assert!(made.len() == 1 && made[0] != one && made[0] != two, "neither: {made:?}");
        assert_eq!(cat.artist_named(ArtistId::from_raw(made[0])).unwrap().unwrap().number, Some(3));
        assert_eq!(apart.len(), 1, "listed");
        // A2.1.6: MusicBrainz merged B into C after #2 was opened with C: files' B is held by none; #2 holds C, so never B on #2.
        let cat = tracks(2);
        let first = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let had = cat.record_for_tests("Moon", 2);
        cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", params![had, first]).unwrap();
        let (second, _) = beyond_kite(&cat, ID_C);
        pass(&cat, &[by_files("Two Rooms", &[1, 2], &["Kite Theory"], &[ID_B])]);
        let credited = cat.record_artists(record_of_track(&cat, 1)).unwrap();
        assert!(credited.len() == 1 && credited[0] != second && credited[0] != first, "an artist of their own: {credited:?}");
        assert_eq!(mb_ids(&cat, second), [(ID_C.to_string(), "search".to_string())], "never B on the one holding C");
        assert!(mb_ids(&cat, first).is_empty());
    }

    /// A2.1.6's race (run 20 times): an open from Beyond of B while a build's record pass credits an album tagged with B: one artist
    /// holds B, and the album's record is theirs.
    #[test]
    fn an_open_from_beyond_during_a_build_is_one_artist() {
        for round in 0..20 {
            let cat = tracks(2);
            let two = (cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap(), cat.file().write_blocking(|cat_tx| cat.artist_apart(cat_tx, "Glass Harbour")).unwrap());
            let album = by_files("Tide Tables", &[1, 2], &["Glass Harbour"], &[ID_B]);
            let opened = std::thread::scope(|s| {
                let build = s.spawn(|| cat.assign_records(std::slice::from_ref(&album)).unwrap());
                let open = s.spawn(|| cat.file().write_blocking(|cat_tx| cat.artist_by_reference(cat_tx, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", ID_B), "Glass Harbour", "search", true)).unwrap());
                build.join().unwrap();
                open.join().unwrap()
            });
            let holders: Vec<String> = cat.subject_of(&cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", ID_B)).unwrap();
            assert_eq!(holders, [ids::artist(opened)], "round {round}: one artist holds B");
            assert_eq!(cat.record_artists(record_of_track(&cat, 1)).unwrap(), [opened], "round {round}: the album's record is theirs");
            assert!(opened != two.0 && opened != two.1, "round {round}: two of the name: an artist of their own");
        }
    }

    /// A2.1.4: bob's Want "Two Rooms" by "Kite Theory" by names alone is credited to #1 (C55's first, `listing`); its album arrives tagged
    /// with B, which #2 holds: the files' credit takes the Want's place (R17), the record #2's; B never put on #1.
    #[test]
    fn a_wants_name_credit_gives_way_to_its_files_id() {
        let cat = tracks(2);
        let first = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let (second, _) = beyond_kite(&cat, ID_B);
        let wanted = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &Wanted { artist: "Kite Theory".into(), artists: vec!["Kite Theory".into()], title: "Two Rooms".into(), ..Wanted::default() })).unwrap();
        assert_eq!(credits_of(&cat, first).iter().filter(|(r, _)| *r == wanted).count(), 1, "credited by name to #1");
        assert!(cat.file().write_blocking(|cat_tx| cat.expect_record(cat_tx, FolderKey::of_row(0), "Kite Theory/Two Rooms", wanted)).unwrap());
        pass(&cat, &[by_files("Two Rooms", &[1, 2], &["Kite Theory"], &[ID_B])]);
        assert_eq!(record_of_track(&cat, 1), wanted, "the Want's record");
        assert_eq!(cat.record_artists(wanted).unwrap(), [second], "credited as its files say: #2");
        assert!(mb_ids(&cat, first).is_empty(), "B never put on #1");
        assert_eq!(mb_ids(&cat, second), [(ID_B.to_string(), "files".to_string())]);
    }

    /// A2.2.1: "Kite Theory" and "Kite Theöry", their files both tagged with K, one album credited to both names (as staging's "YIN
    /// YIN" / "YĪN YĪN"): every record of K credited to one artist, the name most files pair with K (R6, the lower of two named as
    /// often: "Kite Theory"), made first; the other spelling's row is credited on nothing; the shared record once.
    #[test]
    fn spellings_of_one_artist_id_credit_one_artist() {
        let cat = tracks(6);
        let albums = [
            by_files("Two Rooms", &[3, 4], &["Kite The\u{f6}ry"], &[ID_A]),
            by_files("Night Walks", &[1, 2], &["Kite Theory"], &[ID_A]),
            by_files("Together", &[5, 6], &["Kite Theory", "Kite The\u{f6}ry"], &[ID_A, ID_A]),
        ];
        let spelling = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite The\u{f6}ry")).unwrap();
        pass(&cat, &albums);
        let holder = cat.subject_of(&cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", ID_A)).unwrap();
        assert_eq!(holder.len(), 1, "one artist holds K");
        let holder = ids::artist_number(&holder[0]).unwrap();
        assert_eq!(cat.artist_named(ArtistId::from_raw(holder)).unwrap().unwrap().name, "Kite Theory", "the name most files pair with K");
        for track in [1, 3, 5] {
            assert_eq!(cat.record_artists(record_of_track(&cat, track)).unwrap(), [holder], "track {track}'s record: the one artist, once");
        }
        assert!(credits_of(&cat, spelling).is_empty(), "the other spelling's row is credited on nothing");
    }

    /// A2.2.3 (pins): two spellings no one id joins stay two ("Björk" and "Bjork": the key folds case and quotes alone), and so do two
    /// spellings with two ids; same-name artists each keep their own id (C55).
    #[test]
    fn two_spellings_without_one_id_stay_two() {
        let cat = tracks(8);
        pass(&cat, &[
            by_files("Debut", &[1, 2], &["Bj\u{f6}rk"], &[]),
            by_files("Post", &[3, 4], &["Bjork"], &[]),
            by_files("Night Walks", &[5, 6], &["Kite Theory"], &[ID_A]),
            by_files("Two Rooms", &[7, 8], &["Kite The\u{f6}ry"], &[ID_B]),
        ]);
        let artist = |t: i64| cat.record_artists(record_of_track(&cat, t)).unwrap();
        assert_ne!(artist(1), artist(3), "no id: two");
        assert_ne!(artist(5), artist(7), "two ids: two");
        assert_eq!(mb_ids(&cat, artist(5)[0]), [(ID_A.to_string(), "files".to_string())]);
        assert_eq!(mb_ids(&cat, artist(7)[0]), [(ID_B.to_string(), "files".to_string())]);
    }

    /// F15.4 (a pin, Q8, the had rule): two had records of master 5000004 (10 and 12 tracks) stay two; a record not had of the same master
    /// stays a record of its own, never merged into a had record by the master by the release memory.
    #[test]
    fn had_editions_of_one_master_stay_two() {
        let cat = Catalogue::open(None).unwrap();
        let kite = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let ten = cat.record_for_tests("A Slow Commitment", 10);
        let twelve = cat.record_for_tests("A Slow Commitment", 12);
        for r in [ten, twelve] {
            cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", params![r, kite]).unwrap();
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(r), &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "5000004"), "search")).unwrap());
        }
        let not_had = kites(&cat, kite, "A Slow Commitment", &[("discogs", "release", "3600041")]);
        cat.file().write_blocking(|cat_tx| cat.learn_from_read(cat_tx, not_had, &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", "3600041"), &[cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "5000004")], &[])).unwrap();
        for r in [ten, twelve, not_had] {
            assert_eq!(cat.record(r).unwrap().unwrap().id, r, "al-{r} stays its own");
        }
        assert!(cat.file().write_blocking(|cat_tx| cat.learn_from_read(cat_tx, ten, &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", "3600042"), &[cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "5000009")], &[])).unwrap() == ten);
        assert!(!refs_held(&cat, ten).iter().any(|(s, k, v)| s == "discogs" && k == "master" && v == "5000009"), "a had record takes nothing by the memory");
    }

    /// F15.7: (a) Discogs moved release 3600002 to another master since: the record keeps 5000001, 5000009 is not put on it (never two
    /// masters on one record), nothing split. (b) Two pages read at once, each naming one master (20 rounds): one live record, the older.
    /// (c) A master whose record is retired: a release of it is a record of its own.
    #[test]
    fn a_master_learned_twice_or_changed_joins_once() {
        let cat = Catalogue::open(None).unwrap();
        let kite = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let x = kites(&cat, kite, "Two Rooms", &[("discogs", "release", "3600002")]);
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.learn_from_read(cat_tx, x, &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", "3600002"), &[cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "5000001")], &[])).unwrap(), x);
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.learn_from_read(cat_tx, x, &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", "3600002"), &[cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "5000009")], &[])).unwrap(), x);
        let masters: Vec<String> = refs_held(&cat, x).into_iter().filter(|(s, k, _)| s == "discogs" && k == "master").map(|(.., v)| v).collect();
        assert_eq!(masters, ["5000001"], "(a) kept as it was");
        // (b)
        for round in 0..20 {
            let cat = Catalogue::open(None).unwrap();
            let kite = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
            let a = kites(&cat, kite, "Two Rooms", &[("discogs", "release", "3600071")]);
            let b = kites(&cat, kite, "Two Rooms", &[("discogs", "release", "3600072")]);
            std::thread::scope(|s| {
                for (r, release) in [(a, "3600071"), (b, "3600072")] {
                    let cat = &cat;
                    s.spawn(move || cat.file().write_blocking(|cat_tx| cat.learn_from_read(cat_tx, r, &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", release), &[cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "5000071")], &[])).unwrap());
                }
            });
            assert_eq!((cat.record(a).unwrap().unwrap().id, cat.record(b).unwrap().unwrap().id), (a, a), "round {round}: one record, the older");
        }
        // (c)
        let cat = Catalogue::open(None).unwrap();
        let kite = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let gone = kites(&cat, kite, "Undertow", &[("discogs", "master", "5000072")]);
        cat.db().execute("UPDATE records SET retired_at = 1 WHERE id = ?1", [gone]).unwrap();
        let fresh = kites(&cat, kite, "Undertow", &[("discogs", "release", "3600073")]);
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.learn_from_read(cat_tx, fresh, &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", "3600073"), &[cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "5000072")], &[])).unwrap(), fresh, "(c) a record of its own");
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod playing_testing {
    use std::sync::Arc;
    use anyhow::Result;
    use cratarr_playing::app::playing::RecordPage;
    use cratarr_playing::app::playing::page_at;
    use cratarr_playing::app::playing::record_page;
    use cratarr_playing::app::playing::said;
    use cratarr_discography::discography_catalogue::CatalogueRecordRows;

    /// A record opened at `now` (RV12; C54, F1): its read begun at its open as a job, its sources read through `read`
    /// (`references::read_at_open`; the server's open is `POST /api/records/open`'s), and its page as a GET then gives it. The tests'.
    pub(crate) async fn open_at<R, F>(cat: &Arc<cratarr_store::catalogue::Catalogue>, record: i64, now: i64, read: R) -> Result<Option<RecordPage>>
    where
        R: Fn(cratarr_catalogue::catalogue::identity::Ref) -> F + Send + Sync + 'static,
        F: std::future::Future<Output = Result<Option<cratarr_records::app::references::Read>>> + Send + 'static,
    {
        let c = cat.clone();
        let end = cratarr_core::run::spawn_blocking(move || c.record(record).map(|r| r.map(|r| (r.id, r.had)))).await??;
        if let Some((end, false)) = end {
            let list = cratarr_records::app::references::read_at_open(cat, &cratarr_outside::app::outside::Outside::for_tests(), end, now, cratarr_records::app::references::ReadingContext::new(read, crate::app::app_serve::testing::learns())).await;
            let c = cat.clone();
            let mut page = cratarr_core::run::spawn_blocking(move || record_page(&c, record, now)).await??;
            if let Some(RecordPage::NotHad(view)) = &mut page
                && view.more.looking
            {
                said(view, Some(list));
            }
            return Ok(page);
        }
        page_at(cat, &cratarr_outside::app::outside::Outside::for_tests(), record, now).await
    }
}

#[cfg(test)]
mod playing_tests {
    use cratarr_domain::ids::AccountId;
    use std::sync::Arc;
    use anyhow::Result;
    use cratarr_core::app::error::ToggleError;
    use cratarr_playing::app::playing::testing::{NOW, page, track};

    // ---- C54: the page of a record not had

    use cratarr_store::catalogue::Catalogue;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_domain::ids::served as ids;

    /// C54 (G3): a record merged into another answers as that one: its page moves to the record it is now; merged into a record
    /// had, that record's usual view answers. A record had is the library's, no page.
    #[test]
    fn a_merged_record_moves() {
        let cat = Catalogue::open(None).unwrap();
        let (from, into) = (cat.record_for_tests("Two Rooms", 0), cat.record_for_tests("Two Rooms (Deluxe)", 0));
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, from, into)).unwrap();
        let v = page(&cat, from);
        assert_eq!((v.id, v.title), (ids::record(into), "Two Rooms (Deluxe)".to_string()));
        let (gone, had) = (cat.record_for_tests("Signal", 0), cat.record_for_tests("Signal", 2));
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, gone, had)).unwrap();
        assert!(matches!(record_page(&cat, gone, NOW).unwrap(), Some(RecordPage::Held(id)) if id == ids::record(had)), "its usual view");
        assert!(record_page(&cat, had, NOW).unwrap().is_none(), "a record had is the library's");
    }

    // ---- C55: an artist page for anyone, by id or name

    /// Cratarr's own library, in memory, its catalogue attached.
    fn own_library() -> Arc<cratarr_served::serve::Serve> {
        let served = cratarr_served::serve::Serve::open_on(None, &|_| None, Arc::new(Catalogue::open(None).unwrap())).unwrap();
        served
    }

    /// C55: an artist with no albums here (a record not had of theirs alone) is a page all the same: by their id, their name and
    /// number, no albums, no rows. A forgotten id is no longer known; an id never given is no artist.
    #[tokio::test]
    async fn an_artist_with_no_albums_here_is_a_page() {
        let served = own_library();
        let cat = served.catalogue().clone();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Paper Lantern")).unwrap();
        let record = cat.record_for_tests("After Hours", 0);
        cat.db_for_tests().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'listing')", [record, artist]).unwrap();
        let (asked, works) = own_artist(&served.library, &served.catalogue, &served.userdata, &AccountId::from_raw("me"), Some(ids::artist(artist).as_str()), "").await.unwrap().expect("a page");
        assert_eq!((asked.id, asked.name.as_str(), asked.number, asked.namesakes), (ids::artist(artist), "Paper Lantern", Some(1), false));
        assert!(works.albums.is_empty() && works.appears_on.is_empty() && works.tracks.is_empty(), "nothing here");
        assert_eq!(works.favorite, Some(false));
        let gone = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Quiet Lanes")).unwrap();
        let kept: std::collections::BTreeSet<i64> = [artist].into();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_quiet_artists(cat_tx, cratarr_core::app::moment::now_secs() + 2 * 86_400, &kept)).unwrap(), [gone]);
        assert!(matches!(own_artist(&served.library, &served.catalogue, &served.userdata, &AccountId::from_raw("me"), Some(ids::artist(gone).as_str()), "").await, Err(ToggleError::Gone(_))), "no longer known");
        assert!(matches!(own_artist(&served.library, &served.catalogue, &served.userdata, &AccountId::from_raw("me"), Some("ar-999999"), "").await, Err(ToggleError::Refused(_))), "no artist");
    }

    /// C55: an artist asked for by name hands back the id it resolved: the first of the name, with their number and whether
    /// another has it, named as asked. By that other's id, the view is theirs. A name no artist has is no one's.
    #[tokio::test]
    async fn a_name_hands_back_its_id() {
        let served = own_library();
        let cat = served.catalogue().clone();
        let (first, second) = (cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Rone")).unwrap(), cat.file().write_blocking(|cat_tx| cat.artist_apart(cat_tx, "Rone")).unwrap());
        let (asked, _) = own_artist(&served.library, &served.catalogue, &served.userdata, &AccountId::from_raw("me"), None, " rone ").await.unwrap().expect("the first of the name");
        assert_eq!((asked.id, asked.name.as_str(), asked.number, asked.namesakes), (ids::artist(first), "rone", Some(1), true));
        let (asked, _) = own_artist(&served.library, &served.catalogue, &served.userdata, &AccountId::from_raw("me"), Some(ids::artist(second).as_str()), "Rone").await.unwrap().expect("the second");
        assert_eq!((asked.id, asked.name.as_str(), asked.number), (ids::artist(second), "Rone", Some(2)), "by id, though another has the name");
        assert!(own_artist(&served.library, &served.catalogue, &served.userdata, &AccountId::from_raw("me"), None, "Nobody Here").await.unwrap().is_none());
    }

    // ---- F1 (preview 1's fix batch): a record not had says why it has no tracks

    use cratarr_records::{
        app::references::page_read_of, app::references::page_read_settled, app::references::Read, app::references::Said,
        app::references::TestState,
    };
    use cratarr_store::{app::switches::DISCOGS, app::switches::MUSICBRAINZ, app::switches::set_for_tests};
    use crate::app::app_catalogue::testing::open_at;
    use cratarr_playing::app::playing::AlbumView;
    use cratarr_playing::app::playing::RecordPage;
    use cratarr_playing::app::playing::own_artist;
    use cratarr_playing::app::playing::record_page;
    use cratarr_playing::app::playing::source_refs;
    use crate::app::app_catalogue::AppCatalogue;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueReferences, CatalogueTracklists, CatalogueForgetting};

    /// A record not had's page as `record_view` answers it at `now`, its list asked for through `read`.
    async fn opened<R, F>(cat: &Arc<Catalogue>, record: i64, now: i64, read: R) -> AlbumView
    where
        R: Fn(Ref) -> F + Send + Sync + 'static,
        F: std::future::Future<Output = Result<Option<Read>>> + Send + 'static,
    {
        match open_at(cat, record, now, read).await.unwrap() {
            Some(RecordPage::NotHad(v)) => *v,
            _ => panic!("al-{record} is no page of a record not had"),
        }
    }

    /// A reader that keeps what it is asked and answers `answer`.
    fn asking(asked: &Arc<std::sync::Mutex<Vec<String>>>, answer: fn() -> Result<Option<Read>>) -> impl Fn(Ref) -> std::future::Ready<Result<Option<Read>>> + Clone + Send + Sync + 'static {
        let asked = asked.clone();
        move |r: Ref| {
            asked.lock().unwrap().push(format!("{}:{}", r.source, r.kind));
            std::future::ready(answer())
        }
    }

    fn off(source: &'static str) -> Said {
        Said { source, said: "off", until: None }
    }

    /// F1.1: a record not had every source of whose references is switched off says so at once, as the page reads it: no rows, not
    /// looking, MusicBrainz and Discogs said off, nothing asked and no read kept for it (one switched on is read at once). Never
    /// Bandcamp named: it has no page. F1.4: one with no reference, or only an AcoustID one, says it has none to read one from.
    #[tokio::test]
    async fn a_record_whose_sources_are_switched_off_says_so_at_once() {
        let state = TestState::set().await;
        set_for_tests(state.held(), MUSICBRAINZ, false);
        set_for_tests(state.held(), DISCOGS, false);
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let record = cat.record_for_tests("Answered", 0);
        for r in [Ref::new("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000514"), Ref::new("discogs", "master", "4001")] {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &r, "link")).unwrap());
        }
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let t = cratarr_core::app::moment::now_secs();
        let v = opened(&cat, record, t, asking(&asked, || Ok(None))).await;
        assert!(v.rows.is_empty() && !v.more.looking, "said at once, not being read");
        assert_eq!(v.more.no_list, Some(vec![off("musicbrainz"), off("discogs")]));
        assert!(asked.lock().unwrap().is_empty(), "nothing asked");
        assert_eq!(page_read_of(&cat, record), None, "no read kept for it");
        let shown = serde_json::to_value(&v).unwrap();
        assert_eq!(shown["no_list"], serde_json::json!([{ "source": "musicbrainz", "said": "off" }, { "source": "discogs", "said": "off" }]), "{shown}");
        assert!(shown.get("looking").is_none() && shown.get("reading").is_none(), "{shown}");
        // F1.4: no reference to read one from.
        let bare = cat.record_for_tests("Quiet Lanes", 0);
        let heard = cat.record_for_tests("Lamplight", 0);
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(heard), &Ref::new("acoustid", "track", "00000000-0000-4000-8000-000000000515"), "link")).unwrap();
        for record in [bare, heard] {
            let v = opened(&cat, record, t, asking(&asked, || Ok(None))).await;
            assert_eq!((v.rows.len(), v.more.looking, v.more.no_list.clone()), (0, false, Some(Vec::new())), "{record}");
            assert_eq!(serde_json::to_value(&v).unwrap()["no_list"], serde_json::json!([]));
        }
        assert!(asked.lock().unwrap().is_empty(), "nothing asked");
    }

    /// F1.7 (kind 3, a pin): a list kept another way after a read came to none (Soulseek's `tracklist`, Search now): the next open shows
    /// its rows, never the old reason beside them, and reads nothing.
    #[tokio::test]
    async fn a_list_kept_since_shows_its_rows_not_the_old_reason() {
        let _state = TestState::set().await;
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let record = cat.record_for_tests("Answered", 0);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &Ref::new("musicbrainz", "release", "r17"), "link")).unwrap());
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let away = asking(&asked, || Err(anyhow::anyhow!("MusicBrainz answered 503 Service Unavailable")));
        let t = cratarr_core::app::moment::now_secs();
        assert!(opened(&cat, record, t, away.clone()).await.more.looking);
        page_read_settled(&cat, record).await;
        assert!(!opened(&cat, record, t + 60, away.clone()).await.more.looking, "its read came to nothing");
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, record, "musicbrainz", &[track(1, "Lamplight"), track(2, "Morning")])).unwrap();
        let v = opened(&cat, record, t + 180, away.clone()).await;
        assert_eq!((v.rows.len(), v.more.looking, v.more.no_list.clone()), (2, false, None), "the rows, not the old reason");
        assert_eq!(page(&cat, record).rows.len(), 2);
        assert_eq!(asked.lock().unwrap().len(), 1, "nothing read again");
    }

    // ---- F7 (preview 1's fix batch): About says where a record comes from

    /// F7.1: a record's About names where it comes from (`sources`). A record not had (a MusicBrainz release group, a Bandcamp page)
    /// names both in the design's order while its list is read, none marked; once its page read the same list from both, both are
    /// marked as giving its tracks (TRL-3). An album had (a MusicBrainz release) names its release, none marked:
    /// its rows are its files; its AcoustID reference is not named. A record with no reference names none, and its answer has no
    /// `sources`. Never an address the guard for outside hosts refuses (a page off Bandcamp's hosts, a name and key in it), a query
    /// (a token), an id that is no id, or a reference of another kind (a recording).
    #[tokio::test]
    async fn a_records_about_says_where_it_comes_from() {
        let _state = TestState::set().await;
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let (group, page_bc) = ("00000000-0000-4000-8000-000000000701", "https://kitetheory.bandcamp.com/album/answered");
        let record = cat.record_for_tests("Answered", 0);
        for r in [Ref::new("musicbrainz", "release-group", group), Ref::new("bandcamp", "album", page_bc)] {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &r, "link")).unwrap());
        }
        let named = |c: &Catalogue, r: i64| source_refs(c, r, false).unwrap().into_iter().map(|s| (s.source, s.kind, s.url, s.tracks)).collect::<Vec<_>>();
        let group_page = format!("https://musicbrainz.org/release-group/{group}");
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        // RV9: the sources are the entity's, read from the catalogue, so the read is held at a gate while they are named: none
        // marked while its list is being read.
        let gate = Arc::new(tokio::sync::Semaphore::new(0));
        let reads = {
            let (asked, gate) = (asked.clone(), gate.clone());
            move |r: Ref| {
                asked.lock().unwrap().push(format!("{}:{}", r.source, r.kind));
                let gate = gate.clone();
                async move {
                    let _open = gate.acquire().await;
                    Ok::<Option<Read>, anyhow::Error>(Some((vec![track(1, "Lamplight"), track(2, "Morning")], None, Default::default())))
                }
            }
        };
        let t = cratarr_core::app::moment::now_secs();
        let first = opened(&cat, record, t, reads.clone()).await;
        assert!(first.more.looking, "its list being read");
        assert_eq!(named(&cat, record), [("musicbrainz", "release-group", group_page.clone(), false), ("bandcamp", "album", page_bc.to_string(), false)], "both, none marked yet");
        gate.add_permits(1);
        page_read_settled(&cat, record).await;
        let read = opened(&cat, record, t + 1, reads).await;
        assert_eq!(read.rows.len(), 2, "its list, read from MusicBrainz");
        assert_eq!(named(&cat, record), [("musicbrainz", "release-group", group_page.clone(), true), ("bandcamp", "album", page_bc.to_string(), true)]);
        // VR1, changed by design: every source with a reference is read, each once a round (decision 0105 rule 1).
        assert_eq!(*asked.lock().unwrap(), ["musicbrainz:release-group", "bandcamp:album"], "every source read, MusicBrainz first");
        assert_eq!(
            serde_json::to_value(source_refs(&cat, record, false).unwrap()).unwrap(),
            serde_json::json!([{ "source": "musicbrainz", "kind": "release-group", "url": group_page, "tracks": true }, { "source": "bandcamp", "kind": "album", "url": page_bc, "tracks": true }])
        );
        // An album had: its release, nothing marked; its AcoustID reference not named.
        let owned = cat.record_for_tests("Tide Tables", 2);
        let release = "00000000-0000-4000-8000-000000000702";
        for r in [Ref::new("musicbrainz", "release", release), Ref::new("acoustid", "track", "00000000-0000-4000-8000-000000000703")] {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(owned), &r, "files")).unwrap());
        }
        assert_eq!(
            serde_json::to_value(source_refs(&cat, owned, true).unwrap()).unwrap(),
            serde_json::json!([{ "source": "musicbrainz", "kind": "release", "url": format!("https://musicbrainz.org/release/{release}") }])
        );
        // No reference: none, and no `sources` in its answer.
        let bare = cat.record_for_tests("Quiet Lanes", 0);
        assert!(source_refs(&cat, bare, true).unwrap().is_empty());
        // Never an address the guard refuses, a query, a name and key, an id that is none, a recording; a master by its number.
        let odd = cat.record_for_tests("Night Walks", 0);
        for r in [
            Ref::new("bandcamp", "album", "https://music.example.org/album/night-walks"),
            Ref::new("bandcamp", "album", "https://user:key@kitetheory.bandcamp.com/album/night-walks-live"),
            Ref::new("bandcamp", "album", "https://kitetheory.bandcamp.com/album/night-walks?token=secret"),
            Ref::new("musicbrainz", "release-group", "not-an-id/../x?key=secret"),
            Ref::new("musicbrainz", "recording", "00000000-0000-4000-8000-000000000704"),
            Ref::new("discogs", "master", "4001"),
            Ref::new("discogs", "release", "4002?token=secret"),
            Ref::new("discogs", "release", "r4003"),
        ] {
            cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(odd), &r, "link")).unwrap();
        }
        let shown = named(&cat, odd);
        assert_eq!(
            shown,
            [("discogs", "master", "https://www.discogs.com/master/4001".to_string(), false), ("bandcamp", "album", "https://kitetheory.bandcamp.com/album/night-walks".to_string(), false)]
        );
        for (source, _, url, _) in shown {
            let u = reqwest::Url::parse(&url).unwrap();
            let guard = if source == "bandcamp" { cratarr_core::app::reach::Purpose::BandcampPages } else { cratarr_core::app::reach::Purpose::Metadata };
            assert!(guard.allows(&u) && u.query().is_none() && u.username().is_empty() && u.password().is_none(), "{url}");
        }
    }

    /// TRL-3: a list that is not the files' names its sources, every agreeing one. A record not had shows MusicBrainz's list and
    /// Bandcamp's page has the same: both are marked, Discogs' longer one is not. A record had shows its files, none marked, until
    /// an administrator picks a list: then the pick's source and each that agrees with it.
    #[test]
    fn every_source_agreeing_with_the_list_shown_is_marked() {
        use cratarr_domain::facts::Reference;
        let cat = Catalogue::open(None).unwrap();
        let record = cat.record_for_tests("Answered", 0);
        let [mb, dc, bc] = [
            ("musicbrainz", "release", "00000000-0000-4000-8000-000000000711"),
            ("discogs", "release", "2000711"),
            ("bandcamp", "album", "https://kitetheory.bandcamp.com/album/answered"),
        ];
        let two = [track(1, "Lamplight"), track(2, "Morning")];
        let longer = [track(1, "Lamplight"), track(2, "Morning"), track(3, "Night Walks")];
        for ((source, kind, value), list) in [(mb, &two[..]), (dc, &longer[..]), (bc, &two[..])] {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &Ref::new(source, kind, value), "link")).unwrap());
            cat.file().write_blocking(|cat_tx| cat.keep_list(cat_tx, record, &Reference::new(source, kind, value), list, 1)).unwrap();
        }
        let marked = |had: bool| source_refs(&cat, record, had).unwrap().into_iter().filter(|s| s.tracks).map(|s| s.source).collect::<Vec<_>>();
        assert_eq!(marked(false), ["musicbrainz", "bandcamp"], "not had: the list shown, by both");
        assert!(marked(true).is_empty(), "had: its files");
        for (pick, by) in [(dc, vec!["discogs"]), (bc, vec!["musicbrainz", "bandcamp"])] {
            cat.file().write_blocking(|cat_tx| cat.pick_list(cat_tx, record, Some(&Reference::new(pick.0, pick.1, pick.2)))).unwrap();
            assert_eq!(marked(true), by, "had, picked: {pick:?}");
        }
        cat.file().write_blocking(|cat_tx| cat.pick_list(cat_tx, record, None)).unwrap();
        assert!(marked(true).is_empty(), "had, the pick taken back: its files");
    }
}

#[cfg(test)]
mod beyond {
    use cratarr_store::catalogue::Catalogue;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_domain::ids::served as ids;
    use cratarr_records::app::beyond::testing::album;
    use cratarr_records::app::beyond::testing::master;
    use cratarr_records::app::beyond::testing::person;
    use cratarr_records::app::beyond::testing::record;
    use cratarr_search::app::beyond::testing::rows;
    use cratarr_records::app::beyond::testing::{ARTIST_1, GROUP_1, GROUP_2, GROUP_3};
    use cratarr_search::app::beyond::artists;
    use cratarr_search::app::beyond::known;
    use crate::app::app_catalogue::AppCatalogue;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueReferences, CatalogueRecordRows};

    /// C57: an album row names the record that holds its release group or its master, as merged now, and is had by the one had
    /// rule on it; a row of a had album's names that no reference ties to it names none, and is had through its names alone
    /// (Z6: the untagged Lamplight); artists by their MusicBrainz id alone.
    #[test]
    fn a_beyond_row_names_its_record_by_reference_only() {
        let cat = Catalogue::open(None).unwrap();
        let had = record(&cat, "Night Walks", 2, &[("musicbrainz", "release-group", GROUP_1)]);
        let wanted = record(&cat, "Paper Kites", 0, &[("discogs", "master", "3002")]);
        let merged = record(&cat, "Undertow", 0, &[("musicbrainz", "release-group", GROUP_2)]);
        let into = record(&cat, "Undertow (Deluxe)", 0, &[]);
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, merged, into)).unwrap();
        // Had by its names, untagged: Beyond's rows of those names name no record, and are had through their names (Z6).
        record(&cat, "Lamplight", 2, &[]);
        let mb = [album(&GROUP_1.to_uppercase(), "Night Walks", "Kite Theory"), album(GROUP_2, "Undertow", "Kite Theory"), album(GROUP_3, "Lamplight", "Kite Theory")];
        let discogs = [master(3002, "Paper Kites", "Kite Theory"), master(3003, "Lamplight", "Kite Theory")];
        let listed = rows(&cat, &mb, &discogs);
        let named: Vec<(&str, Option<String>, bool)> = listed.iter().map(|r| (r.title.as_str(), r.record.clone(), r.have.expect("read"))).collect();
        assert_eq!(
            named,
            [
                ("Night Walks", Some(ids::record(had)), true),
                ("Undertow", Some(ids::record(into)), false),
                ("Lamplight", None, true),
                ("Paper Kites", Some(ids::record(wanted)), false),
                ("Lamplight", None, true),
            ],
            "by reference alone, merges followed; a name alone is no record, and had through its names"
        );
        // An artist by their MusicBrainz id: had where the library has albums by them; one of the same name with no id is not them.
        let theirs = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        cat.db_for_tests().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", rusqlite::params![had, theirs]).unwrap();
        let people = [person(ARTIST_1, "Kite Theory")];
        assert_eq!(artists(&people, &known(&cat, &[], &[], &people).unwrap())[0].artist, None, "the library's Kite Theory holds no MusicBrainz id");
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::artist(theirs), &Ref::new("musicbrainz", "artist", ARTIST_1), "files")).unwrap();
        let listed = artists(&people, &known(&cat, &[], &[], &people).unwrap());
        assert_eq!((listed[0].artist.clone(), listed[0].have.expect("read")), (Some(ids::artist(theirs)), true));
    }

    /// F11.2 (the owner's word: an outside album never shows beside a record the house has), Beyond: "Night Walks" the house has,
    /// untagged, credited to Kite Theory, an EP by the type set on it (RG1: "Night Walks EP" names an EP alone). MusicBrainz's row of it
    /// and Discogs' "Night Walks EP" are one row, that record's, had;
    /// opened, each is that record, its reference added (how `link`), no live record of the name beside it. A name two had records
    /// share (X8): the row names none, and opened it is a record of its own. Records not had stay as F2.8 has them.
    #[test]
    fn an_outside_album_on_beyond_joins_the_record_the_house_has() {
        use cratarr_records::app::labels::{Opened, open_record};
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let credit = |record: i64| {
            cat.db_for_tests().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", rusqlite::params![record, artist]).unwrap();
            record
        };
        let had = credit(record(&cat, "Night Walks", 2, &[]));
        cat.file().write_blocking(|cat_tx| cat.keep_types(cat_tx, &[(had, "ep".to_string())])).unwrap();
        let shown = rows(&cat, &[album(GROUP_1, "Night Walks", "Kite Theory")], &[master(3001, "Night Walks EP", "Kite Theory")]);
        let named: Vec<(Option<String>, bool, Vec<&str>)> = shown.iter().map(|r| (r.record.clone(), r.have.expect("read"), r.sources.clone())).collect();
        assert_eq!(named, [(Some(ids::record(had)), true, vec!["musicbrainz", "discogs"])], "one row: the record the house has");
        let opened = |o: Opened| cat.record(open_record(&cat, &o).unwrap().expect("opened")).unwrap().unwrap().id;
        assert_eq!(opened(Opened { discogs_master: Some(3001), title: "Night Walks EP".into(), artist: "Kite Theory".into(), ..Opened::default() }), had);
        assert_eq!(opened(Opened { release_group: Some(GROUP_1.into()), title: "Night Walks".into(), artist: "Kite Theory".into(), ..Opened::default() }), had);
        let held: Vec<(String, String)> = cat.references_of(&ids::record(had)).unwrap().into_iter().map(|(r, row)| (r.value, row.how)).collect();
        for value in ["3001", GROUP_1] {
            assert!(held.contains(&(value.to_string(), "link".to_string())), "{value} added: {held:?}");
        }
        let live: i64 = cat.db_for_tests().query_row("SELECT count(*) FROM records WHERE merged_into IS NULL AND retired_at IS NULL AND title LIKE 'Night Walks%'", [], |r| r.get(0)).unwrap();
        assert_eq!(live, 1, "none beside it");
        let orbital = [credit(record(&cat, "Orbital", 2, &[])), credit(record(&cat, "Orbital", 3, &[]))];
        let shown = rows(&cat, &[album(GROUP_2, "Orbital", "Kite Theory")], &[]);
        assert_eq!((shown.len(), shown[0].record.clone()), (1, None), "a name two had records share: a row of its own");
        let own = opened(Opened { release_group: Some(GROUP_2.into()), title: "Orbital".into(), artist: "Kite Theory".into(), ..Opened::default() });
        assert!(!orbital.contains(&own), "opened: a record of its own");
    }
}

#[cfg(test)]
mod cover_cache {
    use std::time::Duration;
    use cratarr_records::app::cover_cache::testing::{PNG, GROUP, record_with, Asks, answering, keep_folder};

    use cratarr_store::catalogue::Catalogue;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_domain::ids::served as ids;
    use std::sync::Arc;
    use cratarr_records::app::cover_cache::Picture;
    use cratarr_records::app::cover_cache::named;
    use cratarr_records::app::cover_cache::of_record_with;
    use crate::app::app_catalogue::AppCatalogue;
    use cratarr_discography::discography_catalogue::CatalogueReferences;

    /// F16.4: a picture answering none, or failing (out of reach), gives way to the next; none kept as "no cover" after a failure (the
    /// next ask fetches again); a kept picture older than a month fetched again, the old one served while that fails; a record merged
    /// since gives the record it is now's pictures; a record had since gives none here (its files' cover is the album route's).
    #[tokio::test]
    async fn a_cover_that_fails_gives_way_to_the_next() {
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let keep = keep_folder("fails");
        let page = "https://kitetheory.bandcamp.com/album/answered";
        let r = record_with(&cat, None, &[("musicbrainz", "release-group", GROUP), ("bandcamp", "album", page)]);
        let asked: Asks = Arc::default();
        let failing = |p: &Picture| if matches!(p, Picture::Group(_)) { Err(anyhow::anyhow!("out of reach")) } else { Ok(Some(PNG.to_vec())) };
        assert!(of_record_with(cat.clone(), &ids::record(r), Some(keep.clone()), answering(&asked, failing)).await.is_some());
        assert_eq!(*asked.lock().unwrap(), [Picture::Group(GROUP.into()), Picture::Bandcamp(page.into())], "the next tried");
        // Nothing gives one, a failure among them: nothing kept, and the next ask asks again.
        let other = record_with(&cat, None, &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000f17")]);
        let asked: Asks = Arc::default();
        assert!(of_record_with(cat.clone(), &ids::record(other), Some(keep.clone()), answering(&asked, |_| Err(anyhow::anyhow!("timed out")))).await.is_none());
        assert!(!keep.join(named(&format!("rec:{other}"))).exists(), "no \"no cover\" kept");
        assert!(of_record_with(cat.clone(), &ids::record(other), Some(keep.clone()), answering(&asked, |_| Ok(Some(PNG.to_vec())))).await.is_some(), "asked again");
        assert_eq!(asked.lock().unwrap().len(), 2);
        // Kept over a month: fetched again; failing, the old one served.
        let file = keep.join(named(&format!("rec:{r}")));
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(31 * 86_400)).unwrap();
        let asked: Asks = Arc::default();
        let old = of_record_with(cat.clone(), &ids::record(r), Some(keep.clone()), answering(&asked, |_| Err(anyhow::anyhow!("away")))).await;
        assert_eq!((old.map(|(b, _)| b), asked.lock().unwrap().len()), (Some(PNG.to_vec()), 2), "asked again, the old one served");
        // Merged since: the record it is now.
        let gone = record_with(&cat, None, &[("bandcamp", "album", "https://kitetheory.bandcamp.com/album/merged")]);
        let now = record_with(&cat, None, &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000f18")]);
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, gone, now)).unwrap();
        let asked: Asks = Arc::default();
        of_record_with(cat.clone(), &ids::record(gone), None, answering(&asked, |_| Ok(None))).await;
        assert!(asked.lock().unwrap().contains(&Picture::Group("00000000-0000-4000-8000-000000000f18".into())), "the record it is now: {:?}", asked.lock().unwrap());
        // Had since: none here, nothing asked.
        let had = cat.record_for_tests("Had", 2);
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(had), &Ref::new("musicbrainz", "release-group", GROUP), "link")).unwrap();
        let asked: Asks = Arc::default();
        assert!(of_record_with(cat.clone(), &ids::record(had), None, answering(&asked, |_| Ok(Some(PNG.to_vec())))).await.is_none());
        assert!(asked.lock().unwrap().is_empty());
        std::fs::remove_dir_all(&keep).ok();
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod discover_testing {
    use cratarr_store::catalogue::Catalogue;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_discography::discography_catalogue::CatalogueReferences;

    /// The record that holds `r`.
    pub fn holder_of(cat: &Catalogue, r: &Ref) -> i64 {
        let held = cat.subject_of(r).unwrap();
        assert_eq!(held.len(), 1, "{r:?} held by {held:?}");
        cratarr_domain::ids::served::record_number(&held[0]).unwrap()
    }
}

#[cfg(test)]
mod discover_missing_tests {
    use cratarr_domain::ids::ArtistId;
    use std::sync::Arc;
    use std::time::Duration;
    use cratarr_discover::app::discover::ArtistAsked;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_discover::app::discover::ArtistList;
    use cratarr_discover::app::discover::ListRead;
    use cratarr_discover::app::discover::missing_reading_told;
    use cratarr_discography::discography_catalogue::CatalogueArtists;

    /// MusicBrainz, with no list of them, answering only once the test says it has looked: its read runs still at the look.
    struct Answering(Arc<tokio::sync::Notify>);

    impl ArtistList for Answering {
        fn source(&self) -> &'static str {
            "musicbrainz"
        }

        fn read<'a>(&'a self, _: &'a ArtistAsked, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, ListRead> {
            Box::pin(async {
                self.0.notified().await;
                Ok(None)
            })
        }
    }

    /// G2 (e) (SCENARIOS-S3 G2c: a Drop holds its server, set where it is made): an artist's list read begun for server A, ending on
    /// another thread (a worker's), is told to A's pages, whatever server the test's own thread names (B) or that thread knows. RED
    /// before: its end looked the server up through the process-wide locator, and the worker found none, or another.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn g2_e_a_list_reads_end_is_told_to_the_server_it_was_begun_for() {
        let _state = cratarr_records::app::references::TestState::set().await;
        let a = crate::app::app_serve::with_catalogue_for_tests(Arc::new(Catalogue::open(None).unwrap()));
        let _b = crate::app::app_serve::with_catalogue_for_tests(Arc::new(Catalogue::open(None).unwrap()));
        let artist = { let cat = a.catalogue(); cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")) }.unwrap();
        let mut told = a.library.changes().subscribe_artists();
        let looked = Arc::new(tokio::sync::Notify::new());
        let sources: Vec<Arc<dyn ArtistList>> = vec![Arc::new(Answering(looked.clone()))];
        assert!(missing_reading_told(&a.catalogue, &a.userdata, &crate::app::discography_db::testing::of(&a), ArtistId::from_raw(artist), &sources, cratarr_core::app::moment::now_secs(), cratarr_outside::app::outside::By::for_tests()).await.unwrap().read.looking, "its read begun");
        looked.notify_one();
        let (id, by) = (cratarr_domain::ids::served::artist(artist), std::time::Instant::now() + Duration::from_secs(5));
        loop {
            while let Ok(c) = told.try_recv() {
                if c.ids.iter().any(|i| i.id == id) {
                    return;
                }
            }
            assert!(std::time::Instant::now() < by, "A's pages never told its read's end");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

#[cfg(test)]
mod discover_discogs_own_tests {
    use cratarr_domain::ids::ArtistId;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_discography::discography_catalogue::records::Listing;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_discover::app::discover::testing::kept;
    use cratarr_records::app::discover::testing::listed;
    use cratarr_discover::app::discover::testing::titles;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueArtistLists, CatalogueCredits, CatalogueReferences};
    use crate::app::app_catalogue::AppCatalogue;

    /// A1.1.5: records an earlier Discogs read made, credited `listing` to Kite Theory, holding Discogs references alone (an untyped
    /// master, a "CD, Comp" release), and one of that kind bob asked for: read again, the two lose the list's credit and leave the page;
    /// bob's keeps it (a request keeps a record); one this read did not see keeps its credit.
    #[test]
    fn records_a_discogs_list_no_longer_keeps_leave_its_page() {
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let made = |title: &str, r: (&str, &str)| {
            let row = Listing { title: title.into(), artist: "Kite Theory".into(), kind: Some("album".into()), refs: vec![Ref::new("discogs", r.0, r.1)], ..Listing::default() };
            cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[row], "link")).unwrap()[0]
        };
        let untyped = made("Untyped", ("master", "5000301"));
        let comp = made("Best Of", ("release", "3600401"));
        let asked = made("Asked For", ("release", "3600402"));
        let unseen = made("Not Seen", ("release", "3600403"));
        // Never un-credited: one linked by hand, one another record was merged into.
        let linked = made("Linked", ("release", "3600404"));
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(linked), &Ref::new("discogs", "release", "3600404"), "hand")).unwrap();
        let into = made("Merged Into", ("release", "3600405"));
        let copy = made("Merged Copy", ("release", "3600406"));
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, copy, into)).unwrap();
        let protected: std::collections::BTreeSet<i64> = [asked].into();
        let comp_row = |id: u64, title: &str| listed(id, false, title, Some("CD, Comp"));
        kept(&cat, artist, &[listed(5000301, true, "Untyped", None), comp_row(3600401, "Best Of"), comp_row(3600402, "Asked For"), comp_row(3600404, "Linked"), comp_row(3600405, "Merged Into")], &protected);
        let left = titles(&cat, artist);
        assert_eq!(left, ["Asked For", "Linked", "Merged Into", "Not Seen"], "the two leave their page; the requested, the hand-linked, the merged and the unseen stay");
        assert!(cat.record_artists(untyped).unwrap().is_empty() && cat.record_artists(comp).unwrap().is_empty());
        assert_eq!(cat.record_artists(unseen).unwrap(), [artist]);
        assert_eq!((cat.record_artists(linked).unwrap(), cat.record_artists(into).unwrap()), (vec![artist], vec![artist]));
    }
}

#[cfg(test)]
mod discover_tests {
    use cratarr_domain::ids::AccountId;
    use std::collections::HashSet;
    use cratarr_discover::app::discover::testing::c;
    use cratarr_discover::app::discover::ARTIST_ANSWER;
    use cratarr_discover::app::discover::Candidate;
    use cratarr_discover::app::discover::Everywhere;
    use cratarr_discover::app::discover::excluded_everywhere;
    use cratarr_discover::app::discover::one_list;
    use cratarr_crates::app::crates_data::CratesData;
    use cratarr_discover::discover_data::DiscoverData;
    use cratarr_listening::app::listening_data::UserDataLeftOut;

    #[test]
    fn an_artist_excluded_everywhere_is_suggested_by_no_credit_and_not_interested_stays_discovers() {
        // Decision 0083: the everywhere list reaches Discover; Discover's own Not interested in an artist stays Discover's alone,
        // and is no exclusion everywhere. Since 3a-3 (NAMES.17, F54.4 (3); changed by design): a suggestion is a Listed artist, its
        // line one name, judged to an artist here (MATCH.5) and matched by its id; an entry naming no artist here matches it by
        // name; never a cut of its line ("Air feat. Beck" is no Beck's).
        let ud = cratarr_store::userdata::UserData::open(None).unwrap();
        ud.file().write_blocking(|ud_tx| ud.exclude_artist(ud_tx, &AccountId::from_raw("me"), &cratarr_rules::excluded_artists::key("Beck"), "Beck")).unwrap();
        ud.file().write_blocking(|ud_tx| ud.answer_discover(ud_tx, &AccountId::from_raw("me"), "artist:bonobo", "bonobo", ARTIST_ANSWER)).unwrap();
        let (answered, no_artists) = ud.discover_answered(&AccountId::from_raw("me")).unwrap();
        let everywhere = Everywhere { out: ud.excluded_artists(&AccountId::from_raw("me")).unwrap(), here: Vec::new(), groups: HashSet::new() };
        assert_eq!(everywhere.out, HashSet::from(["beck".to_string()]), "Not interested is not everywhere");
        assert!(no_artists.contains("bonobo") && !no_artists.contains("beck"), "nor is everywhere Discover's Not interested");
        let mut list = one_list(
            vec![
                c("Odelay", "Beck", Some("rg-1"), "lastfm", "w", 1.0),
                c("Together", "Air feat. Beck", Some("rg-2"), "lastfm", "w", 1.0),
                c("Black Sands", "Bonobo", Some("rg-3"), "lastfm", "w", 1.0),
                c("Moon Safari", "Air", Some("rg-4"), "lastfm", "w", 1.0),
            ],
            &|_: &Candidate| false,
            &HashSet::new(),
            &answered,
            &no_artists,
        );
        let all = list.clone();
        list.retain(|s| !excluded_everywhere(s, &everywhere));
        assert_eq!(list.iter().map(|s| s.album.as_str()).collect::<Vec<_>>(), ["Moon Safari", "Together"], "Beck's own left out; a line is one name");
        assert!(ud.excluded_artists(&AccountId::from_raw("you")).unwrap().is_empty(), "each account its own");
        // An entry by id: the suggestion judged to the artist here by one sure name, never one of namesakes (X8).
        use cratarr_domain::identity::Here;
        let here = vec![
            Here { id: 7, name: "Air".into(), refs: Vec::new() },
            Here { id: 8, name: "Bonobo".into(), refs: Vec::new() },
            Here { id: 9, name: "Bonobo".into(), refs: Vec::new() },
        ];
        let by_id = Everywhere { out: HashSet::from(["ar-7".to_string(), "ar-8".to_string()]), here, groups: HashSet::new() };
        let left: Vec<&str> = all.iter().filter(|s| !excluded_everywhere(s, &by_id)).map(|s| s.album.as_str()).collect();
        assert!(!left.contains(&"Moon Safari") && left.contains(&"Odelay"), "Air's left out by its id: {left:?}");
    }
}

#[cfg(test)]
mod app_labels {
    use cratarr_store::catalogue::Catalogue;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_domain::ids::served as ids;
    use cratarr_records::app::labels::testing::{GROUP_1, GROUP_2};
    use cratarr_records::app::labels::Opened;
    use cratarr_records::app::labels::open_record;
    use cratarr_discography::discography_catalogue::CatalogueReferences;
    use crate::app::app_catalogue::AppCatalogue;

    /// C56: a row opened twice is one record, by its reference: a record of the same names with another reference is not it, and one
    /// merged into another answers that one. Never by its names alone; seen as it is made.
    #[test]
    fn opening_a_row_makes_its_record_once_by_reference() {
        let cat = Catalogue::open(None).unwrap();
        let namesake = cat.record_for_tests("Night Walks", 0);
        cat.db_for_tests().execute("UPDATE records SET artist = 'Kite Theory' WHERE id = ?1", [namesake]).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(namesake), &Ref::new("musicbrainz", "release-group", GROUP_2), "link")).unwrap();
        let opened = Opened { release_group: Some(GROUP_1.to_uppercase()), title: "Night Walks".into(), artist: "Kite Theory".into(), year: Some(2020), ..Opened::default() };
        let first = open_record(&cat, &opened).unwrap().expect("made");
        assert_ne!(first, namesake, "a record of its names with another reference is another");
        assert_eq!(open_record(&cat, &opened).unwrap(), Some(first), "opened again: the same record");
        let group = Ref::new("musicbrainz", "release-group", GROUP_1);
        assert!(cat.references_of(&ids::record(first)).unwrap().iter().any(|(r, _)| *r == group), "by its reference, as MusicBrainz writes it");
        let seen: Option<i64> = cat.db_for_tests().query_row("SELECT seen_at FROM records WHERE id = ?1", [first], |r| r.get(0)).unwrap();
        assert!(seen.is_some(), "seen as it is made: RT01's rules from then on");
        // Merged into another (G3): its reference answers that one.
        let deluxe = Opened { discogs_master: Some(3001), title: "Night Walks (Deluxe)".into(), artist: "Kite Theory".into(), ..Opened::default() };
        let deluxe = open_record(&cat, &deluxe).unwrap().expect("made");
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, first, deluxe)).unwrap();
        assert_eq!(open_record(&cat, &opened).unwrap(), Some(deluxe), "as merged now");
        // Never by its names alone.
        let named = Opened { title: "Night Walks".into(), artist: "Kite Theory".into(), ..Opened::default() };
        assert_eq!(open_record(&cat, &named).unwrap(), None);
        assert_eq!(open_record(&cat, &Opened { release_group: Some("not an id".into()), ..named }).unwrap(), None);
        let made: i64 = cat.db_for_tests().query_row("SELECT count(*) FROM records", [], |r| r.get(0)).unwrap();
        assert_eq!(made, 3, "nothing made by names");
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod requests_testing {
    // Shared with the tests of the crates above (test-utils), and with this crate's: the helpers only its own tests
    // call are idle there.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]
    use crate::app::app_base::own_stores;
    use cratarr_domain::ids::AccountId;
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::sync::Mutex;
    use anyhow::Result;
    use cratarr_fetchers::lidarr::Progress;
    use cratarr_base::ports::Fetcher;
    use cratarr_served::serve::Serve;
    use cratarr_domain::serve::users::Permissions;
    use cratarr_store::userdata::parts::requests::Request;
    use cratarr_base::app::albums_base::WantCopy;
    use cratarr_discography::discography_catalogue::records::record_of_album;
    use cratarr_base::app::requests_base::RequestState;
    use cratarr_requests::app::requests_data::UserDataRequests;
    use cratarr_domain::app::requests::APPROVED;
    use cratarr_requests::app::requests::House;
    use cratarr_requests::app::requests::OPEN;
    use cratarr_requests::app::requests::RecordOf;
    use cratarr_requests::app::requests::STOPPED_ON_ARRIVAL;
    use cratarr_requests::app::requests::Story;
    use cratarr_requests::app::requests::named;
    use cratarr_requests::app::requests::story_with;
    use cratarr_requests::app::requests::views;
    use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueFiles, CatalogueMoves};
    use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
    use cratarr_discography::discography_catalogue::CatalogueReferences;

    /// Lidarr as the scenarios' `Strict` fake: made with what it expects, it records what it is asked, and a call it does not expect
    /// is a violation, answered "not expected" (each test ends asserting there are none). `want` takes only the release groups
    /// listed, in their order, each once, and never one with no group; `cancel` only the groups listed; `fail_grab` never (T9 decides
    /// grabs, and nothing here should); `statuses` answers from its map (AL03.2: `Looking`, monitored with nothing grabbed, or
    /// `Fetching`, in its queue), knowing of nothing else.
    #[derive(Default)]
    pub struct Strict {
        wants: Vec<String>,
        cancels: Vec<String>,
        statuses: HashMap<String, Progress>,
        /// Asked how far it is, it doesn't answer.
        away: bool,
        wanted: Mutex<Vec<String>>,
        cancelled: Mutex<Vec<String>>,
        violations: Mutex<Vec<String>>,
    }

    impl Strict {
        pub fn expecting_nothing() -> Self {
            Self::default()
        }

        pub fn expecting_wants(groups: &[&str]) -> Self {
            Strict { wants: groups.iter().map(|g| g.to_string()).collect(), ..Self::default() }
        }

        /// Expecting to be told to stop by these groups too, each once.
        pub fn and_cancels(self, groups: &[String]) -> Self {
            Strict { cancels: groups.to_vec(), ..self }
        }

        /// Saying how far it is with these groups.
        pub(crate) fn with_statuses(self, statuses: &[(&str, Progress)]) -> Self {
            Strict { statuses: statuses.iter().map(|(g, p)| (g.to_string(), p.clone())).collect(), ..self }
        }

        /// Not answering when asked how far it is.
        pub(crate) fn away() -> Self {
            Strict { away: true, ..Self::default() }
        }

        pub fn wanted(&self) -> Vec<String> {
            self.wanted.lock().unwrap().clone()
        }

        pub(crate) fn cancelled(&self) -> Vec<String> {
            self.cancelled.lock().unwrap().clone()
        }

        pub fn violations(&self) -> Vec<String> {
            self.violations.lock().unwrap().clone()
        }

        fn refused<'a, T: Send + 'a>(&'a self, what: String) -> cratarr_core::source::Fut<'a, T> {
            self.violations.lock().unwrap().push(what);
            Box::pin(async { Err(anyhow::anyhow!("not expected")) })
        }
    }

    impl Fetcher for Strict {
        fn want<'a>(&'a self, release_group: Option<&'a str>, artist: &'a str, _: &'a [String], album: &'a str) -> cratarr_core::source::Fut<'a, cratarr_fetchers::lidarr::Handed> {
            let Some(group) = release_group else { return self.refused(format!("want with no group: {artist} - {album}")) };
            let mut wanted = self.wanted.lock().unwrap();
            if self.wants.get(wanted.len()).map(String::as_str) != Some(group) {
                drop(wanted);
                return self.refused(format!("want {group}"));
            }
            wanted.push(group.to_string());
            let group = group.to_string();
            Box::pin(async move { Ok(cratarr_fetchers::lidarr::Handed { said: "Lidarr is looking for it".into(), release_group: group }) })
        }

        fn statuses<'a>(&'a self, groups: &'a [String]) -> cratarr_core::source::Fut<'a, HashMap<String, Progress>> {
            if self.away {
                return Box::pin(async { Err(anyhow::anyhow!("error sending request for url (http://lidarr.test:8686/api/v1/queue)")) });
            }
            let known: HashMap<String, Progress> = groups.iter().filter_map(|g| Some((g.clone(), self.statuses.get(g)?.clone()))).collect();
            Box::pin(async move { Ok(known) })
        }

        fn cancel<'a>(&'a self, release_group: &'a str) -> cratarr_core::source::Fut<'a, ()> {
            let mut cancelled = self.cancelled.lock().unwrap();
            if !self.cancels.iter().any(|g| g == release_group) || cancelled.iter().any(|g| g == release_group) {
                drop(cancelled);
                return self.refused(format!("cancel {release_group}"));
            }
            cancelled.push(release_group.to_string());
            Box::pin(async { Ok(()) })
        }

        fn fail_grab<'a>(&'a self, release_group: &'a str, folder: &'a str) -> cratarr_core::source::Fut<'a, cratarr_fetchers::lidarr::Imported> {
            self.refused(format!("fail_grab {release_group} {folder}"))
        }
    }

    /// The house's copy as the tests make it (C52, T5's `App::copy_for`): each ask recorded; for an account given its own music's
    /// catalogue folder, the copy's rows written as Copy to writes them (`copy_rows`), each file of `from` (folder and place) into
    /// theirs at the same place, sharing blocks as the sharing stand-in says (`shares`: btrfs; ext4 where not); asked for a copy that
    /// shares alone (below the floor, AL03.1) where it would not, none made. Asked for one who holds the copy already, or has no own
    /// music: nothing to copy.
    pub struct Copies {
        cat: Option<Arc<cratarr_store::catalogue::Catalogue>>,
        from: Vec<(i64, String)>,
        own: HashMap<String, i64>,
        shares: bool,
        asked: Mutex<Vec<(String, i64)>>,
        /// The account each copy was asked as (A4); none, Cratarr's own.
        acted: Mutex<Vec<Option<String>>>,
    }

    impl Copies {
        pub fn none() -> Self {
            Copies { cat: None, from: Vec::new(), own: HashMap::new(), shares: false, asked: Mutex::default(), acted: Mutex::default() }
        }

        pub(crate) fn of(cat: &Arc<cratarr_store::catalogue::Catalogue>, from: &[(i64, String)], own: &[(&str, i64)], shares: bool) -> Self {
            Copies { cat: Some(cat.clone()), from: from.to_vec(), own: own.iter().map(|(a, f)| (a.to_string(), *f)).collect(), shares, asked: Mutex::default(), acted: Mutex::default() }
        }

        pub(crate) fn asked(&self) -> Vec<(String, i64)> {
            self.asked.lock().unwrap().clone()
        }

        pub(crate) fn acted(&self) -> Vec<Option<String>> {
            self.acted.lock().unwrap().clone()
        }
    }

    impl House for Copies {
        #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
        fn copy_into_own<'a>(&'a self, account: &'a str, record: i64, sharing: bool, acting: &'a cratarr_domain::serve::who::Acting) -> std::pin::Pin<Box<dyn std::future::Future<Output = WantCopy> + Send + 'a>> {
            self.asked.lock().unwrap().push((account.to_string(), record));
            self.acted.lock().unwrap().push(acting.account().map(ToString::to_string));
            let made = match (&self.cat, self.own.get(account)) {
                (Some(cat), Some(&to)) if !self.from.iter().any(|(_, rel)| cat.has_row(cratarr_domain::ids::FolderKey::of_row(to), rel)) && sharing && !self.shares => WantCopy::NoSpace,
                (Some(cat), Some(&to)) if !self.from.iter().any(|(_, rel)| cat.has_row(cratarr_domain::ids::FolderKey::of_row(to), rel)) => {
                    let pairs: Vec<((i64, String), (i64, String), bool)> = self.from.iter().map(|(f, rel)| ((*f, rel.clone()), (to, rel.clone()), self.shares)).collect();
                    match cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &pairs)) {
                        Ok(_) => WantCopy::Made,
                        Err(e) => WantCopy::Failed(format!("{e:#}")),
                    }
                }
                _ => WantCopy::Nothing,
            };
            Box::pin(async move { made })
        }
    }

    /// AL02's accounts on `serve`, production's shape (every user with Request records, none with a yes of their own): root, an
    /// administrator; ann, bob and eve, users; dee, a user without Request records.
    pub fn with_accounts(serve: &Serve) {
        for (name, admin) in [("root", true), ("ann", false), ("bob", false), ("eve", false), ("dee", false)] {
            serve.accounts.users.create(name, "pw", admin).unwrap();
        }
        assert!(serve.accounts.users.set_permissions("dee", Permissions { request: false, ..Permissions::default() }).unwrap());
    }

    /// `f` as `user` asks it, signed in (`admin`: as an administrator).
    pub async fn acting<F: std::future::Future>(user: &str, admin: bool, f: F) -> F::Output {
        // Who acts is handed to each call (A2: `Acting::Account` for `user`, `admin`); the scope only says whose the test is.
        let _ = (user, admin);
        f.await
    }

    /// A record not had, of the release group `group`: a Want's.
    pub fn not_had(serve: &Serve, title: &str, group: &str) -> i64 {
        record_of_album(serve.catalogue(), Some(group), "Glass Harbour", title, None, None).unwrap()
    }

    // RQ01 (preview 1's fix batch): a request's story, its route's half (SCENARIOS-P1-FIX's RQ01.3, RQ01.6). The scenarios' alice is
    // room_shape's ann here, whose own music it holds.

    /// A catalogue folder's library named by the folder's last part, as Cratarr's own server names one given no name of its own.
    pub fn last_part(serve: &Serve) -> impl Fn(cratarr_domain::ids::FolderKey) -> String + Sync + '_ {
        move |folder| serve.catalogue().folders().get(folder).and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// Request `id`'s story as `who` reads it, signed in (`admin`: as an administrator), Lidarr as `f`.
    pub async fn told(sk: &cratarr_requests::app::soulseek::Soulseek, serve: &Serve, f: Option<&dyn Fetcher>, who: &str, admin: bool, id: i64) -> Story {
        let named = last_part(serve);
        acting(who, admin, story_with(sk, &own_stores(&serve), f, &AccountId::from_raw(who) /* I2: requests next */, id, &named, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw(who), admin: admin, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap().unwrap_or_else(|| panic!("{who} reads no story of request {id}"))
    }

    /// A log the test reads: what a `fmt` subscriber writes.
    #[derive(Clone, Default)]
    pub struct Logged(pub Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Logged {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Logged {
        pub fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }
    }

    /// A record of `tracks` tracks held by a copy in catalogue folder `folder`, each file `size` bytes, come at `came`, of the
    /// release group `group`: its files' places.
    pub fn held_in(serve: &Serve, title: &str, tracks: usize, group: &str, folder: i64, size: u64, came: i64) -> (i64, Vec<(i64, String)>) {
        let cat = serve.catalogue();
        let record = cat.record_for_tests(title, tracks);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(record), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", group), "files")).unwrap());
        cat.copy_for_tests(record, cratarr_domain::ids::FolderKey::of_row(folder));
        cat.execute_for_tests(&format!("UPDATE files SET size = {size}, came = {came} WHERE folder = {folder} AND rel LIKE 'copy-{record}/%'"));
        (record, places_of(serve, folder, record))
    }

    /// `user`'s approved request of `record`, asked at `at`, by `group`, its line `fetched`: as kept.
    pub fn kept_request(serve: &Serve, user: &str, record: i64, group: &str, at: i64, fetched: &str) -> Request {
        let r = Request {
            id: 0,
            user: AccountId::from_raw(user) /* I2: requests next */,
            album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("{group}-{user}")),
            artist_key: "glass harbour".into(),
            release_group: Some(group.into()),
            album: format!("Record {record}"),
            artist: "Glass Harbour".into(),
            year: None,
            cover: None,
            at,
            status: APPROVED.into(),
            reason: None,
            decided_by: Some(user.into()),
            decided_at: Some(at),
            fetched: Some(fetched.into()),
            record: Some(record),
        };
        Request { id: serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &r)).unwrap(), ..r }
    }

    /// A request as it is kept now.
    pub fn now_of(serve: &Serve, id: i64) -> Request {
        serve.userdata.request(id).unwrap().unwrap()
    }

    /// The places of `record`'s copy in catalogue folder `folder` (`copy_for_tests`' files).
    pub fn places_of(serve: &Serve, folder: i64, record: i64) -> Vec<(i64, String)> {
        let db = serve.catalogue().writer_for_tests();
        let mut st = db.prepare("SELECT rel FROM files WHERE folder = ?1 AND rel LIKE 'copy-' || ?2 || '/%' ORDER BY rel").unwrap();
        let rels: Vec<String> = st.query_map(rusqlite::params![folder, record], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        rels.into_iter().map(|rel| (folder, rel)).collect()
    }

    /// A request's state as the Requests page reads it.
    pub async fn state_of(sk: &cratarr_requests::app::soulseek::Soulseek, serve: &Serve, id: i64) -> RequestState {
        views(sk, &own_stores(&serve), None, vec![now_of(serve, id)]).await.pop().unwrap().state
    }

    /// The groups the first arrival's stop tells Lidarr of (`stop_arrived`) on these rows as they stand: what a strict Lidarr must
    /// expect of a round over 0.16's data.
    pub async fn stops_due(serve: &Serve) -> Vec<String> {
        let approved = serve.userdata.requests(None, Some(APPROVED), OPEN).unwrap();
        let of = named(&serve.library, &serve.catalogue, &approved).await;
        approved
            .iter()
            .zip(&of)
            .filter(|(r, o)| o.as_ref().is_some_and(RecordOf::had) && r.fetched.as_deref().is_some_and(|f| f.contains("Lidarr") && !f.starts_with("Not handed over") && !f.contains(STOPPED_ON_ARRIVAL)))
            .filter_map(|(r, o)| r.release_group.clone().or_else(|| o.as_ref()?.groups.first().cloned()))
            .collect()
    }

    /// A server on a copy of `data_0_18` (FX18) with `more` run on its user data first, and the accounts root, ann and bob; its
    /// folder. The libraries' own rule: `/music` the Music folder.
    pub fn upgraded(tag: &str, more: &str) -> (Arc<Serve>, std::path::PathBuf) {
        let d = std::env::temp_dir().join(format!("cratarr-requests-{tag}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        cratarr_discography::discography_catalogue::records::data_0_18(&d).unwrap();
        rusqlite::Connection::open(d.join("userdata.sqlite")).unwrap().execute_batch(more).unwrap();
        let serve = Serve::open_on(Some(&d), &|_| None, Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(Some(&d.join("catalogue.sqlite")), vec![std::path::PathBuf::from("/music")]).unwrap())).unwrap();
        for (name, admin) in [("root", true), ("ann", false), ("bob", false)] {
            serve.accounts.users.create(name, "pw", admin).unwrap();
        }
        (serve, d)
    }

    /// A fake Lidarr, each answering its wants one way.
    pub enum Answering {
        /// One that never says how far it is (0.18.4: a label page's GET waited ~2.6 and ~4.4 s on production while the marks
        /// were built again, asking Lidarr).
        Silent,
        /// One that can't be reached: its want fails as a refused connection does (reqwest's own error).
        Unreachable,
        /// One that doesn't know the record by its names (K14's typed answer).
        Unknowing,
        /// One that now finds every record it is asked for.
        Finding,
        /// One that answers every want with this status.
        Failing(reqwest::StatusCode),
    }

    impl Fetcher for Answering {
        fn want<'a>(&'a self, _: Option<&'a str>, artist: &'a str, _: &'a [String], album: &'a str) -> cratarr_core::source::Fut<'a, cratarr_fetchers::lidarr::Handed> {
            match self {
                Answering::Silent => Box::pin(async { Err(anyhow::anyhow!("not asked here")) }),
                Answering::Unreachable => Box::pin(async { Err(reqwest::get("http://127.0.0.1:9/").await.expect_err("nothing listens there").into()) }),
                Answering::Unknowing => {
                    let not = cratarr_fetchers::lidarr::NotKnown { album: album.into(), artist: artist.into() };
                    Box::pin(async move { Err(not.into()) })
                }
                Answering::Finding => Box::pin(async { Ok(cratarr_fetchers::lidarr::Handed { said: cratarr_fetchers::lidarr::LOOKING.into(), release_group: "rg-found".into() }) }),
                Answering::Failing(status) => {
                    let status = *status;
                    Box::pin(async move { Err(cratarr_fetchers::lidarr::Answered(status).into()) })
                }
            }
        }

        fn statuses<'a>(&'a self, _: &'a [String]) -> cratarr_core::source::Fut<'a, HashMap<String, Progress>> {
            match self {
                Answering::Silent => Box::pin(std::future::pending()),
                _ => Box::pin(async { Ok(HashMap::new()) }),
            }
        }

        fn cancel<'a>(&'a self, _: &'a str) -> cratarr_core::source::Fut<'a, ()> {
            match self {
                Answering::Silent => Box::pin(async { Err(anyhow::anyhow!("not asked here")) }),
                _ => Box::pin(async { Ok(()) }),
            }
        }

        fn fail_grab<'a>(&'a self, _: &'a str, _: &'a str) -> cratarr_core::source::Fut<'a, cratarr_fetchers::lidarr::Imported> {
            Box::pin(async { Err(anyhow::anyhow!("not asked here")) })
        }
    }

    /// The Lidarr a test hands requests to: what it was asked to want, and to stop wanting; the release group it finds; whether it
    /// is out of reach (the third); its grabs marked failed and its wants, in order (the fourth, U5); and whether it finds no grab to
    /// mark (the fifth).
    #[derive(Default)]
    pub struct Wanting(pub Mutex<Vec<(Option<String>, String, String)>>, pub Mutex<Vec<String>>, pub std::sync::atomic::AtomicBool, pub Mutex<Vec<String>>, pub std::sync::atomic::AtomicBool);

    /// The release group the test Lidarr finds.
    pub const FOUND: &str = "00000000-0000-4000-8000-000000000131";

    impl Fetcher for Wanting {
        fn want<'a>(&'a self, release_group: Option<&'a str>, artist: &'a str, _: &'a [String], album: &'a str) -> cratarr_core::source::Fut<'a, cratarr_fetchers::lidarr::Handed> {
            self.0.lock().unwrap().push((release_group.map(str::to_string), artist.to_string(), album.to_string()));
            self.3.lock().unwrap().push("want".into());
            Box::pin(async { Ok(cratarr_fetchers::lidarr::Handed { said: "Lidarr added it and is looking for it".into(), release_group: FOUND.into() }) })
        }

        fn statuses<'a>(&'a self, _: &'a [String]) -> cratarr_core::source::Fut<'a, HashMap<String, Progress>> {
            Box::pin(async { Ok(HashMap::new()) })
        }

        fn cancel<'a>(&'a self, release_group: &'a str) -> cratarr_core::source::Fut<'a, ()> {
            if self.2.load(std::sync::atomic::Ordering::SeqCst) {
                return Box::pin(async { Err(anyhow::anyhow!("Lidarr could not be reached")) });
            }
            self.1.lock().unwrap().push(release_group.to_string());
            Box::pin(async { Ok(()) })
        }

        fn fail_grab<'a>(&'a self, release_group: &'a str, _: &'a str) -> cratarr_core::source::Fut<'a, cratarr_fetchers::lidarr::Imported> {
            self.3.lock().unwrap().push(format!("failed {release_group}"));
            let found = if self.4.load(std::sync::atomic::Ordering::SeqCst) { cratarr_fetchers::lidarr::Imported::Not } else { cratarr_fetchers::lidarr::Imported::Failed };
            Box::pin(async move { Ok(found) })
        }
    }

    /// The house's copy as a script answers it, one answer an ask (none left: a copy made), each ask recorded.
    pub struct Answers {
        pub answers: Mutex<std::collections::VecDeque<WantCopy>>,
        pub asked: Mutex<Vec<(String, i64)>>,
    }

    impl Answers {
        pub fn of(answers: Vec<WantCopy>) -> Self {
            Answers { answers: Mutex::new(answers.into()), asked: Mutex::default() }
        }
    }

    impl House for Answers {
        fn copy_into_own<'a>(&'a self, account: &'a str, record: i64, _sharing: bool, _acting: &'a cratarr_domain::serve::who::Acting) -> std::pin::Pin<Box<dyn std::future::Future<Output = WantCopy> + Send + 'a>> {
            self.asked.lock().unwrap().push((account.to_string(), record));
            let answer = self.answers.lock().unwrap().pop_front().unwrap_or(WantCopy::Made);
            Box::pin(async move { answer })
        }
    }
}

#[cfg(test)]
mod requests_tests {
    use crate::app::app_base::own_stores;
    use cratarr_domain::ids::AccountId;
    use cratarr_domain::ids::AlbumKey;
    use cratarr_domain::request::Lidarr;
    use cratarr_domain::request::On;
    use std::sync::Arc;
    use std::time::Duration;
    use std::time::Instant;
    use cratarr_fetchers::lidarr::Progress;
    use cratarr_base::ports::Fetcher;
    use cratarr_served::serve::Serve;
    use cratarr_domain::serve::users::Permissions;
    use cratarr_store::userdata::parts::requests::Request;
    use cratarr_discography::discography_catalogue::records::cover_kept;
    use cratarr_base::app::albums_base::WantCopy;

    // AL02 (run 13): Wants and room, no approval per request (SCENARIOS-RUNS-13-14's AL02.1-AL02.10, the owner's "No approval per
    // request", Q1-Q3, (c), OQ-R4 answered "go ahead").

    use crate::app::room::testing::{ANN, BOB, Roomy};
    use crate::app::room::testing::{FOLDERS, LIDARR, MUSIC, gb, put_file, room_shape, room_shape_in, rows_of, used};
    use cratarr_base::{app::requests_base::Album, app::requests_base::Fetching, app::requests_base::mark_of, app::requests_base::RequestState, app::requests_base::View};
    use cratarr_domain::app::requests_base::Mark;
    use cratarr_outside::app::requests_turn::release_day;
    use cratarr_discography::discography_catalogue::records::record_of_album;
    use cratarr_requests::app::requests::testing::asked_for;
    use super::requests_testing::*;
    use crate::app::app_catalogue::testing::{Logged, held_in, kept_request, now_of, state_of, stops_due, upgraded};
    use cratarr_discover::bandcamp_found::UserDataBandcampFound;
    use cratarr_requests::app::requests_data::UserDataRequests;
    use cratarr_requests::app::requests::ALREADY_HAD;
    use cratarr_domain::app::requests::APPROVED;
    use cratarr_requests::app::requests::CANCELLED;
    use cratarr_requests::app::requests::CLOSED_BY_DELETE;
    use cratarr_requests::app::requests::COPIED_INTO_OWN;
    use cratarr_requests::app::requests::COPY_WAITS;
    use cratarr_requests::app::requests::DECLINED;
    use cratarr_requests::app::requests::DELIVERED;
    use cratarr_requests::app::requests::DeletedCopy;
    use cratarr_requests::app::requests::Hands;
    use cratarr_requests::app::room::Floor;
    use cratarr_requests::app::requests::Holding;
    use cratarr_requests::app::requests::KeptMarks;
    use cratarr_requests::app::requests::LIDARR_AWAY;
    use cratarr_requests::app::requests::LIDARR_KEPT;
    use cratarr_requests::app::requests::LIDARR_TOLD;
    use cratarr_requests::app::requests::LIDARR_TO_TELL;
    use cratarr_requests::app::requests::LIST;
    use cratarr_requests::app::requests::MARKS_KEEP;
    use cratarr_requests::app::requests::NOT_COPIED;
    use cratarr_domain::app::requests::PENDING;
    use cratarr_requests::app::requests::REJECTED;
    use cratarr_requests::app::requests::REJECTED_WHY;
    use cratarr_requests::app::requests::SOULSEEK_SEARCHES;
    use cratarr_requests::app::requests::STOPPED_ON_ARRIVAL;
    use cratarr_requests::app::requests::Step;
    use cratarr_requests::app::requests::Story;
    use cratarr_requests::app::requests::WAITS_FOR_RELEASE;
    use cratarr_requests::app::requests::WAITS_FOR_ROOM;
    use cratarr_requests::app::requests::WAITS_FOR_SPACE;
    use cratarr_requests::app::requests::Where;
    use cratarr_requests::app::requests::Whose;
    use cratarr_requests::app::requests::accept_short;
    use cratarr_requests::app::requests::arrived_for;
    use cratarr_requests::app::requests::ask_lidarr_again;
    use cratarr_requests::app::requests::ask_lidarr_by_hand;
    use cratarr_requests::app::requests::ask_record_with;
    use cratarr_requests::app::requests::asked_of;
    use cratarr_requests::app::requests::cancel;
    use cratarr_requests::app::requests::closed_by;
    use cratarr_requests::app::requests::deleted;
    use cratarr_requests::app::requests::deliver_in;
    use cratarr_requests::app::requests::testing::faked;
    use cratarr_requests::app::requests::hand_after;
    use cratarr_requests::app::requests::hand_to;
    use cratarr_requests::app::requests::marks_in;
    use cratarr_requests::app::requests::marks_of;
    use cratarr_requests::app::requests::named;
    use cratarr_requests::app::requests::newest_of;
    use cratarr_requests::app::requests::newest_of_record;
    use cratarr_requests::app::requests::not_in_library;
    use cratarr_requests::app::requests::open_of;
    use cratarr_requests::app::requests::open_request;
    use cratarr_requests::app::requests::record_of_album_in;
    use cratarr_requests::app::requests::records_of;
    use cratarr_requests::app::requests::reject;
    use cratarr_requests::app::requests::ServedRequesters;
    use cratarr_requests::app::requests::retry_stops;
    use cratarr_requests::app::requests::round_with;
    use cratarr_requests::app::requests::shown;
    use cratarr_requests::app::requests::shown_to;
    use cratarr_requests::app::requests::stop_arrived;
    use cratarr_requests::app::requests::story_with;
    use cratarr_requests::app::requests::tell_stopped;
    use cratarr_requests::app::requests::viewed;
    use cratarr_requests::app::requests::views;
    use cratarr_requests::app::requests::views_of;
    use cratarr_requests::app::requests::views_read;
    use cratarr_requests::app::requests::waiting;
    use cratarr_requests::app::requests::whose;
    use crate::app::app_catalogue::AppCatalogue;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueArtistLists, CatalogueLabels, CatalogueReferences, CatalogueTracklists, CatalogueHoldings, CatalogueRecordRows};
    use cratarr_catalogue::catalogue_ext::CatalogueTags;

    /// The request `r` in the user data, by the id it got there.
    fn filed(serve: &Serve, r: Request) -> Request {
        let id = serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &r)).unwrap();
        Request { id, ..r }
    }

    /// C49b: an open request's mark is found by the record it asks for (the one a merge made it, too), by what names that
    /// record (its release group, its names), and by the names it was asked with; and the request shows its record's names.
    #[test]
    fn a_mark_finds_its_record() {
        let cat = cratarr_store::catalogue::Catalogue::open(None).unwrap();
        let group = "00000000-0000-4000-8000-000000000130";
        let record = record_of_album(&cat, Some(group), "Paper Lantern", "Tape Club - After Hours (Paper Lantern)", Some(2020), None).unwrap();
        let asked = cat.record_for_tests("After Hours (a copy asked for)", 0);
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, asked, record)).unwrap();
        let r = Request {
            id: 1,
            user: AccountId::from_raw("ann"),
            album_key: cratarr_domain::ids::AlbumKey::named("Paper Lantern", "Tape Club - After Hours (Paper Lantern)"),
            artist_key: "paper lantern".into(),
            release_group: None,
            album: "Tape Club - After Hours (Paper Lantern)".into(),
            artist: "Paper Lantern".into(),
            year: None,
            cover: None,
            at: 1,
            status: APPROVED.into(),
            reason: None,
            decided_by: None,
            decided_at: None,
            fetched: None,
            record: Some(asked),
        };
        let of = records_of(&cat, std::slice::from_ref(&r)).unwrap();
        assert_eq!(of[0].as_ref().map(|o| o.record), Some(record), "merged: the record it went into");
        let views = vec![View { request: shown(r, of[0].as_ref()), state: RequestState::WaitingForApproval, album_state: Album::Requested, hand_over_again: false, fetches: false, line: String::new(), ask_lidarr_again: false, accept: false }];
        assert_eq!((views[0].request.artist.as_str(), views[0].request.album.as_str(), views[0].request.release_group.as_deref()), ("Tape Club", "After Hours", Some(group)));
        let marks = marks_of(&views, &of);
        let wanted = Some(Mark { state: "wanted", done: None });
        assert_eq!(marks.of_record(record), wanted);
        assert_eq!(mark_of(&marks, Some(group), "", ""), wanted, "by its record's group");
        assert_eq!(mark_of(&marks, None, "Tape Club", "After Hours"), wanted, "by its record's names");
        assert_eq!(mark_of(&marks, None, "Paper Lantern", "Tape Club - After Hours (Paper Lantern)"), wanted, "by the names it was asked with");
        assert_eq!(mark_of(&marks, None, "Tape Club", "Before Hours"), None);
    }

    /// R13 (F1): a requested album that came as a record of its own, by its artist and title (an untagged copy kept from Incoming
    /// into Music), is in the library and leaves the requested lists; where the two hold one source's same kind with no value in
    /// common they are two records, and it stays requested.
    #[tokio::test]
    async fn a_requested_album_kept_into_music_leaves_the_requested_lists() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let serve = served();
        let cat = serve.catalogue();
        let asked = record_of_album(cat, None, "Glass Harbour", "Tide Tables", Some(2012), None).unwrap();
        let rs = vec![asked_for(asked)];
        assert_eq!(not_in_library(&serve.library, &serve.catalogue, rs.clone()).await.len(), 1, "nothing of it had yet");
        let kept = cat.record_for_tests("Tide Tables", 2);
        assert!(not_in_library(&serve.library, &serve.catalogue, rs.clone()).await.is_empty(), "in the library");
        let of = records_of(cat, &rs).unwrap();
        let views = views_of(sk, None, rs.clone(), &of).await;
        assert_eq!((of[0].as_ref().and_then(|o| o.holder), &views[0].album_state), (Some(kept), &Album::InLibrary));
        assert_eq!(marks_of(&views, &of).of_record(asked), None, "no mark");
        let page = |record: i64, url: &str| assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(record), &cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", url), "link")).unwrap());
        page(asked, "https://glassharbour.bandcamp.com/album/tide-tables");
        page(kept, "https://glassharbour.bandcamp.com/album/tide-tables-live");
        assert_eq!(not_in_library(&serve.library, &serve.catalogue, rs).await.len(), 1, "two records");
    }

    /// R13 (F1): the requester of an album that came as a record of its own (C50 did not join it to the request's record) is still
    /// its requester, by the record that holds the request's record's files: its Incoming copy goes into the requester's own music.
    #[test]
    fn the_requester_of_an_arrival_not_joined_is_still_its_requester() {
        let serve = served();
        let asked = record_of_album(serve.catalogue(), None, "Glass Harbour", "Two Rooms", Some(2019), None).unwrap();
        let arrived = serve.catalogue().record_for_tests("Two Rooms", 2);
        filed(&serve, asked_for(asked));
        let who = ServedRequesters::new(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone()).read();
        assert_eq!((who.get(&asked).map(|r| r.user.as_str()), who.get(&arrived).map(|r| r.user.as_str())), (Some("bob"), Some("bob")));
    }

    /// R13 with R30: an arrival built while who asked for what is kept is its requester's at once. A build is how an arrival comes,
    /// so the kept ones are read again after one (0.19.1: the first asker's Add to was refused for the keep's 30 s).
    #[test]
    fn an_arrival_built_while_the_requesters_are_kept_is_its_requesters() {
        let serve = served();
        let asked = record_of_album(serve.catalogue(), None, "Glass Harbour", "Two Rooms", Some(2019), None).unwrap();
        filed(&serve, asked_for(asked));
        let requesters = ServedRequesters::new(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone());
        assert_eq!(requesters.read().get(&asked).map(|r| r.user.as_str()), Some("bob"), "read and kept before it came");
        let arrived = serve.catalogue().record_for_tests("Two Rooms", 2);
        serve.library.built_for_tests();
        assert_eq!(requesters.read().get(&arrived).map(|r| r.user.as_str()), Some("bob"), "the arrival, built since, is bob's");
    }

    /// X5: with two askers of a record, its requester (where its Incoming copy goes by default, who may add it) is the first to ask.
    #[test]
    fn with_two_askers_the_first_is_the_requester() {
        let serve = served();
        let record = record_of_album(serve.catalogue(), None, "Glass Harbour", "Two Rooms", Some(2019), None).unwrap();
        let first = Request { user: AccountId::from_raw("ann"), at: 10, ..asked_for(record) };
        let second = Request { user: AccountId::from_raw("bob"), at: 20, album_key: cratarr_domain::ids::AlbumKey::from_raw("k2"), ..asked_for(record) };
        for r in [&second, &first] {
            serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, r)).unwrap();
        }
        assert_eq!(ServedRequesters::new(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone()).read().get(&record).map(|r| r.user.as_str()), Some("ann"));
    }

    /// R16 (F5): who asked for what is read on one reader, never under the writer's lock: while a build holds it, the Albums
    /// page's requesters still answer, the catalogue opened once for all the requests.
    #[test]
    fn requesters_read_the_catalogue_once() {
        let dir = std::env::temp_dir().join(format!("cratarr-requesters-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let serve = Serve::open_on(None, &|_| None, Arc::new(cratarr_store::catalogue::Catalogue::open(Some(&dir.join("catalogue.sqlite"))).unwrap())).unwrap();
        for title in ["Tide Tables", "Two Rooms", "Quiet Lanes"] {
            let record = record_of_album(serve.catalogue(), None, "Glass Harbour", title, None, None).unwrap();
            serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &asked_for(record))).unwrap();
        }
        let opened = serve.catalogue().readers_for_tests();
        let build = serve.catalogue().writer_for_tests();
        let (tx, rx) = std::sync::mpsc::channel();
        let s = serve.clone();
        std::thread::spawn(move || tx.send(ServedRequesters::new(s.library.clone(), s.catalogue.clone(), s.userdata.clone()).read()).ok());
        let who = rx.recv_timeout(Duration::from_secs(5)).expect("answered while a build holds the writer");
        drop(build);
        assert_eq!(who.len(), 3);
        assert_eq!(serve.catalogue().readers_for_tests() - opened, 1, "one reader for them all");
        drop(serve);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// F15: Lidarr is asked with the release group the request names, where its record holds several.
    #[tokio::test]
    async fn lidarr_is_asked_with_the_group_the_request_names() {
        let (first, second) = ("00000000-0000-4000-8000-000000000150", "00000000-0000-4000-8000-000000000151");
        let serve = served();
        let record = record_of_album(serve.catalogue(), Some(second), "Glass Harbour", "Two Rooms", None, None).unwrap();
        assert!({ let cat = serve.catalogue(); cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(record), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", first), "files")) }.unwrap());
        let r = Request { release_group: Some(second.to_string()), ..asked_for(record) };
        let lidarr = Wanting::default();
        hand_to(Some(&lidarr), false, &serve.library, &serve.catalogue, &serve.userdata, &r).await;
        assert_eq!(lidarr.0.lock().unwrap()[0].0.as_deref(), Some(second));
    }

    /// R22 (N2), changed by the plan (SCENARIOS-LOOKUPS LK.P3, SCENARIOS-DC3 ENT.16): a Want of a record Bandcamp alone lists keeps the
    /// page the card sends by its link; one Discover found by its names, or by the release group its record holds, is a guess, never
    /// kept as its reference (Discover's memory is not read to find a record's page).
    #[tokio::test]
    async fn a_bandcamp_want_made_now_is_judged_by_its_page() {
        let serve = served();
        let page_of = |record: i64| serve.catalogue().references_of(&cratarr_domain::ids::served::record(record)).unwrap().into_iter().find(|(r, _)| r.source == "bandcamp").map(|(r, _)| r.value);
        let sent = record_of_album_in(&serve.catalogue, &serve.userdata, None, "Paper Lantern", "Tape Club - Neon (Paper Lantern)", None, None, Some("https://paperlantern.bandcamp.com/album/neon".into())).await.unwrap();
        assert_eq!(page_of(sent).as_deref(), Some("https://paperlantern.bandcamp.com/album/neon"), "the card's");
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_bandcamp_found(ud_tx, &AlbumKey::named("Orbit Lane", "Undertow"), 1, Some("https://orbitlane.bandcamp.com/album/undertow"))).unwrap();
        let by_names = record_of_album_in(&serve.catalogue, &serve.userdata, None, "Orbit Lane", "Undertow", None, None, None).await.unwrap();
        assert_eq!(page_of(by_names), None, "one found by its names is a guess, never kept");
        let group = "00000000-0000-4000-8000-000000000210";
        let listed = record_of_album(serve.catalogue(), Some(group), "Kite Theory", "Night Walks", None, None).unwrap();
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_bandcamp_found(ud_tx, &AlbumKey::group(group), 1, Some("https://kitetheory.bandcamp.com/album/night-walks"))).unwrap();
        let asked = record_of_album_in(&serve.catalogue, &serve.userdata, None, "Kite Theory", "Night Walks", None, None, None).await.unwrap();
        assert_eq!((asked, page_of(asked)), (listed, None), "nor one found by the group its record holds");
    }

    /// W1: a Want with a Bandcamp page that names no record yet is named as Bandcamp lists the album, as kept from its read: its own
    /// artist, not a track's sent, and a label's release sorted out with the page's account as its label.
    #[tokio::test]
    async fn a_want_with_a_page_is_named_as_bandcamp_lists_the_album() {
        let serve = served();
        let page = "https://paperlantern.bandcamp.com/album/tape-club-harbour-songs";
        cratarr_outside::bandcamp::Bandcamp::get().keep(cratarr_outside::bandcamp::Album {
            url: page.into(),
            title: "Tape Club - Harbour Songs".into(),
            artist: "Paper Lantern".into(),
            cover: None,
            tracks: Vec::new(),
            released: None,
            label: None,
            account: Some("Paper Lantern".into()),
            about: None,
            credits: None,
            tags: Vec::new(),
        });
        let record = record_of_album_in(&serve.catalogue, &serve.userdata, None, "A Track's Singer", "Tape Club - Harbour Songs", None, None, Some(page.into())).await.unwrap();
        let row = serve.catalogue().record(record).unwrap().unwrap();
        assert_eq!((row.artist.as_str(), row.title.as_str()), ("Tape Club", "Harbour Songs"));
        let label = { let cat = serve.catalogue(); cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Paper Lantern")) }.unwrap();
        assert!(serve.catalogue().label_records(label).unwrap().iter().any(|(r, _)| *r == record), "the account its label");
    }

    /// X1: an album not out yet waits for its release: Lidarr is not asked, the request says so, and Soulseek's turn is its release.
    #[tokio::test]
    async fn an_unreleased_album_waits_for_its_release() {
        let serve = served();
        let cat = serve.catalogue();
        let record = record_of_album(cat, None, "Glass Harbour", "Next Year", None, None).unwrap();
        cat.db_for_tests().execute("UPDATE records SET released = '2999-04-01' WHERE id = ?1", [record]).unwrap();
        let r = filed(&serve, asked_for(record));
        let lidarr = Wanting::default();
        assert_eq!(hand_to(Some(&lidarr), true, &serve.library, &serve.catalogue, &serve.userdata, &r).await, "Waits for its release: 2999-04-01");
        assert!(lidarr.0.lock().unwrap().is_empty(), "Lidarr not asked yet");
        let r = serve.userdata.request(r.id).unwrap().unwrap();
        let day = release_day("2999-04-01").unwrap();
        assert_eq!(cratarr_requests::app::soulseek::first_search(&r, Some(day), true), day, "Soulseek waits for it too");
        assert_eq!(release_day("1970-01-02"), Some(86_400));
        assert_eq!(release_day("2000"), release_day("2000-01-01"));
    }

    /// X1: the first arrival stops the other: Lidarr is told to stop by the group it was asked with, once, where no other open
    /// request still wants the record.
    #[tokio::test]
    async fn the_first_arrival_stops_the_other_fetcher() {
        let serve = served();
        let group = "00000000-0000-4000-8000-000000000305";
        let arrived = serve.catalogue().record_for_tests("Harbour Lights", 2);
        let r = filed(&serve, Request { release_group: Some(group.into()), fetched: Some("Lidarr added it and is looking for it".into()), ..asked_for(arrived) });
        let lidarr = Wanting::default();
        assert_eq!(stop_arrived(Some(&lidarr), &serve.library, &serve.catalogue, &serve.userdata).await, [r.id]);
        assert_eq!(*lidarr.1.lock().unwrap(), [group.to_string()]);
        assert!(serve.userdata.request(r.id).unwrap().unwrap().fetched.unwrap().ends_with(STOPPED_ON_ARRIVAL));
        assert!(stop_arrived(Some(&lidarr), &serve.library, &serve.catalogue, &serve.userdata).await.is_empty(), "once");
    }

    /// X2: a request taken back is cancelled first; Lidarr, out of reach then, is told to stop at a later round, by the group it was
    /// asked with.
    #[tokio::test]
    async fn cancelling_writes_first_and_tells_lidarr_after() {
        let serve = served();
        let group = "00000000-0000-4000-8000-000000000306";
        let record = record_of_album(serve.catalogue(), Some(group), "Glass Harbour", "Two Rooms", None, None).unwrap();
        let r = filed(&serve, Request { release_group: Some(group.into()), fetched: Some("Lidarr added it and is looking for it".into()), ..asked_for(record) });
        assert!(serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_request_status(ud_tx, r.id, APPROVED, CANCELLED, None, Some(&AccountId::from_raw("ann")))).unwrap());
        let lidarr = Wanting::default();
        lidarr.2.store(true, std::sync::atomic::Ordering::SeqCst);
        tell_stopped(Some(&lidarr), &serve.library, &serve.catalogue, &serve.userdata, &r).await;
        let now = serve.userdata.request(r.id).unwrap().unwrap();
        assert_eq!(now.status, CANCELLED, "written first");
        assert!(now.fetched.as_deref().unwrap().ends_with(LIDARR_TO_TELL));
        lidarr.2.store(false, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(retry_stops(Some(&lidarr), &serve.library, &serve.catalogue, &serve.userdata).await, [r.id]);
        assert_eq!(*lidarr.1.lock().unwrap(), [group.to_string()]);
        assert!(serve.userdata.request(r.id).unwrap().unwrap().fetched.as_deref().unwrap().ends_with(LIDARR_TOLD));
        assert!(retry_stops(Some(&lidarr), &serve.library, &serve.catalogue, &serve.userdata).await.is_empty(), "told once");
    }

    /// X2: taking back one of two requests of a record leaves Lidarr looking for it, for the other.
    #[tokio::test]
    async fn cancelling_one_of_two_requests_keeps_lidarr_looking() {
        let serve = served();
        let group = "00000000-0000-4000-8000-000000000307";
        let record = record_of_album(serve.catalogue(), Some(group), "Glass Harbour", "Two Rooms", None, None).unwrap();
        let mut bob = Request { release_group: Some(group.into()), fetched: Some("Lidarr added it and is looking for it".into()), ..asked_for(record) };
        bob.id = serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &bob)).unwrap();
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &Request { user: AccountId::from_raw("ann"), ..bob.clone() })).unwrap();
        assert!(serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_request_status(ud_tx, bob.id, APPROVED, CANCELLED, None, Some(&AccountId::from_raw("bob")))).unwrap());
        let lidarr = Wanting::default();
        tell_stopped(Some(&lidarr), &serve.library, &serve.catalogue, &serve.userdata, &bob).await;
        assert!(lidarr.1.lock().unwrap().is_empty(), "ann's still wants it");
        assert!(serve.userdata.request(bob.id).unwrap().unwrap().fetched.as_deref().unwrap().ends_with(LIDARR_KEPT));
    }

    /// X3: Lidarr's guess of a release group by names goes only onto a record no reference speaks for: one holding a Bandcamp page
    /// keeps it as what Soulseek judges by.
    #[tokio::test]
    async fn lidarrs_guessed_group_goes_only_onto_a_record_with_no_reference() {
        let serve = served();
        let cat = serve.catalogue();
        let paged = record_of_album(cat, None, "Glass Harbour", "Two Rooms", None, None).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(paged), &cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", "https://glassharbour.bandcamp.com/album/two-rooms"), "link")).unwrap());
        let bare = record_of_album(cat, None, "Glass Harbour", "Quiet Lanes", None, None).unwrap();
        let lidarr = Wanting::default();
        for record in [paged, bare] {
            let r = filed(&serve, asked_for(record));
            hand_to(Some(&lidarr), false, &serve.library, &serve.catalogue, &serve.userdata, &r).await;
        }
        let groups = |record: i64| cat.references_of(&cratarr_domain::ids::served::record(record)).unwrap().into_iter().filter(|(r, _)| r.kind == "release-group").count();
        assert_eq!((groups(paged), groups(bare)), (0, 1));
    }

    /// W6 (H): an account has one open request of a record: found by its record wherever it is among the account's requests (past
    /// its newest 200), and a second open one is not kept; a status write checks the status it replaces.
    #[tokio::test]
    async fn an_account_has_one_open_request_of_a_record() {
        let serve = served();
        let record = record_of_album(serve.catalogue(), None, "Glass Harbour", "Two Rooms", None, None).unwrap();
        let first = serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &asked_for(record))).unwrap();
        for n in 0..210 {
            serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &Request { status: DECLINED.into(), album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("k{n}")), record: None, ..asked_for(record) })).unwrap();
        }
        assert_eq!(serve.userdata.open_request(&AccountId::from_raw("bob"), Some(record), &AlbumKey::from_raw("another key")).unwrap().map(|r| r.id), Some(first), "past the newest 200");
        assert!(serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &asked_for(record))).is_err(), "no second open one");
        assert!(!serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_request_status(ud_tx, first, PENDING, DECLINED, None, Some(&AccountId::from_raw("ann")))).unwrap(), "it is approved, not pending");
        assert_eq!(serve.userdata.request(first).unwrap().unwrap().status, APPROVED);
    }

    /// Y5 (the review's finding 5): a request is never written with a cover that fails W6's check, whatever its record holds, and no
    /// view of one shows such a cover, the record's or a row's written before; a kept one shows.
    #[tokio::test]
    async fn a_request_keeps_and_shows_only_a_kept_cover() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let serve = served();
        let cat = serve.catalogue();
        let record = cat.record_for_tests("Two Rooms", 0);
        cat.db_for_tests().execute("UPDATE records SET cover = 'https://example.org/two-rooms.jpg' WHERE id = ?1", [record]).unwrap();
        assert_eq!(asked_of(cat, record, None, None).unwrap().cover, None, "never onto the row");
        let row = Request { cover: Some("https://example.org/old.jpg".into()), ..asked_for(record) };
        assert_eq!(views(sk, &own_stores(&serve), None, vec![row.clone()]).await[0].request.cover, Some(cratarr_records::app::cover_cache::record_address(record)), "F16.3: the record's own address; neither its outside picture nor the row's");
        let kept = "/api/covers/release-group/00000000-0000-4000-8000-000000000116";
        cat.db_for_tests().execute("UPDATE records SET cover = ?2 WHERE id = ?1", rusqlite::params![record, kept]).unwrap();
        assert_eq!(views(sk, &own_stores(&serve), None, vec![row]).await[0].request.cover, Some(cratarr_records::app::cover_cache::record_address(record)), "F16.3: the record's own address");
    }

    /// F16.3 (F3): a request's row shows its record's cover: one whose row kept no cover and one whose row kept a Cover Art Archive
    /// address both show `/api/albums/cratarr/al-<n>/cover`; one with no record shows its row's as before; `cover_kept` takes exactly
    /// that shape (`al-` and digits); the stored rows as they were. Never O3's refused shapes (`/api/albums/cratarr/1/cover`, `..`).
    #[tokio::test]
    async fn a_requests_cover_is_its_records() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let serve = served();
        let cat = serve.catalogue();
        let (bare, with) = (cat.record_for_tests("Two Rooms", 0), cat.record_for_tests("Undertow", 0));
        let caa = "https://coverartarchive.org/release-group/00000000-0000-4000-8000-000000000f21/front";
        let mut stored = Request { cover: Some(caa.into()), ..asked_for(with) };
        stored.id = serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &stored)).unwrap();
        let rows = vec![Request { cover: None, ..asked_for(bare) }, stored.clone(), Request { cover: Some(caa.into()), record: None, ..asked_for(0) }];
        let covers: Vec<Option<String>> = views(sk, &own_stores(&serve), None, rows).await.into_iter().map(|v| v.request.cover).collect();
        let address = cratarr_records::app::cover_cache::record_address;
        assert_eq!(covers, [Some(address(bare)), Some(address(with)), Some(caa.to_string())]);
        assert_eq!(serve.userdata.request(stored.id).unwrap().unwrap().cover.as_deref(), Some(caa), "the stored row as it was");
        assert!(cover_kept(&address(bare)));
        for left in ["/api/albums/cratarr/al-/cover", "/api/albums/cratarr/al-12x/cover", "/api/albums/cratarr/al-1/cover/../x", "/api/albums/jellyfin/al-1/cover", "/api/albums/cratarr/1/cover", "/api/albums/cratarr/al-1/../cover"] {
            assert!(!cover_kept(left), "{left}");
        }
    }

    /// W5 (G1): every view reads one state of a request (`request_state`): the Requests page (and Hand over again on it, open while
    /// no fetcher has spoken), the marks the lists show, the requested lists (search's, Discover's), and Health's count of those
    /// waiting for an answer, which leaves one the library has out.
    #[tokio::test]
    async fn every_view_reads_one_request_state() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let serve = served();
        let cat = serve.catalogue();
        let owned = cat.record_for_tests("Harbour Lights", 2);
        let mut done = Request { status: PENDING.into(), ..asked_for(owned) };
        done.id = serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &done)).unwrap();
        let wanted = record_of_album(cat, None, "Glass Harbour", "Quiet Lanes", None, None).unwrap();
        let mut asking = Request { status: PENDING.into(), album_key: cratarr_domain::ids::AlbumKey::from_raw("k2"), ..asked_for(wanted) };
        asking.id = serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &asking)).unwrap();
        let other = record_of_album(cat, None, "Glass Harbour", "Two Rooms", None, None).unwrap();
        let mut asked = Request { album_key: cratarr_domain::ids::AlbumKey::from_raw("k3"), ..asked_for(other) };
        asked.id = serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &asked)).unwrap();
        let rs = vec![done.clone(), asking.clone(), asked.clone()];
        let shown = views(sk, &own_stores(&serve), None, rs.clone()).await;
        assert_eq!(shown.iter().map(|v| v.state.clone()).collect::<Vec<_>>(), [RequestState::Done, RequestState::WaitingForApproval, RequestState::Wanted { lidarr: None, soulseek: None }]);
        assert_eq!(shown.iter().map(|v| v.album_state.clone()).collect::<Vec<_>>(), [Album::InLibrary, Album::Requested, Album::Unknown], "the page's own, from the one state");
        assert_eq!(shown.iter().map(|v| v.hand_over_again).collect::<Vec<_>>(), [false, false, true], "no fetcher has spoken of the one wanted");
        assert_eq!(waiting(&serve.library, &serve.catalogue, &serve.userdata).unwrap().iter().map(|r| r.id).collect::<Vec<_>>(), [asking.id], "Health: the one waiting for an answer");
        assert_eq!(not_in_library(&serve.library, &serve.catalogue, rs.clone()).await.iter().map(|r| r.id).collect::<Vec<_>>(), [asking.id, asked.id], "the requested lists");
        let marks = marks_of(&shown, &named(&serve.library, &serve.catalogue, &rs).await);
        assert!(!marks.by_record.contains_key(&owned) && marks.by_record.contains_key(&wanted) && marks.by_record.contains_key(&other), "the marks");
    }

    /// DW2, DW3, DW13'' (b): a Discogs-only Want Lidarr didn't know, Soulseek searching for it (the 57 of 2026-12-20), is fetched: its
    /// line says only Soulseek's, no Hand over again (no red mark, N28), and Ask Lidarr again is open. Soulseek switched off since:
    /// nothing fetches it, and the line says why. Red first: "Not handed over" in its words opened Hand over again, the page's red.
    #[tokio::test]
    async fn a_want_lidarr_didnt_know_is_fetched_while_soulseek_searches() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let serve = served();
        let wanted = record_of_album(serve.catalogue(), None, "Rowan Fell", "Quiet Lanes", None, None).unwrap();
        let r = Request { fetched: Some("Not handed over to Lidarr: Lidarr does not know Quiet Lanes by Rowan Fell; Soulseek searches for it".into()), ..asked_for(wanted) };
        let v = views_read(sk, vec![(r.clone(), Holding::None)], None, On { lidarr: true, soulseek: true }).remove(0);
        assert!(matches!(v.state, RequestState::Wanted { .. }), "{:?}", v.state);
        assert!(v.fetches, "Soulseek searches for it");
        assert!(!v.hand_over_again, "no red mark while something fetches");
        assert_eq!(v.line, SOULSEEK_SEARCHES, "Lidarr's miss left to the log");
        assert!(v.ask_lidarr_again, "asked again from its menu, quietly");
        let v = views_read(sk, vec![(r.clone(), Holding::None)], None, On { lidarr: true, soulseek: false }).remove(0);
        assert!(!v.fetches && v.hand_over_again, "Soulseek off since: nothing fetches it");
        assert_eq!(v.line, "Nothing fetches it: Lidarr doesn't know it, and Soulseek is off");
        let v = views_read(sk, vec![(r, Holding::None)], None, On { lidarr: false, soulseek: true }).remove(0);
        assert!(!v.ask_lidarr_again, "Lidarr off: not asked again");
    }

    /// A request's row says what holds its fetch, never what was under way before. Its files being checked, not "fetched 100%"; its
    /// source away, in its own words and not a percentage standing still; Soulseek switched off, never a frozen "Found".
    #[tokio::test]
    async fn a_row_says_what_holds_its_soulseek_fetch() {
        use cratarr_requests::{app::soulseek::change_for_tests, app::soulseek::list_for_tests, app::soulseek::State};
        const ID: &str = "ss-row-holds";
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let serve = served();
        let wanted = record_of_album(serve.catalogue(), None, "Rowan Fell", "Quiet Lanes", None, None).unwrap();
        let r = Request { id: 7, fetched: Some(SOULSEEK_SEARCHES.into()), ..asked_for(wanted) };
        list_for_tests(sk, ID, wanted);
        let later = cratarr_core::app::moment::now_secs() + 600;
        let row = |soulseek: bool| {
            let v = views_read(sk, vec![(r.clone(), Holding::None)], None, On { lidarr: true, soulseek }).remove(0);
            (serde_json::to_value(&v.state).unwrap()["soulseek"].clone(), v.line, v.hand_over_again)
        };
        change_for_tests(sk, ID, |i| (i.state, i.percent, i.due, i.why) = (State::Checking, 100.0, 0, None));
        assert_eq!(row(true).0, serde_json::json!({ "state": "checking" }), "its files are being checked");
        for state in [State::Approved, State::Fetching, State::Checking] {
            change_for_tests(sk, ID, |i| (i.state, i.percent, i.due, i.why) = (state, 10.0, later, Some("Soulseek didn't answer".into())));
            assert_eq!(row(true).0, serde_json::json!({ "state": "waiting", "why": "Soulseek didn't answer" }), "{state:?}, held");
        }
        for state in [State::Found, State::Fetching] {
            change_for_tests(sk, ID, |i| (i.state, i.percent, i.due, i.why) = (state, 10.0, 0, None));
            assert_eq!(row(false), (serde_json::Value::Null, "Nothing fetches it: Soulseek is off".to_string(), true), "{state:?}, switched off");
        }
    }

    /// Lidarr asked how far it is and not answering: the row of a request it took says so, and its story too. One Soulseek alone
    /// searches for says nothing of Lidarr.
    #[tokio::test]
    async fn a_row_says_that_lidarr_isnt_answering() {
        const G: [&str; 2] = ["00000000-0000-4000-8000-000000002471", "00000000-0000-4000-8000-000000002472"];
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let serve = room_shape();
        with_accounts(&serve);
        let took = kept_request(&serve, "ann", not_had(&serve, "Two Rooms", G[0]), G[0], 100, "Lidarr is looking for it");
        let soulseeks = kept_request(&serve, "ann", not_had(&serve, "Night Ferry", G[1]), G[1], 110, SOULSEEK_SEARCHES);
        let lidarr = Strict::away();
        let of = views(sk, &own_stores(&serve), Some(&lidarr), vec![now_of(&serve, took.id), now_of(&serve, soulseeks.id)]).await;
        let said = |v: &View| serde_json::to_value(&v.state).unwrap()["lidarr"].clone();
        assert_eq!(said(&of[0]), serde_json::json!({ "state": "not_answering" }));
        assert_eq!(said(&of[1]), serde_json::Value::Null, "never Lidarr's to fetch");
        let story = told(sk, &serve, Some(&lidarr), "ann", false, took.id).await;
        assert_eq!(serde_json::to_value(&story).unwrap()["lidarr"], serde_json::json!({ "step": "not_answering" }), "as its row");
    }

    /// C54: a record not had's page shows the account's newest request of it, whatever its status, as the Requests page shows it, by
    /// the record each asked for as merged now (G3); another account's, and its own of another record, are not its.
    #[tokio::test]
    async fn a_record_not_had_shows_its_request() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let serve = served();
        let cat = serve.catalogue();
        let (record, merged, other) = (cat.record_for_tests("Quiet Lanes", 0), cat.record_for_tests("Quiet Lanes (Deluxe)", 0), cat.record_for_tests("Two Rooms", 0));
        let add = |r: Request| Request { id: serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &r)).unwrap(), ..r };
        add(Request { status: CANCELLED.into(), at: 1, album_key: cratarr_domain::ids::AlbumKey::from_raw("k1"), ..asked_for(record) });
        let newest = add(Request { at: 2, album_key: cratarr_domain::ids::AlbumKey::from_raw("k2"), ..asked_for(merged) });
        add(Request { user: AccountId::from_raw("ann"), at: 3, album_key: cratarr_domain::ids::AlbumKey::from_raw("k3"), ..asked_for(record) });
        let elsewhere = add(Request { at: 4, album_key: cratarr_domain::ids::AlbumKey::from_raw("k4"), ..asked_for(other) });
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, merged, record)).unwrap();
        let v = newest_of_record(sk, &own_stores(&serve), None, "bob", record).await.unwrap().expect("bob asked for it");
        assert_eq!((v.request.id, v.request.record), (newest.id, Some(record)), "the newest, by its record as merged now");
        assert!(matches!(v.state, RequestState::Wanted { .. }) && v.hand_over_again, "as the Requests page shows it");
        assert_eq!(newest_of_record(sk, &own_stores(&serve), None, "bob", other).await.unwrap().map(|v| v.request.id), Some(elsewhere.id));
        assert!(newest_of_record(sk, &own_stores(&serve), None, "carol", record).await.unwrap().is_none(), "carol asked for nothing");
    }

    /// G11: a request just asked for is answered as the Requests page shows it, where it stands with it.
    #[tokio::test]
    async fn a_request_just_asked_for_says_where_it_stands() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let serve = served();
        let record = serve.catalogue().record_for_tests("Quiet Lanes", 0);
        let asked = Request { status: PENDING.into(), ..asked_for(record) };
        let asked = Request { id: serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &asked)).unwrap(), ..asked };
        let v = viewed(sk, &own_stores(&serve), None, &AccountId::from_raw("bob"), &asked).await;
        assert_eq!((v.request.id, v.state), (asked.id, RequestState::WaitingForApproval));
        let bare = viewed(sk, &own_stores(&serve), None, &AccountId::from_raw("bob"), &Request { record: None, ..asked.clone() }).await;
        assert_eq!((bare.request.id, bare.state, bare.album_state), (asked.id, RequestState::WaitingForApproval, Album::Requested), "no record: where it stands all the same");
    }

    /// G3: a view names its album by its record, else by its release group: the request of the record that group names is found
    /// either way; nothing by neither, or by a group no record holds.
    #[tokio::test]
    async fn a_request_is_found_by_its_record_or_its_group() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let serve = served();
        let cat = serve.catalogue();
        let group = "00000000-0000-4000-8000-000000000392";
        let record = cat.record_for_tests("Quiet Lanes", 0);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(record), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", group), "link")).unwrap());
        let asked = serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &Request { album_key: cratarr_domain::ids::AlbumKey::from_raw(group), release_group: Some(group.into()), ..asked_for(record) })).unwrap();
        let found = |record: Option<i64>, group: Option<&str>| {
            let serve = serve.clone();
            let group = group.map(str::to_string);
            async move { newest_of(sk, &own_stores(&serve), None, "bob", record, group.as_deref()).await.unwrap().map(|v| v.request.id) }
        };
        assert_eq!(found(Some(record), None).await, Some(asked), "by its record");
        assert_eq!(found(None, Some(group)).await, Some(asked), "by its group's record");
        assert_eq!(found(None, Some("00000000-0000-4000-8000-000000000393")).await, None, "a group no record holds");
        assert_eq!(found(None, None).await, None);
    }

    /// W4 (D3): Health's "Ask for the full album" fetches it again: its group finds the owned record, short of the list its files
    /// name, which reads "partly there" and stays open; Lidarr is asked for it, and Soulseek searches it by that full list.
    #[tokio::test]
    async fn asking_for_the_full_album_fetches_it() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let serve = served();
        let cat = serve.catalogue();
        let group = "00000000-0000-4000-8000-000000000303";
        let owned = cat.record_for_tests("Tide Tables", 2);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(owned), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", group), "files")).unwrap());
        let list: Vec<cratarr_domain::facts::RefTrack> =
            (1..=3).map(|n| cratarr_domain::facts::RefTrack { side: None, disc: 1, position: n, title: format!("Track {n}"), length_ms: Some(200_000), recording: None }).collect();
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, owned, "musicbrainz", &list)).unwrap();
        assert_eq!(record_of_album(cat, Some(group), "Glass Harbour", "Tide Tables", None, None).unwrap(), owned, "by its group, the owned album");
        let r = filed(&serve, Request { release_group: Some(group.into()), ..asked_for(owned) });
        let of = records_of(cat, std::slice::from_ref(&r)).unwrap().pop().flatten().unwrap();
        assert_eq!(of.holding, Holding::Partly { has: 2, of: 3 });
        assert_eq!(views(sk, &own_stores(&serve), None, vec![r.clone()]).await[0].album_state, Album::PartlyThere { tracks: 2, of: 3 });
        let lidarr = Wanting::default();
        hand_to(Some(&lidarr), false, &serve.library, &serve.catalogue, &serve.userdata, &r).await;
        assert_eq!(lidarr.0.lock().unwrap()[0].0.as_deref(), Some(group), "Lidarr asked for it");
        let none = |_: cratarr_catalogue::catalogue::identity::Ref| std::future::ready(Ok::<Option<cratarr_records::app::references::Read>, anyhow::Error>(None));
        let judged = cratarr_records::app::references::tracklist(cat, owned, cratarr_records::app::references::ReadingContext::new(none, crate::app::app_serve::testing::learns())).await.unwrap().unwrap();
        assert_eq!(judged.timed.map(|(source, l)| (source, l.len())), Some(("musicbrainz".to_string(), 3)), "searched by the full list");
    }

    /// W4 (D2, the owner's answer (d)): a requested album in Incoming reads "Arrived" (Incoming's state) until it is added; a whole
    /// copy in a main library or someone's own music makes it done.
    #[tokio::test]
    async fn a_requested_album_in_incoming_reads_arrived() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let serve = served();
        let cat = serve.catalogue();
        let record = cat.record_for_tests("Two Rooms", 2);
        cat.copy_for_tests(record, cratarr_domain::ids::FolderKey::of_row(1));
        let r = filed(&serve, asked_for(record));
        assert_eq!(views(sk, &own_stores(&serve), None, vec![r.clone()]).await[0].album_state, Album::InIncoming, "in Incoming alone (its second folder)");
        assert!(!not_in_library(&serve.library, &serve.catalogue, vec![r.clone()]).await.is_empty(), "still among those coming");
        cat.copy_for_tests(record, cratarr_domain::ids::FolderKey::of_row(0));
        assert_eq!(views(sk, &own_stores(&serve), None, vec![r]).await[0].album_state, Album::InLibrary, "and in Music (its first)");
    }

    /// W4 (the owner's answer (c)): deleting a copy that arrived for a request (after it was asked) closes the request as rejected,
    /// Lidarr told to stop by its record's group; wanted again, it is a new request.
    #[tokio::test]
    async fn rejecting_the_arrival_closes_its_request() {
        let serve = served();
        let group = "00000000-0000-4000-8000-000000000304";
        let record = record_of_album(serve.catalogue(), Some(group), "Glass Harbour", "Two Rooms", None, None).unwrap();
        let r = filed(&serve, Request { release_group: Some(group.into()), at: 100, ..asked_for(record) });
        let arrived = arrived_for(&serve.library, &serve.catalogue, &serve.userdata, record, Some(200)).await;
        assert_eq!(arrived.iter().map(|r| r.id).collect::<Vec<_>>(), [r.id]);
        let lidarr = Wanting::default();
        reject(Some(&lidarr), &serve.userdata, &arrived, None).await;
        let closed = serve.userdata.request(r.id).unwrap().unwrap();
        assert_eq!((closed.status.as_str(), closed.reason.as_deref()), (REJECTED, Some("Rejected")));
        assert_eq!(*lidarr.1.lock().unwrap(), [group.to_string()], "Lidarr told to stop, by the record's group");
        assert!(open_request(&serve.userdata, "bob", &r.album_key).unwrap().is_none(), "wanted again, a new request");
    }

    /// Y4 (the review's finding 4): a requester's Delete of the copy that arrived closes their own request alone, as rejected; the
    /// other asker's stays open as it was, and keeps a fetcher (V2: `a_requesters_delete_leaves_the_other_asker_a_fetcher`). An
    /// administrator's Delete closes every asker's. Both asked by the album's one release group, as in life (V2).
    #[tokio::test]
    async fn a_requesters_delete_closes_only_their_request() {
        let serve = served();
        let group = "00000000-0000-4000-8000-000000000308";
        let record = record_of_album(serve.catalogue(), Some(group), "Glass Harbour", "Two Rooms", None, None).unwrap();
        let ask = |user: &str| {
            let r = Request { user: AccountId::from_raw(user) /* I2: requests next */, album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("k-{user}")), release_group: Some(group.into()), at: 100, ..asked_for(record) };
            Request { id: serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &r)).unwrap(), ..r }
        };
        let (ann, bob) = (ask("ann"), ask("bob"));
        let arrived = arrived_for(&serve.library, &serve.catalogue, &serve.userdata, record, Some(200)).await;
        assert_eq!(arrived.len(), 2, "it arrived for both");
        let closed = reject(None, &serve.userdata, &closed_by(arrived.clone(), false, Some("ann")), None).await;
        assert_eq!(closed.iter().map(|c| (c.id, c.status.as_str())).collect::<Vec<_>>(), [(ann.id, APPROVED)], "Ann's, as it was");
        let status = |id: i64| serve.userdata.request(id).unwrap().unwrap().status;
        assert_eq!((status(ann.id), status(bob.id)), (REJECTED.to_string(), APPROVED.to_string()), "Bob's stays open");
        assert!(closed_by(arrived.clone(), false, None).is_empty(), "an account not known closes none");
        assert_eq!(closed_by(arrived, true, Some("root")).len(), 2, "an administrator's: every asker's");
    }

    /// V2 (the review of run 8b, finding 2): Ann and Bob asked for one album, by its one release group, and Lidarr was told to stop
    /// when it arrived. Ann's Delete of the arrival closes hers alone and leaves Bob a fetcher: Lidarr is not told to stop, hers says it
    /// goes on, and his is handed to Lidarr again, its "told to stop: it arrived" gone. An administrator's Delete of the next arrival,
    /// no request left, tells Lidarr to stop.
    #[tokio::test]
    async fn a_requesters_delete_leaves_the_other_asker_a_fetcher() {
        let serve = served();
        let group = "00000000-0000-4000-8000-000000000310";
        let record = record_of_album(serve.catalogue(), Some(group), "Glass Harbour", "Two Rooms", None, None).unwrap();
        let ask = |user: &str| {
            let fetched = Some(format!("Lidarr added it and is looking for it; {STOPPED_ON_ARRIVAL}"));
            let r = Request { user: AccountId::from_raw(user) /* I2: requests next */, album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("k-{user}")), release_group: Some(group.into()), at: 100, fetched, ..asked_for(record) };
            Request { id: serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &r)).unwrap(), ..r }
        };
        let (ann, bob) = (ask("ann"), ask("bob"));
        let (arrived, open) = (arrived_for(&serve.library, &serve.catalogue, &serve.userdata, record, Some(200)).await, open_of(&serve.library, &serve.catalogue, &serve.userdata, record).await);
        assert_eq!((arrived.len(), open.len()), (2, 2), "both asked for it, by one group");
        let lidarr = Wanting::default();
        assert!(deleted(Some(&lidarr), true, &serve.library, &serve.catalogue, &serve.userdata, &closed_by(arrived, false, Some("ann")), open, Some(&lidarrs_copy()), None).await, "Lidarr goes on");
        assert_eq!(*lidarr.3.lock().unwrap(), [format!("failed {group}"), "want".to_string()], "U5: its grab marked failed first");
        assert!(lidarr.1.lock().unwrap().is_empty(), "Lidarr not told to stop: Bob's still wants it");
        assert_eq!(*lidarr.0.lock().unwrap(), [(Some(group.to_string()), "Glass Harbour".to_string(), "Two Rooms".to_string())], "Bob's handed to it again");
        let now = |id: i64| serve.userdata.request(id).unwrap().unwrap();
        assert_eq!((now(ann.id).status, now(bob.id).status), (REJECTED.to_string(), APPROVED.to_string()));
        assert!(now(ann.id).fetched.unwrap().ends_with(LIDARR_KEPT), "hers says Lidarr goes on");
        // X2, DW1': her line ended in the arrival's stop; the one it says now takes its place, so it reads again. Red first: both.
        assert_eq!(now(ann.id).fetched.as_deref(), Some(format!("Lidarr added it and is looking for it; {LIDARR_KEPT}").as_str()), "one stop");
        assert!(matches!(cratarr_requests::app::handover::line_of(now(ann.id).fetched.as_deref()), cratarr_requests::app::handover::Line::Handed(h) if h.lidarr == Lidarr::KeptForAnother));
        assert_eq!(now(bob.id).fetched.unwrap(), format!("Lidarr added it and is looking for it; {SOULSEEK_SEARCHES}"), "his no longer told to stop");
        let (arrived, open) = (arrived_for(&serve.library, &serve.catalogue, &serve.userdata, record, Some(200)).await, open_of(&serve.library, &serve.catalogue, &serve.userdata, record).await);
        assert!(!deleted(Some(&lidarr), false, &serve.library, &serve.catalogue, &serve.userdata, &closed_by(arrived, true, Some("root")), open, Some(&lidarrs_copy()), None).await, "none left");
        assert_eq!(*lidarr.1.lock().unwrap(), [group.to_string()], "Lidarr told to stop");
        assert_eq!(now(bob.id).status, REJECTED);
    }

    /// U5 (the review of 8c/8d, finding 5), changed by RF3 (the review of runs 11 and 12, RB3; V2): Ann's Delete of a copy Lidarr
    /// brought, Bob's request left, and Lidarr's history holds no grab of it: no grab is marked, and Lidarr goes on for Bob's (never
    /// told to stop, asked to want it again), Soulseek too. A copy Soulseek brought leaves Lidarr to go on, no grab asked after.
    #[tokio::test]
    async fn a_lidarr_copy_whose_grab_is_not_found_leaves_lidarr_fetching() {
        let serve = served();
        let group = "00000000-0000-4000-8000-000000000312";
        let record = record_of_album(serve.catalogue(), Some(group), "Glass Harbour", "Two Rooms", None, None).unwrap();
        let ask = |user: &str| {
            let fetched = Some(format!("Lidarr added it and is looking for it; {STOPPED_ON_ARRIVAL}"));
            let r = Request { user: AccountId::from_raw(user) /* I2: requests next */, album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("k-{user}")), release_group: Some(group.into()), at: 100, fetched, ..asked_for(record) };
            Request { id: serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &r)).unwrap(), ..r }
        };
        let (ann, bob) = (ask("ann"), ask("bob"));
        let (arrived, open) = (arrived_for(&serve.library, &serve.catalogue, &serve.userdata, record, Some(200)).await, open_of(&serve.library, &serve.catalogue, &serve.userdata, record).await);
        let lidarr = Wanting::default();
        lidarr.4.store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(deleted(Some(&lidarr), true, &serve.library, &serve.catalogue, &serve.userdata, &closed_by(arrived, false, Some("ann")), open, Some(&lidarrs_copy()), None).await, "Lidarr goes on");
        assert_eq!(*lidarr.3.lock().unwrap(), [format!("failed {group}"), "want".to_string()], "asked for its grab (none found), then to want it for Bob's");
        assert!(lidarr.1.lock().unwrap().is_empty(), "never told to stop while Bob asks");
        let now = |id: i64| serve.userdata.request(id).unwrap().unwrap();
        assert_eq!((now(ann.id).status, now(bob.id).status), (REJECTED.to_string(), APPROVED.to_string()));
        assert!(now(ann.id).fetched.unwrap().ends_with(LIDARR_KEPT), "hers says Lidarr goes on");
        assert_eq!(now(bob.id).fetched.unwrap(), format!("Lidarr added it and is looking for it; {SOULSEEK_SEARCHES}"), "Lidarr and Soulseek look for Bob's");
        // A copy Soulseek brought: Lidarr goes on for the one left, no grab asked after.
        let carol = ask("carol");
        let (arrived, open) = (arrived_for(&serve.library, &serve.catalogue, &serve.userdata, record, Some(200)).await, open_of(&serve.library, &serve.catalogue, &serve.userdata, record).await);
        let lidarr = Wanting::default();
        assert!(deleted(Some(&lidarr), true, &serve.library, &serve.catalogue, &serve.userdata, &closed_by(arrived, false, Some("bob")), open, Some(&soulseeks_copy()), None).await);
        assert_eq!(*lidarr.3.lock().unwrap(), ["want".to_string()], "no grab asked after: Carol's handed to it");
        assert_eq!(now(carol.id).status, APPROVED);
    }

    /// U5: only an approved request left keeps a fetcher. A pending one alone is no reason to fetch: Ann's Delete of her arrival tells
    /// Lidarr to stop, and Bob's pending request stays as it is, handed to no one.
    #[tokio::test]
    async fn a_delete_leaves_no_fetcher_for_a_pending_request_alone() {
        let serve = served();
        let group = "00000000-0000-4000-8000-000000000313";
        let record = record_of_album(serve.catalogue(), Some(group), "Glass Harbour", "Two Rooms", None, None).unwrap();
        let ask = |user: &str, status: &str| {
            let r = Request { user: AccountId::from_raw(user) /* I2: requests next */, album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("k-{user}")), release_group: Some(group.into()), at: 100, status: status.into(), ..asked_for(record) };
            Request { id: serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &r)).unwrap(), ..r }
        };
        let (_ann, bob) = (ask("ann", APPROVED), ask("bob", PENDING));
        let (arrived, open) = (arrived_for(&serve.library, &serve.catalogue, &serve.userdata, record, Some(200)).await, open_of(&serve.library, &serve.catalogue, &serve.userdata, record).await);
        assert_eq!((arrived.len(), open.len()), (1, 2), "arrived for Ann's; both open");
        let lidarr = Wanting::default();
        assert!(!deleted(Some(&lidarr), false, &serve.library, &serve.catalogue, &serve.userdata, &closed_by(arrived, false, Some("ann")), open, Some(&lidarrs_copy()), None).await, "no fetcher goes on");
        assert_eq!(*lidarr.1.lock().unwrap(), [group.to_string()], "Lidarr told to stop");
        assert!(lidarr.3.lock().unwrap().is_empty(), "no grab marked, nothing wanted");
        let now = serve.userdata.request(bob.id).unwrap().unwrap();
        assert_eq!((now.status.as_str(), now.fetched), (PENDING, None), "Bob's pending, as it was");
    }

    /// U5: the requests left are read again once the copy has gone: Bob's, cancelled while the Delete ran, is not handed to Lidarr
    /// again, and Lidarr is told to stop.
    #[tokio::test]
    async fn a_request_cancelled_during_a_delete_is_not_handed_again() {
        let serve = served();
        let group = "00000000-0000-4000-8000-000000000314";
        let record = record_of_album(serve.catalogue(), Some(group), "Glass Harbour", "Two Rooms", None, None).unwrap();
        let ask = |user: &str| {
            let r = Request { user: AccountId::from_raw(user) /* I2: requests next */, album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("k-{user}")), release_group: Some(group.into()), at: 100, ..asked_for(record) };
            Request { id: serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &r)).unwrap(), ..r }
        };
        let (_ann, bob) = (ask("ann"), ask("bob"));
        let (arrived, open) = (arrived_for(&serve.library, &serve.catalogue, &serve.userdata, record, Some(200)).await, open_of(&serve.library, &serve.catalogue, &serve.userdata, record).await);
        assert_eq!(open.len(), 2);
        assert!(serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_request_status(ud_tx, bob.id, APPROVED, CANCELLED, None, None)).unwrap(), "Bob takes his back meanwhile");
        let lidarr = Wanting::default();
        assert!(!deleted(Some(&lidarr), false, &serve.library, &serve.catalogue, &serve.userdata, &closed_by(arrived, false, Some("ann")), open, Some(&lidarrs_copy()), None).await);
        assert!(lidarr.0.lock().unwrap().is_empty() && lidarr.3.lock().unwrap().is_empty(), "nothing handed again");
        assert_eq!(*lidarr.1.lock().unwrap(), [group.to_string()], "Lidarr told to stop");
        assert_eq!(serve.userdata.request(bob.id).unwrap().unwrap().status, CANCELLED);
    }

    /// A deleted copy in a library naming Lidarr (U5's tests): Lidarr's whatever its history says.
    fn lidarrs_copy() -> DeletedCopy {
        DeletedCopy { fetcher: Some("lidarr".into()), folder: "Glass Harbour/Two Rooms".into() }
    }

    /// A deleted copy in Soulseek's library: Lidarr is not asked of it.
    fn soulseeks_copy() -> DeletedCopy {
        DeletedCopy { fetcher: Some(cratarr_requests::app::soulseek::FETCHER.into()), folder: "Glass Harbour/Two Rooms".into() }
    }

    /// T9's shape: Ann and Bob ask for Salt Meridian's Both Shores by the release group Lidarr knows (`fake::GROUP`), Lidarr told to
    /// stop when it arrived for both. Ann's and Bob's requests, those it arrived for, and those open.
    async fn both_shores_asked(serve: &Serve) -> (Request, Request, Vec<Request>, Vec<Request>) {
        let group = cratarr_fetchers::lidarr::fake::GROUP;
        let record = record_of_album(serve.catalogue(), Some(group), "Salt Meridian", "Both Shores", Some(2018), None).unwrap();
        let ask = |user: &str| {
            let fetched = Some(format!("Lidarr added it and is looking for it; {STOPPED_ON_ARRIVAL}"));
            let r = Request { user: AccountId::from_raw(user) /* I2: requests next */, album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("k-{user}")), release_group: Some(group.into()), at: 100, fetched, ..asked_for(record) };
            Request { id: serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &r)).unwrap(), ..r }
        };
        let (ann, bob) = (ask("ann"), ask("bob"));
        let (arrived, open) = (arrived_for(&serve.library, &serve.catalogue, &serve.userdata, record, Some(200)).await, open_of(&serve.library, &serve.catalogue, &serve.userdata, record).await);
        assert_eq!((arrived.len(), open.len()), (2, 2), "it arrived for both, asked by one group");
        (ann, bob, arrived, open)
    }

    /// T9.1, T9.4 (the review of run 10, finding 9): Ann deletes her arrival, Bob still asking. Lidarr's history holds grab 50, D1's,
    /// whose tracks it imported into the copy's folder as its own container names it (`/data/music/...`; Cratarr's copy at
    /// `Salt Meridian/Both Shores (2018)` in a library naming no fetcher, OQ-J), and grab 52, D2's, newer and still downloading for
    /// Bob: exactly one grab is marked failed, 50, and Lidarr goes on for Bob. Lidarr away, answering 503 or not in time: no grab
    /// marked, Lidarr not asked again now, Soulseek looks for Bob's meanwhile, and the warning is logged once; the Delete says Lidarr
    /// goes on, as it does once it answers (RF3: `lidarr_away_at_a_delete_is_asked_again_for_the_askers_left_once_it_answers`).
    #[tokio::test]
    async fn only_the_grab_whose_import_is_the_deleted_copy_is_marked_failed() {
        use cratarr_fetchers::lidarr::fake;
        let copy = DeletedCopy { fetcher: None, folder: "Salt Meridian/Both Shores (2018)".into() };
        let imported = || fake::imports("D1", "/data/music/Salt Meridian/Both Shores (2018)", "2026-11-10");
        let now = |serve: &Serve, id: i64| serve.userdata.request(id).unwrap().unwrap();
        let serve = served();
        let (ann, bob, arrived, open) = both_shores_asked(&serve).await;
        let (url, seen) = fake::lidarr(fake::Mode::Answers, imported()).await;
        assert!(deleted(Some(&faked(&url, None)), true, &serve.library, &serve.catalogue, &serve.userdata, &closed_by(arrived, false, Some("ann")), open, Some(&copy), None).await, "Lidarr goes on for Bob");
        assert_eq!(seen.writes(), ["failed 50", "monitor [7] true", "search [7]"], "D1's grab alone marked, never 52; Bob's handed to Lidarr again");
        assert_eq!(seen.reads(), ["history 3", "history 1"]);
        assert!(seen.refused().is_empty(), "{:?}", seen.refused());
        assert_eq!((now(&serve, ann.id).status, now(&serve, bob.id).status), (REJECTED.to_string(), APPROVED.to_string()));
        assert_eq!(now(&serve, bob.id).fetched.unwrap(), format!("Lidarr is looking for it; {SOULSEEK_SEARCHES}"));
        for mode in [fake::Mode::Away, fake::Mode::Slow] {
            let serve = served();
            let (ann, bob, arrived, open) = both_shores_asked(&serve).await;
            let (url, seen) = fake::lidarr(mode, imported()).await;
            let log = Logged::default();
            let writer = log.clone();
            let _logging = cratarr_core::diagnostics::testing::log_here(tracing_subscriber::fmt().with_writer(move || writer.clone()).with_ansi(false).with_max_level(tracing::Level::INFO).finish());
            let lidarr = faked(&url, Some(std::time::Duration::from_millis(300)));
            assert!(deleted(Some(&lidarr), true, &serve.library, &serve.catalogue, &serve.userdata, &closed_by(arrived, false, Some("ann")), open, Some(&copy), None).await, "Lidarr goes on, once it answers ({mode:?})");
            assert!(seen.writes().is_empty(), "no grab marked, nothing wanted ({mode:?}): {:?}", seen.writes());
            assert_eq!((now(&serve, ann.id).status, now(&serve, bob.id).status), (REJECTED.to_string(), APPROVED.to_string()));
            assert_eq!(now(&serve, bob.id).fetched.unwrap(), format!("{LIDARR_AWAY}; {SOULSEEK_SEARCHES}"), "Soulseek looks for Bob's meanwhile ({mode:?})");
            let text = log.text();
            let warned: Vec<&str> = text.lines().filter(|l| l.contains("WARN")).collect();
            assert_eq!(warned.len(), 1, "the warning once ({mode:?}): {text}");
            assert!(warned[0].contains("Lidarr is asked again once it answers"), "{text}");
        }
    }

    /// T9.2: files dropped by hand into Lidarr's library at `Salt Meridian/Both Shores (2018)`, Lidarr's history holding imports of the
    /// album elsewhere only (a folder whose name begins alike, another artist's folder of that name): no grab marked, and, changed by
    /// design (RF3, the review of runs 11 and 12, RB3; V2), Lidarr goes on for Bob's: never told to stop, his handed to it again, and
    /// Soulseek looks too; Ann's says Lidarr goes on. Alike where the library names Lidarr (`Lidarr { failed: false }`) and where it
    /// names no fetcher (staging's `lidarr-music`: `Nobody`).
    #[tokio::test]
    async fn a_hand_dropped_copy_marks_no_grab() {
        use cratarr_fetchers::lidarr::fake;
        for fetcher in [Some("lidarr"), None] {
            let serve = served();
            let (ann, bob, arrived, open) = both_shores_asked(&serve).await;
            let elsewhere = [
                fake::imports("D1", "/data/music/Salt Meridian/Both Shores (2018) (Deluxe)", "2026-11-10"),
                fake::imports("D3", "/data/music/Other Artist/Both Shores (2018)", "2026-11-11"),
            ]
            .concat();
            let copy = DeletedCopy { fetcher: fetcher.map(str::to_string), folder: "Salt Meridian/Both Shores (2018)".into() };
            let is = whose(Some(&faked(&fake::lidarr(fake::Mode::Answers, elsewhere.clone()).await.0, None)), &copy, Some(fake::GROUP)).await;
            assert_eq!(is, if fetcher.is_some() { Whose::Lidarr { failed: false } } else { Whose::Nobody }, "{fetcher:?}");
            let (url, seen) = fake::lidarr(fake::Mode::Answers, elsewhere).await;
            assert!(deleted(Some(&faked(&url, None)), true, &serve.library, &serve.catalogue, &serve.userdata, &closed_by(arrived, false, Some("ann")), open, Some(&copy), None).await, "Lidarr goes on ({fetcher:?})");
            assert_eq!(seen.writes(), ["monitor [7] true", "search [7]"], "no POST, never told to stop: Bob's handed to Lidarr again ({fetcher:?})");
            assert_eq!(seen.reads(), ["history 3"], "its imports read, no grab ({fetcher:?})");
            assert!(seen.refused().is_empty(), "{:?}", seen.refused());
            let now = |id: i64| serve.userdata.request(id).unwrap().unwrap();
            assert_eq!((now(ann.id).status, now(bob.id).status), (REJECTED.to_string(), APPROVED.to_string()));
            assert!(now(ann.id).fetched.unwrap().ends_with(LIDARR_KEPT), "hers says Lidarr goes on ({fetcher:?})");
            assert_eq!(now(bob.id).fetched.unwrap(), format!("Lidarr is looking for it; {SOULSEEK_SEARCHES}"), "Lidarr and Soulseek look for Bob's ({fetcher:?})");
        }
    }

    /// RF3 (the review of runs 11 and 12, RB3; V2: "Lidarr keeps looking for them, and so does Soulseek"): Ann deletes her arrival,
    /// Bob still asking, and Lidarr's history marks no grab of it (`Lidarr { failed: false }`): a manual import into the copy's folder
    /// (its imports carry no `downloadId`), a download whose grab is not in the history, or, the library naming Lidarr, a history
    /// cleaned of the album's imports. Each time Lidarr keeps fetching for Bob's: never told to stop, his handed to it again, Soulseek
    /// too, and Ann's says Lidarr goes on. Never a grab marked.
    #[tokio::test]
    async fn a_delete_whose_grab_is_not_found_leaves_lidarr_fetching_for_the_askers_left() {
        use cratarr_fetchers::lidarr::fake;
        let into = "/data/music/Salt Meridian/Both Shores (2018)";
        let manual: Vec<serde_json::Value> = fake::imports("D1", into, "2026-11-10")
            .into_iter()
            .map(|mut i| {
                i.as_object_mut().unwrap().remove("downloadId");
                i
            })
            .collect();
        let cases = [
            ("a manual import", None, manual, vec!["history 3"]),
            ("a grab not in the history", None, fake::imports("D9", into, "2026-11-10"), vec!["history 3", "history 1"]),
            ("a history cleaned", Some("lidarr"), Vec::new(), vec!["history 3"]),
        ];
        for (case, fetcher, imports, reads) in cases {
            let copy = DeletedCopy { fetcher: fetcher.map(str::to_string), folder: "Salt Meridian/Both Shores (2018)".into() };
            let is = whose(Some(&faked(&fake::lidarr(fake::Mode::Answers, imports.clone()).await.0, None)), &copy, Some(fake::GROUP)).await;
            assert_eq!(is, Whose::Lidarr { failed: false }, "{case}");
            let serve = served();
            let (ann, bob, arrived, open) = both_shores_asked(&serve).await;
            let (url, seen) = fake::lidarr(fake::Mode::Answers, imports).await;
            assert!(deleted(Some(&faked(&url, None)), true, &serve.library, &serve.catalogue, &serve.userdata, &closed_by(arrived, false, Some("ann")), open, Some(&copy), None).await, "Lidarr goes on ({case})");
            assert_eq!(seen.reads(), reads, "{case}");
            assert_eq!(seen.writes(), ["monitor [7] true", "search [7]"], "no grab marked, never told to stop: Bob's handed to Lidarr again ({case})");
            assert!(seen.refused().is_empty(), "{case}: {:?}", seen.refused());
            let now = |id: i64| serve.userdata.request(id).unwrap().unwrap();
            assert_eq!((now(ann.id).status, now(bob.id).status), (REJECTED.to_string(), APPROVED.to_string()), "{case}");
            assert!(now(ann.id).fetched.unwrap().ends_with(LIDARR_KEPT), "hers says Lidarr goes on ({case})");
            assert_eq!(now(bob.id).fetched.unwrap(), format!("Lidarr is looking for it; {SOULSEEK_SEARCHES}"), "Lidarr and Soulseek look for Bob's ({case})");
        }
    }

    /// RF3 (RB3's last case: "Nothing puts Lidarr back when Lidarr returns"): Lidarr away at Ann's Delete (503 to everything), Bob
    /// and Carol still asking. No grab is marked and Lidarr is not asked again now: Bob's and Carol's are Soulseek's meanwhile, each
    /// line saying Lidarr is asked again once it answers, and the Delete says Lidarr goes on (its entry keeps Lidarr fetching, which
    /// Incoming's handler puts back once Lidarr answers: `incoming`'s `a_delete_that_left_a_request_has_lidarr_go_on`). Carol takes
    /// hers back. A round while Lidarr is still away hands nothing and keeps Bob's line; once it answers, the round hands Bob's to
    /// Lidarr (it monitors the album again and searches), his line Lidarr's and Soulseek's; the next round asks nothing more. Never
    /// Carol's, taken back, or Ann's, closed, handed; never a grab marked.
    #[tokio::test]
    async fn lidarr_away_at_a_delete_is_asked_again_for_the_askers_left_once_it_answers() {
        use cratarr_fetchers::lidarr::fake;
        let serve = served();
        let (ann, bob, _, _) = both_shores_asked(&serve).await;
        let record = bob.record.unwrap();
        let carol = {
            let r = Request { id: 0, user: AccountId::from_raw("carol"), album_key: cratarr_domain::ids::AlbumKey::from_raw("k-carol"), ..bob.clone() };
            Request { id: serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &r)).unwrap(), ..r }
        };
        let (arrived, open) = (arrived_for(&serve.library, &serve.catalogue, &serve.userdata, record, Some(200)).await, open_of(&serve.library, &serve.catalogue, &serve.userdata, record).await);
        assert_eq!((arrived.len(), open.len()), (3, 3), "it arrived for all three");
        let copy = DeletedCopy { fetcher: None, folder: "Salt Meridian/Both Shores (2018)".into() };
        let (url, seen) = fake::lidarr(fake::Mode::Away, fake::imports("D1", "/data/music/Salt Meridian/Both Shores (2018)", "2026-11-10")).await;
        let lidarr = faked(&url, None);
        assert!(deleted(Some(&lidarr), true, &serve.library, &serve.catalogue, &serve.userdata, &closed_by(arrived, false, Some("ann")), open, Some(&copy), None).await, "Lidarr goes on, once it answers");
        let line = |id: i64| now_of(&serve, id).fetched.unwrap();
        let meanwhile = format!("{LIDARR_AWAY}; {SOULSEEK_SEARCHES}");
        assert_eq!((line(bob.id), line(carol.id)), (meanwhile.clone(), meanwhile.clone()), "Soulseek's meanwhile, Lidarr asked again once it answers");
        assert!(seen.writes().is_empty(), "no grab marked, nothing wanted while it is away: {:?}", seen.writes());
        cancel(None, &own_stores(&serve), &AccountId::from_raw("carol"), carol.id, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let house = Copies::none();
        let h = Hands { lidarr: Some(&lidarr), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        let at = cratarr_core::app::moment::now_secs();
        round_with(&h, &own_stores(&serve), at, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(seen.writes().is_empty(), "still away: nothing handed: {:?}", seen.writes());
        assert_eq!(line(bob.id), meanwhile, "Bob's line kept for the next round");
        seen.answers(fake::Mode::Answers);
        round_with(&h, &own_stores(&serve), at, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(seen.writes(), ["monitor [7] true", "search [7]"], "Bob's handed to Lidarr once it answers, Carol's never");
        assert_eq!(line(bob.id), format!("Lidarr is looking for it; {SOULSEEK_SEARCHES}"), "his line Lidarr's and Soulseek's");
        round_with(&h, &own_stores(&serve), at, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(seen.writes().len(), 2, "the next round asks nothing more: {:?}", seen.writes());
        assert!(seen.refused().is_empty(), "{:?}", seen.refused());
        let status = |id: i64| now_of(&serve, id).status;
        assert_eq!((status(ann.id), status(bob.id), status(carol.id)), (REJECTED.to_string(), APPROVED.to_string(), CANCELLED.to_string()));
    }

    /// W4: deleting a copy that was there before the request was asked changes nothing of it.
    #[tokio::test]
    async fn deleting_an_older_copy_leaves_the_request_alone() {
        let serve = served();
        let record = record_of_album(serve.catalogue(), None, "Glass Harbour", "Quiet Lanes", None, None).unwrap();
        let r = filed(&serve, Request { at: 300, ..asked_for(record) });
        assert!(arrived_for(&serve.library, &serve.catalogue, &serve.userdata, record, Some(200)).await.is_empty());
        assert!(arrived_for(&serve.library, &serve.catalogue, &serve.userdata, record, None).await.is_empty(), "nor one whose coming is not known");
        assert_eq!(serve.userdata.request(r.id).unwrap().unwrap().status, APPROVED);
    }

    /// T5.5: a Want whose copy cannot be made (its own music not made, its copies not read, its copy not listed) says why in the
    /// log, as a warning of `requests` naming its request and record, and on its line, never "Already in the library", and asks no
    /// fetcher of a record held; no own music, or a copy there already, says nothing new.
    #[tokio::test]
    async fn a_want_that_cannot_copy_says_why_in_the_log() {
        let serve = served();
        let owned = serve.catalogue().record_for_tests("Harbour Lights", 2);
        let r = filed(&serve, asked_for(owned));
        let log = Logged::default();
        let writer = log.clone();
        let subscriber = tracing_subscriber::fmt().with_writer(move || writer.clone()).with_ansi(false).with_max_level(tracing::Level::INFO).finish();
        let _logging = tracing::subscriber::set_default(subscriber);
        let lidarr = Wanting::default();
        for why in ["its own music could not be made: no room", "its copies could not be read: the catalogue is busy", "its copies could not be read: its record is not listed"] {
            let said = hand_after(Some(&lidarr), false, &serve.library, &serve.catalogue, &serve.userdata, &r, WantCopy::Failed(why.into())).await;
            assert_eq!(said, format!("{NOT_COPIED}: {why}"));
            assert_ne!(said, ALREADY_HAD);
            let text = log.text();
            assert!(text.lines().any(|l| l.contains("WARN") && l.contains("requests") && l.contains(why) && l.contains(&format!("record {owned}"))), "{text}");
        }
        assert!(lidarr.0.lock().unwrap().is_empty(), "held: no fetcher asked");
        log.0.lock().unwrap().clear();
        assert_eq!(hand_after(Some(&lidarr), false, &serve.library, &serve.catalogue, &serve.userdata, &r, WantCopy::Nothing).await, ALREADY_HAD, "no own music, or one there already: as before");
        assert!(!log.text().contains("WARN"), "and nothing to warn of: {}", log.text());
    }

    /// S.2 (cases 1 and 2): Music's lone copy whose three files each say eight tracks is short by its clean tags (read from the
    /// catalogue as the choice reads them), though `copies.short` says whole: no copy for Ann, and her Want goes to the fetchers
    /// as a record not held whole, never "Copied into your music". Ten files with no totals cannot say: copied, as today.
    #[tokio::test]
    async fn a_want_copies_only_a_copy_not_known_short() {
        use cratarr_catalogue::catalogue::identity::Judged;
        use cratarr_libraries::catalogue::identity::lacks;
        use cratarr_index::serve::copies::Copy;
        use cratarr_domain::settings::LibraryKind as Kind;
        use cratarr_base::{app::albums_base::Chosen, app::albums_base::want_copy};
        let serve = served();
        let owned = serve.catalogue().record_for_tests("Other Room", 8);
        // Music's three files saying eight (folder 0), and five more saying no total (folder 1).
        for (folder, dir, n, number) in [(0, "A", 1, "1/8"), (0, "A", 2, "2/8"), (0, "A", 3, "3/8"), (1, "B", 4, "1"), (1, "B", 5, "2")] {
            let rel = format!("{dir}/Other Room/{n}.mp3");
            serve.catalogue().execute_for_tests(&format!("INSERT INTO files (folder, rel, size, mtime, track) VALUES ({folder}, '{rel}', 1, 1, {n})"));
            serve.catalogue().execute_for_tests(&format!(
                "INSERT INTO tags (folder, rel, n, raw, name, value) VALUES ({folder}, '{rel}', 0, 'tracknumber', 'tracknumber', '{number}'), ({folder}, '{rel}', 1, 'discnumber', 'discnumber', '1')"
            ));
        }
        let lone = |folder: i64, dir: &str| Copy { folder: cratarr_domain::ids::FolderKey::of_row(folder), dir: dir.into(), kind: Kind::Main, order: 0, format: Some("MP3".into()), min_kbps: Some(320), bits: None, rate: None, short: false, added: Some(1) };
        let judged = |folder: i64, dir: &str| lacks(&Judged { files: serve.catalogue().numbers_under(cratarr_domain::ids::FolderKey::of_row(folder), dir).unwrap().into_iter().map(|(_, n)| n).collect(), ..Judged::default() });
        // 1. Three files, each saying eight: short.
        assert_eq!(serve.catalogue().numbers_under(cratarr_domain::ids::FolderKey::of_row(0), "A/Other Room").unwrap().len(), 3);
        assert_eq!(want_copy(&[(lone(0, "A/Other Room"), judged(0, "A/Other Room"))], Some(2), &[]), Chosen::NoneWhole);
        let r = filed(&serve, asked_for(owned));
        let lidarr = Wanting::default();
        let said = hand_after(Some(&lidarr), false, &serve.library, &serve.catalogue, &serve.userdata, &r, WantCopy::NoneWhole).await;
        assert!(said != COPIED_INTO_OWN && said != ALREADY_HAD, "{said}");
        assert_eq!(lidarr.0.lock().unwrap().len(), 1, "to the fetchers, as a record not held whole");
        // 2. Files with no totals: the tags cannot say, which copies.
        assert_eq!(want_copy(&[(lone(1, "B/Other Room"), judged(1, "B/Other Room"))], Some(2), &[]), Chosen::From(1, "B/Other Room".into()));
    }

    /// A3.1.1: a Want of a record whose one copy went (deleted outside Cratarr, its tracks within their day) or sits in a parked
    /// library: handed to the fetchers, never "Already in the library"; the requests' round delivers neither.
    #[tokio::test]
    async fn a_want_of_a_copy_gone_or_parked_is_fetched_and_never_delivered() {
        let serve = served();
        let cat = serve.catalogue();
        let gone = cat.record_for_tests("Gone Copy", 2);
        cat.copy_for_tests(gone, cratarr_domain::ids::FolderKey::of_row(0));
        cat.execute_for_tests(&format!("UPDATE files SET gone_at = {} WHERE track IN (SELECT id FROM tracks WHERE record = {gone})", cratarr_core::app::moment::now_secs()));
        let parked = cat.record_for_tests("Parked Copy", 2);
        cat.copy_for_tests(parked, cratarr_domain::ids::FolderKey::of_row(-1));
        for record in [gone, parked] {
            let r = filed(&serve, asked_for(record));
            let lidarr = Wanting::default();
            let said = hand_to(Some(&lidarr), false, &serve.library, &serve.catalogue, &serve.userdata, &r).await;
            assert_ne!(said, ALREADY_HAD, "{record}");
            assert_eq!(lidarr.0.lock().unwrap().len(), 1, "{record}: to the fetchers");
        }
        assert!(deliver_in(&serve.userdata, cat, &[(0, cratarr_domain::settings::LibraryKind::Main)], None).is_empty(), "the round delivers neither");
    }

    /// W3 (F4): a Want of an album the library has is handed to no fetcher: Lidarr is not asked (it would fetch it again where its
    /// folder no longer holds it), and nothing says Soulseek searches for it. It reads as had.
    #[tokio::test]
    async fn a_want_of_a_had_album_is_not_handed_to_lidarr() {
        let serve = served();
        let owned = serve.catalogue().record_for_tests("Harbour Lights", 2);
        let r = filed(&serve, asked_for(owned));
        let lidarr = Wanting::default();
        assert_eq!(hand_to(Some(&lidarr), true, &serve.library, &serve.catalogue, &serve.userdata, &r).await, ALREADY_HAD);
        assert!(lidarr.0.lock().unwrap().is_empty(), "Lidarr not asked");
        let wanted = record_of_album(serve.catalogue(), None, "Glass Harbour", "Quiet Lanes", None, None).unwrap();
        let mut other = asked_for(wanted);
        other.id = serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &other)).unwrap();
        hand_to(Some(&lidarr), false, &serve.library, &serve.catalogue, &serve.userdata, &other).await;
        assert_eq!(lidarr.0.lock().unwrap().len(), 1, "one not had is handed over");
    }

    /// W2 (B2): a Want's release group and Bandcamp page are never written onto an owned record found by its names: the had rule
    /// would count another album had. The request keeps the group it asked with.
    #[tokio::test]
    async fn an_asked_group_is_never_written_onto_an_owned_record_found_by_names() {
        let serve = served();
        let cat = serve.catalogue();
        let owned = cat.record_for_tests("Two Rooms", 2);
        let group = "00000000-0000-4000-8000-000000000302";
        let record = record_of_album_in(&serve.catalogue, &serve.userdata, Some(group.into()), "Glass Harbour", "Two Rooms", None, None, Some("https://glassharbour.bandcamp.com/album/two-rooms".into())).await.unwrap();
        assert_eq!(record, owned, "its own names, nothing it holds against them");
        let asked = asked_of(cat, record, None, Some(group.into())).unwrap();
        assert_eq!(asked.release_group.as_deref(), Some(group), "the request keeps what it asked");
        assert!(cat.references_of(&cratarr_domain::ids::served::record(owned)).unwrap().is_empty(), "nothing written onto the owned record");
    }

    /// R30 (N15): who asked for what is kept with the marks (`MARKS_KEEP`): the Albums page, asking at every open, reads the
    /// requests and their records once in that while; a request made meanwhile shows once it has passed.
    #[test]
    fn requesters_are_kept_with_the_marks() {
        let serve = served();
        let first = record_of_album(serve.catalogue(), None, "Glass Harbour", "Tide Tables", None, None).unwrap();
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &asked_for(first))).unwrap();
        let requesters = ServedRequesters::new(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone());
        assert_eq!(requesters.read().len(), 1);
        let second = record_of_album(serve.catalogue(), None, "Glass Harbour", "Two Rooms", None, None).unwrap();
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &asked_for(second))).unwrap();
        assert_eq!(requesters.read().len(), 1, "kept, not read again");
    }

    /// R22 (the owner's GROUCH request, as production's copy holds it, made up: FX01's 12): asked by the label's account with no
    /// release group, it takes the record the artist's discography made of its split names, and Lidarr is asked with that record's
    /// group, by its names.
    #[tokio::test]
    async fn a_label_named_request_asks_lidarr_with_its_discography_records_group() {
        let d = std::env::temp_dir().join(format!("cratarr-requests-label-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        cratarr_discography::discography_catalogue::records::data_0_18(&d).unwrap();
        let serve = Serve::open_on(Some(&d), &|_| None, Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(Some(&d.join("catalogue.sqlite")), vec![std::path::PathBuf::from("/music")]).unwrap())).unwrap();
        let r = serve.userdata.requests(None, Some(APPROVED), LIST).unwrap().into_iter().find(|r| r.id == 12).unwrap();
        assert_eq!(r.release_group, None, "asked with none");
        let lidarr = Wanting::default();
        hand_to(Some(&lidarr), false, &serve.library, &serve.catalogue, &serve.userdata, &r).await;
        assert_eq!(lidarr.0.lock().unwrap()[0], (Some("00000000-0000-4000-8000-000000000116".to_string()), "Tape Club".to_string(), "Long Player".to_string()));
        drop(serve);
        std::fs::remove_dir_all(&d).ok();
    }

    /// DW13'' (b): "Ask Lidarr again" hands a Want Lidarr didn't know to Lidarr alone again, Soulseek's part kept; its asker or one
    /// who answers requests may; not another asker, not one Lidarr took, not with Lidarr off. Red first: nothing asked Lidarr again
    /// about a Want it didn't know while Soulseek searched (no red mark, so no Retry).
    #[tokio::test]
    async fn ask_lidarr_by_hand_hands_a_want_it_didnt_know_to_lidarr_alone() {
        let serve = served();
        let record = record_of_album(serve.catalogue(), None, "Rowan Fell", "Quiet Lanes", None, None).unwrap();
        let unknown = "Not handed over to Lidarr: Lidarr does not know Quiet Lanes by Rowan Fell; Soulseek searches for it";
        let r = filed(&serve, Request { status: APPROVED.into(), fetched: Some(unknown.into()), ..asked_for(record) });
        let as_ = |who: &str| cratarr_domain::serve::who::Acting::Account { account: AccountId::from_raw(who), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true };
        let carol = ask_lidarr_by_hand(Some(&Answering::Finding), &own_stores(&serve), &AccountId::from_raw("carol"), r.id, &as_("carol")).await;
        assert!(carol.is_err_and(|e| e.to_string().contains("another account's")), "not another asker's");
        assert!(ask_lidarr_by_hand(None, &own_stores(&serve), &r.user, r.id, &as_(r.user.as_str())).await.is_err(), "Lidarr off: nothing to ask");
        assert_eq!(now_of(&serve, r.id).fetched.as_deref(), Some(unknown), "refused: unchanged");
        let said = ask_lidarr_by_hand(Some(&Answering::Finding), &own_stores(&serve), &r.user, r.id, &as_(r.user.as_str())).await.unwrap();
        assert_eq!(said, format!("{}; {SOULSEEK_SEARCHES}", cratarr_fetchers::lidarr::LOOKING), "Lidarr took it; Soulseek's part kept");
        assert_eq!(now_of(&serve, r.id).fetched.as_deref(), Some(said.as_str()));
        assert!(ask_lidarr_by_hand(Some(&Answering::Finding), &own_stores(&serve), &r.user, r.id, &as_(r.user.as_str())).await.is_err(), "Lidarr took it: nothing to ask again");
    }

    /// K7 (P40, P44): Accept as delivered refuses another asker's request, and one whose copy did not arrive short (here none came),
    /// changing nothing; an undo token not Accept's is refused.
    #[tokio::test]
    async fn accept_short_refuses_what_did_not_arrive_short() {
        let serve = served();
        let record = record_of_album(serve.catalogue(), None, "Rowan Fell", "Quiet Lanes", None, None).unwrap();
        let r = filed(&serve, Request { status: APPROVED.into(), fetched: Some(SOULSEEK_SEARCHES.into()), ..asked_for(record) });
        let as_ = |who: &str| cratarr_domain::serve::who::Acting::Account { account: AccountId::from_raw(who), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true };
        let carol = accept_short(None, &own_stores(&serve), &AccountId::from_raw("carol"), r.id, &as_("carol")).await;
        assert!(carol.is_err_and(|e| e.to_string().contains("another account's")), "not another asker's");
        let own = accept_short(None, &own_stores(&serve), &r.user, r.id, &as_(r.user.as_str())).await;
        assert!(own.is_err_and(|e| e.to_string().contains("didn't arrive short")), "nothing arrived: nothing to accept");
        assert_eq!(now_of(&serve, r.id).status, APPROVED, "refused: unchanged");
    }

    /// DW6: Lidarr failing in itself at a hand-over (a server error: 22 of production's open Wants said "Lidarr answered 503" or
    /// "500") is away, asked again once it answers; any other status is about the record, refused. Red first: both were refused,
    /// never asked again, and Health would count them as Lidarr's refusals.
    #[tokio::test]
    async fn lidarr_failing_in_itself_at_a_hand_over_is_away() {
        let serve = served();
        let record = record_of_album(serve.catalogue(), None, "Rowan Fell", "Quiet Lanes", None, None).unwrap();
        let r = filed(&serve, asked_for(record));
        let said = hand_to(Some(&Answering::Failing(reqwest::StatusCode::SERVICE_UNAVAILABLE)), true, &serve.library, &serve.catalogue, &serve.userdata, &r).await;
        assert_eq!(said, format!("{LIDARR_AWAY}; {SOULSEEK_SEARCHES}"));
        let said = hand_to(Some(&Answering::Failing(reqwest::StatusCode::BAD_REQUEST)), true, &serve.library, &serve.catalogue, &serve.userdata, &r).await;
        assert_eq!(said, format!("Not handed over to Lidarr: Lidarr answered 400 Bad Request; {SOULSEEK_SEARCHES}"));
    }

    /// DW20: the round asks Lidarr again about every Want it was away for, as the line reads: 0.19.8's own errors (19 open on
    /// production) and Lidarr's server errors (22) too. Red first: it picked only today's away words.
    #[tokio::test]
    async fn the_round_asks_again_every_want_lidarr_was_away_for() {
        let serve = served();
        let mut ids = Vec::new();
        for (n, line) in [
            "Not handed over to Lidarr: asking Lidarr: error sending request for url (http://lidarr.test:8686/api/v1/album/lookup); Soulseek searches for it",
            "Not handed over to Lidarr: Lidarr answered 503 Service Unavailable; Soulseek searches for it",
            "Not handed over to Lidarr: away, asked again once it answers; Soulseek searches for it",
        ]
        .into_iter()
        .enumerate()
        {
            let record = record_of_album(serve.catalogue(), None, "Rowan Fell", &format!("Quiet Lanes {n}"), None, None).unwrap();
            let r = filed(&serve, Request { status: APPROVED.into(), fetched: Some(line.into()), at: n as i64, ..asked_for(record) });
            ids.push(r.id);
        }
        assert_eq!(ask_lidarr_again(Some(&Answering::Finding), true, &serve.library, &serve.catalogue, &serve.userdata).await.unwrap(), ids);
        for id in ids {
            assert_eq!(now_of(&serve, id).fetched, Some(format!("{}; {SOULSEEK_SEARCHES}", cratarr_fetchers::lidarr::LOOKING)));
        }
    }

    /// DW5, DW20: Lidarr away at a Want's hand-over leaves the away line, as a Delete's away does, so the round asks it again
    /// (`ask_lidarr_again`); Lidarr not knowing it reads as Unknown (DW4), Soulseek searching on in both. Red first: an away
    /// hand-over wrote reqwest's own words, which the round never picks: such a Want was never handed to Lidarr again.
    #[tokio::test]
    async fn lidarr_away_at_a_hand_over_is_asked_again() {
        let serve = served();
        let record = record_of_album(serve.catalogue(), None, "Rowan Fell", "Quiet Lanes", None, None).unwrap();
        let r = filed(&serve, asked_for(record));
        let said = hand_to(Some(&Answering::Unreachable), true, &serve.library, &serve.catalogue, &serve.userdata, &r).await;
        assert_eq!(said, format!("{LIDARR_AWAY}; {SOULSEEK_SEARCHES}"));
        assert_eq!(now_of(&serve, r.id).fetched.as_deref(), Some(said.as_str()), "kept as said");
        let said = hand_to(Some(&Answering::Unknowing), true, &serve.library, &serve.catalogue, &serve.userdata, &r).await;
        assert_eq!(
            cratarr_requests::app::handover::line_of(Some(&said)),
            cratarr_requests::app::handover::Line::Handed(cratarr_domain::request::Handed {
                lidarr: cratarr_domain::request::Lidarr::Unknown,
                soulseek: true,
                house: cratarr_domain::request::House::Nothing,
                said: Some("Lidarr does not know Quiet Lanes by Rowan Fell".into()),
            })
        );
    }

    /// 0.18.4 (the owner 2026-12-02: "Lidarr wait off the page"; lookups are jobs): a page's read of the marks never waits on
    /// Lidarr. With none kept they are read from the store at once (a request approved: wanted), Lidarr's word coming with the build
    /// begun beside it; kept ones past `MARKS_KEEP` are answered as kept while that build runs, and no second build begins.
    #[tokio::test]
    async fn a_pages_read_of_the_marks_never_waits_on_lidarr() {
        let serve = served();
        let group = "00000000-0000-4000-8000-000000000184";
        let record = record_of_album(serve.catalogue(), Some(group), "Glass Harbour", "Tide Tables", None, None).unwrap();
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &Request { release_group: Some(group.into()), ..asked_for(record) })).unwrap();
        let kept = Arc::new(KeptMarks::default());
        let sk = Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let silent: Arc<dyn Fetcher> = Arc::new(Answering::Silent);
        let read = || tokio::time::timeout(Duration::from_secs(5), marks_in(&kept, &sk, &serve.library, &serve.catalogue, &serve.userdata, Some(silent.clone())));
        let first = read().await.expect("read without waiting on Lidarr").unwrap();
        assert_eq!(first.of_record(record).map(|m| m.state), Some("wanted"), "from the store at once");
        if let Some((at, _)) = kept.kept.lock().unwrap().as_mut() {
            *at = Instant::now().checked_sub(MARKS_KEEP).unwrap();
        }
        let again = read().await.expect("past their keep, answered as kept").unwrap();
        assert!(Arc::ptr_eq(&first, &again), "the kept marks, while the build waits on Lidarr");
        assert!(kept.building.load(std::sync::atomic::Ordering::SeqCst), "one build on its way, Lidarr asked there");
    }

    /// A server of the tests' own, in memory, its catalogue attached.
    fn served() -> Arc<Serve> {
        crate::app::app_serve::testing::with_empty_catalogue()
    }

    /// C51b: Lidarr is asked for a request as its record is named, a label's release by the artist and title split from what
    /// the label's page said (S12, the owner's GROUCH case's shape); the request keeps the names it was asked with, and the
    /// release group Lidarr found goes on the record, found by names (`search`).
    #[tokio::test]
    async fn lidarr_is_asked_with_the_records_names() {
        let serve = served();
        let record = record_of_album(serve.catalogue(), None, "Paper Lantern", "Tape Club - After Hours (Paper Lantern)", Some(2020), None).unwrap();
        let mut r = Request {
            id: 0,
            user: AccountId::from_raw("bob"),
            album_key: cratarr_domain::ids::AlbumKey::named("Paper Lantern", "Tape Club - After Hours (Paper Lantern)"),
            artist_key: "paper lantern".into(),
            release_group: None,
            album: "Tape Club - After Hours (Paper Lantern)".into(),
            artist: "Paper Lantern".into(),
            year: Some(2020),
            cover: None,
            at: 1,
            status: APPROVED.into(),
            reason: None,
            decided_by: Some("ann".into()),
            decided_at: Some(1),
            fetched: None,
            record: Some(record),
        };
        r.id = serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &r)).unwrap();
        let lidarr = Wanting::default();
        assert_eq!(hand_to(Some(&lidarr), false, &serve.library, &serve.catalogue, &serve.userdata, &r).await, "Lidarr added it and is looking for it");
        assert_eq!(*lidarr.0.lock().unwrap(), [(None, "Tape Club".to_string(), "After Hours".to_string())]);
        let kept = serve.userdata.request(r.id).unwrap().unwrap();
        assert_eq!((kept.artist.as_str(), kept.album.as_str(), kept.release_group.as_deref()), ("Paper Lantern", "Tape Club - After Hours (Paper Lantern)", Some(FOUND)), "as asked, the group Lidarr took it by kept (X1)");
        let refs = serve.catalogue().references_of(&cratarr_domain::ids::served::record(record)).unwrap();
        assert!(refs.iter().any(|(r, row)| (r.source.as_str(), r.kind.as_str(), r.value.as_str(), row.how.as_str()) == ("musicbrainz", "release-group", FOUND, "search")), "{refs:?}");
        // Asked again, the record names its group.
        hand_to(Some(&lidarr), false, &serve.library, &serve.catalogue, &serve.userdata, &r).await;
        assert_eq!(lidarr.0.lock().unwrap()[1].0.as_deref(), Some(FOUND));
    }

    /// RQ01.3 (OQ-RQ1 (a), W6): ann's R1-R6 handed to Lidarr, which says of their groups: G1 monitored, in no queue row; G2 grabbed,
    /// 42% downloaded; G3 waiting to import; G4 importing; G5 stuck, its warning naming a path and Lidarr's address; G6 imported, 11 of
    /// 11. R7 not handed over (Lidarr out of reach then, its error naming its address). Each story says where Lidarr is with it, for ann
    /// as for root; the request's one state (W5) is the row the Requests page gives, as before (fetching 0.42 for G2, stuck for G5).
    /// Ann reads no word of Lidarr's own, nor its address or a path; root reads them. And RQ01.1's rule: bob, with Manage requests
    /// too (OQ-RQ2 (a)), reads no story of hers, as none of a request that does not exist.
    #[tokio::test]
    async fn a_story_says_where_lidarr_is_and_its_words_are_the_administrators() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        const G: [&str; 7] = [
            "00000000-0000-4000-8000-000000002811",
            "00000000-0000-4000-8000-000000002812",
            "00000000-0000-4000-8000-000000002813",
            "00000000-0000-4000-8000-000000002814",
            "00000000-0000-4000-8000-000000002815",
            "00000000-0000-4000-8000-000000002816",
            "00000000-0000-4000-8000-000000002817",
        ];
        const WARNING: &str = "warning: Import failed: /media/music not found on http://192.168.1.20:8686";
        const AWAY: &str = "Not handed over to Lidarr: error sending request for url (http://192.168.1.20:8686/api/v1/album/lookup)";
        const HANDED: &str = "Lidarr is looking for it; Soulseek searches for it";
        let serve = room_shape();
        with_accounts(&serve);
        let titles = ["Night Ferry", "Quiet Lanes", "Signal", "Late Shift", "Two Rooms", "Far Room", "Low Tide"];
        let ids: Vec<i64> = (0..7).map(|n| kept_request(&serve, "ann", not_had(&serve, titles[n], G[n]), G[n], 100 + n as i64, if n == 6 { AWAY } else { HANDED }).id).collect();
        let strict = Strict::expecting_nothing().with_statuses(&[
            (G[0], Progress::Looking),
            (G[1], Progress::Fetching { done: 0.42 }),
            (G[2], Progress::Importing { done: 1.0 }),
            (G[3], Progress::Importing { done: 1.0 }),
            (G[4], Progress::Stuck { said: Some(WARNING.into()) }),
            (G[5], Progress::Fetched { tracks: 11, of: 11 }),
        ]);
        let f: Option<&dyn Fetcher> = Some(&strict);
        let (mut anns, mut roots) = (Vec::new(), Vec::new());
        for &id in &ids {
            anns.push(told(sk, &serve, f, "ann", false, id).await);
            roots.push(told(sk, &serve, f, "root", true, id).await);
        }
        let steps = |stories: &[Story]| stories.iter().map(|s| s.lidarr.as_ref().map(|l| l.step)).collect::<Vec<_>>();
        let want = [Step::Looking, Step::Grabbed, Step::Importing, Step::Importing, Step::Stuck, Step::Imported, Step::NotHanded].map(Some).to_vec();
        assert_eq!(steps(&anns), want, "ann's");
        assert_eq!(steps(&roots), want, "root's");
        assert!(anns[1].lidarr.as_ref().and_then(|l| l.done).is_some_and(|d| (d - 0.42).abs() < 1e-6), "grabbed, 42%: {:?}", anns[1].lidarr);
        // W6: Lidarr's own words are the administrators'.
        let said = |s: &Story| s.lidarr.as_ref().and_then(|l| l.said.clone());
        assert_eq!((said(&anns[4]), said(&anns[6])), (None, None), "ann reads none of Lidarr's own words");
        assert_eq!(said(&roots[4]).as_deref(), Some(WARNING), "root reads its queue's words");
        assert_eq!(said(&roots[6]).as_deref(), Some(AWAY), "and what the hand-over said of it");
        for s in &anns {
            let json = serde_json::to_string(s).unwrap();
            assert!(!json.contains("192.168.1.20") && !json.contains("/media/music") && !json.contains("Import failed"), "nothing of Lidarr's own in hers: {json}");
        }
        // W5: the request's one state, the row the Requests page gives, as before.
        for (n, s) in anns.iter().enumerate() {
            let row = shown_to(views(sk, &own_stores(&serve), f, vec![now_of(&serve, ids[n])]).await, false).pop().unwrap();
            assert_eq!(s.view, row, "R{}: its row as the Requests page gives it", n + 1);
        }
        assert!(matches!(anns[1].view.state, RequestState::Wanted { lidarr: Some(Fetching::Fetching { done }), .. } if (done - 0.42).abs() < 1e-6), "{:?}", anns[1].view.state);
        assert!(matches!(anns[2].view.state, RequestState::Wanted { lidarr: Some(Fetching::Fetching { .. }), .. }), "importing reads fetching, as before: {:?}", anns[2].view.state);
        assert!(matches!(anns[4].view.state, RequestState::Wanted { lidarr: Some(Fetching::Stuck), .. }), "{:?}", anns[4].view.state);
        // RQ01.1's rule: bob, Manage requests or not, reads none of hers, as none of a request that does not exist.
        let named = last_part(&serve);
        for manages in [false, true] {
            assert!(serve.accounts.users.set_permissions("bob", Permissions { manage_requests: manages, ..Permissions::default() }).unwrap());
            for id in [ids[0], 999_999] {
                assert!(acting("bob", false, story_with(sk, &own_stores(&serve), f, &AccountId::from_raw("bob"), id, &named, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("bob"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap().is_none(), "bob (manages: {manages}) reads no story of {id}");
            }
        }
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
    }

    /// RQ01.6: why ann's requests wait, and when and where each came. W waits for room, 130 of her 100 GB: the numbers /api/me's room
    /// gives (`room::rooms`). S waits for space. D, asked at t1, came whole into Music at t2, and was delivered. I arrived in Soulseek's
    /// Incoming. O is done in her own music. Each story says so, and where her copy is, by its library's id and name ("Your music" to
    /// her, its own name to root). None for W, S, nor E, held only in bob's own music. Never room numbers but /api/me's, nor a "where"
    /// with no copy of hers.
    #[tokio::test]
    async fn a_story_says_why_it_waits_and_when_and_where_it_came() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        use crate::app::room::testing::SOULSEEK;
        const G: [&str; 6] = [
            "00000000-0000-4000-8000-000000002821",
            "00000000-0000-4000-8000-000000002822",
            "00000000-0000-4000-8000-000000002823",
            "00000000-0000-4000-8000-000000002824",
            "00000000-0000-4000-8000-000000002825",
            "00000000-0000-4000-8000-000000002826",
        ];
        const T1: i64 = 1_790_000_000;
        const T2: i64 = T1 + 86_400;
        let serve = room_shape();
        with_accounts(&serve);
        let cat = serve.catalogue().clone();
        put_file(&cat, ANN, "Mine/1.flac", None, gb(130.0), 10, false, 100);
        let w = kept_request(&serve, "ann", not_had(&serve, "Night Ferry", G[0]), G[0], 100, WAITS_FOR_ROOM);
        let s = kept_request(&serve, "ann", not_had(&serve, "Signal", G[1]), G[1], 110, WAITS_FOR_SPACE);
        let (d_record, _) = held_in(&serve, "Quiet Lanes", 2, G[2], MUSIC, 0, T2);
        let d = kept_request(&serve, "ann", d_record, G[2], T1, SOULSEEK_SEARCHES);
        let (i_record, _) = held_in(&serve, "Two Rooms", 2, G[3], SOULSEEK, 0, T1 + 600);
        let i = kept_request(&serve, "ann", i_record, G[3], T1 + 100, SOULSEEK_SEARCHES);
        let (o_record, _) = held_in(&serve, "Far Room", 2, G[4], ANN, 0, T1 + 700);
        let o = kept_request(&serve, "ann", o_record, G[4], T1 + 200, SOULSEEK_SEARCHES);
        let (e_record, _) = held_in(&serve, "Other Room", 2, G[5], BOB, 0, T1 + 800);
        let e = kept_request(&serve, "ann", e_record, G[5], T1 + 300, SOULSEEK_SEARCHES);
        let delivered = deliver_in(&serve.userdata, &cat, &serve.library.kinds(), Some(d_record));
        assert_eq!(delivered.iter().map(|c| c.id).collect::<Vec<_>>(), [d.id], "D delivered");
        let room = cratarr_requests::app::room::rooms(&serve.library, &serve.catalogue, &ServedRequesters::new(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone()), &[serve.accounts.users.get("ann").unwrap()]).unwrap()["ann"];
        assert_eq!((room.used, room.size), (gb(130.0), gb(100.0)), "her room as /api/me gives it");
        // W and S: why each waits, with /api/me's numbers; no copy of hers, no where.
        let ws = told(sk, &serve, None, "ann", false, w.id).await;
        assert_eq!(ws.view.state, RequestState::WaitingForRoom { used: room.used, room: room.size }, "130 of 100 GB");
        assert_eq!((&ws.held_in, ws.delivered_at), (&None, None));
        let ss = told(sk, &serve, None, "ann", false, s.id).await;
        assert_eq!(ss.view.state, RequestState::WaitingForSpace);
        assert_eq!((&ss.held_in, ss.delivered_at), (&None, None));
        // D: asked at t1, came whole into Music at t2, delivered.
        let ds = told(sk, &serve, None, "ann", false, d.id).await;
        assert_eq!(ds.view.state, RequestState::Delivered);
        assert_eq!((ds.asked_at, ds.delivered_at), (T1, Some(T2)), "asked at t1, came at t2: when its copy came, not when the round saw it");
        assert_eq!(ds.held_in, Some(Where { library: MUSIC, name: "music".into() }), "Music, by its id and its name");
        assert_eq!(ds.opens, Some(cratarr_domain::ids::served::record(d_record)), "it opens its record");
        // I: in Soulseek's Incoming.
        let is = told(sk, &serve, None, "ann", false, i.id).await;
        assert_eq!(is.view.state, RequestState::Arrived);
        assert_eq!((is.held_in.clone(), is.delivered_at), (Some(Where { library: SOULSEEK, name: "soulseek".into() }), Some(T1 + 600)));
        // O: in her own music, "Your music" to her, by its own name to root.
        let os = told(sk, &serve, None, "ann", false, o.id).await;
        assert_eq!(os.view.state, RequestState::Done);
        assert_eq!((os.held_in.clone(), os.delivered_at), (Some(Where { library: ANN, name: cratarr_store::settings::YOUR_MUSIC.into() }), Some(T1 + 700)));
        let roots = told(sk, &serve, None, "root", true, o.id).await;
        assert_eq!(roots.held_in, Some(Where { library: ANN, name: "ann".into() }), "root reads her library by its own name");
        // E: held only in bob's own music: still wanted for her, and no where.
        let es = told(sk, &serve, None, "ann", false, e.id).await;
        assert!(matches!(es.view.state, RequestState::Wanted { .. }), "{:?}", es.view.state);
        assert_eq!((&es.held_in, es.delivered_at), (&None, None), "no copy of hers, no where");
    }

    /// RG10 (PB4, the review of preview 1's fixes): with Lidarr connected, a story's Lidarr part says what is true. Ann's Wants: W1
    /// waits for her room, W2 for space, W3 for its release (no fetcher was to have them yet): each says that wait, never "not handed
    /// over". S, Soulseek's alone (handed while Lidarr was not connected): no Lidarr part. A, handed
    /// to Lidarr, came into Soulseek's Incoming, Lidarr told to stop: says so, Lidarr's own words beside it for root alone. H, had
    /// (handed to no fetcher), and P, 0.16's waiting one: none. Not handed over only where Lidarr should have had it and didn't (pins):
    /// R7's hand-over that failed (RQ01.3), and D, handed, which Lidarr no longer looks for, never told to stop.
    #[tokio::test]
    async fn a_storys_lidarr_part_says_what_is_true() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        use crate::app::room::testing::SOULSEEK;
        const G: [&str; 9] = [
            "00000000-0000-4000-8000-000000002961",
            "00000000-0000-4000-8000-000000002962",
            "00000000-0000-4000-8000-000000002963",
            "00000000-0000-4000-8000-000000002964",
            "00000000-0000-4000-8000-000000002965",
            "00000000-0000-4000-8000-000000002966",
            "00000000-0000-4000-8000-000000002967",
            "00000000-0000-4000-8000-000000002968",
            "00000000-0000-4000-8000-000000002969",
        ];
        const AWAY: &str = "Not handed over to Lidarr: error sending request for url (http://192.168.1.20:8686/api/v1/album/lookup)";
        const HANDED: &str = "Lidarr is looking for it; Soulseek searches for it";
        let serve = room_shape();
        with_accounts(&serve);
        let w1 = kept_request(&serve, "ann", not_had(&serve, "Night Ferry", G[0]), G[0], 100, WAITS_FOR_ROOM);
        let w2 = kept_request(&serve, "ann", not_had(&serve, "Signal", G[1]), G[1], 110, WAITS_FOR_SPACE);
        let w3 = kept_request(&serve, "ann", not_had(&serve, "Late Shift", G[2]), G[2], 120, &format!("{WAITS_FOR_RELEASE} 2026-12-04"));
        let s = kept_request(&serve, "ann", not_had(&serve, "Quiet Lanes", G[3]), G[3], 130, SOULSEEK_SEARCHES);
        let (a_record, _) = held_in(&serve, "Two Rooms", 2, G[4], SOULSEEK, 0, 1_790_000_600);
        let a = kept_request(&serve, "ann", a_record, G[4], 140, &format!("{HANDED}; {STOPPED_ON_ARRIVAL}"));
        let (h_record, _) = held_in(&serve, "Far Room", 2, G[5], MUSIC, 0, 1_790_000_700);
        let h = kept_request(&serve, "ann", h_record, G[5], 150, ALREADY_HAD);
        let low_tide = Request {
            id: 0,
            user: AccountId::from_raw("ann"),
            album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("{}-ann", G[6])),
            artist_key: "glass harbour".into(),
            release_group: Some(G[6].into()),
            album: "Low Tide".into(),
            artist: "Glass Harbour".into(),
            year: None,
            cover: None,
            at: 160,
            status: PENDING.into(),
            reason: None,
            decided_by: None,
            decided_at: None,
            fetched: None,
            record: Some(not_had(&serve, "Low Tide", G[6])),
        };
        let p = serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &low_tide)).unwrap();
        let r7 = kept_request(&serve, "ann", not_had(&serve, "Other Room", G[7]), G[7], 170, AWAY);
        let d = kept_request(&serve, "ann", not_had(&serve, "Long Way", G[8]), G[8], 180, HANDED);
        let strict = Strict::expecting_nothing().with_statuses(&[(G[4], Progress::NotWanted), (G[8], Progress::NotWanted)]);
        let f: Option<&dyn Fetcher> = Some(&strict);
        let ids = [w1.id, w2.id, w3.id, s.id, a.id, h.id, p, r7.id, d.id];
        let (mut anns, mut roots) = (Vec::new(), Vec::new());
        for &id in &ids {
            anns.push(told(sk, &serve, f, "ann", false, id).await);
            roots.push(told(sk, &serve, f, "root", true, id).await);
        }
        let steps = |stories: &[Story]| stories.iter().map(|s| s.lidarr.as_ref().map(|l| l.step)).collect::<Vec<_>>();
        let want = vec![
            Some(Step::WaitsForRoom),
            Some(Step::WaitsForSpace),
            Some(Step::WaitsForRelease),
            None,
            Some(Step::Stopped),
            None,
            None,
            Some(Step::NotHanded),
            Some(Step::NotHanded),
        ];
        assert_eq!(steps(&anns), want, "ann's");
        assert_eq!(steps(&roots), want, "root's");
        // The waits as sent: their own step, the release's day, no words of Lidarr's.
        let sent = |s: &Story| serde_json::to_value(s).unwrap()["lidarr"].clone();
        assert_eq!(sent(&anns[0]), serde_json::json!({ "step": "waits_for_room" }));
        assert_eq!(sent(&roots[1]), serde_json::json!({ "step": "waits_for_space" }));
        assert_eq!(sent(&anns[2]), serde_json::json!({ "step": "waits_for_release", "day": "2026-12-04" }));
        assert_eq!(sent(&roots[2]), serde_json::json!({ "step": "waits_for_release", "day": "2026-12-04" }));
        // Told to stop: Lidarr's own words beside it, root's alone (W6).
        assert_eq!(sent(&anns[4]), serde_json::json!({ "step": "stopped" }));
        assert_eq!(roots[4].lidarr.as_ref().and_then(|l| l.said.as_deref()), Some("Lidarr is looking for it; Lidarr told to stop: it arrived"));
        assert_eq!(roots[7].lidarr.as_ref().and_then(|l| l.said.as_deref()), Some(AWAY), "R7: what the hand-over said of Lidarr");
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
    }

    /// A Soulseek folder of `user`'s as a search finds one (RQ01.4).
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    fn found_folder(user: &str, dir: &str, format: &str, lossless: bool, free_slot: bool, queue: i64, speed: i64, extra: usize) -> cratarr_requests::app::soulseek::Folder {
        cratarr_requests::app::soulseek::Folder { user: user.into(), dir: dir.into(), format: format.into(), lossless, free_slot, queue, speed, extra, files: Vec::new(), unchecked: None, tracks: Vec::new() }
    }

    /// `room_shape` on a data folder of its own whose requests are numbered above `floor`: Soulseek's list is one per test binary, so
    /// a story test's items name requests no other test's do. Its folder, to remove after.
    fn room_shape_above(tag: &str, floor: i64) -> (Arc<Serve>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("cratarr-requests-{tag}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let serve = room_shape_in(Some(&dir.join("data")), None);
        let db = rusqlite::Connection::open(dir.join("data").join("userdata.sqlite")).unwrap();
        db.execute("INSERT INTO sqlite_sequence (name, seq) VALUES ('request', ?1)", [floor]).unwrap();
        (serve, dir)
    }

    /// Request `id`'s Soulseek part as `who` reads it in its story (`admin`: as an administrator), and the story as sent.
    async fn part_told(sk: &cratarr_requests::app::soulseek::Soulseek, serve: &Serve, who: &str, admin: bool, id: i64) -> (cratarr_requests::app::soulseek::Part, String) {
        let s = told(sk, serve, None, who, admin, id).await;
        let json = serde_json::to_string(&s).unwrap();
        (s.soulseek.unwrap_or_else(|| panic!("no Soulseek part in {json}")), json)
    }

    /// RQ01.4 (OQ-RQ1 (a)): ann's request R of record X; X's item through each of its states. Found, with peer-a's folder (FLAC, a free
    /// slot, 2.1 MB/s) and peer-b's (MP3, 4 queued, an extra file); fetching from peer-a, 37%; ticked and held, slskd out of reach, for
    /// five minutes; held at its check, AcoustID not asked, for ten; waiting, three misses, searched again tomorrow; stuck, no list of
    /// it. Throughout, peer-c's folder set aside with why per file, and peer-d failed. Ann's story holds the item whole, each as given,
    /// her whys Cratarr's own words (up to the first ": "), root's whole. Never the set-aside's path on the server, nor an address in
    /// hers.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn a_story_tells_soulseeks_whole_part_to_its_asker() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        use cratarr_requests::app::soulseek::{Aside, AsideFile, Folder, Held, Part, SetAside, Source, State, change_for_tests, list_for_tests};
        const G: &str = "00000000-0000-4000-8000-000000002831";
        const ID: &str = "ss-rq01-4";
        const SLSKD_AWAY: &str = "slskd could not be reached: error sending request for url (http://192.168.1.20:5030/api/v0/transfers/downloads)";
        const ACOUSTID: &str = "AcoustID could not be asked: error sending request for url (http://192.168.1.20:8080/v2/lookup)";
        const NO_LIST: &str = "MusicBrainz has no list of it: 503 from http://192.168.1.30:5000/ws/2/release";
        let _state = cratarr_store::app::switches::TEST_STATE.write().await;
        let (serve, dir) = room_shape_above("rq01-4", 96_400);
        with_accounts(&serve);
        { let cat = serve.catalogue(); cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, 9_610)) }.unwrap();
        let x = not_had(&serve, "Night Ferry", G);
        let r = kept_request(&serve, "ann", x, G, 100, SOULSEEK_SEARCHES);
        let a = found_folder("peer-a", "a\\Music\\Glass Harbour\\Night Ferry", "flac", true, true, 0, 2_100_000, 0);
        let b = found_folder("peer-b", "b\\shared\\Night Ferry (2019)", "mp3", false, false, 4, 600_000, 1);
        let aside = SetAside {
            user: "peer-c".into(),
            path: "/data/soulseek-set-aside/ss-rq01-4 peer-c".into(),
            why: [("01 Slack Water.flac".to_string(), "Clipping at 1:23".to_string()), ("02 Neap.flac".to_string(), "Too short".to_string())].into(),
        };
        list_for_tests(sk, ID, x);
        change_for_tests(sk, ID, |i| (i.record.request, i.folders, i.failed, i.set_aside) = (r.id, vec![a.clone(), b.clone()], vec!["peer-d".into()], vec![aside]));
        let source = |f: &Folder, folder: &str| Source {
            user: f.user.clone(),
            folder: folder.into(),
            format: f.format.clone(),
            lossless: f.lossless,
            free_slot: f.free_slot,
            queue: f.queue,
            speed: f.speed,
            extra: f.extra,
            unchecked: None,
        };
        let files = vec![AsideFile { file: "01 Slack Water.flac".into(), why: "Clipping at 1:23".into() }, AsideFile { file: "02 Neap.flac".into(), why: "Too short".into() }];
        let whole = |state: State| Part {
            id: ID.into(),
            state,
            percent: None,
            sources: vec![source(&a, "Night Ferry"), source(&b, "Night Ferry (2019)")],
            chosen: None,
            failed: vec!["peer-d".into()],
            held: None,
            stuck: None,
            misses: 0,
            next_search: None,
            set_aside: vec![Aside { user: "peer-c".into(), files: files.clone() }],
            off: false,
        };
        let clean = |json: &str| assert!(!json.contains("soulseek-set-aside") && !json.contains("192.168.1."), "nothing of the server's paths nor an address in hers: {json}");
        // Found: two sources, waiting for a tick.
        let (found, json) = part_told(sk, &serve, "ann", false, r.id).await;
        assert_eq!(found, whole(State::Found), "{json}");
        clean(&json);
        // Fetching from peer-a, 37%.
        change_for_tests(sk, ID, |i| (i.state, i.chosen, i.percent, i.batch) = (State::Fetching, Some(0), 37.0, Some("b-rq01-4".into())));
        let (fetching, _) = part_told(sk, &serve, "ann", false, r.id).await;
        assert_eq!(fetching, Part { percent: Some(37.0), chosen: Some(0), ..whole(State::Fetching) });
        assert_eq!(fetching.chosen.map(|c| fetching.sources[c].user.as_str()), Some("peer-a"), "peer-a's, the one fetching");
        // Ticked and held: slskd out of reach, for five minutes.
        let now = cratarr_core::app::moment::now_secs();
        change_for_tests(sk, ID, |i| (i.state, i.percent, i.batch, i.why, i.due) = (State::Approved, 0.0, None, Some(SLSKD_AWAY.into()), now + 300));
        let (held, json) = part_told(sk, &serve, "ann", false, r.id).await;
        assert_eq!(held, Part { chosen: Some(0), held: Some(Held { why: "slskd could not be reached".into(), until: now + 300 }), ..whole(State::Approved) }, "{json}");
        clean(&json);
        let (theirs, _) = part_told(sk, &serve, "root", true, r.id).await;
        assert_eq!(theirs.held, Some(Held { why: SLSKD_AWAY.into(), until: now + 300 }), "root reads it whole");
        // Held at its check: AcoustID not asked, for ten minutes.
        change_for_tests(sk, ID, |i| (i.state, i.why, i.due) = (State::Checking, Some(ACOUSTID.into()), now + 600));
        let (checking, json) = part_told(sk, &serve, "ann", false, r.id).await;
        assert_eq!(checking, Part { chosen: Some(0), held: Some(Held { why: "AcoustID could not be asked".into(), until: now + 600 }), ..whole(State::Checking) });
        clean(&json);
        // Waiting: three misses, searched again tomorrow.
        change_for_tests(sk, ID, |i| (i.state, i.chosen, i.why, i.misses, i.due) = (State::Waiting, None, None, 3, now + 86_400));
        let (waiting, _) = part_told(sk, &serve, "ann", false, r.id).await;
        assert_eq!(waiting, Part { misses: 3, next_search: Some(now + 86_400), ..whole(State::Waiting) });
        // Stuck: no list of it.
        change_for_tests(sk, ID, |i| (i.state, i.why, i.due) = (State::Stuck, Some(NO_LIST.into()), 0));
        let (stuck, json) = part_told(sk, &serve, "ann", false, r.id).await;
        assert_eq!(stuck, Part { misses: 3, stuck: Some("MusicBrainz has no list of it".into()), ..whole(State::Stuck) }, "{json}");
        clean(&json);
        let (theirs, _) = part_told(sk, &serve, "root", true, r.id).await;
        assert_eq!(theirs.stuck.as_deref(), Some(NO_LIST), "root reads it whole");
        drop(serve);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// RQ01.5 (kind 2): ann's R_a and bob's R_b of record X; X's one item names R_a (one item a record), fetching from peer-a at 60%.
    /// Bob's story of R_b holds X's item, its source and 60%; his request reads Soulseek's word, fetching 60%, in his list as in his
    /// story, as hers does. Nothing in his answers names ann or her request. Never his Wanted with no Soulseek word while X's item
    /// fetches.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: read beside the other readers (TEST_STATE), until G4 removes it")]
    async fn two_askers_of_one_record_each_see_its_soulseek_part() {
        // Its stories read slskd's switch (`part_of`'s `off`), which the next test turns off for a while: read under the lock.
        let _state = cratarr_store::app::switches::TEST_STATE.read().await;
        use cratarr_requests::{app::soulseek::change_for_tests, app::soulseek::list_for_tests, app::soulseek::State};
        use cratarr_requests::app::track_fetch::{SLSKD_FOLDER, SLSKD_KEY, SLSKD_URL};
        use cratarr_base::app::soulseek_base::Word;
        const G: &str = "00000000-0000-4000-8000-000000002841";
        const ID: &str = "ss-rq01-5";
        let (serve, dir) = room_shape_above("rq01-5", 96_500);
        with_accounts(&serve);
        // Set up, as a Soulseek that fetches is: one that isn't says nothing on a row.
        let folder = dir.join("slskd").to_string_lossy().into_owned();
        for (key, value) in [(SLSKD_URL, "http://slskd.invalid:5030"), (SLSKD_KEY, "a-key"), (SLSKD_FOLDER, folder.as_str())] {
            serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_import_choice(ud_tx, key, value)).unwrap();
        }
        let list = cratarr_requests::app::soulseek_list::SoulseekList::of(&serve.outside, &serve.data_dir);
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::of(&own_stores(&serve), &serve.outside, &serve.journal, &serve.data_dir, &crate::app::discography_db::testing::of(&serve), list));
        { let cat = serve.catalogue(); cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, 9_630)) }.unwrap();
        let x = not_had(&serve, "Quiet Lanes", G);
        let ra = kept_request(&serve, "ann", x, G, 100, SOULSEEK_SEARCHES);
        let rb = kept_request(&serve, "bob", x, G, 200, SOULSEEK_SEARCHES);
        list_for_tests(sk, ID, x);
        let a = found_folder("peer-a", "a\\Music\\Glass Harbour\\Quiet Lanes", "flac", true, true, 0, 2_100_000, 0);
        change_for_tests(sk, ID, |i| (i.record.request, i.state, i.folders, i.chosen, i.percent, i.batch) = (ra.id, State::Fetching, vec![a], Some(0), 60.0, Some("b-rq01-5".into())));
        let fetching = RequestState::Wanted { lidarr: None, soulseek: Some(Word::Fetching { percent: 60.0 }) };
        assert_eq!(state_of(sk, &serve, rb.id).await, fetching, "his row reads Soulseek's word");
        assert_eq!(state_of(sk, &serve, ra.id).await, fetching, "as hers does");
        let his = told(sk, &serve, None, "bob", false, rb.id).await;
        assert_eq!(his.view.state, fetching, "in his story too");
        let part = his.soulseek.clone().expect("X's item in his story");
        assert_eq!((part.id.as_str(), part.state, part.percent, part.chosen), (ID, State::Fetching, Some(60.0), Some(0)));
        assert_eq!(part.sources.iter().map(|s| s.user.as_str()).collect::<Vec<_>>(), ["peer-a"]);
        let hers = told(sk, &serve, None, "ann", false, ra.id).await;
        assert_eq!(hers.soulseek, Some(part), "the one item, for both");
        let listed = shown_to(views(sk, &own_stores(&serve), None, vec![now_of(&serve, rb.id)]).await, false);
        for text in [serde_json::to_string(&his).unwrap(), serde_json::to_string(&listed).unwrap()] {
            assert!(!text.contains("\"ann\"") && !text.contains("-ann") && !text.contains("\"request\""), "nothing of hers in his: {text}");
        }
        drop(serve);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// RQ01.7 (kind 3): what changed since a sheet was read. ann's R of X, handed to Lidarr and Soulseek, X's item fetching from peer-a.
    /// (b) peer-a goes offline: the next story has peer-b chosen and peer-a failed. (c) Lidarr disconnected or switched off: no Lidarr
    /// part, no Lidarr word in the state. (d) slskd switched off: the item as kept, `off`. (e) X merged into Y: the story names Y and
    /// opens it, its item still its own. (a) ann takes R back while her sheet is open: closed, cancelled, with when, and neither part.
    /// (f) One declined, one rejected: the same. Never a stale item for a closed request.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn a_story_follows_what_changed() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        use cratarr_requests::app::soulseek::{Part, State, change_for_tests, failed_for_tests, list_for_tests};
        const G: [&str; 3] = ["00000000-0000-4000-8000-000000002851", "00000000-0000-4000-8000-000000002852", "00000000-0000-4000-8000-000000002853"];
        const ID: &str = "ss-rq01-7";
        const HANDED: &str = "Lidarr is looking for it; Soulseek searches for it";
        let state = cratarr_store::app::switches::TEST_STATE.write().await;
        let (serve, dir) = room_shape_above("rq01-7", 96_700);
        with_accounts(&serve);
        let cat = serve.catalogue().clone();
        cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, 9_650)).unwrap();
        let x = not_had(&serve, "Night Ferry", G[0]);
        let r = kept_request(&serve, "ann", x, G[0], 100, HANDED);
        list_for_tests(sk, ID, x);
        let folders = vec![found_folder("peer-a", "a\\Night Ferry", "flac", true, true, 0, 1_000_000, 0), found_folder("peer-b", "b\\Night Ferry", "flac", true, true, 0, 900_000, 0)];
        change_for_tests(sk, ID, |i| (i.record.request, i.state, i.folders, i.chosen, i.percent, i.batch) = (r.id, State::Fetching, folders, Some(0), 10.0, Some("b-rq01-7".into())));
        let strict = Strict::expecting_nothing().with_statuses(&[(G[0], Progress::Looking)]);
        let lidarr: Option<&dyn Fetcher> = Some(&strict);
        let before = told(sk, &serve, lidarr, "ann", false, r.id).await;
        assert!(before.lidarr.is_some() && before.soulseek.as_ref().is_some_and(|p| p.chosen == Some(0) && p.sources[0].user == "peer-a"), "{before:?}");
        // (b) The chosen peer goes offline.
        failed_for_tests(sk, ID, "peer-a");
        let next = told(sk, &serve, lidarr, "ann", false, r.id).await.soulseek.expect("its item");
        assert_eq!((next.state, next.chosen), (State::Approved, Some(0)));
        assert_eq!((next.sources.iter().map(|s| s.user.as_str()).collect::<Vec<_>>(), next.failed.clone()), (vec!["peer-b"], vec!["peer-a".to_string()]), "the next source chosen, the peer failed");
        // (c) Lidarr disconnected or switched off.
        let away = told(sk, &serve, None, "ann", false, r.id).await;
        assert_eq!(away.lidarr, None, "no Lidarr part");
        assert!(matches!(away.view.state, RequestState::Wanted { lidarr: None, .. }), "no Lidarr word: {:?}", away.view.state);
        // (d) slskd switched off: the item as kept, nothing moving.
        let was = cratarr_store::app::switches::set_for_tests(&state, cratarr_store::app::switches::SLSKD, false);
        let off = told(sk, &serve, lidarr, "ann", false, r.id).await.soulseek;
        cratarr_store::app::switches::set_for_tests(&state, cratarr_store::app::switches::SLSKD, was);
        assert_eq!(off, Some(Part { off: true, ..next.clone() }), "as kept, slskd off");
        // (e) X merged into Y.
        let y = cat.record_for_tests("Night Ferry (Remastered)", 0);
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, x, y)).unwrap();
        let merged = told(sk, &serve, None, "ann", false, r.id).await;
        assert_eq!((merged.view.request.record, merged.opens.clone()), (Some(y), Some(cratarr_domain::ids::served::record(y))), "the merge's end, and it opens it");
        assert_eq!(merged.soulseek.map(|p| p.id), Some(ID.to_string()), "its item still its own");
        // (a) Taken back while the sheet is open.
        acting("ann", false, cancel(None, &own_stores(&serve), &AccountId::from_raw("ann"), r.id, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        let back = told(sk, &serve, lidarr, "ann", false, r.id).await;
        assert_eq!((back.view.request.status.as_str(), &back.view.state), (CANCELLED, &RequestState::Cancelled));
        assert!(back.view.request.decided_at.is_some(), "with when");
        assert_eq!((&back.lidarr, &back.soulseek), (&None, &None), "neither part: no stale item for a closed request");
        // (f) Declined, rejected: as taken back.
        for (n, (to, why, state)) in [(DECLINED, Some("No"), RequestState::Declined), (REJECTED, Some(REJECTED_WHY), RequestState::Rejected)].into_iter().enumerate() {
            let record = not_had(&serve, &format!("Signal {n}"), G[n + 1]);
            let closed = kept_request(&serve, "ann", record, G[n + 1], 300 + n as i64, HANDED);
            let id = format!("ss-rq01-7{n}");
            list_for_tests(sk, &id, record);
            change_for_tests(sk, &id, |i| i.record.request = closed.id);
            assert!(serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_request_status(ud_tx, closed.id, APPROVED, to, why, Some(&AccountId::from_raw("root")))).unwrap());
            let s = told(sk, &serve, lidarr, "ann", false, closed.id).await;
            assert_eq!(s.view.state, state);
            assert_eq!((&s.lidarr, &s.soulseek), (&None, &None), "{to}: neither part");
        }
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
        drop(serve);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// AL02.1 (the owner's "No approval per request"; production's shape: every user `request: true`, none with a yes of their own):
    /// ann's Want of R goes ahead at once with no administrator's answer: approved, handed (the strict Lidarr wants its group once),
    /// Soulseek woken (its line says Soulseek searches); Health has no "requests waiting" for it. Asked again: the same request,
    /// Lidarr not asked twice. dee, without Request records, is refused, and no row is made. Never a pending row from an account with
    /// Request records.
    #[tokio::test]
    async fn a_want_goes_ahead_on_request_albums_alone() {
        const G: &str = "00000000-0000-4000-8000-000000000401";
        let serve = room_shape();
        with_accounts(&serve);
        let r = not_had(&serve, "Night Ferry", G);
        let (strict, house) = (Strict::expecting_wants(&[G]), Copies::none());
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        let asked = acting("ann", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("ann"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        let row = now_of(&serve, asked.id);
        assert_eq!((row.status.as_str(), row.decided_by.as_deref()), (APPROVED, Some("ann")), "approved at once, no administrator's answer");
        assert_eq!(strict.wanted(), [G], "handed: Lidarr asked once");
        assert!(row.fetched.as_deref().is_some_and(|f| f.contains("Lidarr is looking for it") && f.contains(SOULSEEK_SEARCHES)), "and Soulseek woken: {row:?}");
        assert!(waiting(&serve.library, &serve.catalogue, &serve.userdata).unwrap().is_empty(), "none waits for an answer");
        let health = cratarr_requests::app::health_requests::check_requests(&cratarr_requests::app::soulseek::Soulseek::of(&crate::app::app_base::own_stores(&serve), &serve.outside, &serve.journal, &serve.data_dir, &crate::app::discography_db::testing::of(&serve), cratarr_requests::app::soulseek_list::SoulseekList::of(&serve.outside, &serve.data_dir)), Some(&serve.as_ref().library), Some(&serve.as_ref().catalogue), Some(&serve.as_ref().userdata), Some(&serve.as_ref().data_dir)).unwrap();
        assert!(!health.iter().any(|f| f.key == "requests:waiting"), "Health: no requests waiting");
        let again = acting("ann", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("ann"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!((again.id, strict.wanted().len()), (asked.id, 1), "asked again: the same request, Lidarr not asked twice");
        let rows = serve.userdata.requests(None, None, LIST).unwrap().len();
        let refused = acting("dee", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("dee"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("dee"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap_err();
        assert!(refused.to_string().contains("Requesting records is not on for this account"), "{refused:#}");
        assert_eq!(serve.userdata.requests(None, None, LIST).unwrap().len(), rows, "no row made for dee");
        assert!(serve.userdata.requests(None, Some(PENDING), LIST).unwrap().is_empty(), "never a pending row");
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
    }

    /// AL02.2: ann at 101 of her 100 GB. Her Want of R is approved, its line the room's word, its state `waiting_for_room` with her
    /// room's numbers; Lidarr is not asked, and Soulseek takes no item of it. Her asking again and the requests' round hand nothing
    /// (SD3: no one's yes answers a Want); root's own Want of S is handed at once. Never a pending row for ann; never an administrator's yes handing a Want over
    /// room.
    #[tokio::test]
    async fn a_want_over_room_waits_and_no_yes_lets_it_through() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        const R: &str = "00000000-0000-4000-8000-000000000402";
        const S: &str = "00000000-0000-4000-8000-000000000403";
        let serve = room_shape();
        with_accounts(&serve);
        put_file(serve.catalogue(), ANN, "Mine/1.flac", None, gb(101.0), 10, false, 100);
        let (r, s) = (not_had(&serve, "Night Ferry", R), not_had(&serve, "Signal", S));
        let (strict, house) = (Strict::expecting_wants(&[S]), Copies::none());
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        let asked = acting("ann", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("ann"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        let row = now_of(&serve, asked.id);
        assert_eq!((row.status.as_str(), row.fetched.as_deref()), (APPROVED, Some(WAITS_FOR_ROOM)), "approved, its line the room's word");
        assert_eq!(state_of(sk, &serve, row.id).await, RequestState::WaitingForRoom { used: gb(101.0), room: gb(100.0) });
        assert!(strict.wanted().is_empty(), "Lidarr not asked for R");
        let (approved, of) = cratarr_requests::app::soulseek::requests_taken(&serve.userdata, serve.catalogue(), &serve.library.kinds()).unwrap();
        assert!(!approved.iter().any(|a| a.id == row.id), "not among the requests Soulseek reads");
        assert!(!cratarr_requests::app::soulseek::items_of(&approved, &of).contains(&r), "Soulseek takes no item of R");
        // No yes lets it through (SD3: no one answers a Want): what a Want really takes, her asking again and the requests' round,
        // hands nothing while she is over.
        let again = acting("ann", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("ann"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!((again.id, again.fetched.as_deref()), (row.id, Some(WAITS_FOR_ROOM)), "asked again: the same request, still waiting");
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(now_of(&serve, row.id).fetched.as_deref(), Some(WAITS_FOR_ROOM), "nothing handed");
        assert!(strict.wanted().is_empty());
        let roots = acting("root", true, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("root"), s, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("root"), admin: true, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!(strict.wanted(), [S], "root's handed at once");
        assert!(roots.fetched.as_deref().is_some_and(|f| f.contains("Lidarr is looking for it")), "{roots:?}");
        assert!(serve.userdata.requests(None, Some(PENDING), LIST).unwrap().is_empty(), "never a pending row");
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
    }

    /// AL02.5 (INTERACTIONS top 11 (c), I21): Music holds R whole (2 GB); ann at 99 of 100 GB, bob at 101. Ann's Want is met from the
    /// house: her copy made (C52), and her room read from its rows after: 101 GB where the disk could not share (ext4), 99 where it
    /// shares (btrfs). Bob's Want waits, and no copy is made for him; once he is under, the round hands it and his copy is made.
    /// Never a copy made while its asker is full, nor its cost assumed before it is made.
    #[tokio::test]
    async fn a_want_met_from_the_house_waits_for_room_like_any_want() {
        const R: &str = "00000000-0000-4000-8000-000000000408";
        for shares in [false, true] {
            let serve = room_shape();
            with_accounts(&serve);
            let cat = serve.catalogue().clone();
            let (r, files) = held_in(&serve, "Two Rooms", 2, R, MUSIC, gb(1.0), 50);
            put_file(&cat, ANN, "Mine/1.flac", None, gb(99.0), 10, false, 100);
            put_file(&cat, BOB, "His/1.flac", None, gb(101.0), 10, false, 100);
            let (strict, house) = (Strict::expecting_nothing(), Copies::of(&cat, &files, &[("ann", ANN), ("bob", BOB)], shares));
            let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
            let anns = acting("ann", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("ann"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
            assert_eq!(anns.fetched.as_deref(), Some(COPIED_INTO_OWN), "shares {shares}: her copy made");
            assert_eq!(used(&serve, "ann"), if shares { gb(99.0) } else { gb(101.0) }, "shares {shares}: read from the rows after the copy");
            let his = rows_of(&cat, BOB);
            let bobs = acting("bob", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("bob"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("bob"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
            assert_eq!(now_of(&serve, bobs.id).fetched.as_deref(), Some(WAITS_FOR_ROOM), "shares {shares}: his waits");
            assert_eq!(house.asked(), [("ann".to_string(), r)], "shares {shares}: no copy asked for while he is full");
            assert_eq!(rows_of(&cat, BOB), his, "shares {shares}: nothing copied into his music");
            serve.accounts.users.set_room("bob", gb(200.0)).unwrap();
            round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
            assert_eq!(house.asked(), [("ann".to_string(), r), ("bob".to_string(), r)], "shares {shares}: under, his copy made at the round");
            assert_eq!(house.acted(), [Some("ann".to_string()), Some("bob".to_string())], "shares {shares}: each copy asked as its asker, the round's too (A4)");
            assert_eq!(rows_of(&cat, BOB).len(), his.len() + files.len(), "shares {shares}: his copy's rows");
            assert!(strict.violations().is_empty(), "shares {shares}: {:?}", strict.violations());
        }
    }

    /// RF17 (the review of run 13, RM1): a Want the house meets that waits stays waiting through the requests' round. Music holds R
    /// whole; bob is at 101 of 100 GB, so his Want of R waits for room, and it reads that it waits, not "In the library" (Music's copy
    /// is in everyone's view). A round runs while he is still over: not delivered, its line and its state still the room's, no copy
    /// made. Once he is under, the round makes his copy, and only then is it delivered. Never delivered before its copy is made.
    #[tokio::test]
    async fn a_want_met_from_the_house_waits_through_a_round_while_its_asker_is_over() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        const R: &str = "00000000-0000-4000-8000-000000000491";
        let serve = room_shape();
        with_accounts(&serve);
        let cat = serve.catalogue().clone();
        let (r, files) = held_in(&serve, "Two Rooms", 2, R, MUSIC, gb(1.0), 50);
        put_file(&cat, BOB, "His/1.flac", None, gb(101.0), 10, false, 100);
        let (strict, house) = (Strict::expecting_nothing(), Copies::of(&cat, &files, &[("bob", BOB)], false));
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        let bobs = acting("bob", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("bob"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("bob"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!(now_of(&serve, bobs.id).fetched.as_deref(), Some(WAITS_FOR_ROOM), "his waits");
        assert!(matches!(state_of(sk, &serve, bobs.id).await, RequestState::WaitingForRoom { .. }), "it reads that it waits, not done");
        let his = rows_of(&cat, BOB);
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let row = now_of(&serve, bobs.id);
        assert_eq!((row.status.as_str(), row.fetched.as_deref()), (APPROVED, Some(WAITS_FOR_ROOM)), "a round on, still waiting: not delivered");
        assert!(matches!(state_of(sk, &serve, bobs.id).await, RequestState::WaitingForRoom { .. }), "still reads that it waits");
        assert!(house.asked().is_empty() && rows_of(&cat, BOB) == his, "no copy made while he is over");
        serve.accounts.users.set_room("bob", gb(200.0)).unwrap();
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(house.asked(), [("bob".to_string(), r)], "under: his copy made at the round");
        assert_eq!(rows_of(&cat, BOB).len(), his.len() + files.len(), "its rows in his music");
        assert_eq!(now_of(&serve, bobs.id).status, DELIVERED, "delivered once his copy is made");
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
    }

    /// RF17 (RM1), below the floor (AL03.1): ann, under her room, Wants a record Music holds whole where her copy would not share its
    /// blocks: it waits for space, and reads so. A round below the floor leaves it waiting, not delivered, no copy made; once there is
    /// space, the round makes her copy, then delivers it.
    #[tokio::test]
    async fn a_want_met_from_the_house_waits_through_a_round_below_the_floor() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        use crate::app::room::testing::Stand;
        const M: &str = "00000000-0000-4000-8000-000000000492";
        let serve = room_shape();
        with_accounts(&serve);
        let cat = serve.catalogue().clone();
        let stand = Stand::of(&[(FOLDERS[1], 150.0), (FOLDERS[2], 150.0)]);
        let (m, apart) = held_in(&serve, "Far Room", 2, M, MUSIC, gb(1.0), 50);
        let (strict, house) = (Strict::expecting_nothing(), Copies::of(&cat, &apart, &[("ann", ANN)], false));
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &stand } };
        let anns = acting("ann", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("ann"), m, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!(now_of(&serve, anns.id).fetched.as_deref(), Some(WAITS_FOR_SPACE), "hers waits for space");
        assert_eq!(state_of(sk, &serve, anns.id).await, RequestState::WaitingForSpace, "it reads that it waits, not done");
        let hers = rows_of(&cat, ANN);
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let row = now_of(&serve, anns.id);
        assert_eq!((row.status.as_str(), row.fetched.as_deref()), (APPROVED, Some(WAITS_FOR_SPACE)), "a round below the floor: still waiting, not delivered");
        assert_eq!(state_of(sk, &serve, anns.id).await, RequestState::WaitingForSpace, "still reads that it waits");
        assert_eq!(rows_of(&cat, ANN), hers, "no copy made");
        let h = Hands { floor: Floor { data_dir: None, disks: &Roomy }, ..h };
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(rows_of(&cat, ANN).len(), hers.len() + apart.len(), "space again: her copy made at the round");
        assert_eq!(now_of(&serve, anns.id).status, DELIVERED, "then delivered");
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
    }

    /// `room_shape` with AL02's accounts, and "Two Rooms", of the release group `group`, whole only in bob's own music: the record, and
    /// its files' places.
    fn two_rooms_of_bobs(group: &str) -> (Arc<Serve>, i64, Vec<(i64, String)>) {
        let serve = room_shape();
        with_accounts(&serve);
        let (record, files) = held_in(&serve, "Two Rooms", 2, group, BOB, 10, 50);
        (serve, record, files)
    }

    /// WNT-2: a record that waited in Incoming when ann asked for it (her line says it is here), and then went into bob's own music,
    /// is still hers to get: the round makes her copy and delivers her request. A line that says the record is here says nothing of
    /// her copy.
    #[tokio::test]
    async fn a_request_that_says_had_is_looked_at_again() {
        const R: &str = "00000000-0000-4000-8000-000000000451";
        let (serve, r, files) = two_rooms_of_bobs(R);
        let cat = serve.catalogue().clone();
        let hers = kept_request(&serve, "ann", r, R, 100, ALREADY_HAD);
        let (strict, house) = (Strict::expecting_nothing(), Copies::of(&cat, &files, &[("ann", ANN)], false));
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(house.asked(), [("ann".to_string(), r)], "her copy looked for");
        assert_eq!(rows_of(&cat, ANN).len(), files.len(), "and made");
        assert_eq!(now_of(&serve, hers.id).status, DELIVERED);
        assert!(strict.violations().is_empty(), "no fetcher asked: {:?}", strict.violations());
    }

    /// WNT-4: ann has no own music, and R is whole only in bob's: her Want waits for an administrator, and says so. No fetcher is asked,
    /// Soulseek takes no item of it, nothing is copied, at the asking or at a round, and Health names it for those who answer. Once an
    /// administrator saved bob's copy into Music, the next round delivers it.
    #[tokio::test]
    async fn a_want_of_what_only_another_has_waits_for_an_administrator() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        const R: &str = "00000000-0000-4000-8000-000000000452";
        let (serve, r, files) = two_rooms_of_bobs(R);
        let cat = serve.catalogue().clone();
        let (strict, house) = (Strict::expecting_nothing(), Copies::of(&cat, &files, &[], false));
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        let hers = ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("ann"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap();
        for when in ["asked", "a round on"] {
            let row = now_of(&serve, hers.id);
            assert_eq!((row.status.as_str(), row.fetched.as_deref()), (APPROVED, Some("Waits for an administrator")), "{when}");
            assert_eq!(state_of(sk, &serve, hers.id).await, RequestState::WaitingForApproval, "{when}");
            assert_eq!(waiting(&serve.library, &serve.catalogue, &serve.userdata).unwrap().iter().map(|w| w.id).collect::<Vec<_>>(), [hers.id], "{when}: Health names it");
            let (approved, _) = cratarr_requests::app::soulseek::requests_taken(&serve.userdata, &cat, &serve.library.kinds()).unwrap();
            assert!(!approved.iter().any(|a| a.id == hers.id), "{when}: not among the requests Soulseek reads");
            round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        }
        // Health names it as an administrator answers it: its record opens, and what to do there.
        let health = cratarr_requests::app::health_requests::check_requests(sk, Some(&serve.library), Some(&serve.catalogue), Some(&serve.userdata), None).unwrap();
        let item = &health.iter().find(|f| f.key == "requests:waiting").expect("listed").items[0];
        assert_eq!(item.album, Some(("cratarr".to_string(), cratarr_domain::ids::served::record(r))), "a tap opens its record");
        assert_eq!(item.line.as_deref(), Some("Glass Harbour · asked by ann · only in someone else's music: save it into a main library from here"));
        assert!(rows_of(&cat, ANN).is_empty() && rows_of(&cat, MUSIC).is_empty(), "nothing copied before an administrator did");
        cat.copy_for_tests(r, cratarr_domain::ids::FolderKey::of_row(MUSIC));
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(now_of(&serve, hers.id).status, DELIVERED, "saved into Music: hers too");
        assert!(waiting(&serve.library, &serve.catalogue, &serve.userdata).unwrap().is_empty(), "and waits for no one");
        assert!(strict.violations().is_empty(), "no fetcher asked: {:?}", strict.violations());
    }

    /// WNT-4: a request stuck before comes loose at the next round, and waits for an administrator; her room full does not change that.
    /// Every round looks at it again: once ann's own music is on, her copy is made as any asker's, and her request is delivered.
    #[tokio::test]
    async fn own_music_switched_on_ends_the_wait_for_an_administrator() {
        const R: &str = "00000000-0000-4000-8000-000000000453";
        let (serve, r, files) = two_rooms_of_bobs(R);
        let cat = serve.catalogue().clone();
        let hers = kept_request(&serve, "ann", r, R, 100, ALREADY_HAD);
        let (strict, off, on) = (Strict::expecting_nothing(), Copies::of(&cat, &files, &[], false), Copies::of(&cat, &files, &[("ann", ANN)], false));
        let round = async |house: &Copies| {
            let h = Hands { lidarr: Some(&strict), soulseek: true, house, floor: Floor { data_dir: None, disks: &Roomy } };
            round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
            let row = now_of(&serve, hers.id);
            (row.status, row.fetched.unwrap_or_default())
        };
        let waits = (APPROVED.to_string(), "Waits for an administrator".to_string());
        assert_eq!(round(&off).await, waits, "one stuck so comes loose");
        put_file(&cat, ANN, "Mine/1.flac", None, gb(101.0), 10, false, 100);
        assert_eq!(round(&off).await, waits, "over her room: Music's copy takes none of it");
        serve.accounts.users.set_room("ann", gb(200.0)).unwrap();
        assert_eq!(round(&on).await, (DELIVERED.to_string(), COPIED_INTO_OWN.to_string()), "her own music on");
        assert!(strict.violations().is_empty(), "no fetcher asked: {:?}", strict.violations());
    }

    /// WNT-4: the only copy goes before an administrator has answered: the round cancels the request by itself, and it says why. A copy
    /// is gone once it is in the trash, or a day after its files went (a folder renamed outside Cratarr is back under its new name
    /// within it); one whose library is out of use for now is not.
    #[tokio::test]
    async fn the_only_copy_gone_cancels_what_waits_for_an_administrator() {
        const R: &str = "00000000-0000-4000-8000-000000000454";
        let now = cratarr_core::app::moment::now_secs();
        for (case, sql, cancelled) in [
            ("in the trash", format!("trashed = '{now}/Two Rooms'"), true),
            ("just gone", format!("gone_at = {now}"), false),
            ("gone two days", format!("gone_at = {}", now - 2 * 86_400), true),
            ("its library out of use", "folder = -folder".to_string(), false),
        ] {
            let serve = room_shape();
            with_accounts(&serve);
            let cat = serve.catalogue().clone();
            let (r, files) = held_in(&serve, "Two Rooms", 2, R, BOB, 10, 50);
            let hers = kept_request(&serve, "ann", r, R, 100, "Waits for an administrator");
            let (strict, house) = (Strict::expecting_nothing(), Copies::of(&cat, &files, &[], false));
            let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
            round_with(&h, &own_stores(&serve), now, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
            assert_eq!(now_of(&serve, hers.id).status, APPROVED, "{case}: it waits while the copy is there");
            cat.execute_for_tests(&format!("UPDATE files SET {sql} WHERE folder = {BOB}"));
            round_with(&h, &own_stores(&serve), now, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
            let row = now_of(&serve, hers.id);
            let want = if cancelled { (CANCELLED, Some("Its only copy here is gone"), None) } else { (APPROVED, None, Some("ann")) };
            assert_eq!((row.status.as_str(), row.reason.as_deref(), row.decided_by.as_deref()), want, "{case}");
            assert!(strict.violations().is_empty(), "{case}: no fetcher asked: {:?}", strict.violations());
        }
    }

    /// WNT-4 (the owner, 2026-12-26: Approve on the request too): what waits for an administrator is among everyone's waiting requests on
    /// the Requests page of those who answer them, newest first, counted, and read on by page; an asker who answers none has no such
    /// list, and their own is counted as waiting. One under way is not among them, nor one whose record is in Music since.
    #[tokio::test]
    async fn what_waits_for_an_administrator_is_listed_for_those_who_answer() {
        use cratarr_domain::serve::who::{Acting, Scope};
        use cratarr_requests::app::requests::{Which, list, more};
        const R: &str = "00000000-0000-4000-8000-000000000455";
        const G: &str = "00000000-0000-4000-8000-000000000456";
        let (serve, r, _) = two_rooms_of_bobs(R);
        let d = std::env::temp_dir().join(format!("cratarr-waiting-listed-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let saved = cratarr_store::settings::Saved { music_folder: Some(d.to_string_lossy().into_owned()), ..Default::default() };
        let app = crate::app::App::new(cratarr_core::config::Config::from_lookup(|_| None).unwrap(), saved, cratarr_store::settings::Origin::Env, Some(serve.clone()), cratarr_discography::discography_catalogue::open_steps::testing::open_as_top(None), cratarr_store::userdata::open_steps::testing::for_tests()).await.unwrap();
        let hers = kept_request(&serve, "ann", r, R, 100, "Waits for an administrator").id;
        let later = kept_request(&serve, "eve", r, R, 200, "Waits for an administrator").id;
        kept_request(&serve, "ann", not_had(&serve, "Quiet Lanes", G), G, 300, SOULSEEK_SEARCHES);
        let stores = own_stores(&serve);
        let who = |name: &str, admin: bool| Acting::Account { account: AccountId::from_raw(name), admin, scope: Scope::Full, home: true };
        let ids = |views: Vec<View>| views.iter().map(|v| v.request.id).collect::<Vec<_>>();
        let roots = list(&*app, &stores, "root", &who("root", true)).await.unwrap();
        assert_eq!((roots.totals.waiting, roots.totals.mine_waiting), (Some(2), 0), "counted");
        assert_eq!(ids(roots.waiting.expect("root answers requests")), [later, hers], "the newest first, none under way");
        assert_eq!(ids(more(&*app, &stores, "root", Which::Waiting, later, &who("root", true)).await.unwrap()), [hers], "read on from the last one shown");
        let anns = list(&*app, &stores, "ann", &who("ann", false)).await.unwrap();
        assert_eq!((anns.waiting.is_none(), anns.totals.waiting, anns.totals.mine_waiting), (true, None, 1), "no one else's, her own counted as waiting");
        serve.catalogue().copy_for_tests(r, cratarr_domain::ids::FolderKey::of_row(MUSIC));
        let after = list(&*app, &stores, "root", &who("root", true)).await.unwrap();
        assert_eq!((after.waiting.map(|w| w.len()), after.totals.waiting), (Some(0), Some(0)), "in Music since: nobody's to answer");
        std::fs::remove_dir_all(&d).ok();
    }

    /// AL02.7 (OQ-R4, the owner's answer, 2026-11-17: 0.16's pending requests "go ahead" at the upgrade, like any Want of an account
    /// with Request records): 0.16's user data with three pending requests of bob's (production's account with three). 0.17 starts:
    /// at its first round they go ahead as Wants, oldest first, each handed once (a strict Lidarr expecting their groups, and the
    /// first arrival's stops 0.16's rows call for), approved by no yes but bob's own; none is left pending, Health lists none waiting
    /// for an answer, and the second round asks nothing more. Never a request pending since 0.17.
    #[tokio::test]
    async fn pending_requests_from_0_16_go_ahead_at_the_upgrade() {
        const G: [&str; 3] = ["00000000-0000-4000-8000-000000000431", "00000000-0000-4000-8000-000000000432", "00000000-0000-4000-8000-000000000433"];
        let rows: Vec<String> = G
            .iter()
            .enumerate()
            .map(|(n, g)| format!("('bob', '{g}', 'orbit lane', '{g}', 'Pending {n}', 'Orbit Lane', 2020, NULL, {}, 'pending', NULL, NULL, NULL, NULL)", 1_793_951_000 + 100 * n as i64))
            .collect();
        let more = format!("INSERT INTO request (user, album_key, artist_key, release_group, album, artist, year, cover, at, status, reason, decided_by, decided_at, fetched) VALUES {};", rows.join(", "));
        let (serve, d) = upgraded("al02-pending", &more);
        let pending = serve.userdata.requests(Some(&AccountId::from_raw("bob")), Some(PENDING), LIST).unwrap();
        assert_eq!(pending.len(), 3, "0.16's three pending");
        assert_eq!(waiting(&serve.library, &serve.catalogue, &serve.userdata).unwrap().len(), 3, "listed as waiting till the first round");
        let strict = Strict::expecting_wants(&G).and_cancels(&stops_due(&serve).await);
        let house = Copies::none();
        let h = Hands { lidarr: Some(&strict), soulseek: false, house: &house, floor: Floor { data_dir: serve.data_dir.as_deref(), disks: &Roomy } };
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(strict.wanted(), G, "they went ahead at the first round, oldest first");
        for r in &pending {
            let now = now_of(&serve, r.id);
            assert_eq!((now.status.as_str(), now.decided_by.as_deref(), now.fetched.as_deref()), (APPROVED, Some("bob"), Some("Lidarr is looking for it")), "as a Want: {now:?}");
        }
        assert!(serve.userdata.requests(None, Some(PENDING), LIST).unwrap().is_empty(), "none left pending");
        assert!(waiting(&serve.library, &serve.catalogue, &serve.userdata).unwrap().is_empty(), "Health: none waiting for an answer");
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(strict.wanted(), G, "the second round asks nothing more");
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
        drop(serve);
        std::fs::remove_dir_all(&d).ok();
    }

    /// AL02.8 ((c); INTERACTIONS top 3): ann's R delivered, then root's Lidarr's FLAC of it in Incoming, came after she asked. Root's
    /// Delete of the FLAC closes nothing: no request is its arrival's, its journal entry keeps no closed list, ann's R stays
    /// delivered, and Lidarr is never told to stop by her group (the strict Lidarr refuses any cancel).
    #[tokio::test]
    async fn deleting_a_later_upgrade_closes_no_delivered_request() {
        const R: &str = "00000000-0000-4000-8000-000000000444";
        let serve = room_shape();
        with_accounts(&serve);
        let (r, _) = held_in(&serve, "Two Rooms", 2, R, ANN, gb(1.0), 200);
        let rq = kept_request(&serve, "ann", r, R, 100, &format!("Lidarr is looking for it; {STOPPED_ON_ARRIVAL}"));
        let (strict, house) = (Strict::expecting_nothing(), Copies::none());
        let h = Hands { lidarr: Some(&strict), soulseek: false, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(now_of(&serve, rq.id).status, DELIVERED);
        serve.catalogue().copy_for_tests(r, cratarr_domain::ids::FolderKey::of_row(LIDARR));
        serve.catalogue().came_for_tests(cratarr_domain::ids::FolderKey::of_row(LIDARR), 5000);
        let journal = cratarr_store::journal::Journal::open(None).unwrap();
        let event = cratarr_store::journal::Event::AlbumRejected {
            source: "cratarr".into(),
            album_id: cratarr_domain::ids::served::record(r),
            title: "Two Rooms".into(),
            folder: cratarr_domain::ids::FolderKey::of_row(LIDARR),
            dir: format!("copy-{r}"),
            token: "100/Two Rooms".into(),
            release_group: Some(R.into()),
        };
        let id = journal.write_blocking(|tx| journal.intend(tx, 5100, &event, None)).unwrap();
        journal.write_blocking(|tx| journal.applied(tx, id)).unwrap();
        let (arrived, open) = (arrived_for(&serve.library, &serve.catalogue, &serve.userdata, r, Some(5000)).await, open_of(&serve.library, &serve.catalogue, &serve.userdata, r).await);
        assert!(arrived.is_empty() && open.is_empty(), "no request is its arrival's, none open of it");
        let closing = closed_by(arrived, true, Some("root"));
        let copy = DeletedCopy { fetcher: None, folder: "Glass Harbour/Two Rooms".into() };
        assert!(!deleted(Some(&strict), false, &serve.library, &serve.catalogue, &serve.userdata, &closing, open, Some(&copy), Some((&journal, id))).await, "no fetcher goes on");
        assert_eq!(journal.result(id, CLOSED_BY_DELETE).unwrap(), None, "its entry's closed list empty");
        assert_eq!(now_of(&serve, rq.id).status, DELIVERED, "ann's R stays delivered");
        assert!(strict.violations().is_empty(), "Lidarr never told to stop by her group: {:?}", strict.violations());
    }

    /// AL02.9's rule at the round (I05; OQ-S; T5), unit: bob added a record ann asked for too to his own music. For ann it is had by
    /// the house but not in her view: it reads wanted, never "In the library", and Lidarr is not asked for it; bob's own request of
    /// it reads done. At the round her copy is made through C52's path (the house's copy, named by folder), and hers reads done once
    /// it is there. A second record he added while she is over her room: hers waits for room, nothing copied, through rounds; once
    /// she is under, the round makes her copy. Never a copy into a full account's music.
    #[tokio::test]
    async fn a_want_held_only_in_anothers_music_is_copied_for_its_asker_room_permitting() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        const G: &str = "00000000-0000-4000-8000-000000000451";
        const G2: &str = "00000000-0000-4000-8000-000000000452";
        let serve = room_shape();
        with_accounts(&serve);
        let cat = serve.catalogue().clone();
        let (r, files) = held_in(&serve, "Other Room", 1, G, BOB, gb(0.5), 50);
        let hers = kept_request(&serve, "ann", r, G, 100, SOULSEEK_SEARCHES);
        let his = kept_request(&serve, "bob", r, G, 90, SOULSEEK_SEARCHES);
        let holding = named(&serve.library, &serve.catalogue, std::slice::from_ref(&now_of(&serve, hers.id))).await.pop().flatten().map(|o| o.holding);
        assert_eq!(holding, Some(Holding::Elsewhere), "had by the house, not in her view");
        assert!(matches!(state_of(sk, &serve, hers.id).await, RequestState::Wanted { lidarr: None, .. }), "never In the library for her yet");
        assert_eq!(state_of(sk, &serve, his.id).await, RequestState::Done, "in his own music: his is done");
        let (strict, house) = (Strict::expecting_nothing(), Copies::of(&cat, &files, &[("ann", ANN)], true));
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(house.asked(), [("ann".to_string(), r)], "her copy, made at the round");
        assert_eq!(now_of(&serve, hers.id).fetched.as_deref(), Some(COPIED_INTO_OWN));
        assert!(matches!(state_of(sk, &serve, hers.id).await, RequestState::Done | RequestState::Delivered), "done once her copy is there");
        // A second record bob added, ann over her room meanwhile.
        let (r2, files2) = held_in(&serve, "Far Room", 1, G2, BOB, gb(0.5), 60);
        let hers2 = kept_request(&serve, "ann", r2, G2, 200, SOULSEEK_SEARCHES);
        put_file(&cat, ANN, "Mine/1.flac", None, gb(101.0), 10, false, 100);
        let house = Copies::of(&cat, &files2, &[("ann", ANN)], true);
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        let hers_now = rows_of(&cat, ANN);
        for _ in 0..2 {
            round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
            assert_eq!(now_of(&serve, hers2.id).fetched.as_deref(), Some(WAITS_FOR_ROOM), "over room: hers waits");
            assert!(matches!(state_of(sk, &serve, hers2.id).await, RequestState::WaitingForRoom { .. }));
            assert!(house.asked().is_empty() && rows_of(&cat, ANN) == hers_now, "nothing copied into her full music");
        }
        serve.accounts.users.set_room("ann", gb(200.0)).unwrap();
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(house.asked(), [("ann".to_string(), r2)], "under: her copy made");
        assert!(matches!(state_of(sk, &serve, hers2.id).await, RequestState::Done | RequestState::Delivered));
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
    }

    /// PL2: an asker's copy that fails for a passing reason is tried again. Bob and ann want Night Ferry; bob's fetch added it to his
    /// music; ann's copy is tried before the served library has rebuilt, so `copy_into_own` finds no copy whole while the served
    /// holding says bob holds it: passing. Her request waits, saying why, and is tried again at the next round, where it is made. One
    /// still finding none after the served library's next rebuild ends with its words; a failure that won't pass ends at once, as
    /// today. Never a request closed for good by a failure the next round would not have.
    #[tokio::test]
    async fn an_askers_copy_is_tried_again_after_a_passing_failure() {
        const G: &str = "00000000-0000-4000-8000-000000000471";
        const G2: &str = "00000000-0000-4000-8000-000000000472";
        const G3: &str = "00000000-0000-4000-8000-000000000473";
        let serve = room_shape();
        with_accounts(&serve);
        let strict = Strict::expecting_nothing();
        let now = cratarr_core::app::moment::now_secs;
        // Night Ferry: none whole at first (the served library not rebuilt yet), then made.
        let (r, _) = held_in(&serve, "Night Ferry", 1, G, BOB, gb(0.5), 50);
        let hers = kept_request(&serve, "ann", r, G, 100, SOULSEEK_SEARCHES);
        let house = Answers::of(vec![WantCopy::NoneWhole]);
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        round_with(&h, &own_stores(&serve), now(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let waits = now_of(&serve, hers.id).fetched.unwrap_or_default();
        assert!(!waits.starts_with(NOT_COPIED), "not closed for good by a passing failure: {waits}");
        assert_eq!(waits, COPY_WAITS, "her request waits, saying why");
        round_with(&h, &own_stores(&serve), now(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(*house.asked.lock().unwrap(), [("ann".to_string(), r), ("ann".to_string(), r)], "tried again at the next round");
        assert_eq!(now_of(&serve, hers.id).fetched.as_deref(), Some(COPIED_INTO_OWN), "made");
        // Still none whole after the served library's next rebuild: it ends with its words.
        let (r2, _) = held_in(&serve, "Far Ferry", 1, G2, BOB, gb(0.5), 60);
        let eves = kept_request(&serve, "eve", r2, G2, 200, SOULSEEK_SEARCHES);
        let house = Answers::of(vec![WantCopy::NoneWhole, WantCopy::NoneWhole]);
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        round_with(&h, &own_stores(&serve), now(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(!now_of(&serve, eves.id).fetched.unwrap_or_default().starts_with(NOT_COPIED), "passing until the library rebuilt");
        serve.library.build_passed_for_tests();
        round_with(&h, &own_stores(&serve), now(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(now_of(&serve, eves.id).fetched.is_some_and(|f| f.starts_with(NOT_COPIED)), "after the rebuild, it ends with its words");
        // A failure that won't pass (her music's folder refused): it ends at once, as today.
        let (r3, _) = held_in(&serve, "Near Ferry", 1, G3, BOB, gb(0.5), 70);
        let anns = kept_request(&serve, "ann", r3, G3, 300, SOULSEEK_SEARCHES);
        let house = Answers::of(vec![WantCopy::Failed("her music's folder refused it".into())]);
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        round_with(&h, &own_stores(&serve), now(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(now_of(&serve, anns.id).fetched.as_deref(), Some(format!("{NOT_COPIED}: her music's folder refused it").as_str()));
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
    }

    /// AL02.10: ann's Want waiting for room. (i) She takes it back, then drops under: cancelled, never handed. (ii) The server
    /// restarts while it waits: it still waits (the word on its row), and is handed at the first round once she is under. (iii)
    /// Her two tabs Want R at once while she is full: one row, waiting. Never a cancelled Want handed, nor a waiting one lost.
    #[tokio::test]
    async fn a_waiting_want_survives_a_restart_and_a_cancel_ends_it() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        const G: &str = "00000000-0000-4000-8000-000000000461";
        /// Ann over her room (101 GB held of 100) and Night Ferry not had: its record.
        fn ann_over(serve: &Serve) -> i64 {
            with_accounts(serve);
            put_file(serve.catalogue(), ANN, "Mine/1.flac", None, gb(101.0), 10, false, 100);
            not_had(serve, "Night Ferry", G)
        }
        let house = Copies::none();
        // (i)
        let serve = room_shape();
        let r = ann_over(&serve);
        let strict = Strict::expecting_nothing();
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        let asked = acting("ann", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("ann"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!(now_of(&serve, asked.id).fetched.as_deref(), Some(WAITS_FOR_ROOM));
        acting("ann", false, cancel(Some(&strict), &own_stores(&serve), &AccountId::from_raw("ann"), asked.id, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        serve.accounts.users.set_room("ann", gb(200.0)).unwrap();
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!((now_of(&serve, asked.id).status.as_str(), state_of(sk, &serve, asked.id).await), (CANCELLED, RequestState::Cancelled), "(i) cancelled");
        assert!(strict.wanted().is_empty() && strict.violations().is_empty(), "(i) never handed: {:?}", strict.violations());
        // (ii)
        let dir = std::env::temp_dir().join(format!("cratarr-requests-al02-restart-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let (data, file) = (dir.join("data"), dir.join("catalogue.sqlite"));
        let (id, r) = {
            let serve = room_shape_in(Some(&data), Some(&file));
            let r = ann_over(&serve);
            let strict = Strict::expecting_nothing();
            let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: serve.data_dir.as_deref(), disks: &Roomy } };
            let asked = acting("ann", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("ann"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
            assert!(strict.wanted().is_empty() && strict.violations().is_empty());
            (asked.id, r)
        };
        let serve = room_shape_in(Some(&data), Some(&file));
        assert_eq!(now_of(&serve, id).fetched.as_deref(), Some(WAITS_FOR_ROOM), "(ii) the word on its row, after the restart");
        assert_eq!(state_of(sk, &serve, id).await, RequestState::WaitingForRoom { used: gb(101.0), room: gb(100.0) }, "(ii) still waiting");
        serve.accounts.users.set_room("ann", gb(200.0)).unwrap();
        let strict = Strict::expecting_wants(&[G]);
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: serve.data_dir.as_deref(), disks: &Roomy } };
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(strict.wanted(), [G], "(ii) handed at the first round once she is under");
        assert_eq!(now_of(&serve, id).record, Some(r));
        assert!(strict.violations().is_empty(), "(ii) {:?}", strict.violations());
        drop(serve);
        std::fs::remove_dir_all(&dir).ok();
        // (iii)
        let serve = room_shape();
        let r = ann_over(&serve);
        let strict = Strict::expecting_nothing();
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        let ann_id = AccountId::from_raw("ann");
        let as_ann = cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true };
        let stores = own_stores(&serve);
        let (one, two) = tokio::join!(acting("ann", false, ask_record_with(&h, &stores, &ann_id, r, &as_ann)), acting("ann", false, ask_record_with(&h, &stores, &ann_id, r, &as_ann)));
        let (one, two) = (one.unwrap(), two.unwrap());
        assert_eq!(one.id, two.id, "(iii) one request");
        assert_eq!(serve.userdata.requests(Some(&AccountId::from_raw("ann")), None, LIST).unwrap().len(), 1, "(iii) one row");
        assert_eq!(now_of(&serve, one.id).fetched.as_deref(), Some(WAITS_FOR_ROOM), "(iii) waiting");
        assert!(strict.violations().is_empty(), "(iii) {:?}", strict.violations());
    }

    // AL03 (run 13): the disk floor (SCENARIOS-RUNS-13-14's AL03.1, AL03.2; the owner's "No approval per request"; OQ-F1).

    /// AL03.1: the disks users' music lands on 150 GB free, the floor 200 GB; ann under her room. Ann's Want of R: approved, its line
    /// the floor's word, `waiting_for_space`, Lidarr not asked, and Soulseek takes no item of it. Root's Want of S: handed at once (the
    /// strict Lidarr expects his alone). Ann's Want of a record Music holds whole, where the sharing stand-in says her copy shares its
    /// blocks: made, as it takes no new space; of another, where it would not: none made, it waits for space. Never a user's Want
    /// handed below the floor; never an administrator's held by it.
    #[tokio::test]
    async fn below_the_floor_users_wants_wait_and_administrators_go() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        use crate::app::room::testing::Stand;
        const R: &str = "00000000-0000-4000-8000-000000000481";
        const S: &str = "00000000-0000-4000-8000-000000000482";
        const M1: &str = "00000000-0000-4000-8000-000000000483";
        const M2: &str = "00000000-0000-4000-8000-000000000484";
        let serve = room_shape();
        with_accounts(&serve);
        let cat = serve.catalogue().clone();
        let stand = Stand::of(&[(FOLDERS[1], 150.0), (FOLDERS[2], 150.0)]);
        let (r, s) = (not_had(&serve, "Night Ferry", R), not_had(&serve, "Signal", S));
        let (m1, shares) = held_in(&serve, "Two Rooms", 2, M1, MUSIC, gb(1.0), 50);
        let (m2, apart) = held_in(&serve, "Far Room", 2, M2, MUSIC, gb(1.0), 50);
        let strict = Strict::expecting_wants(&[S]);
        let (sharing, not_sharing) = (Copies::of(&cat, &shares, &[("ann", ANN)], true), Copies::of(&cat, &apart, &[("ann", ANN)], false));
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &sharing, floor: Floor { data_dir: None, disks: &stand } };
        let anns = acting("ann", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("ann"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        let row = now_of(&serve, anns.id);
        assert_eq!((row.status.as_str(), row.fetched.as_deref()), (APPROVED, Some(WAITS_FOR_SPACE)), "approved, its line the floor's word");
        assert_eq!(state_of(sk, &serve, row.id).await, RequestState::WaitingForSpace);
        assert!(strict.wanted().is_empty(), "Lidarr not asked for R");
        let (approved, of) = cratarr_requests::app::soulseek::requests_taken(&serve.userdata, &cat, &serve.library.kinds()).unwrap();
        assert!(!cratarr_requests::app::soulseek::items_of(&approved, &of).contains(&r), "Soulseek takes no item of R");
        let roots = acting("root", true, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("root"), s, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("root"), admin: true, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!(strict.wanted(), [S], "root's handed at once, below the floor");
        assert!(roots.fetched.as_deref().is_some_and(|f| f.contains("Lidarr is looking for it")), "{roots:?}");
        let hers = rows_of(&cat, ANN);
        let copied = acting("ann", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("ann"), m1, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!(copied.fetched.as_deref(), Some(COPIED_INTO_OWN), "her copy that shares its blocks made: no new space");
        assert_eq!(rows_of(&cat, ANN).len(), hers.len() + shares.len(), "its rows in her own music");
        let h = Hands { house: &not_sharing, ..h };
        let hers = rows_of(&cat, ANN);
        let waits = acting("ann", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("ann"), m2, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!(now_of(&serve, waits.id).fetched.as_deref(), Some(WAITS_FOR_SPACE), "where it would not share: none made, it waits for space");
        assert_eq!(not_sharing.asked(), [("ann".to_string(), m2)], "asked for a copy that shares alone");
        assert_eq!(rows_of(&cat, ANN), hers, "nothing copied into her music");
        assert_eq!(strict.wanted(), [S], "never a user's Want handed below the floor");
        assert!(serve.userdata.requests(None, Some(PENDING), LIST).unwrap().is_empty(), "never a pending row");
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
    }

    /// AL03.2 (INTERACTIONS top 13, I14; OQ-F1 (a)), Lidarr's side: ann's R handed and only looked for (monitored, nothing grabbed),
    /// her R2 in Lidarr's queue (0.4 of it), her R3 Soulseek's alone, root's S looked for. The disk drops below the floor: at the round
    /// Lidarr is told to stop R, once, and R waits for space, never reading fetching; R2 is left to finish, R3 and root's S untouched.
    /// The server restarts below the floor: its round tells Lidarr nothing more, the states as before. The disk rises to the floor and
    /// its margin: at the round R is handed again, once. R2 then arrives: placed in Incoming, it counts in ann's room. Never a second
    /// stop, an administrator's fetch stopped, nor one in Lidarr's queue.
    #[tokio::test]
    async fn below_the_floor_handed_requests_pause_where_they_are() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        use crate::app::room::testing::Stand;
        const G_R: &str = "00000000-0000-4000-8000-000000000485";
        const G_R2: &str = "00000000-0000-4000-8000-000000000486";
        const G_R3: &str = "00000000-0000-4000-8000-000000000487";
        const G_S: &str = "00000000-0000-4000-8000-000000000488";
        const HANDED: &str = "Lidarr is looking for it; Soulseek searches for it";
        let dir = std::env::temp_dir().join(format!("cratarr-requests-al03-pause-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let (data, file) = (dir.join("data"), dir.join("catalogue.sqlite"));
        let serve = room_shape_in(Some(&data), Some(&file));
        with_accounts(&serve);
        let r2_record = not_had(&serve, "Quiet Lanes", G_R2);
        let r = kept_request(&serve, "ann", not_had(&serve, "Night Ferry", G_R), G_R, 1000, HANDED);
        let r2 = kept_request(&serve, "ann", r2_record, G_R2, 1100, HANDED);
        let r3 = kept_request(&serve, "ann", not_had(&serve, "Signal", G_R3), G_R3, 1200, SOULSEEK_SEARCHES);
        let s = kept_request(&serve, "root", not_had(&serve, "Late Shift", G_S), G_S, 1300, HANDED);
        let statuses = [(G_R, Progress::Looking), (G_R2, Progress::Fetching { done: 0.4 }), (G_S, Progress::Looking)];
        let strict = Strict::expecting_wants(&[G_R]).and_cancels(&[G_R.to_string()]).with_statuses(&statuses);
        let house = Copies::none();
        let stand = Stand::of(&[(FOLDERS[1], 150.0), (FOLDERS[2], 150.0)]);
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: Some(data.as_path()), disks: &stand } };
        let lines = |serve: &Serve| [&r, &r2, &r3, &s].map(|q| now_of(serve, q.id).fetched);
        let below = [Some(WAITS_FOR_SPACE.to_string()), Some(HANDED.to_string()), Some(SOULSEEK_SEARCHES.to_string()), Some(HANDED.to_string())];

        // Below the floor: a round.
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(strict.cancelled(), [G_R], "Lidarr told to stop R alone");
        assert_eq!(lines(&serve), below, "R waits for space; R2, R3 and root's S as they were");
        let viewed = views(sk, &own_stores(&serve), Some(&strict as &dyn Fetcher), vec![now_of(&serve, r.id), now_of(&serve, r2.id), now_of(&serve, s.id)]).await;
        assert_eq!((&viewed[0].state, &viewed[0].album_state), (&RequestState::WaitingForSpace, &Album::Requested), "R waits for space, never fetching");
        assert!(matches!(viewed[1].state, RequestState::Wanted { lidarr: Some(Fetching::Fetching { done }), .. } if (done - 0.4).abs() < 1e-6), "R2 left to finish: {:?}", viewed[1].state);
        assert!(matches!(viewed[2].state, RequestState::Wanted { lidarr: Some(Fetching::Looking), .. }), "root's S looked for still: {:?}", viewed[2].state);

        // The server restarts below the floor: its round tells Lidarr nothing more.
        drop(serve);
        let serve = room_shape_in(Some(&data), Some(&file));
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(strict.cancelled(), [G_R], "no second stop after the restart");
        assert_eq!(lines(&serve), below, "the states as before");
        assert!(strict.wanted().is_empty(), "nothing handed below the floor");

        // The disk rises to the floor and its margin: R handed again, once.
        for d in [FOLDERS[1], FOLDERS[2]] {
            stand.set(d, Some(210.0));
        }
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(strict.wanted(), [G_R], "R handed again, once");
        assert_eq!(now_of(&serve, r.id).fetched.as_deref(), Some(HANDED));
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!((strict.wanted(), strict.cancelled()), (vec![G_R.to_string()], vec![G_R.to_string()]), "a round on asks nothing more");

        // R2, left to finish, arrives: placed in Lidarr's Incoming, counted in ann's room.
        let cat = serve.catalogue().clone();
        cat.execute_for_tests(&format!("INSERT INTO tracks (born, record, disc, number) VALUES (1, {r2_record}, 1, 1), (1, {r2_record}, 1, 2)"));
        cat.copy_for_tests(r2_record, cratarr_domain::ids::FolderKey::of_row(LIDARR));
        cat.execute_for_tests(&format!("UPDATE files SET size = {}, came = 2000 WHERE folder = {LIDARR}", gb(0.5)));
        assert_eq!(state_of(sk, &serve, r2.id).await, RequestState::Arrived, "R2 placed");
        assert_eq!(used(&serve, "ann"), gb(1.0), "and counted in her room");
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
        drop(serve);
        std::fs::remove_dir_all(&dir).ok();
    }

    // ---- F2: an artist's own list and a Want meet on one record

    const ANSWERED_GROUP: &str = "00000000-0000-4000-8000-000000002701";
    const ANSWERED_PAGE: &str = "https://kitetheory.bandcamp.com/album/answered-ep";

    /// The scenarios' accounts on `serve`: root, an administrator (the first made); alice and bob, users with Request records.
    fn askers(serve: &Serve) {
        for (name, admin) in [("root", true), ("alice", false), ("bob", false)] {
            serve.accounts.users.create(name, "pw", admin).unwrap();
        }
    }

    /// A row of Kite Theory's own list kept (`keep_listing(Some(artist), …)`): its record.
    fn their_row(serve: &Serve, title: &str, kind: Option<&str>, refs: &[(&str, &str, &str)]) -> i64 {
        let cat = serve.catalogue();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let refs = refs.iter().map(|(s, k, v)| cratarr_catalogue::catalogue::identity::Ref::new(s, k, v)).collect();
        let row = cratarr_discography::discography_catalogue::records::Listing { title: title.into(), artist: "Kite Theory".into(), kind: kind.map(str::to_string), refs, ..Default::default() };
        cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(cratarr_domain::ids::ArtistId::from_raw(artist)), &[row], "link")).unwrap()[0]
    }

    /// An untagged had record of Kite Theory's, `title`, its files crediting them.
    fn had_of_theirs(serve: &Serve, title: &str) -> i64 {
        let cat = serve.catalogue();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let record = cat.record_for_tests(title, 3);
        cat.execute_for_tests(&format!("UPDATE records SET artist = 'Kite Theory' WHERE id = {record}"));
        cat.execute_for_tests(&format!("INSERT INTO record_artists (record, artist, position, how) VALUES ({record}, {artist}, 0, 'files')"));
        record
    }

    fn records_now(serve: &Serve) -> i64 {
        serve.catalogue().writer_for_tests().query_row("SELECT count(*) FROM records", [], |r| r.get(0)).unwrap()
    }

    /// F2.7 (kind 4, kind 6: a Want's record). (a) alice Wants Bandcamp's "Answered EP" (its page, no group): record R holds the page.
    /// MusicBrainz's list then names "Answered" (its group): the group joins R; her request still names R, and shows R's names and
    /// the group; Soulseek's item of R keeps its record. (b) A joined record ("Answered", its group and its page): bob's Want from
    /// Bandcamp's card and alice's from MusicBrainz's both name it, and no record is made. (c) OQ-F2b (a): bob's Want of "Answered
    /// EP" by its names alone (no page, no group, as a Spotify Want) names the record not had "Answered", found by its title's key
    /// (X8 permitting); a had record by its title's key only where its type agrees (RG1), this one's the rule cannot place. Never a
    /// Want making a record beside a
    /// joined one that holds its page or group.
    #[tokio::test]
    async fn a_list_after_a_want_joins_its_record_and_a_want_after_finds_it() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let house = Copies::none();
        let h = Hands { lidarr: None, soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        // (a)
        let serve = served();
        askers(&serve);
        cratarr_outside::bandcamp::Bandcamp::get().keep(cratarr_outside::bandcamp::Album {
            url: ANSWERED_PAGE.into(),
            title: "Answered EP".into(),
            artist: "Kite Theory".into(),
            cover: None,
            tracks: Vec::new(),
            released: None,
            label: None,
            account: None,
            about: None,
            credits: None,
            tags: Vec::new(),
        });
        let r = record_of_album_in(&serve.catalogue, &serve.userdata, None, "Kite Theory", "Answered EP", None, None, Some(ANSWERED_PAGE.into())).await.unwrap();
        let asked = acting("alice", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("alice"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!(now_of(&serve, asked.id).record, Some(r), "(a) her request names R");
        assert_eq!(their_row(&serve, "Answered", Some("ep"), &[("musicbrainz", "release-group", ANSWERED_GROUP)]), r, "(a) the group joins R");
        assert_eq!(now_of(&serve, asked.id).record, Some(r), "(a) her request still names R");
        let view = views(sk, &own_stores(&serve), None, vec![now_of(&serve, asked.id)]).await.pop().unwrap();
        assert_eq!(
            (view.request.album.as_str(), view.request.artist.as_str(), view.request.release_group.as_deref()),
            ("Answered EP", "Kite Theory", Some(ANSWERED_GROUP)),
            "(a) R's names, and its group"
        );
        let (approved, of) = cratarr_requests::app::soulseek::requests_taken(&serve.userdata, serve.catalogue(), &serve.library.kinds()).unwrap();
        assert!(cratarr_requests::app::soulseek::items_of(&approved, &of).contains(&r), "(a) Soulseek's item of R keeps its record");
        // (b)
        let serve = served();
        askers(&serve);
        let joined = their_row(&serve, "Answered", Some("ep"), &[("musicbrainz", "release-group", ANSWERED_GROUP)]);
        assert_eq!(their_row(&serve, "Answered EP", None, &[("bandcamp", "album", ANSWERED_PAGE)]), joined, "(b) joined");
        let before = records_now(&serve);
        let by_page = record_of_album_in(&serve.catalogue, &serve.userdata, None, "Kite Theory", "Answered EP", None, None, Some(ANSWERED_PAGE.into())).await.unwrap();
        let by_group = record_of_album_in(&serve.catalogue, &serve.userdata, Some(ANSWERED_GROUP.into()), "Kite Theory", "Answered", None, None, None).await.unwrap();
        let bobs = acting("bob", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("bob"), by_page, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("bob"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        let alices = acting("alice", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("alice"), by_group, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!((now_of(&serve, bobs.id).record, now_of(&serve, alices.id).record), (Some(joined), Some(joined)), "(b) by its page, by its group");
        assert_eq!(records_now(&serve), before, "(b) no record made");
        // (c)
        let serve = served();
        askers(&serve);
        let answered = their_row(&serve, "Answered", Some("ep"), &[("musicbrainz", "release-group", ANSWERED_GROUP)]);
        let by_names = record_of_album_in(&serve.catalogue, &serve.userdata, None, "Kite Theory", "Answered EP", None, None, None).await.unwrap();
        let bobs = acting("bob", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("bob"), by_names, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("bob"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!(now_of(&serve, bobs.id).record, Some(answered), "(c) by its title's key: the record not had \"Answered\"");
        let owned = had_of_theirs(&serve, "Kyverdale Road");
        let loose = record_of_album_in(&serve.catalogue, &serve.userdata, None, "Kite Theory", "Kyverdale Road EP", None, None, None).await.unwrap();
        assert_ne!(loose, owned, "(c) a had record by its title's key only where its type agrees (RG1): the rule cannot place this one");
        assert_eq!(record_of_album_in(&serve.catalogue, &serve.userdata, None, "Kite Theory", "Kyverdale Road", None, None, None).await.unwrap(), owned, "(c) by its exact names");
    }

    /// F2.9's Want: MusicBrainz's row of an untagged had record's names joins it (its group on it); alice's Want by that group then
    /// finds the had record: "Already in the library", no fetcher asked (the strict Lidarr expects nothing).
    #[tokio::test]
    async fn a_list_row_joins_a_had_record_of_its_names() {
        const G: &str = "00000000-0000-4000-8000-000000002901";
        let serve = served();
        askers(&serve);
        let owned = had_of_theirs(&serve, "Kyverdale Road");
        let joined = their_row(&serve, "Kyverdale Road", Some("album"), &[("musicbrainz", "release-group", G)]);
        assert_eq!(serve.catalogue().record(joined).unwrap().unwrap().id, owned, "MusicBrainz's row joins the had record");
        let (strict, house) = (Strict::expecting_nothing(), Copies::none());
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        let wanted = record_of_album_in(&serve.catalogue, &serve.userdata, Some(G.into()), "Kite Theory", "Kyverdale Road", None, None, None).await.unwrap();
        assert_eq!(wanted, owned, "her Want finds the had record by its group");
        let asked = acting("alice", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("alice"), wanted, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!(now_of(&serve, asked.id).fetched.as_deref(), Some(ALREADY_HAD), "in the library");
        assert!(strict.violations().is_empty() && strict.wanted().is_empty(), "no fetcher asked: {:?}", strict.violations());
    }

    /// RG1 (the owner, 2026-11-18: "When the type agrees"): a Want by its names alone (no group, no page: a Spotify Want) whose title
    /// differs from a had record's by "EP" or "LP" finds it where the had record's class agrees: "Kite EP" a had EP "Kite" (four
    /// tracks), "Kite LP" a had album "Kite" (ten); asked, it is in the library at once, no fetcher asked. Beside a had album "Kite" a
    /// Want "Kite EP", or beside a had EP a Want "Kite LP", takes a record of its own, not had, and stays open.
    #[tokio::test]
    async fn a_want_by_names_finds_a_had_record_only_where_its_type_agrees() {
        for (case, tracks, title, joins) in [("EP, a had EP", 4, "Kite EP", true), ("EP, a had album", 10, "Kite EP", false), ("LP, a had album", 10, "Kite LP", true), ("LP, a had EP", 4, "Kite LP", false)] {
            let serve = served();
            askers(&serve);
            let cat = serve.catalogue();
            let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
            let kite = cat.record_for_tests("Kite", tracks);
            cat.execute_for_tests(&format!("UPDATE records SET artist = 'Kite Theory' WHERE id = {kite}"));
            cat.execute_for_tests(&format!("INSERT INTO record_artists (record, artist, position, how) VALUES ({kite}, {artist}, 0, 'files')"));
            let wanted = record_of_album_in(&serve.catalogue, &serve.userdata, None, "Kite Theory", title, None, None, None).await.unwrap();
            assert_eq!(wanted == kite, joins, "{case}: found the had record");
            let (strict, house) = (Strict::expecting_nothing(), Copies::none());
            if joins {
                let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
                let asked = acting("alice", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("alice"), wanted, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
                assert_eq!(now_of(&serve, asked.id).fetched.as_deref(), Some(ALREADY_HAD), "{case}: in the library");
                assert!(strict.violations().is_empty() && strict.wanted().is_empty(), "{case}: no fetcher asked: {:?}", strict.violations());
            } else {
                let h = Hands { lidarr: None, soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
                let asked = acting("alice", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("alice"), wanted, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
                assert!(!cat.record(wanted).unwrap().unwrap().had, "{case}: a record of its own, not had");
                let now = now_of(&serve, asked.id);
                assert!(now.status == cratarr_domain::app::requests::APPROVED && now.fetched.as_deref() != Some(ALREADY_HAD), "{case}: open: {now:?}");
            }
        }
    }

    /// HS01 RI.1's al-407 (VR01's rule 6, HS01 run 3's "Not done"): bob's open request of Undertow, held whole in MUSIC by its files
    /// (ten tracks), whose only kept list is a guess's (a match found by name, its list kept, failing today's pairing: twelve tracks).
    /// The record is not known whole, so the round never delivers bob's request: it stays open. Kept Gold, held the same with no list,
    /// is delivered in the same round (the rule's other side). Never a request delivered on a record keeping only guessed lists.
    #[tokio::test]
    async fn a_request_of_a_record_known_only_by_a_guess_is_never_delivered() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        use cratarr_domain::facts::{RefTrack, Reference};
        const G: &str = "00000000-0000-4000-8000-000000000407";
        let serve = room_shape();
        with_accounts(&serve);
        let cat = serve.catalogue().clone();
        let (undertow, kept) = (cat.record_for_tests("Undertow", 10), cat.record_for_tests("Kept Gold", 10));
        for record in [undertow, kept] {
            cat.copy_for_tests(record, cratarr_domain::ids::FolderKey::of_row(MUSIC));
        }
        let guess = Reference::new("musicbrainz", "release", "aaaa0000-0000-4000-8000-000000000407");
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(undertow), &cratarr_catalogue::catalogue::identity::Ref::new(&guess.source, &guess.kind, &guess.value), "search")).unwrap());
        let list: Vec<RefTrack> = (1..=12).map(|n| RefTrack { side: None, disc: 1, position: n, title: format!("T{n}"), length_ms: Some(200_000 + i64::from(n) * 9_000), recording: None }).collect();
        cat.file().write_blocking(|cat_tx| cat.keep_list(cat_tx, undertow, &guess, &list, 1)).unwrap();
        assert!(cat.copies_held(&[(undertow, undertow)], &|_| cratarr_rules::holding::Library::Main).unwrap().get(&undertow).is_some_and(|c| c.only_guesses), "Given: only a guess's list kept");
        let bobs = kept_request(&serve, "bob", undertow, G, 100, SOULSEEK_SEARCHES);
        let control = kept_request(&serve, "bob", kept, "00000000-0000-4000-8000-000000000408", 100, SOULSEEK_SEARCHES);
        let delivered: Vec<i64> = deliver_in(&serve.userdata, &cat, &serve.library.kinds(), None).into_iter().map(|c| c.id).collect();
        assert_eq!(delivered, [control.id], "the record with no list is delivered; the one keeping only a guess's is not");
        assert_eq!(now_of(&serve, bobs.id).status, APPROVED, "bob's request of Undertow stays open");
        assert_eq!(state_of(sk, &serve, bobs.id).await == RequestState::Delivered, false, "never read delivered");
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod soulseek_testing {
    use std::collections::HashMap;
    use std::path::Path;
    use std::path::PathBuf;
    use std::sync::Arc;
    use anyhow::Result;
    use cratarr_records::app::track_fetch_records::ReleaseTrack;
    use cratarr_fetchers::slskd::Offered;
    use cratarr_fetchers::slskd::Slskd;
    use crate::app::track_intake_base::testing as bulk;
    use cratarr_outside::app::turn::Turn;
    use bulk::FakeAcoustid;
    use cratarr_requests::app::soulseek::Folder;
    use cratarr_requests::app::soulseek::Item;
    use cratarr_requests::app::soulseek::Kept;
    use cratarr_requests::app::soulseek::Track;
    use cratarr_requests::app::soulseek::testing::tide_list;

    /// `soulseek.json` as written, its items by id.
    pub fn on_disk(d: &Path) -> HashMap<String, Item> {
        let k: Kept = serde_json::from_slice(&std::fs::read(d.join("soulseek.json")).unwrap()).unwrap();
        k.items.into_iter().map(|i| (i.id.clone(), i)).collect()
    }

    /// `user`'s folder of Glass Harbour's `album`, holding the list's three files.
    pub fn folder_of(user: &str, album: &str) -> Folder {
        let file = |t: &Track| Offered {
            filename: format!("Glass Harbour\\{album}\\0{} {}.flac", t.position, t.title),
            size: 1000,
            extension: Some("flac".into()),
            bit_rate: None,
            bit_depth: None,
            sample_rate: None,
            length: Some(10),
            is_locked: false,
        };
        let files = tide_list().iter().map(file).collect();
        Folder { user: user.into(), dir: format!("Glass Harbour\\{album}"), format: "flac".into(), lossless: true, free_slot: true, queue: 0, speed: 100, extra: 0, files, unchecked: None, tracks: Vec::new() }
    }

    /// slskd's answers to a search for `album`: `user`'s folder of it.
    pub fn answers_of(user: &str, album: &str) -> serde_json::Value {
        serde_json::json!([{ "username": user, "files": folder_of(user, album).files, "hasFreeUploadSlot": true, "queueLength": 0, "uploadSpeed": 100 }])
    }

    /// `i` ticked: its folders `users`' (the first chosen), its batch `batch`.
    pub fn ticked(i: Item, users: &[&str], batch: Option<&str>) -> Item {
        let folders = users.iter().map(|u| folder_of(u, &i.record.album)).collect();
        Item { folders, chosen: Some(0), batch: batch.map(Into::into), ..i }
    }

    /// `album`'s three files as slskd lands a batch of them (`<slskd>/cratarr/<batch>`), each a copy of `tone`.
    pub fn landed(slskd_dir: &Path, batch: &str, album: &str, tone: &Path) {
        let at = slskd_dir.join(cratarr_fetchers::slskd::FOLDER).join(batch);
        std::fs::create_dir_all(&at).unwrap();
        for f in folder_of("peer-a", album).files {
            std::fs::copy(tone, at.join(cratarr_fetchers::slskd::base_name(&f.filename))).unwrap();
        }
    }

    /// slskd as Soulseek's rounds have it (`track_fetch::slskd_on`): `slskd` while it is switched on, else why not.
    pub async fn ready(slskd: &Slskd) -> Result<Slskd> {
        cratarr_requests::app::track_fetch::slskd_on()?;
        Ok(slskd.clone())
    }

    /// Whether a hold of `wait` ending at `due` was set within `(from, till)`, the App's times around the step that set it: a step's own
    /// work (a file read, a look a second on) runs a given clock on a little (PRF-1).
    pub fn held_within(due: i64, wait: i64, (from, till): (i64, i64)) -> bool {
        (from..=till).contains(&(due - wait))
    }

    /// The gate as the server's (`gate_track`, background reading's switch with it), AcoustID asked through `heard` in `turn`.
    pub fn gate_through(turn: Arc<Turn>, heard: Arc<FakeAcoustid>) -> impl Fn(PathBuf, ReleaseTrack) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<f32>>>> {
        move |file, track| {
            let (turn, heard) = (turn.clone(), heard.clone());
            Box::pin(async move {
                let lookup = |print: cratarr_outside::acoustid::Print| async move { cratarr_outside::acoustid::lookup_in(&turn, |form| heard.answer(form), "key", &print, &cratarr_outside::app::outside::By::for_tests()).await };
                cratarr_requests::app::track_fetch::gate_track_with(&file, &track, lookup, cratarr_requests::app::track_fetch::door_prints).await
            })
        }
    }
}

#[cfg(test)]
mod soulseek_tests {
    use std::collections::BTreeMap;
    use std::collections::HashMap;
    use std::path::Path;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::time::Duration;
    use anyhow::Result;
    use cratarr_records::app::track_fetch_records::ReleaseTrack;
    use cratarr_domain::failures::Failure;
    use cratarr_fetchers::slskd::Slskd;
    use cratarr_domain::ids::AccountId;
    use cratarr_requests::app::soulseek::testing::{waiting_with, found_twice, asked_item};

    // ---- TN: Soulseek's searches, fetches and checks read the class (TN.5, TN.6, TN.12, TN.13): a pause holds to its source's
    // deadline and uses no attempt, through the bulk queue's slskd and AcoustID fakes (`track_intake::testing`) on tokio's paused clock.
    // slskd has no pause of its own in 0.17 (round 1.3's lane: a 429 is asked again there, SK2.6): where TN's tests held slskd by its
    // 429, slskd is away (503) for that while instead (`FakeSlskd::away_until`), and its records hold as away holds them.

    use std::collections::VecDeque;

    use crate::app::track_intake_base::testing as bulk;
    use cratarr_outside::{app::turn::Paused, app::turn::Turn};
    use cratarr_catalogue::catalogue::identity::Ref;
    use bulk::{Clock, FakeAcoustid, FakeSlskd, T0};
    use super::soulseek_testing::*;
    use cratarr_requests::app::requests_data::UserDataRequests;
    use cratarr_requests::app::soulseek::CHECK_AGAIN;
    use cratarr_requests::app::soulseek::FETCHER;
    use cratarr_requests::app::soulseek::FILES_GONE;
    use cratarr_requests::app::soulseek::Item;
    use cratarr_requests::app::soulseek::Kept;
    use cratarr_requests::app::soulseek::Listing;
    use cratarr_requests::app::soulseek::Look;
    use cratarr_requests::app::soulseek::NotKept;
    use cratarr_requests::app::soulseek::READS;
    use cratarr_requests::app::soulseek::ROUND_AT_LEAST;
    use cratarr_requests::app::soulseek::Record;
    use cratarr_requests::app::soulseek::SLSKD_AGAIN;
    use cratarr_requests::app::soulseek::SetAside;
    use cratarr_requests::app::soulseek::Soulseek;
    use cratarr_requests::app::soulseek::State;
    use cratarr_requests::app::soulseek::Track;
    use cratarr_requests::app::soulseek::testing::fetch_from;
    use cratarr_requests::app::soulseek::files_under;
    use cratarr_requests::app::soulseek::firsts_of;
    use cratarr_requests::app::soulseek::found_item_for_tests;
    use cratarr_requests::app::soulseek::item;
    use cratarr_requests::app::soulseek::kept;
    use cratarr_requests::app::soulseek::ladder;
    use cratarr_requests::app::soulseek::list_reader;
    use cratarr_requests::app::soulseek::listing;
    use cratarr_requests::app::soulseek::looked;
    use cratarr_requests::app::soulseek::testing::next_fetch;
    use cratarr_requests::app::soulseek::next_search;
    use cratarr_requests::app::soulseek::next_to_search;
    use cratarr_requests::app::soulseek::not_ready;
    use cratarr_requests::app::soulseek::now;
    use cratarr_requests::app::soulseek::testing::own_done;
    use cratarr_requests::app::soulseek::testing::own_list_on;
    use cratarr_requests::app::soulseek::pick_certain;
    use cratarr_requests::app::soulseek::read_its_list;
    use cratarr_requests::app::soulseek::requests_taken;
    use cratarr_requests::app::soulseek::restarted;
    use cratarr_requests::app::soulseek::search_in;
    use cratarr_requests::app::soulseek::sweep_at_start;
    use cratarr_requests::app::soulseek::switched_on;
    use cratarr_requests::app::soulseek::take_in;
    use cratarr_requests::app::soulseek::take_requests;
    use cratarr_requests::app::soulseek::testing::tide_list;
    use cratarr_requests::app::soulseek::testing::tn_item;
    use cratarr_requests::app::soulseek::testing::track;
    use cratarr_requests::app::soulseek::with_item;
    use crate::app::app_catalogue::AppCatalogue;
    use cratarr_discography::discography_catalogue::{CatalogueReferences, CatalogueTracklists, CatalogueRecordRows};

    /// F2.11 (kind 6): a record merged into another (0.17's fold) takes its Soulseek item along: the next round names the record its
    /// request reads now, one item still.
    #[test]
    fn a_merged_records_soulseek_item_names_the_record_it_went_into() {
        let _one = cratarr_store::app::switches::TEST_STATE.blocking_read(); // reads now(), the turns' clock (`moment::PINNED`), which TN's tests move
        let cat = cratarr_store::catalogue::Catalogue::open(None).unwrap();
        let (older, newer) = (cat.record_for_tests("Stone Sky", 0), cat.record_for_tests("Stone Sky", 0));
        let asked = cratarr_store::userdata::parts::requests::Request {
            id: 9701,
            user: AccountId::from_raw("alice"),
            album_key: cratarr_domain::ids::AlbumKey::from_raw("glassharbour|stonesky"),
            artist_key: "glass harbour".into(),
            release_group: None,
            album: "Stone Sky".into(),
            artist: "Glass Harbour".into(),
            year: None,
            cover: None,
            at: 1,
            status: cratarr_domain::app::requests::APPROVED.into(),
            reason: None,
            decided_by: None,
            decided_at: None,
            fetched: None,
            record: Some(newer),
        };
        let mut k = Kept::default();
        let round = |k: &mut Kept| {
            let of = cratarr_requests::app::requests::records_of(&cat, std::slice::from_ref(&asked)).unwrap();
            take_requests(k, std::slice::from_ref(&asked), &of, &[]);
        };
        round(&mut k);
        assert_eq!(k.items.iter().map(|i| (i.record.request, i.record.record)).collect::<Vec<_>>(), [(9701, newer)]);
        cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, newer, older)).unwrap();
        round(&mut k);
        assert_eq!(k.items.iter().map(|i| (i.record.request, i.record.record)).collect::<Vec<_>>(), [(9701, older)], "the next round names the record it went into");
    }

    /// F15.6: alice's open request on one record of a master and bob's on the other, a Soulseek item for each, none ticked; the two
    /// records joined by their master (the newer into the older): both requests read the one record, one item searches it (alice's, the
    /// first made) and bob's is taken off, his request reading the record's item. Where bob's is under way (fetching), it stays and
    /// alice's is taken off, her request waiting on his: never two searching, never one under way taken off.
    #[test]
    fn a_merge_by_a_master_leaves_one_item_searching() {
        let _one = cratarr_store::app::switches::TEST_STATE.blocking_read(); // reads now(), the turns' clock (`moment::PINNED`), which TN's tests move
        for (case, bobs_fetching) in [("none ticked", false), ("bob's fetching", true)] {
            let cat = cratarr_store::catalogue::Catalogue::open(None).unwrap();
            let (older, newer) = (cat.record_for_tests("Two Rooms", 0), cat.record_for_tests("Two Rooms", 0));
            let request = |id: i64, user: &str, record: i64| cratarr_store::userdata::parts::requests::Request {
                id,
                user: AccountId::from_raw(user) /* I2: requests next */,
                album_key: cratarr_domain::ids::AlbumKey::from_raw("glassharbour|tworooms"),
                artist_key: "glass harbour".into(),
                release_group: None,
                album: "Two Rooms".into(),
                artist: "Glass Harbour".into(),
                year: None,
                cover: None,
                at: 1,
                status: cratarr_domain::app::requests::APPROVED.into(),
                reason: None,
                decided_by: None,
                decided_at: None,
                fetched: None,
                record: Some(record),
            };
            let asked = [request(9801, "alice", older), request(9802, "bob", newer)];
            let mut k = Kept::default();
            let round = |k: &mut Kept| {
                let of = cratarr_requests::app::requests::records_of(&cat, &asked).unwrap();
                take_requests(k, &asked, &of, &[])
            };
            round(&mut k);
            assert_eq!(k.items.len(), 2, "{case}: an item each");
            if bobs_fetching {
                let bobs = k.items.iter_mut().find(|i| i.record.request == 9802).unwrap();
                bobs.state = State::Fetching;
                bobs.chosen = Some(0);
            }
            for (record, master) in [(older, "5000031"), (newer, "5000031")] {
                cat.file().write_blocking(|cat_tx| cat.learn_from_read(cat_tx, record, &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", &format!("36000{record}")), &[cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", master)], &[])).unwrap();
            }
            assert_eq!(cat.record(newer).unwrap().unwrap().id, older, "{case}: one record");
            round(&mut k);
            let records: Vec<i64> = cratarr_requests::app::requests::records_of(&cat, &asked).unwrap().into_iter().map(|o| o.unwrap().record).collect();
            assert_eq!(records, [older, older], "{case}: both requests read the one record");
            let searching: Vec<(i64, State)> = k.items.iter().map(|i| (i.record.request, i.state)).collect();
            if bobs_fetching {
                assert_eq!(searching, [(9802, State::Fetching)], "{case}: the one under way stays, never taken off; alice's waits on it, taken off");
            } else {
                assert_eq!(searching, [(9801, State::Waiting)], "{case}: one item searches it, the first made; bob's taken off");
            }
        }
    }

    /// A1.4.1: an item Stuck with "No list to judge by", due in the past, whose record has since gained a MusicBrainz reference whose
    /// list has lengths: the round takes it (the longest due first; one not due yet, one fetching or placed never), its list read again:
    /// Searching, judged by it. With still no list: Stuck again, a day on.
    #[tokio::test]
    async fn a_stuck_item_is_searched_again_once_due() {
        let sk = &Arc::new(Soulseek::without_server());
        let _state = cratarr_records::app::references::TestState::set().await;
        let t = now();
        let stuck = |id: &str, due: i64| Item { id: id.into(), state: State::Stuck, why: Some("No list to judge by".into()), due, folders: Vec::new(), ..found_twice(id) };
        let mut k = Kept::default();
        k.items = vec![stuck("ss-a141-1", t - 10), stuck("ss-a141-2", t - 500), stuck("ss-a141-3", t + 3600), Item { state: State::Fetching, ..found_twice("ss-a141-4") }, Item { state: State::Placed, ..found_twice("ss-a141-5") }];
        assert_eq!(next_to_search(&k, t).as_deref(), Some("ss-a141-2"), "the longest due first");
        k.items.retain(|i| i.id != "ss-a141-2");
        assert_eq!(next_to_search(&k, t).as_deref(), Some("ss-a141-1"));
        k.items.retain(|i| i.id != "ss-a141-1");
        assert_eq!(next_to_search(&k, t), None, "never one not due yet, fetching or placed");
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music")]).unwrap());
        for (id, found) in [("ss-a141-found", true), ("ss-a141-none", false)] {
            let record = cat.record_for_tests("Two Rooms", 0);
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(record), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release", &format!("r141-{id}")), "link")).unwrap());
            let it = Item { record: Record { record, ..found_twice(id).record }, ..stuck(id, t - 10) };
            kept(sk, |q| q.items.push(it.clone()));
            let read = move |_: cratarr_catalogue::catalogue::identity::Ref| {
                let list: Vec<Track> = [("Lamplight", 200_000), ("Morning", 180_000)].into_iter().zip(1..).map(|((title, ms), n)| Track { side: None, disc: 1, position: n, title: title.into(), length_ms: Some(ms), recording: None }).collect();
                std::future::ready(Ok::<_, anyhow::Error>(found.then(|| (list, None::<cratarr_catalogue::catalogue::identity::Ref>, cratarr_records::app::references::ReadMore::default()))))
            };
            let goes = read_its_list(sk, id, &it, &cat, cratarr_records::app::references::ReadingContext::new(read, crate::app::app_serve::testing::learns())).await;
            let now_it = item(sk, id).unwrap();
            kept(sk, |q| q.items.retain(|i| i.id != id));
            if found {
                assert!(goes, "judged by its list: on to its search");
                assert_eq!((now_it.state, now_it.tracks.len()), (State::Searching, 2));
            } else {
                assert!(!goes);
                assert_eq!(now_it.state, State::Stuck, "still no list: Stuck again");
                assert!((now_it.due - (t + 86_400)).abs() <= 5, "a day on: {}", now_it.due - t);
            }
        }
    }

    /// THE Bandcamp rule (0109, clause 1: no job reads Bandcamp on its own; request jobs use only facts already kept) and KM13's
    /// Bandcamp half: Soulseek's search, a job, reads no Bandcamp page. A record whose only reference is a Bandcamp page with no list
    /// kept waits (Waiting, a round on, never Stuck, never a day for a bot check), nothing asked of Bandcamp; one whose Bandcamp list
    /// is kept (someone's open of the record read it) is judged by it, nothing asked either. Never a Bandcamp page read by the job.
    #[tokio::test]
    async fn soulseeks_search_reads_no_bandcamp_page() {
        let sk = &Arc::new(Soulseek::without_server());
        use cratarr_records::app::references_door::StandIn;
        use cratarr_catalogue::catalogue::identity::Ref;
        let _state = cratarr_records::app::references::TestState::set().await;
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music")]).unwrap());
        let reference = |title: &str, page: &str| {
            let record = cat.record_for_tests(title, 0);
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(record), &Ref::new("bandcamp", "album", page), "link")).unwrap());
            record
        };
        let only = reference("Tide Tables", "https://glassharbour.bandcamp.com/album/tide-tables");
        let opened = reference("Low Tide", "https://glassharbour.bandcamp.com/album/low-tide");
        let list: Vec<Track> = [("Slack Water", 200_000), ("Neap", 180_000)].into_iter().zip(1..).map(|((title, ms), n)| Track { side: None, disc: 1, position: n, title: title.into(), length_ms: Some(ms), recording: None }).collect();
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, opened, "bandcamp", &list)).unwrap();
        // The list's reader made for a server of the test's own, which it hands its stand-in door (G4).
        let served = crate::app::app_serve::with_catalogue_for_tests(cat.clone());
        let door = StandIn::new().hand(&served.outside);
        let t = now();
        let mut seen = Vec::new();
        for (id, record) in [("ss-bc-only", only), ("ss-bc-kept", opened)] {
            let it = Item { record: Record { record, ..found_twice(id).record }, state: State::Waiting, due: 0, folders: Vec::new(), tracks: Vec::new(), untimed: Vec::new(), ..found_twice(id) };
            kept(sk, |q| q.items.push(it.clone()));
            let goes = read_its_list(sk, id, &it, &cat, cratarr_records::app::references::ReadingContext::new(list_reader(Some(&served.userdata), Some(&served.outside), cratarr_outside::app::outside::By::for_tests()), crate::app::app_serve::testing::learns())).await;
            seen.push((goes, item(sk, id).unwrap()));
            kept(sk, |q| q.items.retain(|i| i.id != id));
        }
        let (only_goes, only_now) = &seen[0];
        assert!(!only_goes, "no list kept: it waits");
        assert_eq!(only_now.state, State::Waiting, "Waiting, never Stuck: {:?}", only_now.why);
        assert!(only_now.due <= t + ROUND_AT_LEAST + 5, "a round on, never a day: {}", only_now.due - t);
        let (kept_goes, kept_now) = &seen[1];
        assert!(kept_goes, "judged by the list kept");
        assert_eq!(kept_now.tracks, list);
        assert!(door.asked().is_empty(), "nothing asked of Bandcamp: {:?}", door.asked());
        assert!(door.violations().is_empty(), "{:?}", door.violations());
    }

    /// DSC-4: a request whose record no reference lists is searched by Discogs' tracks of its very names and year. A reference that gives
    /// a list since takes its place at the next search.
    #[tokio::test]
    async fn a_request_no_reference_lists_is_searched_by_a_list_found_by_name() {
        use cratarr_catalogue::catalogue::identity::Ref;
        let sk = &Arc::new(Soulseek::without_server());
        let _state = cratarr_records::app::references::TestState::set().await;
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music")]).unwrap());
        let record = cat.record_for_tests("Tide Tables", 0);
        cat.execute_for_tests(&format!("UPDATE records SET artist = 'Glass Harbour', year = 2012 WHERE id = {record}"));
        let list = |titles: [&str; 2]| -> Vec<Track> { titles.into_iter().zip(1..).map(|(t, n)| Track { side: None, disc: 1, position: n, title: t.into(), length_ms: Some(200_000), recording: None }).collect() };
        let named = list(["Slack Water", "Neap"]);
        let read = |r: Ref| {
            let found = (r.kind == "by-name").then(|| (named.clone(), Some(Ref::new("discogs", "master", "77")), cratarr_records::app::references::ReadMore::default()));
            std::future::ready(anyhow::Ok(found))
        };
        let it = Item { record: Record { record, ..found_twice("ss-named").record }, state: State::Waiting, due: 0, folders: Vec::new(), tracks: Vec::new(), untimed: Vec::new(), ..found_twice("ss-named") };
        kept(sk, |q| q.items.push(it.clone()));
        let reading = || cratarr_records::app::references::ReadingContext::new(read, crate::app::app_serve::testing::learns());
        let goes = read_its_list(sk, "ss-named", &it, &cat, reading()).await;
        let now_it = item(sk, "ss-named").unwrap();
        assert!(goes, "searched by it: {:?}", now_it.why);

        let own = list(["Harbour", "Pier"]);
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, record, "musicbrainz", &own)).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(record), &Ref::new("musicbrainz", "release", "1cc00000-0000-4000-8000-000000000801"), "link")).unwrap());
        kept(sk, |q| q.items.iter_mut().for_each(|i| i.state = State::Waiting));
        let waits = item(sk, "ss-named").unwrap();
        assert!(read_its_list(sk, "ss-named", &waits, &cat, reading()).await);
        assert_eq!(item(sk, "ss-named").unwrap().tracks, own, "a reference's list takes its place");
    }

    /// KM13's busy-source half (OQ-VR-10 (b), X21, decision 0105 rule 1; VR27): a busy source never stops another. Record 11:
    /// MusicBrainz paused for a minute, Bandcamp's list kept (an open read it), Discogs giving no list now: judged by the list kept
    /// and searched now, MusicBrainz asked again later. A second record, MusicBrainz paused and no list kept: Waiting until the pause
    /// ends, never Stuck. A third whose only reference is a Bandcamp page with no list kept: Waiting a round, nothing asked of
    /// Bandcamp. Never a Bandcamp page read by the job; never Stuck for a pause or a list not yet kept. Red first: `judge` stops a
    /// Soulseek reading at the first source not read (R23).
    #[tokio::test]
    async fn a_busy_source_never_stops_another_for_soulseek() {
        let sk = &Arc::new(Soulseek::without_server());
        use cratarr_catalogue::catalogue::identity::Ref;
        let _state = cratarr_records::app::references::TestState::set().await;
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music")]).unwrap());
        let refer = |title: &str, refs: &[(&str, &str, &str)]| {
            let record = cat.record_for_tests(title, 0);
            for (source, kind, value) in refs {
                assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(record), &Ref::new(source, kind, value), "link")).unwrap());
            }
            record
        };
        let page = |name: &str| format!("https://glassharbour.bandcamp.com/album/{name}");
        let eleven = refer("Record 11", &[("musicbrainz", "release", "00000000-0000-4000-8000-000000000011"), ("discogs", "release", "2000011"), ("bandcamp", "album", &page("record-11"))]);
        let second = refer("Record 12", &[("musicbrainz", "release", "00000000-0000-4000-8000-000000000012")]);
        let third = refer("Record 13", &[("bandcamp", "album", &page("record-13"))]);
        let list: Vec<Track> = [("Slack Water", 200_000), ("Neap", 180_000), ("Spring Tide", 240_000)].into_iter().zip(1..).map(|((title, ms), n)| Track { side: None, disc: 1, position: n, title: title.into(), length_ms: Some(ms), recording: None }).collect();
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, eleven, "bandcamp", &list)).unwrap();
        let t = now();
        let asked: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
        let read = {
            let asked = asked.clone();
            move |r: Ref| -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Option<cratarr_records::app::references::Read>>> + Send>> {
                asked.lock().unwrap().push(r.source.clone());
                Box::pin(std::future::ready(match r.source.as_str() {
                    "musicbrainz" => Err(cratarr_outside::app::turn::Paused { source: "MusicBrainz", until: t + 60, unreachable: false }.into()),
                    // The job reads no Bandcamp page (0109): as `list_reader` answers it.
                    "bandcamp" => Err(NotKept.into()),
                    _ => Ok(None),
                }))
            }
        };
        let mut seen = Vec::new();
        for (id, record) in [("ss-km13-11", eleven), ("ss-km13-12", second), ("ss-km13-13", third)] {
            let it = Item { record: Record { record, ..found_twice(id).record }, state: State::Waiting, due: 0, folders: Vec::new(), tracks: Vec::new(), untimed: Vec::new(), ..found_twice(id) };
            kept(sk, |q| q.items.push(it.clone()));
            let goes = read_its_list(sk, id, &it, &cat, cratarr_records::app::references::ReadingContext::new(read.clone(), crate::app::app_serve::testing::learns())).await;
            seen.push((goes, item(sk, id).unwrap()));
            kept(sk, |q| q.items.retain(|i| i.id != id));
        }
        let (goes, now11) = &seen[0];
        assert!(goes, "record 11 judged by the list kept, searched now: {:?}", now11.why);
        assert_eq!(now11.tracks, list, "Bandcamp's kept list judges it");
        assert_eq!(now11.state, State::Searching);
        let (goes, now12) = &seen[1];
        assert!(!goes);
        assert_eq!(now12.state, State::Waiting, "a pause and no list kept: Waiting, never Stuck: {:?}", now12.why);
        assert!((t + 59..=t + 61).contains(&now12.due), "until the pause ends: {}", now12.due - t);
        let (goes, now13) = &seen[2];
        assert!(!goes);
        assert_eq!(now13.state, State::Waiting, "a Bandcamp list not kept: Waiting, never Stuck: {:?}", now13.why);
        assert!(now13.due <= t + ROUND_AT_LEAST + 5, "a round on, never a day: {}", now13.due - t);
        let asked = asked.lock().unwrap().clone();
        assert_eq!(asked.iter().filter(|s| *s == "musicbrainz").count(), 2, "MusicBrainz asked for 11 and 12, again later: {asked:?}");
    }

    /// A list reader that must not be asked.
    fn never_read(_: cratarr_catalogue::catalogue::identity::Ref) -> std::future::Ready<Result<Option<cratarr_records::app::references::Read>>> {
        panic!("no list is read while background reading is paused")
    }

    /// Y7: while background reading is paused Soulseek reads no list: the item waits a round, saying so, and is not Stuck. Unpaused,
    /// its list is read again.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn soulseek_reads_no_list_while_background_reading_is_paused() {
        let sk = &Arc::new(Soulseek::without_server());
        use cratarr_store::{
            app::switches::BACKGROUND, app::switches::set_for_tests, app::switches::TEST_STATE,
        };
        use cratarr_core::app::switches::PAUSED;
        let one = TEST_STATE.write().await;
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music")]).unwrap());
        let record = cat.record_for_tests("Two Rooms", 2);
        waiting_with(sk, "ss-y7-paused", Vec::new(), Vec::new());
        with_item(sk, "ss-y7-paused", |i| i.record.record = record);
        let it = item(sk, "ss-y7-paused").unwrap();
        let was = set_for_tests(&one, BACKGROUND, false);
        let paused = listing(&it, &cat, cratarr_records::app::references::ReadingContext::new(never_read, crate::app::app_serve::testing::learns()), now()).await;
        set_for_tests(&one, BACKGROUND, true);
        let unpaused = listing(&it, &cat, cratarr_records::app::references::ReadingContext::new(|_| std::future::ready(Ok(None)), crate::app::app_serve::testing::learns()), now()).await;
        set_for_tests(&one, BACKGROUND, was);
        assert_eq!(paused, Listing::Later(PAUSED.into(), ROUND_AT_LEAST));
        assert_ne!(unpaused, paused, "unpaused, its list is read");
    }

    /// The owner, 2026-12-08 (0.19.1): a record waiting for its list to be chosen (C51a: had, no list agreeing with its files) leaves
    /// the round as "Choose a list", and the round takes the next record. Before, it was Stuck a day and taken again first once due,
    /// saying so in the log each time.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn a_record_waiting_for_its_list_to_be_chosen_leaves_the_round() {
        let sk = &Arc::new(Soulseek::without_server());
        let _one = cratarr_store::app::switches::TEST_STATE.read().await; // reads now(), the turns' clock (`moment::PINNED`), which TN's tests move
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music")]).unwrap());
        let record = cat.record_for_tests("Tide Tables", 2);
        let r1 = cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release", "r1");
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(record), &r1, "files")).unwrap());
        let other = |position: u32, title: &str, ms: i64| cratarr_domain::facts::RefTrack { side: None, disc: 1, position, title: title.into(), length_ms: Some(ms), recording: None };
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, record, "musicbrainz", &[other(1, "Other", 1_000), other(2, "Neap", 180_000)])).unwrap();
        waiting_with(sk, "ss-choose", Vec::new(), Vec::new());
        with_item(sk, "ss-choose", |i| (i.record.record, i.due) = (record, 0));
        let far = i64::MAX / 2;
        waiting_with(sk, "ss-next", vec![track(1, "Neap", 180)], Vec::new());
        with_item(sk, "ss-next", |i| (i.record.record, i.due) = (record + 1, far - 1));
        assert_eq!(next_search(sk).as_deref(), Some("ss-choose"));
        search_in(sk, "ss-choose", &cat, cratarr_records::app::references::ReadingContext::new(never_read, crate::app::app_serve::testing::learns()), std::future::ready(Err(anyhow::anyhow!("slskd is not asked")))).await;
        let i = item(sk, "ss-choose").unwrap();
        assert_eq!((i.state, i.why.as_deref()), (State::Stuck, Some("Choose a list")), "said so in Requests");
        assert_eq!(looked(sk, |k| next_to_search(k, far)).as_deref(), Some("ss-next"), "out of the round, however long it waits: the next record");
    }

    /// FX18's data (as 0.18.12 leaves it), and the Soulseek items its approved requests make, as `read_requests` takes them; the
    /// data folder, to remove once the catalogue is let go.
    fn fx01(name: &str) -> (Arc<cratarr_store::catalogue::Catalogue>, Vec<Item>, PathBuf) {
        let d = std::env::temp_dir().join(format!("cratarr-soulseek-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        cratarr_discography::discography_catalogue::records::data_0_18(&d).unwrap();
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(Some(&d.join("catalogue.sqlite")), vec![PathBuf::from("/music")]).unwrap());
        let ud = cratarr_store::userdata::UserData::open(Some(&d.join("userdata.sqlite"))).unwrap();
        let approved = ud.requests(None, Some(cratarr_domain::app::requests::APPROVED), 100).unwrap();
        let of = cratarr_requests::app::requests::records_of(&cat, &approved).unwrap();
        let mut k = Kept::default();
        take_requests(&mut k, &approved, &of, &[]);
        (cat, k.items, d)
    }

    fn of_request(items: &[Item], request: i64) -> &Item {
        items.iter().find(|i| i.record.request == request).expect("its item")
    }

    /// A Bandcamp album's list, as a stub reader answers it: two tracks, no recordings.
    fn bandcamp_list(r: cratarr_catalogue::catalogue::identity::Ref) -> std::future::Ready<Result<Option<cratarr_records::app::references::Read>>> {
        assert_eq!((r.source.as_str(), r.value.as_str()), ("bandcamp", "https://paperlantern.bandcamp.com/album/after-hours"));
        let list = [("Night Ferry", 241_000), ("Last Lights", 198_000)].into_iter().zip(1..).map(|((t, ms), n)| Track { side: None, disc: 1, position: n, title: t.into(), length_ms: Some(ms), recording: None }).collect();
        std::future::ready(Ok(Some((list, None, Default::default()))))
    }

    /// C51b, the owner's production case (FX01's look-alike, "Tape Club - After Hours (Paper Lantern)" asked by the label's own
    /// account, no release group): its record not had holds only its Bandcamp album, and is searched by Bandcamp's list, named
    /// as the record is; each track with no recording (judged by titles and lengths, Q29); a Soulseek folder of those titles and
    /// lengths is a candidate.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn a_labels_bandcamp_only_request_is_searched_by_its_list() {
        // Its list is read in the background, whose switch other tests here move (TS01 item 9: they raced).
        let _one = cratarr_store::app::switches::TEST_STATE.read().await;
        let (cat, items, d) = fx01("bandcamp-list");
        let it = of_request(&items, 11);
        assert_eq!((it.record.artist.as_str(), it.record.album.as_str(), it.state), ("Tape Club", "After Hours", State::Waiting), "taken, though it has no release group");
        // Changed by design (SCENARIOS-VR01 VR8; THE Bandcamp rule, AMENDMENTS 2026-11-21 02:03): the label's page, found by its
        // names, is a guess, whose list is never read for the record, and no Soulseek job reads a Bandcamp page: Bandcamp asked
        // nothing, and with every reference a guess it waits a round for one to be confirmed, never Stuck.
        let asked = std::sync::atomic::AtomicUsize::new(0);
        // Discogs is asked by its names (DSC-4), and has none.
        let reader = |r: cratarr_catalogue::catalogue::identity::Ref| {
            if r.source == "discogs" {
                return std::future::ready(Ok(None));
            }
            asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            bandcamp_list(r)
        };
        assert_eq!(listing(it, &cat, cratarr_records::app::references::ReadingContext::new(reader, crate::app::app_serve::testing::learns()), now()).await, Listing::Later("Waits for a reference to be confirmed".into(), ROUND_AT_LEAST));
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 0, "Bandcamp asked nothing");
        assert_eq!(ladder(&it.record)[0], "Tape Club After Hours 2020");
        drop(cat);
        std::fs::remove_dir_all(&d).ok();
    }

    /// C51b: a record with no list to judge by says why, in few words: no reference at all. A source out of reach is no "none":
    /// it waits for a round. A record had (FX01's Tide Tables, its files and no list agreeing) is no Soulseek's (R26, N9): no
    /// item is made for it.
    #[tokio::test]
    async fn a_record_with_no_tracklist_says_why() {
        let (cat, items, d) = fx01("no-list");
        // Discogs has none of its names (DSC-4); whatever a reference would be read from fails.
        let checked = |r: cratarr_catalogue::catalogue::identity::Ref| std::future::ready(if r.source == "discogs" { Ok(None) } else { Err(anyhow::Error::from(cratarr_outside::bandcamp::NotRead)) });
        assert_eq!(listing(of_request(&items, 8), &cat, cratarr_records::app::references::ReadingContext::new(checked, crate::app::app_serve::testing::learns()), now()).await, Listing::None("No list to judge by".into()), "Quiet Lanes holds no reference");
        assert!(items.iter().all(|i| i.record.request != 6), "Tide Tables is had");
        let away = |_| std::future::ready(Err(anyhow::anyhow!("MusicBrainz could not be reached")));
        assert!(matches!(listing(of_request(&items, 2), &cat, cratarr_records::app::references::ReadingContext::new(away, crate::app::app_serve::testing::learns()), now()).await, Listing::Later(_, ROUND_AT_LEAST)), "Harbour Lights holds its release group");
        drop(cat);
        std::fs::remove_dir_all(&d).ok();
    }

    /// The record-0 guard (Part 4's map): an item 0.16 kept with no record yet, taken up before the round gives it its record, waits
    /// for it a while, never Stuck a day for want of it; nor is it picked by Cratarr.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn an_item_with_no_record_yet_is_neither_stuck_by_a_search_nor_picked() {
        let sk = &Arc::new(Soulseek::without_server());
        let _one = cratarr_store::app::switches::TEST_STATE.read().await; // reads now(), the turns' clock (`moment::PINNED`), which TN's tests move
        let it = Item { state: State::Waiting, due: 0, record: Record { record: 0, ..found_twice("ss-r0").record }, ..found_twice("ss-r0") };
        let cat = Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap());
        kept(sk, |k| k.items.push(it.clone()));
        assert!(!read_its_list(sk, "ss-r0", &it, &cat, cratarr_records::app::references::ReadingContext::new(never_read, crate::app::app_serve::testing::learns())).await);
        let after = item(sk, "ss-r0").unwrap();
        assert!(after.state == State::Waiting && after.due <= now() + 60, "it waits for its record, never Stuck a day: {after:?}");
        let mut k = Kept::default();
        k.items.push(Item { state: State::Found, found_at: now(), ..it });
        assert!(pick_certain(&mut k, &|_: &Item| true, &Look::roomy()).is_empty());
    }

    /// G2.3 (Soulseek's fetching holds its server: no locator). Two servers in one process, each with its slskd settings, its list
    /// (`soulseek.json`, a record of its own) and its Incoming library taking Soulseek's records; B beside it. Through A's handle each part reads A's: (a) single-track fetch's slskd (its folder), (b) the list's
    /// records (retention keeps them), (c) the round's Incoming library, (d) where a check places and sets aside. RED before: each
    /// read B's (or the process's list), through the process-wide locator.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn g23_soulseek_reads_the_server_it_is_for() {
        use cratarr_store::{app::switches::set_for_tests, app::switches::SLSKD, app::switches::TEST_STATE};
        use cratarr_requests::app::track_fetch::{SLSKD_FOLDER, SLSKD_KEY, SLSKD_URL};
        use cratarr_store::{
            settings::Libraries, settings::LibrarySetting, settings::Saved, settings::SourceConfig,
        };
        use cratarr_domain::settings::LibraryKind;
        let one = TEST_STATE.write().await;
        let was = set_for_tests(&one, SLSKD, true);
        let server = |name: &str, record: i64| {
            let d = std::env::temp_dir().join(format!("cratarr-g23-soulseek-{name}-{}", std::process::id()));
            std::fs::remove_dir_all(&d).ok();
            std::fs::create_dir_all(&d).unwrap();
            let incoming = d.join("incoming").to_string_lossy().into_owned();
            let library = LibrarySetting { fetcher: Some(FETCHER.into()), path: Some(incoming), ..LibrarySetting::new("in", LibraryKind::Incoming) };
            let cfg = SourceConfig {
                id: "cratarr".into(),
                kind: cratarr_core::source::cratarr::KIND.id.into(),
                enabled: true,
                libraries: Libraries(vec![library]),
                values: Default::default(),
            };
            cratarr_store::settings::save(&d.join("settings.json"), &Saved { sources: vec![cfg], ..Saved::default() }).unwrap();
            let k = Kept { next: 1, items: vec![found_item_for_tests(&format!("ss-g23-{name}"), record)], ..Kept::default() };
            std::fs::write(d.join("soulseek.json"), serde_json::to_vec(&k).unwrap()).unwrap();
            let s = cratarr_served::serve::Serve::open(Some(&d), &|_| None).unwrap();
            let folder = d.join("slskd").to_string_lossy().into_owned();
            for (key, value) in [(SLSKD_URL, format!("http://slskd-{name}.invalid:5030")), (SLSKD_KEY, format!("key-{name}")), (SLSKD_FOLDER, folder)] {
                s.userdata.file().write_blocking(|ud_tx| s.userdata.set_import_choice(ud_tx, key, &value)).unwrap();
            }
            (d, s)
        };
        let ((da, a), (db, _b)) = (server("a", 101), server("b", 202));
        let sk = Soulseek::of(&crate::app::app_base::own_stores(&a), &a.outside, &a.journal, &a.data_dir, &crate::app::discography_db::testing::of(&a), cratarr_requests::app::soulseek_list::SoulseekList::of(&a.outside, &a.data_dir));
        let folder = sk.slskd_ready().await.map(|(_, folder)| folder).map_err(|e| format!("{e:#}"));
        let records = sk.list.item_records();
        let library = sk.library().map_err(|e| format!("{e:#}"));
        let places = sk.places();
        set_for_tests(&one, SLSKD, was);
        for d in [&da, &db] {
            std::fs::remove_dir_all(d).ok();
        }
        assert_eq!(folder, Ok(da.join("slskd")), "(a) single-track fetch asks A's slskd");
        assert_eq!(records, std::collections::BTreeSet::from([101]), "(b) A's list");
        assert_eq!(library, Ok(da.join("incoming")), "(c) the round's Incoming library is A's");
        assert_eq!((places.library, places.data), (Ok(da.join("incoming")), Some(da.clone())), "(d) A's checks place and set aside in A's");
    }

    /// [`fetch_from`] as the downloads' worker takes it, slskd and its completed-downloads folder as `ready` gives them: not ready
    /// (switched off, not set up), the item held as the worker holds it (`not_ready`).
    async fn fetch_in<G, Fut>(sk: &Soulseek, id: &str, ready: impl std::future::Future<Output = Result<(Slskd, PathBuf)>>, gate: G)
    where
        G: Fn(PathBuf, ReleaseTrack) -> Fut,
        Fut: std::future::Future<Output = Result<f32>>,
    {
        match ready.await {
            Ok((slskd, folder)) => fetch_from(sk, id, &slskd, &folder, gate).await,
            Err(e) => not_ready(sk, &|i: &Item| i.id == id, &e),
        }
    }

    /// The 0.17-shaped list (`soulseek.json`), one item in each state as production's store holds them (Placed, Found, Waiting,
    /// Approved, Fetching, Checking, Stuck), with the users that failed them, folders set aside and failures in a row as such a store
    /// has them.
    fn soulseek_store() -> Vec<Item> {
        let aside = |user: &str| SetAside { user: user.into(), path: format!("soulseek-set-aside/ss-5 {user}"), why: BTreeMap::from([("02 Neap.flac".to_string(), "2 frames would not decode".to_string())]) };
        vec![
            Item { placed: Some("Glass Harbour/Tide Tables".into()), ..ticked(tn_item("ss-1", 9201, "Tide Tables", State::Placed), &["peer-a"], None) },
            Item { chosen: None, ..ticked(tn_item("ss-2", 9202, "Neap Season", State::Found), &["peer-a", "peer-b"], None) },
            Item { misses: 2, failed: vec!["peer-c".into()], ..tn_item("ss-3", 9203, "Harbour Lights", State::Waiting) },
            Item { failed: vec!["peer-d".into()], local_failures: 1, ..ticked(tn_item("ss-4", 9204, "Undertow", State::Approved), &["peer-a", "peer-c"], None) },
            Item { percent: 40.0, set_aside: vec![aside("peer-e")], local_failures: 2, ..ticked(tn_item("ss-5", 9205, "Quiet Lanes", State::Fetching), &["peer-b"], Some("b5")) },
            Item { percent: 100.0, place_failures: 1, ..ticked(tn_item("ss-6", 9206, "Two Rooms", State::Checking), &["peer-a"], Some("b6")) },
            Item { tracks: Vec::new(), why: Some("No list to judge by".into()), due: T0 + 86_400, ..tn_item("ss-7", 9207, "Spring Tide", State::Stuck) },
        ]
    }

    /// TN.6: slskd away until t0+300 (503 to ss-3's search, ss-4's batch and ss-5's reads: slskd has no pause of its own in 0.17), and
    /// AcoustID's code 14 (Retry-After 120) at ss-6's check. In `soulseek.json` as written: ss-3 Waiting with its misses, due a round
    /// on, saying slskd would not search; ss-4 Approved with its folder chosen and every folder, due t0+300; ss-5 Fetching with its
    /// batch, due t0+300; ss-6 at its check with b6's files where they were, due t0+120; the users that failed each, its folders set aside
    /// and its failures in a row as they were; the others untouched. Then ss-6 is gated at AcoustID's deadline, not before, and ss-5
    /// followed again once slskd is back. Never a user failed, a folder set aside, a miss counted, an item Stuck or Waiting that was not,
    /// a DELETE sent or b6's folder removed while slskd is away or AcoustID paused.
    #[tokio::test(start_paused = true)]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn a_rate_limit_uses_no_attempt_and_fails_nothing() {
        // Its App on a clock of its own (PRF-1): no pin, the switches' state read beside the other readers.
        let _one = cratarr_store::app::switches::TEST_STATE.read().await;
        let clock = Clock::given_at_t0();
        let (d, sk) = own_list_on("rate-limit", soulseek_store(), Some(clock.given()));
        let sk = &sk;
        let slskd_dir = d.join("slskd");
        let tone = bulk::tone(&d);
        landed(&slskd_dir, "b6", "Two Rooms", &tone);
        let fake = Arc::new(FakeSlskd { away_until: T0 + 300, folder: slskd_dir.clone(), file: tone.clone(), clock: Some(clock.given()), ..Default::default() });
        let slskd = bulk::slskd_at("http://192.168.1.20:5053", &fake);
        let heard = Arc::new(FakeAcoustid { limits: Mutex::new(VecDeque::from([true])), said: Some(120), clock: Some(clock.given()), ..Default::default() });
        let gate = gate_through(Arc::new(Turn::with_clock(cratarr_outside::app::turn::ACOUSTID, clock.given())), heard.clone());
        let cat = Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap());
        let before = on_disk(&d);

        // When: ss-3 searched, ss-4 fetched, ss-5 followed, ss-6 checked.
        let from = clock.given().now_secs();
        search_in(sk, "ss-3", &cat, cratarr_records::app::references::ReadingContext::new(never_read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
        for id in ["ss-4", "ss-5", "ss-6"] {
            fetch_from(sk, id, &slskd, &slskd_dir, &gate).await;
        }
        let when = (from, clock.given().now_secs());

        // Then, in soulseek.json as written: slskd's holds set while it was asked, AcoustID's from its code 14.
        let after = on_disk(&d);
        let (ss3, ss4, ss5, ss6) = (&after["ss-3"], &after["ss-4"], &after["ss-5"], &after["ss-6"]);
        let limited = heard.asked.lock().unwrap()[0].0;
        assert_eq!((ss3.state, ss3.misses), (State::Waiting, 2), "ss-3");
        assert!(held_within(ss3.due, ROUND_AT_LEAST, when), "ss-3 held a round: {} against {when:?}", ss3.due);
        assert!(ss3.why.as_deref().is_some_and(|w| w == "Soulseek would not search: it is busy"), "{:?}", ss3.why);
        assert_eq!((ss4.state, ss4.chosen, &ss4.folders, ss4.batch.as_deref()), (State::Approved, Some(0), &before["ss-4"].folders, None), "ss-4");
        assert!(held_within(ss4.due, SLSKD_AGAIN, when), "ss-4 held a while: {} against {when:?}", ss4.due);
        assert_eq!((ss5.state, ss5.batch.as_deref(), ss5.percent, ss5.chosen), (State::Fetching, Some("b5"), 40.0, Some(0)), "ss-5");
        assert!(held_within(ss5.due, SLSKD_AGAIN, when), "ss-5 held a while: {} against {when:?}", ss5.due);
        let acoustid_pause = Paused { source: "acoustid", until: limited + 120, unreachable: false }.to_string();
        assert_eq!((ss6.state, ss6.batch.as_deref(), ss6.due, ss6.why.as_deref()), (State::Checking, Some("b6"), limited + 120, Some(acoustid_pause.as_str())), "ss-6");
        for id in ["ss-3", "ss-4", "ss-5", "ss-6"] {
            let (a, b) = (&after[id], &before[id]);
            assert_eq!((&a.failed, &a.set_aside, a.local_failures, a.place_failures, a.misses), (&b.failed, &b.set_aside, b.local_failures, b.place_failures, b.misses), "{id}");
        }
        for id in ["ss-1", "ss-2", "ss-7"] {
            assert_eq!(after[id], before[id], "{id} untouched");
        }
        let b6 = slskd_dir.join(cratarr_fetchers::slskd::FOLDER).join("b6");
        assert_eq!(files_under(&b6).len(), 3, "b6's files where they were");
        assert_eq!(fake.asked.lock().unwrap().len(), 2 + READS as usize, "slskd asked once for each, away: ss-3's search, ss-4's batch, ss-5's reads in a row; no DELETE");
        assert_eq!(heard.asked.lock().unwrap().len(), 1, "AcoustID asked once: ss-6's first file");

        // AcoustID's deadline: ss-6 gated then, not before, on the files it had; slskd still away, b6's transfers left in its list.
        let due_6 = ss6.due;
        clock.to(due_6 - 1 - T0).await;
        assert_eq!(next_fetch(sk), None, "nothing taken up before AcoustID's deadline");
        clock.to(due_6 - T0).await;
        assert_eq!(next_fetch(sk).as_deref(), Some("ss-6"));
        fetch_from(sk, "ss-6", &slskd, &slskd_dir, &gate).await;
        assert_eq!(on_disk(&d)["ss-6"].state, State::Placed, "gated after");
        let checked = heard.asked.lock().unwrap().iter().map(|(at, _)| *at).collect::<Vec<_>>();
        assert!(checked.len() == 4 && checked[0] == limited && checked[1..].iter().all(|at| *at >= due_6), "its three files, at its deadline: {checked:?}");
        assert_eq!(fake.asked.lock().unwrap().len(), 3 + READS as usize, "slskd asked nothing more before t0+300 but b6's transfers, answered 503");

        // slskd back: ss-5 followed again (its batch done meanwhile), on to its check, and placed.
        landed(&slskd_dir, "b5", "Quiet Lanes", &tone);
        let back = ss4.due.max(ss5.due);
        clock.to(ss4.due.min(ss5.due) - 1 - T0).await;
        assert_eq!(next_fetch(sk), None, "nothing taken up before slskd's time");
        clock.to(back - T0).await;
        assert_eq!(next_fetch(sk).as_deref(), Some("ss-5"), "the one under way first");
        fetch_from(sk, "ss-5", &slskd, &slskd_dir, &gate).await;
        let last = on_disk(&d);
        assert_eq!((last["ss-5"].state, last["ss-5"].failed.len()), (State::Placed, 0), "followed again");
        let asked = fake.asked.lock().unwrap().clone();
        assert!(asked.iter().any(|(m, p, at, _)| m == "GET" && p.ends_with("/batches/b5") && *at >= back), "{asked:?}");
        assert!(asked.iter().filter(|(m, ..)| m == "DELETE").all(|(_, _, at, _)| *at >= T0 + 300), "no DELETE while slskd is away: {asked:?}");
        assert!(last.values().all(|i| i.failed == before[&i.id].failed), "no user failed");
        assert!(fake.violations.lock().unwrap().is_empty(), "{:?}", fake.violations.lock().unwrap());
        assert!(heard.violations.lock().unwrap().is_empty(), "{:?}", heard.violations.lock().unwrap());
        own_done(&d);
    }

    /// TN.12, Soulseek's half: slskd away until t0+300 (503 to all it is asked: slskd has no pause of its own in 0.17); then, each alone.
    /// Background reading paused: the gate's AcoustID is not asked, the record holds at its check a while (`CHECK_AGAIN`) saying so, no
    /// deadline; a record's list is not read, it waits a round. MusicBrainz switched off: a record's list passes to its next source
    /// (Discogs'); one with MusicBrainz's alone waits a round, away, not Stuck; slskd still away holds the other a round. slskd switched off
    /// (at t0+10): records wait "slskd is switched off" a round or a while, away with no deadline; switched on at t0+100, while slskd is
    /// still away, they are taken up at once and held for slskd away; switched off again and on at t0+301, slskd back, the one waiting on
    /// it is asked at once. None of it moves a miss or fails a user.
    #[tokio::test(start_paused = true)]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    #[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
    async fn the_switches_are_not_pauses() {
        use cratarr_store::{
            app::switches::BACKGROUND, app::switches::MUSICBRAINZ as MUSICBRAINZ_ON, app::switches::set_for_tests, app::switches::SLSKD as SLSKD_ON, app::switches::TEST_STATE,
        };
        use cratarr_core::app::switches::PAUSED;
        // Its App on a clock of its own (PRF-1): no pin; the switches' state written, as it sets them.
        let one = TEST_STATE.write().await;
        let clock = Clock::given_at_t0();
        let cat = Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap());
        let (both, alone) = (cat.record_for_tests("Harbour Lights", 0), cat.record_for_tests("Neap Season", 0));
        for (record, source, value) in [(both, "musicbrainz", "r-harbour"), (both, "discogs", "2000013"), (alone, "musicbrainz", "r-neap")] {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(record), &Ref::new(source, "release", value), "link")).unwrap());
        }
        let items = vec![
            Item { percent: 100.0, ..ticked(tn_item("ss-c", 9301, "Two Rooms", State::Checking), &["peer-a"], Some("b-c")) },
            Item { tracks: Vec::new(), misses: 1, ..tn_item("ss-b", both, "Harbour Lights", State::Waiting) },
            Item { tracks: Vec::new(), ..tn_item("ss-n", alone, "Neap Season", State::Waiting) },
            Item { misses: 2, ..tn_item("ss-s", 9304, "Low Water", State::Waiting) },
            ticked(tn_item("ss-a", 9305, "Undertow", State::Approved), &["peer-a"], None),
            Item { due: T0 + 7 * 86_400, ..tn_item("ss-x", 9306, "Spring Tide", State::Waiting) },
        ];
        let (d, sk) = own_list_on("switches", items, Some(clock.given()));
        let sk = &sk;
        let slskd_dir = d.join("slskd");
        let tone = bulk::tone(&d);
        landed(&slskd_dir, "b-c", "Two Rooms", &tone);
        let fake = Arc::new(FakeSlskd {
            away_until: T0 + 300,
            found: HashMap::from([("Glass Harbour Spring Tide", answers_of("peer-b", "Spring Tide"))]),
            folder: slskd_dir.clone(),
            file: tone.clone(),
            clock: Some(clock.given()),
            ..Default::default()
        });
        let slskd = bulk::slskd_at("http://192.168.1.20:5054", &fake);
        let given = slskd.search("Glass Harbour").await.unwrap_err();
        assert!(matches!(cratarr_outside::app::turn::class(&given), Failure::Away(_)), "the given: slskd away, its 503: {given:#}");
        let heard = Arc::new(FakeAcoustid { clock: Some(clock.given()), ..Default::default() });
        let gate = gate_through(Arc::new(Turn::with_clock(cratarr_outside::app::turn::ACOUSTID, clock.given())), heard.clone());
        let slskd_away = |w: Option<&str>| w.is_some_and(|w| w == "Soulseek would not search: it is busy");
        let away = |e: &anyhow::Error| matches!(cratarr_outside::app::turn::class(e), Failure::Away(_));
        let with_folder = |slskd: Result<Slskd>| slskd.map(|s| (s, slskd_dir.clone()));

        // Background reading paused: AcoustID not asked at the check, a list not read; each waits a while saying so, no deadline.
        let from = clock.given().now_secs();
        let was = set_for_tests(&one, BACKGROUND, false);
        fetch_from(sk, "ss-c", &slskd, &slskd_dir, &gate).await;
        search_in(sk, "ss-b", &cat, cratarr_records::app::references::ReadingContext::new(never_read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
        set_for_tests(&one, BACKGROUND, was);
        let paused = (from, clock.given().now_secs());
        let held = on_disk(&d);
        let (c, b) = (&held["ss-c"], &held["ss-b"]);
        assert_eq!((c.state, c.batch.as_deref(), c.why.as_deref()), (State::Checking, Some("b-c"), Some(PAUSED)), "held at its check");
        assert!(held_within(c.due, CHECK_AGAIN, paused), "a while: {} against {paused:?}", c.due);
        assert!(heard.asked.lock().unwrap().is_empty(), "AcoustID not asked");
        assert_eq!(files_under(&slskd_dir.join(cratarr_fetchers::slskd::FOLDER).join("b-c")).len(), 3, "its files kept");
        assert_eq!((b.state, b.why.as_deref(), b.tracks.len()), (State::Waiting, Some(PAUSED), 0), "no list read");
        assert!(held_within(b.due, ROUND_AT_LEAST, paused), "a round: {} against {paused:?}", b.due);

        // MusicBrainz switched off: Harbour Lights judged by Discogs' list, then held a round for slskd away; Neap Season, with
        // MusicBrainz's list alone, waits a round, away, not Stuck.
        let read = |r: Ref| async move { if r.source == "musicbrainz" { cratarr_records::app::references::read_reference(cratarr_records::app::discogs::Discogs::anonymous(), r, cratarr_outside::app::outside::By::for_tests()).await } else { Ok(Some((tide_list(), None, Default::default()))) } };
        let from = clock.given().now_secs();
        let was = set_for_tests(&one, MUSICBRAINZ_ON, false);
        search_in(sk, "ss-b", &cat, cratarr_records::app::references::ReadingContext::new(&read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
        search_in(sk, "ss-n", &cat, cratarr_records::app::references::ReadingContext::new(&read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
        let off = cratarr_records::app::references::read_reference(cratarr_records::app::discogs::Discogs::anonymous(), Ref::new("musicbrainz", "release", "r-neap"), cratarr_outside::app::outside::By::for_tests()).await.unwrap_err();
        set_for_tests(&one, MUSICBRAINZ_ON, was);
        let off_round = (from, clock.given().now_secs());
        assert!(away(&off), "switched off: away, no deadline");
        let held = on_disk(&d);
        let (b, n) = (&held["ss-b"], &held["ss-n"]);
        assert_eq!((b.state, b.tracks.len()), (State::Waiting, 3), "Discogs' list; held a round for slskd away");
        assert!(held_within(b.due, ROUND_AT_LEAST, off_round), "a round: {} against {off_round:?}", b.due);
        assert!(slskd_away(b.why.as_deref()), "{:?}", b.why);
        assert_eq!((n.state, n.why.as_deref()), (State::Waiting, Some("MusicBrainz is switched off")), "a round, not Stuck");
        assert!(held_within(n.due, ROUND_AT_LEAST, off_round), "a round: {} against {off_round:?}", n.due);

        // slskd switched off at t0+10: Low Water and Undertow wait for it, a round and a while, away with no deadline.
        clock.to(10).await;
        let from = clock.given().now_secs();
        let slskd_was = set_for_tests(&one, SLSKD_ON, false);
        let Err(off) = ready(&slskd).await else { panic!("slskd switched off is not ready") };
        assert!(off.is::<cratarr_outside::app::references_turn::SwitchedOff>() && away(&off), "switched off: away, no deadline");
        search_in(sk, "ss-s", &cat, cratarr_records::app::references::ReadingContext::new(never_read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
        fetch_in(sk, "ss-a", async { with_folder(ready(&slskd).await) }, &gate).await;
        let off_while = (from, clock.given().now_secs());
        let held = on_disk(&d);
        let (s, a) = (&held["ss-s"], &held["ss-a"]);
        let switched_off = off.to_string();
        assert_eq!(switched_off, "Soulseek is switched off");
        assert_eq!((s.state, s.why.as_deref()), (State::Waiting, Some(switched_off.as_str())), "Low Water");
        assert!(held_within(s.due, ROUND_AT_LEAST, off_while), "Low Water a round: {} against {off_while:?}", s.due);
        assert_eq!((a.state, a.chosen, a.why.as_deref()), (State::Approved, Some(0), Some(switched_off.as_str())), "Undertow");
        assert!(held_within(a.due, SLSKD_AGAIN, off_while), "Undertow a while: {} against {off_while:?}", a.due);

        // Switched on at t0+100, slskd still away: both taken up at once, and held for slskd away (a round, a while), asked once each.
        clock.to(100).await;
        set_for_tests(&one, SLSKD_ON, true);
        switched_on(sk);
        assert_eq!((next_search(sk).as_deref(), next_fetch(sk).as_deref()), (Some("ss-s"), Some("ss-a")), "taken up at once");
        let from = clock.given().now_secs();
        search_in(sk, "ss-s", &cat, cratarr_records::app::references::ReadingContext::new(never_read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
        fetch_in(sk, "ss-a", async { with_folder(ready(&slskd).await) }, &gate).await;
        let on_away = (from, clock.given().now_secs());
        let held = on_disk(&d);
        assert_eq!(held["ss-a"].chosen, Some(0), "the same folder");
        assert!(held_within(held["ss-s"].due, ROUND_AT_LEAST, on_away) && held_within(held["ss-a"].due, SLSKD_AGAIN, on_away), "held for slskd away: {} and {} against {on_away:?}", held["ss-s"].due, held["ss-a"].due);
        assert_eq!(fake.asked.lock().unwrap().len(), 4, "slskd asked once for each while away: the given, ss-b's and ss-s's searches, ss-a's batch");
        for (id, misses) in [("ss-c", 0), ("ss-b", 1), ("ss-n", 0), ("ss-s", 2), ("ss-a", 0)] {
            assert_eq!((held[id].misses, held[id].failed.len(), held[id].set_aside.len()), (misses, 0, 0), "{id}: no miss, no user failed");
        }

        // Switched off again, Spring Tide waiting on it; switched on at t0+301, slskd back: asked at once.
        set_for_tests(&one, SLSKD_ON, false);
        search_in(sk, "ss-x", &cat, cratarr_records::app::references::ReadingContext::new(never_read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
        assert_eq!(on_disk(&d)["ss-x"].why.as_deref(), Some(switched_off.as_str()));
        clock.to(301).await;
        set_for_tests(&one, SLSKD_ON, true);
        switched_on(sk);
        assert_eq!(item(sk, "ss-x").map(|i| i.due), Some(T0 + 301), "taken up at once");
        search_in(sk, "ss-x", &cat, cratarr_records::app::references::ReadingContext::new(never_read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
        set_for_tests(&one, SLSKD_ON, slskd_was);
        assert_eq!(on_disk(&d)["ss-x"].state, State::Found);
        let (words, at) = fake.searches_asked().last().cloned().unwrap();
        assert!(words == "Glass Harbour Spring Tide" && (T0 + 301..=clock.given().now_secs()).contains(&at), "asked at once: {words} at {at}");
        assert!(fake.violations.lock().unwrap().is_empty(), "{:?}", fake.violations.lock().unwrap());
        own_done(&d);
    }

    /// TN.13, Soulseek's list: MusicBrainz held a minute (its 503 saying Retry-After 60). At t0+1 Neap Season's list cannot be read:
    /// the record waits to MusicBrainz's deadline, saying so, its misses as they were, not Stuck, and slskd is asked nothing; a record
    /// with no list at all is Stuck (TN.1's class: someone must act). At t0+59 nothing is taken up; at t0+60 the list is read and the
    /// record searched.
    #[tokio::test(start_paused = true)]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn a_paused_musicbrainz_counts_no_try_against_a_list() {
        // Its App on a clock of its own (PRF-1): no pin, the switches' state read beside the other readers.
        let _one = cratarr_store::app::switches::TEST_STATE.read().await;
        let clock = Clock::given_at_t0();
        let musicbrainz = Turn::with_clock(cratarr_outside::app::turn::MUSICBRAINZ, clock.given());
        assert_eq!(musicbrainz.heard(true, Some(Duration::from_secs(60))), Some(Duration::from_secs(60)), "MusicBrainz's 503, Retry-After 60");
        let cat = Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap());
        let (neap, quiet) = (cat.record_for_tests("Neap Season", 0), cat.record_for_tests("Quiet Lanes", 0));
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(neap), &Ref::new("musicbrainz", "release", "r-neap"), "link")).unwrap());
        let items = vec![Item { tracks: Vec::new(), misses: 2, ..tn_item("ss-p", neap, "Neap Season", State::Waiting) }, Item { tracks: Vec::new(), ..tn_item("ss-q", quiet, "Quiet Lanes", State::Waiting) }];
        let (d, sk) = own_list_on("musicbrainz-paused", items, Some(clock.given()));
        let sk = &sk;
        let fake = Arc::new(FakeSlskd { found: HashMap::from([("Glass Harbour Neap Season", answers_of("peer-a", "Neap Season"))]), clock: Some(clock.given()), ..Default::default() });
        let slskd = bulk::slskd_at("http://192.168.1.20:5055", &fake);
        let asked = Mutex::new(Vec::new());
        let given = clock.given();
        let read = |r: Ref| {
            let (turn, asked) = (&musicbrainz, &asked);
            async move {
                // As the background asks MusicBrainz, behind the pages, within its patience (OQ-T1 (a)).
                turn.take_within(true, cratarr_outside::app::musicbrainz::PATIENCE).await?;
                asked.lock().unwrap().push((r.value, given.now_secs()));
                Ok::<Option<cratarr_records::app::references::Read>, anyhow::Error>(Some((tide_list(), None, Default::default())))
            }
        };

        clock.to(1).await;
        search_in(sk, "ss-p", &cat, cratarr_records::app::references::ReadingContext::new(&read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
        search_in(sk, "ss-q", &cat, cratarr_records::app::references::ReadingContext::new(&read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
        let held = on_disk(&d);
        let (p, q) = (&held["ss-p"], &held["ss-q"]);
        let pause = Paused { source: "musicbrainz", until: T0 + 60, unreachable: false }.to_string();
        assert_eq!((p.state, p.misses, p.due, p.why.as_deref(), p.tracks.len()), (State::Waiting, 2, T0 + 60, Some(pause.as_str()), 0), "held to MusicBrainz's deadline, no try");
        assert_eq!((q.state, q.why.as_deref()), (State::Stuck, Some("No list to judge by")), "no list at all");
        assert!(asked.lock().unwrap().is_empty() && fake.asked.lock().unwrap().is_empty(), "nothing asked");
        clock.to(59).await;
        assert_eq!(next_search(sk), None, "not before its deadline");
        clock.to(60).await;
        assert_eq!(next_search(sk).as_deref(), Some("ss-p"));
        // Asked from its deadline on, within the step (its own work runs the clock on a little first).
        let from = clock.given().now_secs();
        search_in(sk, "ss-p", &cat, cratarr_records::app::references::ReadingContext::new(&read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
        let step = (from, clock.given().now_secs());
        let within = |at: i64| from == T0 + 60 && (step.0..=step.1).contains(&at);
        let read_at = asked.lock().unwrap().clone();
        assert!(read_at.len() == 1 && read_at[0].0 == "r-neap" && within(read_at[0].1), "{read_at:?} against {step:?}");
        assert_eq!((on_disk(&d)["ss-p"].state, on_disk(&d)["ss-p"].misses), (State::Found, 0));
        let searched = fake.searches_asked();
        assert!(searched.len() == 1 && searched[0].0 == "Glass Harbour Neap Season" && within(searched[0].1), "{searched:?} against {step:?}");
        assert!(fake.violations.lock().unwrap().is_empty(), "{:?}", fake.violations.lock().unwrap());
        own_done(&d);
    }

    // ---- TN, Soulseek's part two (TN.9, TN.10, TN.16): a restart mid-pause, two accounts' items waiting on one source, and the
    // queues as they were kept. slskd has no pause of its own in 0.17 (round 1.3's lane): where TN held slskd by its 429, slskd is
    // away (503) for that while instead (`FakeSlskd::away_until`), nothing of it kept across a restart (SK2.6)

    /// TN.9's world for one start, slskd at `url`, the server's holds kept in the journal's rows (OQ-T3, RN's R4). Before the stop, at t0: slskd
    /// away until t0+300 (503 to all it is asked; no hold of its own, so none kept), and AcoustID's code 14 to ss-6's first file at its
    /// check (Retry-After 600): ss-6 held at its check to t0+600, b6's files in slskd's folder; ss-w waiting, its round's wait over at
    /// t0+100. The server stops at t0+60 (b6's folder emptied meanwhile where `emptied`) and starts at t0+120, AcoustID's turn made anew
    /// taking up its hold.
    #[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
    async fn restart_mid_pause(name: &str, url: &str, emptied: bool) {
        use cratarr_outside::{app::turn::ACOUSTID, app::turn::class};
        let clock = Clock::given_at_t0();
        let ud = Arc::new(cratarr_store::journal::Journal::open(None).unwrap());
        let kept_until = |source: &str| ud.pause(source).unwrap().map(|p| p.until);
        let items = vec![
            Item { percent: 100.0, ..ticked(tn_item("ss-6", 9406, "Two Rooms", State::Checking), &["peer-a"], Some("b6")) },
            Item { misses: 1, due: T0 + 100, why: Some("No folder holds every track of its release".into()), ..tn_item("ss-w", 9408, "Spring Tide", State::Waiting) },
        ];
        let (d, sk) = own_list_on(name, items, Some(clock.given()));
        let sk = &sk;
        let slskd_dir = d.join("slskd");
        let tone = bulk::tone(&d);
        landed(&slskd_dir, "b6", "Two Rooms", &tone);
        let b6 = slskd_dir.join(cratarr_fetchers::slskd::FOLDER).join("b6");
        let fake = Arc::new(FakeSlskd {
            away_until: T0 + 300,
            found: HashMap::from([("Glass Harbour Spring Tide", answers_of("peer-b", "Spring Tide"))]),
            folder: slskd_dir.clone(),
            file: tone.clone(),
            clock: Some(clock.given()),
            ..Default::default()
        });
        let heard = Arc::new(FakeAcoustid { limits: Mutex::new(VecDeque::from([true])), said: Some(600), clock: Some(clock.given()), ..Default::default() });
        let cat = Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap());
        // The turns as a start makes them: AcoustID's keeping its hold in its row, as `Outside::keep` keeps the server's own;
        // slskd has none (round 1.3's lane).
        let app_clock = clock.given();
        let turns = || {
            let acoustid = Arc::new(Turn::with_clock(ACOUSTID, app_clock));
            acoustid.keep(ud.clone());
            (acoustid, bulk::slskd_at(url, &fake))
        };

        // Before the stop, at t0.
        let (acoustid, slskd) = turns();
        let given = slskd.search("Glass Harbour").await.unwrap_err();
        assert!(matches!(class(&given), Failure::Away(_)), "the given: slskd away, its 503: {given:#}");
        fetch_from(sk, "ss-6", &slskd, &slskd_dir, gate_through(acoustid.clone(), heard.clone())).await;
        let before = on_disk(&d);
        // AcoustID's hold from its code 14 (the check reads its file first, the clock on a little).
        let limited = heard.asked.lock().unwrap()[0].0;
        let until = limited + 600;
        let acoustid_pause = Paused { source: "acoustid", until, unreachable: false }.to_string();
        let ss6 = &before["ss-6"];
        assert_eq!((ss6.state, ss6.batch.as_deref(), ss6.due, ss6.why.as_deref()), (State::Checking, Some("b6"), until, Some(acoustid_pause.as_str())), "held at its check");
        assert_eq!([kept_until("slskd"), kept_until("acoustid")], [None, Some(until)], "AcoustID's hold kept as it is set; none of slskd's (SK2.6)");

        // The stop at t0+60: nothing of the server kept but its stores. The start at t0+120.
        clock.to(60).await;
        drop((acoustid, slskd));
        sk.list.stopped_for_tests();
        if emptied {
            for f in files_under(&b6) {
                std::fs::remove_file(f).unwrap();
            }
        }
        clock.to(120).await;
        restarted(sk);
        sweep_at_start(sk).await;
        let (acoustid, slskd) = turns();
        let gate = gate_through(acoustid.clone(), heard.clone());
        assert_eq!(on_disk(&d), before, "the list read back as it was written: ss-6 still at its check, nothing failed");
        assert_eq!(files_under(&b6).len(), if emptied { 0 } else { 3 }, "b6 and its files where they were: the start took nothing");
        assert_eq!(acoustid.paused_until(), Some(until), "AcoustID's hold taken up, never lengthened");
        assert_eq!([kept_until("slskd"), kept_until("acoustid")], [None, Some(until)]);

        // t0+120: ss-w's wait over, it meets slskd away and holds a round, no miss. ss-6 waits its time.
        assert_eq!((next_search(sk).as_deref(), next_fetch(sk)), (Some("ss-w"), None));
        let from = clock.given().now_secs();
        search_in(sk, "ss-w", &cat, cratarr_records::app::references::ReadingContext::new(never_read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
        let round = (from, clock.given().now_secs());
        let w = &on_disk(&d)["ss-w"];
        // Waiting, no miss, held a round for slskd away: one assert (each counts on the ratchet's line).
        assert_eq!((w.state, w.misses, held_within(w.due, ROUND_AT_LEAST, round)), (State::Waiting, 1, true), "{} against {round:?}", w.due);
        assert!(w.why.as_deref().is_some_and(|w| w == "Soulseek would not search: it is busy"), "{:?}", w.why);
        for at in [200, 299] {
            clock.to(at).await;
            assert_eq!((next_search(sk), next_fetch(sk)), (None, None), "nothing taken up at t0+{at}");
        }
        assert_eq!(fake.asked.lock().unwrap().len(), 2, "slskd asked nothing before t0+300 but the given and ss-w's search");

        // ss-6 still waits for AcoustID.
        clock.to(until - 1 - T0).await;
        assert_eq!(next_fetch(sk), None, "ss-6 not before AcoustID's deadline");
        assert_eq!(heard.asked.lock().unwrap().iter().map(|(at, _)| *at).collect::<Vec<_>>(), [limited], "AcoustID asked nothing since its code 14");

        // AcoustID's deadline: ss-6 gated on its files; where they went while the server was down, fetched again from the same folder
        // first.
        clock.to(until - T0).await;
        assert_eq!(next_fetch(sk).as_deref(), Some("ss-6"));
        fetch_from(sk, "ss-6", &slskd, &slskd_dir, &gate).await;
        if emptied {
            let gone = &on_disk(&d)["ss-6"];
            assert_eq!((gone.state, gone.batch.as_deref(), gone.chosen, gone.due, gone.why.as_deref()), (State::Approved, None, Some(0), 0, Some(FILES_GONE)), "its checked files were gone: fetched again under its tick");
            assert_eq!(next_fetch(sk).as_deref(), Some("ss-6"));
            fetch_from(sk, "ss-6", &slskd, &slskd_dir, &gate).await;
            let asked = fake.asked.lock().unwrap().clone();
            let batches: Vec<(String, i64)> = asked.iter().filter(|(m, p, ..)| m == "POST" && p.ends_with("/batches")).map(|(_, _, at, b)| (b["username"].as_str().unwrap_or_default().to_string(), *at)).collect();
            assert!(batches.len() == 1 && batches[0].0 == "peer-a" && batches[0].1 >= until, "the same folder, once: {batches:?}");
        }
        let last = on_disk(&d);
        let ss6 = &last["ss-6"];
        assert_eq!((ss6.state, &ss6.failed, &ss6.set_aside), (State::Placed, &before["ss-6"].failed, &before["ss-6"].set_aside), "gated and placed, no user failed");
        let checked = heard.asked.lock().unwrap().iter().map(|(at, _)| *at).collect::<Vec<_>>();
        assert!(checked.len() == 4 && checked[0] == limited && checked[1..].iter().all(|at| *at >= until), "its three files, at its deadline: {checked:?}");
        let asked = fake.asked.lock().unwrap().clone();
        assert_eq!(asked.iter().filter(|(_, _, at, _)| *at < T0 + 300).count(), 2, "while away, slskd asked the given and ss-w's search alone: {asked:?}");

        // ss-w's round over, slskd back: searched.
        clock.to(w.due - T0).await;
        assert_eq!(next_search(sk).as_deref(), Some("ss-w"));
        search_in(sk, "ss-w", &cat, cratarr_records::app::references::ReadingContext::new(never_read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
        assert_eq!(on_disk(&d)["ss-w"].state, State::Found);
        assert!(fake.violations.lock().unwrap().is_empty(), "{:?}", fake.violations.lock().unwrap());
        assert!(heard.violations.lock().unwrap().is_empty(), "{:?}", heard.violations.lock().unwrap());
        own_done(&d);
    }

    /// TN.9 (OQ-T3), Soulseek's start: AcoustID held until t0+600, kept in the server's user data; slskd away until t0+300 (no hold of
    /// its own in 0.17, so none kept, SK2.6); ss-6 held at its check to t0+600 with b6's files in slskd's folder. The server stops at
    /// t0+60 and starts at t0+120: AcoustID's hold is taken up as its turn is made again, so nothing is asked of it before t0+600; ss-w,
    /// due meanwhile, meets slskd away and holds a round, no miss; ss-6 is still at its check, b6 and its files kept, nothing failed,
    /// and the start's sweep does not take b6; at t0+600 ss-6 is gated and placed. The variant, b6's folder emptied while the server
    /// was down: at t0+600 ss-6 finds its files gone ("Its checked files were gone", X4) and is fetched again from the same folder, no
    /// user failed. Never a question asked early, a held item failed by the restart, or a kept deadline lengthened.
    #[tokio::test(start_paused = true)]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn a_restart_mid_pause_asks_nothing_early() {
        // Its App on a clock of its own (PRF-1): no pin, the switches' state read beside the other readers.
        let _one = cratarr_store::app::switches::TEST_STATE.read().await;
        restart_mid_pause("restart-kept", "http://192.168.1.20:5056", false).await;
        restart_mid_pause("restart-emptied", "http://192.168.1.20:5057", true).await;
    }

    /// `user`'s request of `record` (its album `album`, by Glass Harbour), approved at `at`, kept in `ud`: its id.
    fn asked_by(ud: &cratarr_store::userdata::UserData, user: &str, record: i64, album: &str, at: i64) -> i64 {
        let r = cratarr_store::userdata::parts::requests::Request {
            id: 0,
            user: AccountId::from_raw(user) /* I2: requests next */,
            album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("k-{record}")),
            artist_key: "glass harbour".into(),
            release_group: None,
            album: album.into(),
            artist: "Glass Harbour".into(),
            year: None,
            cover: None,
            at,
            status: cratarr_domain::app::requests::APPROVED.into(),
            reason: None,
            decided_by: Some("root".into()),
            decided_at: Some(at),
            fetched: None,
            record: Some(record),
        };
        ud.file().write_blocking(|ud_tx| ud.add_request(ud_tx, &r)).unwrap()
    }

    /// Soulseek's round reading the approved requests as `read_requests` does, Lidarr not connected: each one's record as the
    /// catalogue holds it (Music folder 0, Incoming 1), the list taken by them, and the fetches of the items it took off stopped
    /// through `slskd` and its folder (`take_in`).
    async fn requests_read(sk: &Soulseek, ud: &cratarr_store::userdata::UserData, cat: &cratarr_store::catalogue::Catalogue, slskd: &Slskd, slskd_dir: &Path) {
        use cratarr_domain::settings::LibraryKind;
        let (approved, of) = requests_taken(ud, cat, &[(0, LibraryKind::Main), (1, LibraryKind::Incoming)]).unwrap();
        let firsts = firsts_of(&approved, &of, false);
        take_in(sk, &approved, &of, &firsts, async { Ok::<_, anyhow::Error>((slskd.clone(), slskd_dir.to_path_buf())) }, None).await;
    }

    /// TN.10: ann's approved request of "Tide Tables" (record 11) and bob's of "Neap Season" (record 12), each a Soulseek item waiting;
    /// bob's second request, of record 11 too (one item a record, X2); slskd away until t0+120 (503 to all it is asked: no pause of its
    /// own in 0.17). The rounds read the requests and the searcher takes its work: each item meets slskd away and holds a round with
    /// its misses; after it, one search at a time, the longest waiting first. The variant, ann cancelling at t0+60: record 11's item
    /// passes to bob's request with its `due` (a round on) and its misses (X2), record 12's untouched. Never ann's cancel failing nor
    /// bob's item searched early, two items of record 11, or the wait kept against a request (the requests as their accounts left
    /// them).
    #[tokio::test(start_paused = true)]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn two_accounts_items_wait_on_one_pause() {
        use cratarr_domain::app::requests::APPROVED;
        use cratarr_requests::app::requests::CANCELLED;
        // Its App on a clock of its own (PRF-1): no pin, the switches' state read beside the other readers.
        let _one = cratarr_store::app::switches::TEST_STATE.read().await;
        for (cancels, url) in [(false, "http://192.168.1.20:5058"), (true, "http://192.168.1.20:5059")] {
            let clock = Clock::given_at_t0();
            let cat = Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap());
            // Not had: no tracks (a test catalogue's track with no file reads as present).
            let (tide, neap) = (cat.record_for_tests("Tide Tables", 0), cat.record_for_tests("Neap Season", 0));
            let ud = cratarr_store::userdata::UserData::open(None).unwrap();
            let ann = asked_by(&ud, "ann", tide, "Tide Tables", T0 - 900);
            let bob = asked_by(&ud, "bob", neap, "Neap Season", T0 - 600);
            let bob_too = asked_by(&ud, "bob", tide, "Tide Tables", T0 - 300);
            let items = vec![
                Item { misses: 1, ..asked_item("ss-11", tide, ann, "Tide Tables", State::Waiting) },
                Item { misses: 2, ..asked_item("ss-12", neap, bob, "Neap Season", State::Waiting) },
            ];
            let (d, sk) = own_list_on(&format!("two-accounts-{cancels}"), items, Some(clock.given()));
            let sk = &sk;
            let slskd_dir = d.join("slskd");
            let fake = Arc::new(FakeSlskd {
                away_until: T0 + 120,
                found: HashMap::from([("Glass Harbour Tide Tables", answers_of("peer-a", "Tide Tables")), ("Glass Harbour Neap Season", answers_of("peer-b", "Neap Season"))]),
                folder: slskd_dir.clone(),
                clock: Some(clock.given()),
                ..Default::default()
            });
            let slskd = bulk::slskd_at(url, &fake);
            let given = slskd.search("Glass Harbour").await.unwrap_err();
            assert!(matches!(cratarr_outside::app::turn::class(&given), Failure::Away(_)), "the given: slskd away, its 503: {given:#}");

            // t0: the round reads the three requests (one item a record: none for bob's second), and the searcher meets slskd away.
            let from = clock.given().now_secs();
            requests_read(sk, &ud, &cat, &slskd, &slskd_dir).await;
            for id in ["ss-11", "ss-12"] {
                assert_eq!(next_search(sk).as_deref(), Some(id), "by due, then id");
                search_in(sk, id, &cat, cratarr_records::app::references::ReadingContext::new(never_read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
            }
            assert_eq!(next_search(sk), None);
            let away = (from, clock.given().now_secs());
            let held = on_disk(&d);
            assert_eq!(held.len(), 2, "one item a record");
            for (id, record, request, misses) in [("ss-11", tide, ann, 1), ("ss-12", neap, bob, 2)] {
                let i = &held[id];
                assert_eq!((i.record.record, i.record.request, i.state, i.misses), (record, request, State::Waiting, misses), "{id}");
                assert!(held_within(i.due, ROUND_AT_LEAST, away), "{id} held a round: {} against {away:?}", i.due);
                assert!(i.why.as_deref().is_some_and(|w| w == "Soulseek would not search: it is busy"), "{id}: {:?}", i.why);
            }

            // The variant: ann cancels at t0+60, and the next round reads it.
            if cancels {
                clock.to(60).await;
                assert!(ud.file().write_blocking(|ud_tx| ud.set_request_status(ud_tx, ann, APPROVED, CANCELLED, None, Some(&AccountId::from_raw("ann")))).unwrap(), "ann's cancel goes through");
                requests_read(sk, &ud, &cat, &slskd, &slskd_dir).await;
                let passed = on_disk(&d);
                assert_eq!(passed.len(), 2, "one item a record still");
                let to_bob = Item { record: Record { request: bob_too, ..held["ss-11"].record.clone() }, ..held["ss-11"].clone() };
                assert_eq!(passed["ss-11"], to_bob, "record 11's item passed to bob's request, its due and its misses with it (X2)");
                assert_eq!(passed["ss-12"], held["ss-12"], "record 12's untouched");
                assert_eq!(next_search(sk), None, "nothing searched early");
            }
            let (first_due, last_due) = (held["ss-11"].due.min(held["ss-12"].due), held["ss-11"].due.max(held["ss-12"].due));
            clock.to(first_due - 1 - T0).await;
            assert_eq!(next_search(sk), None, "nothing before their round is over");
            assert_eq!(fake.asked.lock().unwrap().len(), 3, "slskd asked once for each item while away, and the given");

            // A round on, slskd back: one search at a time, the longest waiting first.
            clock.to(last_due - T0).await;
            for id in ["ss-11", "ss-12"] {
                assert_eq!(next_search(sk).as_deref(), Some(id));
                search_in(sk, id, &cat, cratarr_records::app::references::ReadingContext::new(never_read, crate::app::app_serve::testing::learns()), ready(&slskd)).await;
            }
            let searched = fake.searches_asked();
            let words: Vec<&str> = searched.iter().map(|(w, _)| w.as_str()).collect();
            assert_eq!(words, ["Glass Harbour", "Glass Harbour Tide Tables", "Glass Harbour Neap Season", "Glass Harbour Tide Tables", "Glass Harbour Neap Season"]);
            // The given at t0, each item's first search while slskd was away, each again a round on.
            let ats: Vec<i64> = searched.iter().map(|(_, at)| *at).collect();
            let while_away = ats[1..3].iter().all(|at| (away.0..=away.1).contains(at));
            assert!(ats[0] == T0 && while_away && ats[3..].iter().all(|at| *at >= last_due), "{ats:?} against {away:?} and {last_due}");
            let asked = fake.asked.lock().unwrap().clone();
            let posted: Vec<usize> = asked.iter().enumerate().filter(|(_, (m, p, ..))| m == "POST" && p.ends_with("/searches")).map(|(n, _)| n).collect();
            let forgot = asked.iter().position(|(m, p, ..)| m == "DELETE" && p.contains("/searches/")).expect("record 11's search forgotten");
            assert!(posted[3] < forgot && forgot < posted[4], "record 11's search over before record 12's begins: {asked:?}");
            let last = on_disk(&d);
            let owner = if cancels { bob_too } else { ann };
            assert_eq!((last["ss-11"].state, last["ss-11"].record.request, last["ss-12"].state), (State::Found, owner, State::Found));
            // The wait on the items alone: each request as its account left it.
            let status = |id: i64| ud.request(id).unwrap().map(|r| (r.status, r.reason, r.fetched));
            assert_eq!(status(ann), Some(((if cancels { CANCELLED } else { APPROVED }).to_string(), None, None)), "ann's");
            for id in [bob, bob_too] {
                assert_eq!(status(id), Some((APPROVED.to_string(), None, None)), "bob's");
            }
            assert!(fake.violations.lock().unwrap().is_empty(), "{:?}", fake.violations.lock().unwrap());
            own_done(&d);
        }
    }
}

#[cfg(test)]
mod audiomuse {
    use cratarr_analyses::app::audiomuse::Counts;
    use cratarr_analyses::app::audiomuse::import_if_changed;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueTracks};
    use crate::app::app_catalogue::AppCatalogue;
    use cratarr_analyses::analyses_catalogue::AnalysesCatalogue;

    /// CR5: the export holds the id AudioMuse heard a file under. A track a record's track took is that track's now, or the
    /// next file from the PC would count it unknown and `replace_audiomuse` would drop what the take moved. Where the track
    /// that stays was heard itself, its own line comes first, wherever it lies in the file.
    #[test]
    fn a_line_on_a_taken_id_is_the_tracks_that_took_it() {
        use cratarr_catalogue::catalogue_ext::served::AlbumCopy;
        use cratarr_catalogue::catalogue::identity::{Listed, RecordFacts};
        let dirs = ["kept", "second"].map(|n| std::env::temp_dir().join(format!("cratarr-audiomuse-{n}-{}", std::process::id())));
        for d in &dirs {
            std::fs::remove_dir_all(d).ok();
            std::fs::create_dir_all(d.join("A")).unwrap();
            std::fs::write(d.join("A/01 x.flac"), b"some sound").unwrap();
            std::fs::write(d.join("A/02 y.flac"), b"more sound").unwrap();
        }
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, dirs.to_vec()).unwrap();
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let rels = ["A/01 x.flac", "A/02 y.flac"];
        let copy = |folder: i64| AlbumCopy {
            facts: RecordFacts { release: None, artist: "a".into(), title: "b".into(), tracks: vec![Listed::of("X", 200_000), Listed::of("Y", 200_000)] },
            tracks: rels.iter().map(|rel| (cat.track_of(cratarr_domain::ids::FolderKey::of_row(folder), rel).unwrap(), None, None)).collect(),
            files: rels.iter().map(|rel| (folder, rel.to_string())).collect(),
            ..Default::default()
        };
        let (one, two) = (cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), rels[0]).unwrap(), cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), rels[1]).unwrap());
        let (went_one, went_two) = (cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), rels[0]).unwrap(), cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), rels[1]).unwrap());
        cat.assign_records(&[copy(0), copy(1)]).unwrap();
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), rels[0]), Some(one), "taken");
        let line = |track: i64, energy: f64| format!(r#"{{"track":"{}","energy":{energy}}}"#, cratarr_rules::ids::song(track));
        let file = dirs[0].join("audiomuse.jsonl");
        std::fs::write(&file, [line(went_one, 0.1), line(one, 0.7), line(went_two, 0.2)].join("\n")).unwrap();
        let counts = import_if_changed(&cat, &file).unwrap().unwrap();
        assert_eq!(counts, Counts { kept: 2, unknown: 0, bad: 0 }, "one line a track");
        assert_eq!(cat.audiomuse_of(cratarr_domain::ids::TrackId::from_raw(one)).and_then(|r| r.energy), Some(0.7), "its own line");
        assert_eq!(cat.audiomuse_of(cratarr_domain::ids::TrackId::from_raw(two)).and_then(|r| r.energy), Some(0.2), "heard under the id that went");
        dirs.iter().for_each(|d| drop(std::fs::remove_dir_all(d)));
    }
}

#[cfg(test)]
mod index_log {
    use std::collections::BTreeMap;
    use cratarr_catalogue::index_log::log_one;
    use cratarr_catalogue::index_log::rev_in;
    use rusqlite::Connection;
    use std::path::Path;

    use cratarr_catalogue::index_log::LOG_MOST;
    use rusqlite::params;

    use cratarr_analyses::analyses_catalogue::analyses::AudioMuseRow;
    use cratarr_analyses::analyses_catalogue::analyses::BeatThisRow;
    use cratarr_catalogue::catalogue_ext::folders::TAG_BATCH;
    use crate::app::app_catalogue::testing::IndexLogLibrary;
    use crate::app::app_catalogue::testing::index_log_library;
    use crate::app::app_catalogue::testing::just;
    use cratarr_catalogue::catalogue_ext::{CatalogueChanges, CatalogueFolders, CatalogueScan, CatalogueLinks, CatalogueFiles, CatalogueTracks};
    use crate::app::app_catalogue::AppCatalogue;
    use cratarr_analyses::analyses_catalogue::AnalysesCatalogue;

    /// A retag reads a file's tags whole: every tag row of it written, one track logged.
    #[test]
    fn a_retag_logs_the_track_it_touched_and_no_other() {
        let l = index_log_library("retag", None, 3);
        let one = l.track(1);
        let logged = l.logged_by(|cat| cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), "A/01.flac", &[("title", "New"), ("artist", "Other"), ("genre", "Dub")]));
        assert_eq!(logged, just(&[("track", &[one])]));
    }

    /// The owner's proof for D08: a pass over a library as it was, to its end, logs nothing. What it does write is its links, its
    /// time and a first play's shape, none of which a row of the index says.
    #[test]
    fn a_pass_that_changes_nothing_logs_nothing() {
        let l = index_log_library("pass", None, 3);
        let album = l.album();
        let logged = l.logged_by(|cat| {
            assert!(cat.walk_all().is_empty());
            assert_eq!(cat.read_tags_batch(TAG_BATCH).unwrap(), 0);
            cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
            cat.assign_records(std::slice::from_ref(&album)).unwrap();
            cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "jellyfin", "lib", &[("t1".into(), 0, "A/00.flac".into())], 100)).unwrap();
            cat.set_meta("pass:cratarr", "1");
            cat.db().execute("INSERT INTO analysis_shape (folder, rel, spectrum) VALUES (0, 'A/00.flac', x'00')", []).unwrap();
        });
        assert_eq!(logged, BTreeMap::new());
    }

    #[test]
    fn a_write_that_changes_nothing_the_index_reads_logs_nothing() {
        let l = index_log_library("nothing", None, 1);
        let same = [
            "UPDATE files SET bitrate = bitrate",
            "UPDATE files SET issue = 'broken', issue_detail = 'x', error = 'y', mtime = 5",
            "UPDATE tracks SET was_title = 'x', back = NULL",
            "UPDATE records SET counting = 'x'",
        ];
        for sql in same {
            let logged = l.logged_by(|cat| {
                cat.db().execute(sql, []).unwrap();
            });
            assert_eq!(logged, BTreeMap::new(), "{sql}");
        }
    }

    /// Each table the index reads, each way a write reaches it: a table left out would part a device from a fresh index with
    /// nothing to say so.
    #[test]
    fn every_table_the_index_reads_logs_a_write() {
        let l = index_log_library("tables", None, 1);
        let (track, record) = (l.track(0), l.record(0));
        let file = "A/00.flac";
        let (cat, ours) = (&l.cat, &[track][..]);
        let in_file = just(&[("track", ours)]);
        let muse = just(&[("sound", ours), ("track", ours)]);
        let held = |sql: &str| {
            cat.db().execute_batch(sql).unwrap();
        };
        let cases: Vec<(String, BTreeMap<String, Vec<i64>>)> = vec![
            ("UPDATE files SET bitrate = 320".into(), in_file.clone()),
            ("UPDATE files SET duration_ms = 1".into(), in_file.clone()),
            ("UPDATE files SET bits = 24".into(), in_file.clone()),
            (format!("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, '{file}', 0, 'GENRE', 'genre', 'Jazz')"), in_file.clone()),
            ("UPDATE tags SET value = 'Dub'".into(), in_file.clone()),
            ("DELETE FROM tags".into(), in_file.clone()),
            (format!("UPDATE tracks SET born = 1 WHERE id = {track}"), just(&[("record", &[record]), ("track", ours)])),
            (format!("INSERT INTO analysis (folder, rel, size, mtime, version, analysed_at) VALUES (0, '{file}', 1, 1, 1, 1)"), in_file.clone()),
            ("UPDATE analysis SET bpm = 120".into(), in_file.clone()),
            ("UPDATE analysis SET four = 0.5".into(), in_file.clone()),
            ("DELETE FROM analysis".into(), in_file.clone()),
            (format!("INSERT INTO beat_this (folder, rel, size, mtime, beats, downbeats, at) VALUES (0, '{file}', 1, 1, x'00', x'00', 1)"), in_file.clone()),
            ("UPDATE beat_this SET meter = 3".into(), in_file.clone()),
            ("DELETE FROM beat_this".into(), in_file.clone()),
            (format!("INSERT INTO audiomuse (track, energy) VALUES ({track}, 0.5)"), muse.clone()),
            ("UPDATE audiomuse SET embedding = x'00000000'".into(), muse.clone()),
            ("DELETE FROM audiomuse".into(), muse.clone()),
            (format!("UPDATE records SET title = 'New' WHERE id = {record}"), just(&[("record", &[record])])),
            (format!("INSERT INTO record_artists (record, artist) VALUES ({record}, 1); INSERT INTO artists (born, name, key) VALUES (1, 'A', 'a')"), just(&[("artist", &[1])])),
            ("UPDATE artists SET name = 'B'".into(), just(&[("artist", &[1])])),
            ("UPDATE folders SET path = '/elsewhere' WHERE id = 1".into(), just(&[("library", &[1])])),
        ];
        for (sql, wanted) in cases {
            let logged = l.logged_by(|_| held(&sql));
            let sorted: BTreeMap<String, Vec<i64>> = logged.into_iter().map(|(k, mut v)| (k, { v.sort_unstable(); v })).collect();
            assert_eq!(sorted, wanted, "{sql}");
        }
    }

    /// A record nobody holds is no row of a device's index (a record not had, 0100): a discography or a label's page names
    /// hundreds, and each would cost every device a row. The track that joins one logs it, as it moves onto it.
    #[test]
    fn a_record_not_had_logs_nothing_for_devices() {
        let l = index_log_library("not-had", None, 1);
        let (track, had) = (l.track(0), l.record(0));
        let mut wanted = 0;
        let logged = l.logged_by(|cat| {
            let db = cat.db();
            db.execute("INSERT INTO records (born, title, artist, year) VALUES (1, 'Wanted', 'Someone', 2001)", []).unwrap();
            wanted = db.last_insert_rowid();
            for sql in ["UPDATE records SET title = 'Still Wanted', kind = 'ep' WHERE id = ?1", "UPDATE records SET retired_at = 5 WHERE id = ?1", "UPDATE records SET retired_at = NULL WHERE id = ?1"] {
                db.execute(sql, [wanted]).unwrap();
            }
        });
        assert_eq!(logged, BTreeMap::new(), "born, named and retired with no track: nothing");
        let mut logged = l.logged_by(|cat| {
            cat.db().execute("UPDATE tracks SET record = ?1 WHERE id = ?2", [wanted, track]).unwrap();
        });
        logged.values_mut().for_each(|items| items.sort_unstable());
        assert_eq!(logged, just(&[("record", &[had.min(wanted), had.max(wanted)]), ("track", &[track])]), "a track on it makes it a row");
        let logged = l.logged_by(|cat| {
            cat.db().execute("UPDATE records SET title = 'Had' WHERE id = ?1", [wanted]).unwrap();
        });
        assert_eq!(logged, just(&[("record", &[wanted])]), "held, it logs as any record does");
    }

    /// An artist only records not had credit, a discography's or a label's, is no row of a device's index either (C46): named
    /// and renamed, nothing. A record had crediting them makes them one.
    #[test]
    fn an_artist_of_records_not_had_logs_nothing_for_devices() {
        let l = index_log_library("artist-not-had", None, 1);
        let had = l.record(0);
        let logged = l.logged_by(|cat| {
            let db = cat.db();
            db.execute("INSERT INTO records (born, title) VALUES (1, 'Wanted')", []).unwrap();
            let wanted = db.last_insert_rowid();
            db.execute("INSERT INTO artists (born, name, key) VALUES (1, 'Someone', 'someone')", []).unwrap();
            let artist = db.last_insert_rowid();
            db.execute("INSERT INTO record_artists (record, artist) VALUES (?1, ?2)", [wanted, artist]).unwrap();
            db.execute("UPDATE artists SET name = 'Someone Else' WHERE id = ?1", [artist]).unwrap();
        });
        assert_eq!(logged, BTreeMap::new(), "an artist of a record not had: nothing");
        let logged = l.logged_by(|cat| {
            let db = cat.db();
            db.execute("INSERT INTO record_artists (record, artist) SELECT ?1, id FROM artists", [had]).unwrap();
            db.execute("UPDATE artists SET name = 'Someone'", []).unwrap();
        });
        assert_eq!(logged.get("artist").map(Vec::len), Some(1), "credited by a record had, it logs as any artist does");
    }

    /// AudioMuse is taken in whole, and SQLite would empty a table with no trigger on it in one step, row by row or not.
    #[test]
    fn audiomuses_rows_taken_in_whole_log_each_track() {
        let l = index_log_library("muse", None, 2);
        let (a, b) = (l.track(0), l.track(1));
        let row = |track: i64| AudioMuseRow { track, energy: Some(0.5), ..AudioMuseRow::default() };
        l.cat.file().write_blocking(|cat_tx| l.cat.replace_audiomuse(cat_tx, &[row(a), row(b)])).unwrap();
        let logged = l.logged_by(|cat| cat.file().write_blocking(|cat_tx| cat.replace_audiomuse(cat_tx, &[row(a)])).unwrap());
        let mut tracks = logged["track"].clone();
        tracks.sort_unstable();
        assert_eq!(tracks, [a.min(b), a.max(b)], "the one left too: it was deleted and written again");
        assert_eq!(logged["sound"].len(), 2);
    }

    /// The beats written by what the PC heard go by file, and through a statement of their own.
    #[test]
    fn beats_taken_in_log_their_file_as_it_stands() {
        let l = index_log_library("beats", None, 1);
        let (size, mtime) = l.cat.file_stamp(cratarr_domain::ids::FolderKey::of_row(0), "A/00.flac").unwrap();
        let row = BeatThisRow { folder: cratarr_domain::ids::FolderKey::of_row(0), rel: "A/00.flac".into(), size, mtime, beats: vec![500, 1000, 1500, 2000], downbeats: vec![500, 2000] };
        let logged = l.logged_by(|cat| cat.file().write_blocking(|cat_tx| cat.store_beat_this(cat_tx, std::slice::from_ref(&row))).unwrap());
        assert_eq!(logged, just(&[("track", &[l.track(0)])]));
    }

    #[test]
    fn an_item_keeps_only_its_latest_change_and_the_rev_goes_on() {
        let l = index_log_library("latest", None, 2);
        let (a, b) = (l.track(0), l.track(1));
        let before = l.cat.index_rev().unwrap();
        let set = |rel: &str, kbps: i64| {
            l.cat.db().execute("UPDATE files SET bitrate = ?2 WHERE rel = ?1", params![rel, kbps]).unwrap();
        };
        set("A/00.flac", 1);
        set("A/01.flac", 2);
        set("A/00.flac", 3);
        let now = l.cat.index_rev().unwrap();
        assert_eq!(now, before + 3, "each change a rev of its own");
        assert_eq!(l.cat.index_logged(before, now).unwrap(), just(&[("track", &[b, a])]), "in the order of their last change, once each");
        assert_eq!(l.cat.index_logged(now - 1, now).unwrap(), just(&[("track", &[a])]), "what came after a rev alone");
        assert_eq!(l.cat.index_logged(before, before + 1).unwrap(), BTreeMap::new(), "the row that held that rev went on");
    }

    /// `UPDATE OR IGNORE` hands its conflict handling to its triggers: an `OR REPLACE` in one of them would keep the old rev, and a
    /// device past that rev would never hear of it.
    #[test]
    fn a_statement_that_ignores_conflicts_still_moves_its_item_on() {
        let l = index_log_library("ignore", None, 1);
        let track = l.track(0);
        l.cat.db().execute("UPDATE files SET bitrate = 1", []).unwrap();
        let first = l.cat.index_rev().unwrap();
        l.cat.db().execute("UPDATE OR IGNORE files SET bitrate = 2", []).unwrap();
        assert_eq!(l.cat.index_logged(first, i64::MAX).unwrap(), just(&[("track", &[track])]));
    }

    /// Triggers on the file, not on one connection: whoever writes, and whenever it was opened last.
    #[test]
    fn the_log_holds_across_a_restart_and_a_write_from_any_connection() {
        let mut l = index_log_library("restart", Some("catalogue.sqlite"), 1);
        let track = l.track(0);
        let file = l.roots[1].join("catalogue.sqlite");
        let before = l.cat.index_rev().unwrap();
        l.cat.db().execute("UPDATE files SET bitrate = 1", []).unwrap();
        assert_eq!(l.cat.reader().map(|c| rev_in(&c).unwrap()).ok(), Some(before + 1), "beside the writer");
        l.cat = cratarr_catalogue::catalogue::testing::open_with_folders(Some(&file), l.roots.to_vec()).unwrap();
        assert_eq!(l.cat.index_rev().unwrap(), before + 1, "a restart keeps where it stands");
        let other = Connection::open(&file).unwrap();
        other.execute("UPDATE files SET bitrate = 2", []).unwrap();
        drop(other);
        assert_eq!(l.cat.index_logged(before + 1, i64::MAX).unwrap(), just(&[("track", &[track])]));
        l.cat.db().execute("DELETE FROM index_log", []).unwrap();
        l.cat.db().execute("UPDATE files SET bitrate = 3", []).unwrap();
        assert_eq!(l.cat.index_rev().unwrap(), before + 3, "a rev is never handed out again, however much is pruned");
    }

    /// What a row said, as a settle is handed it.
    fn said(l: &IndexLogLibrary, read_at: i64, tracks: &[(i64, u64)]) -> i64 {
        l.cat.file().write_blocking(|cat_tx| l.cat.index_settle(cat_tx, read_at, &[("track", tracks)])).unwrap()
    }

    fn settled(l: &IndexLogLibrary, tracks: &[(i64, u64)]) -> i64 {
        said(l, l.cat.index_rev().unwrap(), tracks)
    }

    /// The first settle tells no one anything: no device holds a row to go on from.
    #[test]
    fn the_first_prints_log_nothing_and_no_rev_before_them_goes_on() {
        let l = index_log_library("first", None, 2);
        let (a, b) = (l.track(0), l.track(1));
        let before = l.cat.index_rev().unwrap();
        let rev = settled(&l, &[(a, 1), (b, 2)]);
        assert_eq!(rev, before, "nothing logged");
        assert_eq!(l.cat.index_floor().unwrap(), rev);
    }

    #[test]
    fn a_row_that_says_something_else_joins_the_log_with_no_write_to_it() {
        let l = index_log_library("moved", None, 3);
        let (a, b, c) = (l.track(0), l.track(1), l.track(2));
        let first = settled(&l, &[(a, 1), (b, 2), (c, 3)]);
        assert_eq!(settled(&l, &[(a, 1), (b, 2), (c, 3)]), first, "as it was: nothing");
        let rev = settled(&l, &[(a, 1), (b, 20), (c, 3)]);
        assert_eq!(rev, first + 1);
        assert_eq!(l.cat.index_logged(first, rev).unwrap(), just(&[("track", &[b])]));
        assert_eq!(settled(&l, &[(a, 1), (b, 20), (c, 3)]), rev, "and it is not told twice");
    }

    #[test]
    fn a_row_gone_or_new_joins_the_log() {
        let l = index_log_library("gone", None, 2);
        let (a, b) = (l.track(0), l.track(1));
        let first = settled(&l, &[(a, 1)]);
        let rev = settled(&l, &[(b, 2)]);
        let mut logged = l.cat.index_logged(first, rev).unwrap().remove("track").unwrap();
        logged.sort_unstable();
        assert_eq!(logged, [a.min(b), a.max(b)]);
    }

    /// A kind not handed over is no kind that went: each is compared with itself alone.
    #[test]
    fn kinds_are_held_apart() {
        let l = index_log_library("kinds", None, 1);
        let a = l.track(0);
        let rev = l.cat.index_rev().unwrap();
        l.cat.file().write_blocking(|cat_tx| l.cat.index_settle(cat_tx, rev, &[("track", &[(a, 1)]), ("record", &[(a + 100, 1)])])).unwrap();
        let before = l.cat.index_rev().unwrap();
        let rev = l.cat.file().write_blocking(|cat_tx| l.cat.index_settle(cat_tx, before, &[("record", &[(a + 100, 2)])])).unwrap();
        assert_eq!(l.cat.index_logged(before, rev).unwrap(), just(&[("record", &[a + 100])]), "and the track's row is no record that left");
    }

    /// Rows read before a write lack it, and a device told the log's rev would never be sent it.
    #[test]
    fn what_was_written_while_the_rows_were_read_comes_again() {
        let l = index_log_library("meanwhile", None, 2);
        let (a, b) = (l.track(0), l.track(1));
        settled(&l, &[(a, 1), (b, 2)]);
        let read_at = l.cat.index_rev().unwrap();
        l.cat.db().execute("UPDATE files SET bitrate = 9 WHERE track = ?1", [b]).unwrap();
        assert_eq!(said(&l, read_at, &[(a, 10), (b, 2)]), read_at, "where the rows were read");
        let logged = l.cat.index_logged(read_at, i64::MAX).unwrap().remove("track").unwrap();
        assert_eq!(logged, [b, a], "both to come, what this logged too");
    }

    #[test]
    fn a_log_past_its_most_goes_from_its_oldest_and_a_device_from_before_starts_again() {
        let l = index_log_library("most", None, 1);
        let a = l.track(0);
        settled(&l, &[(a, 1)]);
        let at = l.cat.index_rev().unwrap();
        {
            let db = l.cat.db();
            let tx = db.unchecked_transaction().unwrap();
            for item in 0..LOG_MOST + 3 {
                log_one(&tx, "artist", item).unwrap();
            }
            tx.commit().unwrap();
        }
        settled(&l, &[(a, 1)]);
        let floor = l.cat.index_floor().unwrap();
        assert!(floor > at, "{floor} over {at}");
        assert_eq!(l.cat.db().query_row("SELECT count(*) FROM index_log", [], |r| r.get::<_, i64>(0)).unwrap(), LOG_MOST);
        assert_eq!(l.cat.index_logged(at, floor).unwrap(), BTreeMap::new(), "nothing is left from before it");
    }

    #[test]
    fn a_folder_parked_is_no_library_until_it_is_back() {
        let l = index_log_library("parked", None, 1);
        let track = l.track(0);
        let root: &Path = &l.roots[0];
        let logged = l.logged_by(|cat| cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![l.roots[1].clone()])).unwrap());
        assert_eq!(logged["library"], [0], "its id for life, and no negative one");
        assert_eq!(logged["track"], [track], "its files went with it");
        let logged = l.logged_by(|cat| cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![root.to_path_buf(), l.roots[1].clone()])).unwrap());
        assert_eq!(logged["library"], [0]);
        assert_eq!(logged["track"], [track]);
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod catalogue_labels_testing {
    use anyhow::Result;
    use rusqlite::Connection;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_catalogue::catalogue_ext::served::AlbumCopy;
    use cratarr_catalogue::catalogue::identity::Listed;
    use cratarr_catalogue::catalogue::identity::RecordFacts;
    use cratarr_domain::identity::fold;

    /// `give_label`: a label of this key and name, born at `born`.
    pub fn give_label(db: &Connection, key: &str, name: &str, born: i64) -> Result<i64> {
        cratarr_discography::discography_catalogue::labels::give_label(db, key, name, born)
    }

    /// `number_labels`: every label with no number given its own.
    pub fn number_labels(db: &Connection) -> Result<usize> {
        cratarr_store::catalogue::labels::number_labels(db)
    }

    /// An album of these tracks, credited and labelled.
    pub fn labelled_album(title: &str, tracks: &[i64], artists: &[&str], artist_ids: &[&str], labels: &[(&str, &str)]) -> AlbumCopy {
        AlbumCopy {
            facts: RecordFacts { release: None, artist: fold(artists[0]), title: fold(title), tracks: tracks.iter().map(|t| Listed::of(&format!("Track {t}"), 200_000)).collect() },
            title: title.into(),
            artist: artists[0].into(),
            tracks: tracks.iter().enumerate().map(|(i, t)| (*t, None, Some(i as u32 + 1))).collect(),
            artists: artists.iter().map(|a| a.to_string()).collect(),
            artist_ids: artist_ids.iter().map(|a| a.to_string()).collect(),
            labels: labels.iter().map(|(l, c)| (l.to_string(), c.to_string())).collect(),
            ..Default::default()
        }
    }

    pub fn known_record_of(cat: &Catalogue, track: i64) -> i64 {
        crate::app::app_catalogue::testing::record_of(cat, track).unwrap()
    }
}

#[cfg(test)]
mod catalogue_labels_tests {
    use anyhow::Result;
    use rusqlite::params;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_domain::ids::served as ids;
    use crate::app::app_catalogue::testing::give_label;
    use crate::app::app_catalogue::testing::number_labels;
    use cratarr_discography::discography_catalogue::testing::numbered;
    use cratarr_catalogue::catalogue_ext::served::AlbumCopy;
    use cratarr_store::catalogue::testing::tracks as with_tracks;
            use cratarr_domain::identity::bare_key;
    use crate::app::app_catalogue::testing::{labelled_album, known_record_of};
    use cratarr_discography::discography_catalogue::labels::apart;
    use crate::app::app_catalogue::AppCatalogue;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueCredits, CatalogueLabels, CatalogueReferences};

    /// The labels an album's files name are its record's, each with its catalogue number, and the label lists its records.
    #[test]
    fn a_labels_records() {
        let cat = with_tracks(3);
        let tide_tables = labelled_album("Tide Tables", &[1, 2], &["Glass Harbour"], &[], &[("Low Tide Records", "LTR-012"), ("Bleep", "")]);
        cat.assign_records(&[tide_tables, labelled_album("Signal", &[3], &["Noor Field"], &[], &[("low tide records", "LTR-020")])]).unwrap();
        let (tide, signal) = (known_record_of(&cat, 1), known_record_of(&cat, 3));
        let low = cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Low Tide Records")).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "LOW TIDE RECORDS")).unwrap(), low, "one name, one label");
        assert_eq!(cat.label(low).unwrap().map(|l| l.name), Some("Low Tide Records".into()));
        assert_eq!(ids::label(low), format!("la-{low}"), "served as its number for life");
        assert_eq!(cat.label_records(low).unwrap(), [(tide, "LTR-012".to_string()), (signal, "LTR-020".to_string())]);
        assert_eq!(cat.label_records(cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Bleep")).unwrap()).unwrap(), [(tide, String::new())]);
        // Retagged: what the files say now.
        cat.assign_records(&[labelled_album("Tide Tables", &[1, 2], &["Glass Harbour"], &[], &[]), labelled_album("Signal", &[3], &["Noor Field"], &[], &[("Low Tide Records", "LTR-020")])]).unwrap();
        assert_eq!(cat.label_records(low).unwrap(), [(signal, "LTR-020".to_string())]);
        assert_eq!(cat.label(9_999).unwrap(), None);
    }

    /// A record's artists in the order its files credit them, the first its album's; each artist's MusicBrainz id a `files`
    /// reference where the files give one for each.
    #[test]
    fn a_records_artists_in_order() {
        let cat = with_tracks(3);
        let (one, two) = ("00000000-0000-4000-8000-000000000201", "00000000-0000-4000-8000-000000000202");
        cat.assign_records(&[
            labelled_album("Together", &[1, 2], &["Noor Field", "Glass Harbour"], &[two, one], &[]),
            labelled_album("Alone", &[3], &["Kite Theory"], &[one, two], &[]),
        ])
        .unwrap();
        let (together, alone) = (known_record_of(&cat, 1), known_record_of(&cat, 3));
        let id = |name: &str| cat.artist_of(name).unwrap().unwrap();
        assert_eq!(cat.record_artists(together).unwrap(), [id("Noor Field"), id("Glass Harbour")]);
        assert_eq!(cat.record_artists(alone).unwrap(), [id("Kite Theory")]);
        let refs = |name: &str| cat.references_of(&ids::artist(id(name))).unwrap().into_iter().map(|(r, row)| (r.value, row.how)).collect::<Vec<_>>();
        assert_eq!(refs("Glass Harbour"), [(one.to_string(), "files".to_string())]);
        assert_eq!(refs("Noor Field"), [(two.to_string(), "files".to_string())]);
        assert!(refs("Kite Theory").is_empty(), "two ids for one artist say nothing of which");
        // The credit turned round: the order follows.
        cat.assign_records(&[labelled_album("Together", &[1, 2], &["Glass Harbour", "Noor Field"], &[], &[]), labelled_album("Alone", &[3], &["Kite Theory"], &[], &[])]).unwrap();
        assert_eq!(cat.record_artists(together).unwrap(), [id("Glass Harbour"), id("Noor Field")]);
    }

    /// A2.4.1: files naming "Warp" and "Warp Records", "Big Dada" and "Big Dada Recordings", "Freestyle Records" and "Freestyle Records
    /// Ltd.", and a label "Records": four labels, Warp, Big Dada, Freestyle and Records, each by its bare name (company words off the
    /// end while one is last, one word kept). Two labels of one bare key holding two Discogs ids stay two (X8), and a name alone finds
    /// neither.
    #[test]
    fn a_label_is_keyed_by_its_bare_name() {
        assert_eq!(bare_key("Warp Records"), "warp");
        assert_eq!(bare_key("Freestyle Records Ltd."), "freestyle");
        assert_eq!(bare_key("Big Dada Recordings"), "big dada");
        assert_eq!(bare_key("Merge Records, Inc."), "merge");
        assert_eq!(bare_key("Limited Edition Records Limited"), "limited edition");
        assert_eq!(bare_key("Records"), "records", "at least one word");
        assert_eq!(bare_key("WARP"), "warp", "case folded as an artist's key");
        let cat = with_tracks(7);
        let names = ["Warp", "Warp Records", "Big Dada", "Big Dada Recordings", "Freestyle Records", "Freestyle Records Ltd.", "Records"];
        let albums: Vec<AlbumCopy> = names.iter().enumerate().map(|(i, l)| labelled_album(&format!("Album {i}"), &[i as i64 + 1], &["Glass Harbour"], &[], &[(l, "")])).collect();
        cat.assign_records(&albums).unwrap();
        let kept: Vec<String> = {
            let db = cat.db();
            let mut st = db.prepare("SELECT name FROM labels ORDER BY id").unwrap();
            st.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
        };
        assert_eq!(kept, ["Big Dada", "Freestyle Records", "Records", "Warp"], "four labels, each first named as its files first name it");
        let warp = cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Warp Records")).unwrap();
        assert_eq!(cat.label_records(warp).unwrap().len(), 2, "Warp's two records on one label");
        // Two of one bare key with two Discogs ids: two, and a name alone finds neither.
        let other = {
            let db = cat.db();
            give_label(&db, &bare_key("Warp Recordings"), "Warp Recordings", 1).unwrap()
        };
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::label(warp), &Ref::new("discogs", "label", "23528"), "link")).unwrap());
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::label(other), &Ref::new("discogs", "label", "777"), "link")).unwrap());
        assert_eq!(cat.labels_shown(&[(None, "Warp".into())]).unwrap(), [None], "a name two labels share names neither (X8)");
    }

    /// A2.4.2: a files' label value naming two labels is two ("," ";" "/"); a part that is a company word alone belongs to the one
    /// before it; never split at "&".
    #[test]
    fn a_files_label_value_is_split_into_its_labels() {
        assert_eq!(apart("Warp Records,Beat Records"), ["Warp Records", "Beat Records"]);
        assert_eq!(apart("Warp; Beat"), ["Warp", "Beat"]);
        assert_eq!(apart("Warp / Beat"), ["Warp", "Beat"]);
        assert_eq!(apart("Merge Records, Inc."), ["Merge Records"]);
        assert_eq!(apart("Simon & Schuster Audio"), ["Simon & Schuster Audio"]);
        let cat = with_tracks(2);
        cat.assign_records(&[labelled_album("Tide Tables", &[1, 2], &["Glass Harbour"], &[], &[("Warp Records,Beat Records", "WARP-1")])]).unwrap();
        let record = known_record_of(&cat, 1);
        let mut tied: Vec<(String, String)> = cat.record_labels(record).unwrap().into_iter().map(|(l, catno)| (l.name, catno)).collect();
        tied.sort();
        assert_eq!(tied, [("Beat Records".to_string(), "WARP-1".to_string()), ("Warp Records".to_string(), "WARP-1".to_string())], "two labels, each with the catalogue number");
    }

    /// SCENARIOS-DC3 LBL.5 (OQ-DC3-3 (a), T-DC3-30): two labels of one bare name. Kept from before the numbers (0.17's labels: `la-302`
    /// "Ninja Tune" of the files and `la-303` "Ninja Tune" made by Discogs' reference `dc:L2`), the step numbers them once, in id order:
    /// 1 and 2, each said to have a namesake; a lone label gets 1 and no namesake. A label of that bare key made later (a namesake-marked
    /// Discogs label, which joins none by its name: L4) takes the next number, 3. As today: the files' name ties the first label of its
    /// bare key (L1); a name alone opens neither (L3). Run again, the numbering gives nothing; a label keeps its number for life. Never
    /// `la-303` tied by a name; the two joined by their name; a number given twice. Red first: labels have no numbers.
    #[test]
    fn same_name_labels_are_numbered_once_for_life() {
        let cat = with_tracks(2);
        let (ninja, ninja_two, warp) = {
            let db = cat.db();
            for name in ["Ninja Tune", "Ninja Tune", "Warp"] {
                db.execute("INSERT INTO labels (born, name, key) VALUES (1, ?1, ?2)", params![name, bare_key(name)]).unwrap();
            }
            db.execute("DELETE FROM label_numbers", []).unwrap();
            db.execute("DELETE FROM label_numbers_given", []).unwrap();
            let ids: Vec<i64> = db.prepare("SELECT id FROM labels ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
            (ids[0], ids[1], ids[2])
        };
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::label(ninja_two), &Ref::new("discogs", "label", "2"), "link")).unwrap());
        assert_eq!(number_labels(&cat.db()).unwrap(), 3, "the step: the labels from before the numbers");
        assert_eq!(number_labels(&cat.db()).unwrap(), 0, "once");
        assert_eq!(numbered(&cat, ninja), ("Ninja Tune".to_string(), Some(1), true));
        assert_eq!(numbered(&cat, ninja_two), ("Ninja Tune".to_string(), Some(2), true), "in id order");
        assert_eq!(numbered(&cat, warp), ("Warp".to_string(), Some(1), false), "a lone label: no namesake");
        // L1: a new record whose files say "Ninja Tune" ties the first of its bare key.
        cat.assign_records(&[labelled_album("Ninja Album", &[1, 2], &["Glass Harbour"], &[], &[("Ninja Tune", "ZEN-1")])]).unwrap();
        assert_eq!(cat.record_labels(known_record_of(&cat, 1)).unwrap().into_iter().map(|(l, _)| l.id).collect::<Vec<_>>(), [ninja], "the files' name: the first of its bare key");
        // L3: a name alone opens neither.
        assert_eq!(cat.labels_shown(&[(None, "Ninja Tune".into())]).unwrap(), [None]);
        // L4: a namesake-marked Discogs label joins none by its name: one of its own, the next number.
        let marked = cat.file().write_blocking(|cat_tx| cat.open_label(cat_tx, &Ref::new("discogs", "label", "3"), "Ninja Tune", false)).unwrap();
        assert!(![ninja, ninja_two].contains(&marked), "joined none by its name");
        assert_eq!(numbered(&cat, marked), ("Ninja Tune".to_string(), Some(3), true), "the next number");
        assert_eq!(numbered(&cat, ninja), ("Ninja Tune".to_string(), Some(1), true), "kept for life");
        let given: i64 = cat.db().query_row("SELECT count(*) FROM label_numbers WHERE key = ?1", [bare_key("Ninja Tune")], |r| r.get(0)).unwrap();
        let distinct: i64 = cat.db().query_row("SELECT count(DISTINCT number) FROM label_numbers WHERE key = ?1", [bare_key("Ninja Tune")], |r| r.get(0)).unwrap();
        assert_eq!((given, distinct), (3, 3), "no number given twice");
    }
}

/// Test helpers, for this module's tests and those moved up to the crates above (SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod catalogue_testing {
    use std::collections::BTreeMap;
    use cratarr_store::files::READ;
    use super::super::*;
    use anyhow::Result;
    use rusqlite::params;
    use std::sync::Arc;
    use std::path::PathBuf;
    use cratarr_catalogue::catalogue_ext::served::AlbumCopy;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_catalogue::catalogue::testing::files_read;
    use cratarr_store::catalogue::testing::fresh_roots;
    use cratarr_catalogue::catalogue_ext::{CatalogueChanges, CatalogueFolders, CatalogueScan, CatalogueTracks, CatalogueCrateFacts, CatalogueServedRows};
    use crate::app::app_catalogue::AppCatalogue;
    use cratarr_analyses::analyses_catalogue::AnalysesCatalogue;
    use cratarr_catalogue::catalogue_in_use::CatalogueInUse;

    /// Two folders on the disk, the first with `files` files of one album in it, read and identified, each on its record.
    pub struct IndexLogLibrary {
        pub roots: [PathBuf; 2],
        pub cat: Catalogue,
    }

    impl Drop for IndexLogLibrary {
        fn drop(&mut self) {
            self.roots.iter().for_each(|r| {
                std::fs::remove_dir_all(r).ok();
            });
        }
    }

    impl IndexLogLibrary {
        /// The album its first folder holds, as a build hands it over.
        pub fn album(&self) -> AlbumCopy {
            let db = self.cat.db();
            let mut st = db.prepare("SELECT track, rel, duration_ms FROM files WHERE folder = 0 ORDER BY rel").unwrap();
            let rows: Vec<(i64, String, i64)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect();
            let listed: Vec<(i64, &str, i64)> = rows.iter().map(|(t, rel, ms)| (*t, rel.as_str(), *ms)).collect();
            AlbumCopy { files: rows.iter().map(|(_, rel, _)| (0, rel.clone())).collect(), ..copy(None, "A", "B", &listed) }
        }

        pub fn track(&self, n: usize) -> i64 {
            self.cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), &format!("A/{n:02}.flac")).unwrap()
        }

        pub fn record(&self, n: usize) -> i64 {
            let track = self.track(n);
            self.cat.db().query_row("SELECT record FROM tracks WHERE id = ?1", [track], |r| r.get(0)).unwrap()
        }

        /// What `f` logged, by kind.
        pub fn logged_by(&self, f: impl FnOnce(&Catalogue)) -> BTreeMap<String, Vec<i64>> {
            let before = self.cat.index_rev().unwrap();
            f(&self.cat);
            self.cat.index_logged(before, i64::MAX).unwrap()
        }
    }

    /// One album of `tracks`, each given a title and length by its id.
    pub fn album(title: &str, tracks: &[i64]) -> AlbumCopy {
        let names: Vec<String> = tracks.iter().map(|t| format!("Track {t}")).collect();
        let list: Vec<(i64, &str, i64)> = tracks.iter().zip(&names).map(|(t, n)| (*t, n.as_str(), 200_000)).collect();
        copy(None, "A", title, &list)
    }

    /// A catalogue of `folders`, its files walked, with a stand-in server for the test to hold; nothing builds its facts (OWN-1:
    /// app's `testing::watched_at_once` does).
    pub fn catalogue_walked(folders: Vec<PathBuf>) -> (Catalogue, Arc<dyn cratarr_index::serve::view::ServeView>) {
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, folders).unwrap();
        let server = cratarr_index::serve::view::StandInForTests::server();
        cat.walk_all();
        (cat, server)
    }

    pub fn copy(release: Option<&str>, artist: &str, title: &str, tracks: &[(i64, &str, i64)]) -> AlbumCopy {
        AlbumCopy {
            facts: identity::RecordFacts {
                release: release.map(str::to_string),
                artist: cratarr_domain::identity::fold(artist),
                title: cratarr_domain::identity::fold(title),
                tracks: tracks.iter().map(|(_, t, ms)| identity::Listed::of(t, *ms)).collect(),
            },
            title: title.to_string(),
            artist: artist.to_string(),
            year: Some(2020),
            tracks: tracks.iter().enumerate().map(|(i, (id, _, _))| (*id, None, Some(i as u32 + 1))).collect(),
            files: Vec::new(),
            ..Default::default()
        }
    }

    /// `cat`'s facts as the catalogue alone reads them now (`Catalogue::facts_read_alone_for_tests`): none built, none watched.
    pub fn facts_as_read(cat: &Catalogue) -> Arc<Vec<cratarr_rules::crates::Facts>> {
        cat.facts_read_alone_for_tests();
        cat.crate_facts_for_request().unwrap()
    }

    /// A file of a track, as `identify` leaves it.
    pub fn file_of_track(cat: &Catalogue, rel: &str, track: i64) {
        cat.db().execute("INSERT INTO files (folder, rel, size, mtime, track, state) VALUES (0, ?1, 1, 1, ?2, ?3)", params![rel, track, READ]).unwrap();
    }

    /// These tracks by name as a folder of the very same release holds them so far.
    pub fn of_the_release(list: &[(i64, &str)]) -> AlbumCopy {
        let tracks: Vec<(i64, &str, i64)> = list.iter().map(|(t, name)| (*t, *name, 200_000)).collect();
        copy(Some("release"), "A", "Three", &tracks)
    }

    pub fn record_of(cat: &Catalogue, track: i64) -> Option<i64> {
        cat.db().query_row("SELECT record FROM tracks WHERE id = ?1", [track], |r| r.get(0)).unwrap()
    }

    /// A catalogue on real folders (MUSIC, IN; IN2 is the second's place in these tests), its files read as a pass reads them.
    pub struct Folders {
        pub roots: Vec<PathBuf>,
        pub cat: Catalogue,
    }

    impl Folders {
        pub fn new(name: &str) -> Self {
            let roots = fresh_roots("wm", name, 2);
            let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, roots.clone()).unwrap();
            Folders { roots, cat }
        }

        /// These files in `folder` (0 or 1), each (path, its tags), read and identified, each 200 s long.
        pub fn add(&self, folder: i64, files: &[(&str, Vec<(&str, &str)>)]) {
            files_read(&self.cat, folder, &self.roots[usize::try_from(folder).unwrap()], files);
        }

        /// Every album as a build reads them now.
        pub fn albums(&self) -> Vec<cratarr_catalogue::catalogue_ext::served::AlbumCopy> {
            let folders: Vec<cratarr_discography::serve::served_library::FolderRows> = self
                .cat
                .folders()
                .iter()
                .map(|(folder, root)| cratarr_discography::serve::served_library::FolderRows { folder, root: root.display().to_string(), rows: self.cat.served_rows(folder).unwrap() })
                .collect();
            cratarr_discography::serve::served_library::album_copies(&folders, &cratarr_store::catalogue::normalise::FolderRules::default())
        }

        /// A record pass over every album.
        pub fn pass(&self) {
            self.cat.assign_records(&self.albums()).unwrap();
        }

        pub fn record_of(&self, folder: i64, rel: &str) -> Option<i64> {
            let track = self.cat.track_of(cratarr_domain::ids::FolderKey::of_row(folder), rel)?;
            self.cat.db().query_row("SELECT record FROM tracks WHERE id = ?1", [track], |r| r.get(0)).ok().flatten()
        }
    }

    impl Drop for Folders {
        fn drop(&mut self) {
            self.roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
        }
    }

    impl Folders {
        /// These files' lengths, as a read gives them.
        pub fn lengths(&self, folder: i64, files: &[(&str, i64)]) {
            for (rel, ms) in files {
                self.cat.db().execute("UPDATE files SET duration_ms = ?3 WHERE folder = ?1 AND rel = ?2", params![folder, rel, ms]).unwrap();
            }
        }

        pub fn records(&self) -> i64 {
            self.cat.db().query_row("SELECT count(*) FROM records", [], |r| r.get(0)).unwrap()
        }
    }

    /// Mumia's second copy, as it arrived from Soulseek: for the tests here and the crates' above, which take tests reading it.
    pub const MUMIA_DIR: &str = "soulseek/Polo & Pan/Mumia (2023) 2";

    /// Deep Harbour's folder, the keys' tests' second record: for the tests here and the crates' above, which take tests
    /// reading it.
    pub const DEEP_HARBOUR: &str = "Commodo & Alfa Mist/Deep Harbour";

    pub const STAMP: &str = "www.electronicfresh.com";

    pub fn index_log_library(name: &str, file: Option<&str>, files: usize) -> IndexLogLibrary {
        let roots: [std::path::PathBuf; 2] = cratarr_store::catalogue::testing::album_roots("index-log", name, files).try_into().unwrap();
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(file.map(|f| roots[1].join(f)).as_deref(), roots.to_vec()).unwrap();
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let held = IndexLogLibrary { cat, roots };
        held.cat.assign_records(&[held.album()]).unwrap();
        held
    }

    /// `a` as a pass after the take lists it: its files where they lay, each on the track it holds now.
    pub fn as_it_stands(cat: &Catalogue, a: &AlbumCopy) -> AlbumCopy {
        let mut now = a.clone();
        for (place, (track, _, _)) in now.files.iter().zip(&mut now.tracks) {
            *track = cat.track_of(cratarr_domain::ids::FolderKey::of_row(place.0), &place.1).unwrap();
        }
        now
    }

    /// `a` with a file of each track in `dir`, as `identify` leaves them.
    pub fn lying_in(cat: &Catalogue, dir: &str, mut a: AlbumCopy) -> AlbumCopy {
        a.files = a.tracks.iter().map(|(t, _, _)| (0, format!("{dir}/{t}.flac"))).collect();
        for ((track, _, _), (_, rel)) in a.tracks.iter().zip(&a.files) {
            file_of_track(cat, rel, *track);
        }
        a
    }

    /// A record of three tracks, on these ids.
    pub fn three(ids: [i64; 3]) -> AlbumCopy {
        copy(None, "A", "Three", &[(ids[0], "One", 200_000), (ids[1], "Two", 200_000), (ids[2], "Three", 200_000)])
    }

    /// Two copies of record `three`, on tracks 1, 2 and 3, the second taken from tracks 4, 5 and 6: the copies, and the record.
    pub fn two_copies(cat: &Catalogue) -> (AlbumCopy, AlbumCopy, i64) {
        let kept = lying_in(cat, "Kept", three([1, 2, 3]));
        cat.assign_records(std::slice::from_ref(&kept)).unwrap();
        let second = lying_in(cat, "Second", three([4, 5, 6]));
        cat.assign_records(&[kept.clone(), second.clone()]).unwrap();
        let second = as_it_stands(cat, &second);
        (kept, second, record_of(cat, 1).unwrap())
    }

    pub const GH1: &str = "6c3a0b22-0000-4000-8000-0000000000a1";

    pub const R1: &str = "00000000-0000-4000-8000-0000000000e1";

    pub const NIGHT_FERRY: &str = "Glass Harbour/Night Ferry (2014)";

    /// "Night Ferry": N1-N10 numbered 1-10, every file ALBUM "Night Ferry", ALBUMARTIST "Glass Harbour" with `gh-1`, DATE 2014, LABEL
    /// "Harbour Tapes", R1. Its record and its files.
    pub fn night_ferry(f: &Folders, folder: i64) -> (i64, Vec<String>) {
        let album = [("album", "Night Ferry"), ("albumartist", "Glass Harbour"), ("musicbrainz_albumartistid", GH1), ("date", "2014"), ("label", "Harbour Tapes"), ("musicbrainz_albumid", R1)];
        let rels: Vec<String> = (1..=10).map(|n| format!("{NIGHT_FERRY}/{n:02} N{n}.flac")).collect();
        for (n, rel) in (1..=10).zip(&rels) {
            let (title, number) = (format!("N{n}"), n.to_string());
            f.add(folder, &[(rel.as_str(), tagged(&album, &[("title", title.as_str()), ("tracknumber", number.as_str())]))]);
        }
        f.lengths(folder, &rels.iter().zip(1..).map(|(rel, n)| (rel.as_str(), 180_000 + n * 7_000)).collect::<Vec<_>>());
        f.pass();
        (f.record_of(folder, &rels[0]).unwrap(), rels)
    }

    pub fn place_of(f: &Folders, folder: i64, rel: &str) -> (Option<u32>, Option<u32>) {
        let track = f.cat.track_of(cratarr_domain::ids::FolderKey::of_row(folder), rel).unwrap();
        f.cat.db().query_row("SELECT disc, number FROM tracks WHERE id = ?1", [track], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
    }

    /// A file of an album as tagged: its own fields over the album's.
    pub fn tagged<'a>(album: &[(&'a str, &'a str)], own: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
        album.iter().chain(own).copied().collect()
    }

    pub fn just(kinds: &[(&str, &[i64])]) -> BTreeMap<String, Vec<i64>> {
        kinds.iter().map(|(k, items)| (k.to_string(), items.to_vec())).collect()
    }

    /// `three` as a copy lacking the tracks after the first `n`, its files those of `a`.
    pub fn the_first(n: usize, a: &AlbumCopy) -> AlbumCopy {
        let names = [(1, "One", 200_000), (2, "Two", 200_000), (3, "Three", 200_000)];
        AlbumCopy { files: a.files[..n].to_vec(), ..copy(None, "A", "Three", &names[..n]) }
    }
}

#[cfg(test)]
mod catalogue_tests {
    use std::collections::BTreeMap;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::atomic::Ordering;
    use anyhow::Result;
    use rusqlite::params;
    use cratarr_store::files::FAILED;
    use cratarr_core::now;
    use cratarr_catalogue::catalogue_ext::folders::Held;
    use cratarr_catalogue::catalogue_ext::identify::Take;
    use cratarr_store::catalogue::*;
    use super::super::*;

        use cratarr_domain::{list_values::Encoding, list_values::Rules};
    use crate::app::app_catalogue::testing::album;
    use crate::app::app_catalogue::testing::catalogue_walked;
    use crate::app::app_catalogue::testing::copy;
    use crate::app::app_catalogue::testing::facts_as_read;
    use crate::app::app_catalogue::testing::file_of_track;
    use cratarr_discography::discography_catalogue::testing::not_had;
    use crate::app::app_catalogue::testing::of_the_release;
    use cratarr_catalogue::catalogue::testing::one_track_twice;
    use crate::app::app_catalogue::testing::record_of;
    use cratarr_store::catalogue::testing::tracks;
    use crate::app::app_catalogue::testing::{as_it_stands, lying_in, three, two_copies};
    use crate::app::app_catalogue::testing::the_first;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_store::catalogue::testing::GONE_KEEP_SECS;
    use cratarr_store::catalogue::testing::gone_a_day;
    use cratarr_catalogue::catalogue::testing::identified;
    use cratarr_store::catalogue::testing::music;
    use cratarr_store::catalogue::testing::music_and_incoming;
    use cratarr_store::catalogue::testing::read_as_audio;
    use cratarr_discography::discography_catalogue::testing::records_follow;
    use cratarr_store::catalogue::testing::retired;
    use cratarr_catalogue::catalogue::testing::track_in_first;
    use cratarr_catalogue::catalogue::testing::walked_and_read;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueCredits, CatalogueLabels, CatalogueReferences, CatalogueTracklists, CataloguePlacing, CatalogueRecordRows};
    use crate::app::app_catalogue::AppCatalogue;
    use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueScan, CatalogueLinks, CatalogueFiles, CatalogueProblems, CatalogueMoves, CatalogueTracks};
    use cratarr_requests::app::requests_catalogue::RequestsCatalogue;
    use cratarr_analyses::analyses_catalogue::AnalysesCatalogue;
    use cratarr_playing::app::playing_catalogue::PlayingCatalogue;

    /// 0100: the same tracks are one record, a deluxe edition its own; a track keeps its record, a new one joins.
    #[test]
    fn albums_get_their_records() {
        let cat = cratarr_discography::discography_catalogue::testing::open_with_owed(None, Vec::new()).unwrap();
        for _ in 0..7 {
            cat.db().execute("INSERT INTO tracks (born) VALUES (1)", []).unwrap();
        }
        let record = |t: i64| cat.db().query_row("SELECT record FROM tracks WHERE id = ?1", [t], |r| r.get::<_, Option<i64>>(0)).unwrap();
        assert!(cat.records_unsettled());
        let music = copy(None, "A", "B", &[(1, "One", 200_000), (2, "Two", 180_000)]);
        let own = copy(None, "A", "B", &[(3, "One", 201_000), (4, "Two", 180_000)]);
        let deluxe = copy(None, "A", "B", &[(5, "One", 200_000), (6, "Two", 180_000), (7, "Bonus", 90_000)]);
        assert_eq!(cat.assign_records(&[music.clone(), own.clone(), deluxe.clone()]).unwrap(), 7);
        assert!(!cat.records_unsettled());
        assert_eq!(cat.moved_tracks().unwrap(), HashMap::from([(3, 1), (4, 2)]), "the same tracks: one record, on one set of them");
        assert_ne!(record(1), record(5), "a deluxe edition is its own");
        let first = record(1);
        let (title, year): (String, u32) = cat.db().query_row("SELECT title, year FROM records WHERE id = ?1", [first], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((title.as_str(), year), ("B", 2020));
        let own = copy(None, "A", "B", &[(1, "One", 201_000), (2, "Two", 180_000)]);
        assert_eq!(cat.assign_records(&[music, own, deluxe]).unwrap(), 0, "for life: nothing to give again");
        cat.db().execute("INSERT INTO tracks (born) VALUES (1)", []).unwrap();
        let grown = copy(None, "A", "B", &[(1, "One", 200_000), (2, "Two", 180_000), (8, "Three", 100_000)]);
        assert_eq!(cat.assign_records(&[grown]).unwrap(), 1);
        assert_eq!(record(8), record(1), "a new track joins its album's record");
        let gone = record(5).unwrap();
        cat.db().execute("UPDATE tracks SET retired_at = 5 WHERE record = ?1", [gone]).unwrap();
        cat.assign_records(&[]).unwrap();
        let retired = |r: i64| cat.db().query_row("SELECT retired_at IS NOT NULL FROM records WHERE id = ?1", [r], |x| x.get::<_, bool>(0)).unwrap();
        assert!(retired(gone), "its last track went");
        cat.db().execute("UPDATE tracks SET retired_at = NULL WHERE id = 5", []).unwrap();
        cat.assign_records(&[]).unwrap();
        assert!(!retired(gone), "a track came back");
    }

    fn record_retired(cat: &Catalogue, record: i64) -> bool {
        cat.db().query_row("SELECT retired_at IS NOT NULL FROM records WHERE id = ?1", [record], |r| r.get(0)).unwrap()
    }

    fn records_made(cat: &Catalogue) -> i64 {
        cat.db().query_row("SELECT count(*) FROM records", [], |r| r.get(0)).unwrap()
    }

    /// These tracks retired, as their last files' day passing leaves them.
    fn retire(cat: &Catalogue, ids: &[i64]) {
        for id in ids {
            cat.db().execute("UPDATE tracks SET retired_at = 5 WHERE id = ?1", [id]).unwrap();
        }
    }

    /// These tracks back from retirement, as `identify` leaves them.
    fn come_back(cat: &Catalogue, ids: &[i64]) {
        for id in ids {
            cat.db().execute("UPDATE tracks SET retired_at = NULL, back = 1 WHERE id = ?1", [id]).unwrap();
        }
    }

    /// A file of a best-of takes a retired track's id back by its name. One track of three is no vote: the album is a
    /// record of its own, and neither takes the old record's id, favourites and facts nor brings it back.
    #[test]
    fn one_returned_track_does_not_pull_an_album_into_its_record() {
        let d = music();
        // Another album stays: a folder that walks to nothing keeps its rows.
        std::fs::create_dir_all(d.join("Stays")).unwrap();
        std::fs::write(d.join("Stays/01 Here.mp3"), b"not really an mp3").unwrap();
        let cat = cratarr_discography::discography_catalogue::testing::open_with_owed(None, vec![d.clone()]).unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        identified(&cat);
        let (one, two) = (track_in_first(&cat, "A - B (2020)/01 One.mp3").unwrap(), track_in_first(&cat, "A - B (2020)/02 Two.flac").unwrap());
        let here = track_in_first(&cat, "Stays/01 Here.mp3").unwrap();
        cat.assign_records(&[copy(None, "A", "B", &[(one, "One", 200_000), (two, "Two", 200_000)]), copy(None, "C", "Stays", &[(here, "Here", 200_000)])]).unwrap();
        let old = record_of(&cat, one).unwrap();
        std::fs::remove_dir_all(d.join("A - B (2020)")).unwrap();
        cat.walk_all();
        gone_a_day(&cat);
        identified(&cat);
        cat.assign_records(&[]).unwrap();
        assert!(record_retired(&cat, old));
        std::fs::create_dir_all(d.join("Best Of")).unwrap();
        for name in ["01 One.mp3", "02 Another.mp3", "03 Third.mp3"] {
            std::fs::write(d.join("Best Of").join(name), name).unwrap();
        }
        cat.walk_all();
        read_as_audio(&cat);
        assert_eq!(identified(&cat), (1, 2), "its name and length: the old id");
        assert_eq!(track_in_first(&cat, "Best Of/01 One.mp3"), Some(one));
        let (another, third) = (track_in_first(&cat, "Best Of/02 Another.mp3").unwrap(), track_in_first(&cat, "Best Of/03 Third.mp3").unwrap());
        let best = copy(None, "Various", "Best Of", &[(one, "One", 200_000), (another, "Another", 200_000), (third, "Third", 200_000)]);
        assert_eq!(cat.assign_records(&[best.clone()]).unwrap(), 3);
        let new = record_of(&cat, another).unwrap();
        assert_ne!(new, old, "a record of its own");
        assert_eq!(record_of(&cat, one), Some(new), "the track's only file is in it, so the track moved");
        assert!(record_retired(&cat, old), "its old record stays gone");
        assert!(!cat.records_unsettled());
        assert_eq!(cat.assign_records(&[best]).unwrap(), 0, "settled");
        std::fs::remove_dir_all(&d).ok();
    }

    /// One track alone is the whole of its album, so it holds the vote; but it came back by its name, and a single with that
    /// recording is not the record, gone or still in use.
    #[test]
    fn a_returned_track_alone_in_an_album_is_not_its_record() {
        let cat = tracks(3);
        records_follow(&cat);
        cat.assign_records(&[album("Long", &[1, 2, 3])]).unwrap();
        let old = record_of(&cat, 1).unwrap();
        retire(&cat, &[1, 2, 3]);
        cat.assign_records(&[]).unwrap();
        come_back(&cat, &[1]);
        assert!(cat.records_unsettled(), "held against its album, though it has a record");
        cat.assign_records(&[album("Single", &[1])]).unwrap();
        assert_ne!(record_of(&cat, 1), Some(old));
        assert!(record_retired(&cat, old), "gone, it stays gone");

        let cat = tracks(3);
        records_follow(&cat);
        cat.assign_records(&[album("Long", &[1, 2, 3])]).unwrap();
        let old = record_of(&cat, 1).unwrap();
        retire(&cat, &[3]);
        come_back(&cat, &[3]);
        cat.assign_records(&[album("Long", &[1, 2]), album("Single", &[3])]).unwrap();
        assert_ne!(record_of(&cat, 3), Some(old), "in use, it takes in no album either");
        assert_eq!(record_of(&cat, 1), Some(old));
    }

    /// Beside a track that stayed, a track back from retirement is simply home, even in an album of two.
    #[test]
    fn a_returned_track_in_its_own_album_keeps_its_record() {
        let cat = tracks(2);
        cat.assign_records(&[album("Two", &[1, 2])]).unwrap();
        let old = record_of(&cat, 1);
        retire(&cat, &[2]);
        come_back(&cat, &[2]);
        assert_eq!(cat.assign_records(&[album("Two", &[1, 2])]).unwrap(), 0);
        assert_eq!(record_of(&cat, 2), old);
        assert!(!cat.records_unsettled(), "it counts as any other track now");
    }

    /// A folder moved back after its day, or fetched again: most of a record's tracks together are the record.
    #[test]
    fn most_of_a_record_coming_back_brings_it_back() {
        let cat = tracks(3);
        records_follow(&cat);
        cat.assign_records(&[album("Three", &[1, 2, 3])]).unwrap();
        let old = record_of(&cat, 1).unwrap();
        retire(&cat, &[1, 2, 3]);
        cat.assign_records(&[]).unwrap();
        assert!(record_retired(&cat, old));
        come_back(&cat, &[1, 2]);
        assert_eq!(cat.assign_records(&[album("Three", &[1, 2])]).unwrap(), 0);
        assert_eq!(record_of(&cat, 1), Some(old));
        assert!(!record_retired(&cat, old));
    }

    /// These tracks each with a file, as the albums of a test lie.
    fn on_files(cat: &Catalogue, tracks: std::ops::RangeInclusive<i64>) {
        tracks.for_each(|t| file_of_track(cat, &format!("A/{t}.flac"), t));
    }

    /// Half of an album holding a record is no vote while another album holds it too: the album is held against the others
    /// as a new one is, and its tracks go with it.
    #[test]
    fn half_of_an_album_holding_a_record_is_no_vote() {
        let cat = tracks(5);
        on_files(&cat, 1..=5);
        cat.assign_records(&[album("Half", &[1, 2, 3])]).unwrap();
        let old = record_of(&cat, 1);
        assert_eq!(cat.assign_records(&[album("Half", &[1, 2, 4, 5]), album("Rest", &[3])]).unwrap(), 4);
        assert_ne!(record_of(&cat, 4), old);
        assert_eq!(record_of(&cat, 1), record_of(&cat, 4));
        assert_eq!(record_of(&cat, 3), old, "the other album keeps it");
    }

    /// m5, the owner: three tracks of a record and seven added outside Cratarr in one pass are no majority, but nothing else
    /// holds it, so it stays, ten tracks, with all that names it.
    #[test]
    fn an_album_keeps_its_id_when_most_of_it_came_in_at_once() {
        let cat = tracks(10);
        on_files(&cat, 1..=10);
        cat.assign_records(&[album("Grown", &[1, 2, 3])]).unwrap();
        let (kept, made) = (record_of(&cat, 1), records_made(&cat));
        let grown = album("Grown", &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
        assert_eq!(cat.assign_records(&[grown.clone()]).unwrap(), 7);
        assert!((1..=10).all(|t| record_of(&cat, t) == kept));
        assert_eq!(records_made(&cat), made, "no record born for it");
        assert_eq!(cat.assign_records(&[grown]).unwrap(), 0, "settled");

        // A file of it gone a while holds nothing: what is left of the record is what is here.
        let cat = tracks(11);
        on_files(&cat, 1..=11);
        cat.assign_records(&[album("Grown", &[1, 2, 3, 4])]).unwrap();
        let kept = record_of(&cat, 1);
        cat.db().execute("UPDATE files SET gone_at = 1 WHERE track = 4", []).unwrap();
        cat.assign_records(&[album("Grown", &[1, 2, 3, 5, 6, 7, 8, 9, 10, 11])]).unwrap();
        assert_eq!(record_of(&cat, 11), kept);

        // So does one not read: it is no file here for any list.
        let cat = tracks(11);
        on_files(&cat, 1..=11);
        cat.assign_records(&[album("Grown", &[1, 2, 3, 4])]).unwrap();
        let kept = record_of(&cat, 1);
        cat.db().execute("UPDATE files SET state = ?1 WHERE track = 4", [FAILED]).unwrap();
        cat.assign_records(&[album("Grown", &[1, 2, 3, 5, 6, 7, 8, 9, 10, 11])]).unwrap();
        assert_eq!(record_of(&cat, 11), kept);
    }

    /// Where a record has a file in another album it has somewhere to be, and the majority rule stands.
    #[test]
    fn another_album_holding_the_record_leaves_the_majority_to_stand() {
        let cat = tracks(11);
        on_files(&cat, 1..=11);
        cat.assign_records(&[album("Whole", &[1, 2, 3, 4])]).unwrap();
        let kept = record_of(&cat, 1);
        cat.assign_records(&[album("Grown", &[1, 2, 3, 5, 6, 7, 8, 9, 10, 11]), album("Left", &[4])]).unwrap();
        assert_eq!(record_of(&cat, 4), kept);
        assert_ne!(record_of(&cat, 11), kept);
        assert_eq!(record_of(&cat, 1), record_of(&cat, 11), "its free tracks went with it");
    }

    /// What came back by its name says nothing of where it landed, however little is left of its record.
    #[test]
    fn a_returned_track_is_no_album_that_holds_its_record_alone() {
        let cat = tracks(5);
        records_follow(&cat);
        on_files(&cat, 1..=5);
        cat.assign_records(&[album("Old", &[1, 2])]).unwrap();
        let old = record_of(&cat, 1).unwrap();
        retire(&cat, &[1, 2]);
        cat.db().execute("DELETE FROM files WHERE track = 2", []).unwrap();
        cat.assign_records(&[]).unwrap();
        come_back(&cat, &[1]);
        cat.assign_records(&[album("Best Of", &[1, 3, 4, 5])]).unwrap();
        assert_ne!(record_of(&cat, 3), Some(old));
        assert!(record_retired(&cat, old));
    }

    /// No track of it retired, so nothing else says it went; and left with no tracks and no retirement, it would read as a
    /// record never had, offering Want for what is here under another id.
    #[test]
    fn a_record_whose_tracks_all_moved_away_retires() {
        let cat = tracks(10);
        on_files(&cat, 1..=10);
        cat.assign_records(&[album("Whole", &[1, 2, 3, 4])]).unwrap();
        let old = record_of(&cat, 1).unwrap();
        cat.assign_records(&[album("One", &[1, 2, 5, 6, 7]), album("Two", &[3, 4, 8, 9, 10])]).unwrap();
        let new = record_of(&cat, 1).unwrap();
        assert_ne!(new, old);
        assert!(record_retired(&cat, old), "born anew: the tracks left it");
        assert!(!record_retired(&cat, new));
        let title: String = cat.db().query_row("SELECT title FROM records WHERE id = ?1", [old], |r| r.get(0)).unwrap();
        assert_eq!(title, "Whole", "it keeps what it was");

        let cat = tracks(4);
        cat.assign_records(&[album("Lone", &[1]), album("Big", &[2, 3, 4])]).unwrap();
        let (lone, big) = (record_of(&cat, 1).unwrap(), record_of(&cat, 2).unwrap());
        cat.assign_records(&[album("Big", &[2, 3, 4, 1])]).unwrap();
        assert_eq!(record_of(&cat, 1), Some(big));
        assert!(record_retired(&cat, lone), "its one track went to a record already there");
    }

    /// What an album's files name at MusicBrainz is their record's `files` reference (C43b), as its copy's files say (R8). One
    /// release's files on two records (G1, a bonus track): the older keeps the release, the newer its group, until a certain
    /// match or a hand says otherwise.
    #[test]
    fn a_files_release_is_a_files_reference() {
        let cat = tracks(6);
        let (release, group) = ("00000000-0000-4000-8000-000000000001", "00000000-0000-4000-8000-000000000101");
        let tagged = |title: &str, ids: &[i64], release: &str| {
            let a = album(title, ids);
            cratarr_catalogue::catalogue_ext::served::AlbumCopy { facts: identity::RecordFacts { release: Some(release.into()), ..a.facts.clone() }, group: Some(group.into()), ..a }
        };
        let refs = |record: i64| -> Vec<(String, String, String)> {
            cat.references_of(&cratarr_domain::ids::served::record(record)).unwrap().into_iter().map(|(r, row)| (r.kind, r.value, row.how)).collect()
        };
        let by_files = |kind: &str, value: &str| (kind.to_string(), value.to_string(), "files".to_string());
        cat.assign_records(&[tagged("Tide Tables", &[1, 2], release)]).unwrap();
        let first = record_of(&cat, 1).unwrap();
        assert_eq!(refs(first), [by_files("release", release), by_files("release-group", group)]);
        let (bonus, junk) = (tagged("Tide Tables", &[3, 4, 5], release), cratarr_catalogue::catalogue_ext::served::AlbumCopy { group: None, ..tagged("Junk", &[6], "not a release") });
        cat.assign_records(&[tagged("Tide Tables", &[1, 2], release), bonus, junk]).unwrap();
        let (second, third) = (record_of(&cat, 3).unwrap(), record_of(&cat, 6).unwrap());
        assert_ne!(first, second, "a bonus track: two records");
        assert_eq!(refs(first), [by_files("release", release), by_files("release-group", group)]);
        assert_eq!(refs(second), [by_files("release-group", group)], "the older keeps the release");
        assert!(refs(third).is_empty(), "a tag that is no MusicBrainz id names nothing");
    }

    /// A copy of `title` over `ids` whose files name `release`, ranked `rank`.
    fn naming(title: &str, ids: &[i64], release: &str, rank: u8) -> cratarr_catalogue::catalogue_ext::served::AlbumCopy {
        let a = album(title, ids);
        cratarr_catalogue::catalogue_ext::served::AlbumCopy { facts: identity::RecordFacts { release: Some(release.into()), ..a.facts.clone() }, rank, ..a }
    }

    /// R8 (N7): a retag that lets go of a release takes the MusicBrainz list read for it, and the count is worked out again
    /// from what is left; a count chosen by hand from that list keeps it.
    #[test]
    fn a_retag_drops_the_old_releases_list_and_count() {
        let cat = tracks(4);
        let mbid = |n: u32| format!("00000000-0000-4000-8000-{n:012}");
        cat.assign_records(&[naming("Tide Tables", &[1, 2], &mbid(1), 0), naming("Two Rooms", &[3, 4], &mbid(3), 0)]).unwrap();
        let (worked, chosen) = (record_of(&cat, 1).unwrap(), record_of(&cat, 3).unwrap());
        for (record, ids, by_hand) in [(worked, [1, 2], false), (chosen, [3, 4], true)] {
            let list: Vec<cratarr_domain::facts::RefTrack> = ids.iter().zip(1..).map(|(t, position)| cratarr_domain::facts::RefTrack { side: None, disc: 1, position, title: format!("Track {t}"), length_ms: Some(200_000), recording: None }).collect();
            cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, record, "musicbrainz", &list)).unwrap();
            cat.file().write_blocking(|cat_tx| cat.set_counting(cat_tx, record, Some("musicbrainz"), by_hand)).unwrap();
        }
        cat.keep_files_names(&[naming("Tide Tables", &[1, 2], &mbid(2), 0), naming("Two Rooms", &[3, 4], &mbid(4), 0)]).unwrap();
        let state = |record: i64| (cat.reference_tracks(record).unwrap().len(), cat.record(record).unwrap().unwrap().counting);
        assert_eq!(state(worked), (0, None), "the old release's list gone, and its count");
        assert_eq!(state(chosen), (1, Some("musicbrainz".to_string())), "chosen by hand: kept");
        assert_eq!(cat.references_of(&cratarr_domain::ids::served::record(worked)).unwrap().into_iter().map(|(r, _)| r.value).collect::<Vec<_>>(), [mbid(2)]);
    }

    /// R8 (N9): a record's `files` release is what its first-ranked copy names (CR18): Music's over an Incoming copy of its
    /// tracks naming another, at a build with every record settled, wherever each comes in the list.
    #[test]
    fn the_main_librarys_copy_names_the_records_release() {
        let mbid = |n: u32| format!("00000000-0000-4000-8000-{n:012}");
        for (incoming_first, label) in [(true, "Incoming listed first"), (false, "Music listed first")] {
            let cat = tracks(2);
            let (main, incoming) = (naming("Tide Tables", &[1, 2], &mbid(1), 2), cratarr_catalogue::catalogue_ext::served::AlbumCopy { folder: cratarr_domain::ids::FolderKey::of_row(1), ..naming("Tide Tables", &[1, 2], &mbid(9), 0) });
            cat.assign_records(std::slice::from_ref(&main)).unwrap();
            let record = record_of(&cat, 1).unwrap();
            let albums = if incoming_first { [incoming, main] } else { [main, incoming] };
            cat.keep_files_names(&albums).unwrap();
            assert_eq!(record_of(&cat, 2), Some(record), "{label}: one record");
            let releases: Vec<String> = cat.references_of(&cratarr_domain::ids::served::record(record)).unwrap().into_iter().filter(|(r, _)| r.kind == "release").map(|(r, _)| r.value).collect();
            assert_eq!(releases, [mbid(1)], "{label}");
        }
    }

    /// A copy of `title` lying in `dir` of folder 0, its tracks `ids` named "Track <id>".
    fn arriving(title: &str, ids: &[i64], dir: &str) -> cratarr_catalogue::catalogue_ext::served::AlbumCopy {
        cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: ids.iter().map(|t| (0, format!("{dir}/{t:02}.flac"))).collect(), ..album(title, ids) }
    }

    /// C50: an album that arrives in a folder a fetcher placed for a record not had is that record, whatever it is named: its
    /// tracks given to it; the expectation used up.
    #[test]
    fn a_wanted_record_gets_its_tracks_by_expectation() {
        let cat = tracks(2);
        let wanted = not_had(&cat, "Quiet Lanes", &[]);
        cat.file().write_blocking(|cat_tx| cat.expect_record(cat_tx, cratarr_domain::ids::FolderKey::of_row(0), "Orbit Lane/Quiet Lanes", wanted)).unwrap();
        cat.assign_records(&[arriving("Silent Roads", &[1, 2], "Orbit Lane/Quiet Lanes")]).unwrap();
        assert_eq!((record_of(&cat, 1), record_of(&cat, 2)), (Some(wanted), Some(wanted)));
        assert!(cat.record(wanted).unwrap().unwrap().had);
        assert_eq!(cat.db().query_row("SELECT count(*) FROM expected", [], |r| r.get::<_, i64>(0)).unwrap(), 0, "used up");
    }

    /// R17 (F7): a record not had, credited as a listing named it, goes by its files once an album joins it: the artist they credit
    /// in place of the listing's, and their own row of a label the listing named too; a label they do not name stays (R9).
    #[test]
    fn a_joined_record_is_credited_as_its_files_say() {
        let cat = tracks(2);
        let group = "00000000-0000-4000-8000-000000000107";
        let wanted = not_had(&cat, "Two Rooms", &[("release-group", group)]);
        let (listed, kite, lantern) = (cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "No\u{f6}r Field")).unwrap(), cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Kite Records")).unwrap(), cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Paper Lantern")).unwrap());
        cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'listing')", params![wanted, listed]).unwrap();
        for label in [kite, lantern] {
            cat.db().execute("INSERT INTO record_labels (record, label, catno, how) VALUES (?1, ?2, '', 'listing')", params![wanted, label]).unwrap();
        }
        let arrival = cratarr_catalogue::catalogue_ext::served::AlbumCopy { group: Some(group.into()), artists: vec!["Noor Field".into()], labels: vec![("Kite Records".into(), "KR-7".into())], ..arriving("Two Rooms", &[1, 2], "Noor Field/Two Rooms") };
        cat.assign_records(&[arrival]).unwrap();
        assert_eq!(record_of(&cat, 1), Some(wanted));
        assert_eq!(cat.record_artists(wanted).unwrap(), [cat.artist_of("Noor Field").unwrap().unwrap()]);
        assert_eq!(cat.label_records(kite).unwrap(), [(wanted, "KR-7".to_string())], "the files' row of it in place of the listing's");
        assert_eq!(cat.label_records(lantern).unwrap(), [(wanted, String::new())], "a label the files do not name stays");
    }

    /// R17 (F8): a build without the copy that names the record's release (its library not read this time, its files gone for a
    /// pass) keeps the release, its list and its count: they are let go of only when the first-ranked copy names another release.
    #[test]
    fn a_copy_missing_for_one_build_keeps_the_records_list() {
        let cat = tracks(2);
        let mbid = |n: u32| format!("00000000-0000-4000-8000-{n:012}");
        let (main, incoming) = (naming("Tide Tables", &[1, 2], &mbid(1), 2), cratarr_catalogue::catalogue_ext::served::AlbumCopy { folder: cratarr_domain::ids::FolderKey::of_row(1), ..album("Tide Tables", &[1, 2]) });
        cat.assign_records(&[main, incoming.clone()]).unwrap();
        let record = record_of(&cat, 1).unwrap();
        let list: Vec<cratarr_domain::facts::RefTrack> = [1, 2].iter().zip(1..).map(|(t, position)| cratarr_domain::facts::RefTrack { side: None, disc: 1, position, title: format!("Track {t}"), length_ms: Some(200_000), recording: None }).collect();
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, record, "musicbrainz", &list)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_counting(cat_tx, record, Some("musicbrainz"), false)).unwrap();
        let state = || {
            let refs: Vec<String> = cat.references_of(&cratarr_domain::ids::served::record(record)).unwrap().into_iter().map(|(r, _)| r.value).collect();
            (refs, cat.reference_tracks(record).unwrap().len(), cat.record(record).unwrap().unwrap().counting)
        };
        cat.keep_files_names(&[incoming.clone()]).unwrap();
        // VR10, changed by design: a count worked out is never written (`set_counting(.., false)` writes nothing), so none to keep.
        assert_eq!(state(), (vec![mbid(1)], 1, None), "kept: its release and its list");
        cat.keep_files_names(&[naming("Tide Tables", &[1, 2], &mbid(2), 2), incoming]).unwrap();
        assert_eq!(state(), (vec![mbid(2)], 0, None), "a retag lets them go");
    }

    /// R25 (N6): a record not had that a list counted before its album came (Soulseek's search) works its count out against the
    /// files that came: where the list disagrees, none counts until one is chosen; where it agrees, it still counts.
    #[test]
    fn a_count_given_before_the_album_came_goes_where_the_files_disagree() {
        let cat = tracks(4);
        let list = |ids: &[i64]| -> Vec<cratarr_domain::facts::RefTrack> { ids.iter().zip(1..).map(|(t, position)| cratarr_domain::facts::RefTrack { side: None, disc: 1, position, title: format!("Track {t}"), length_ms: Some(200_000), recording: None }).collect() };
        let (odd_group, fits_group) = ("00000000-0000-4000-8000-000000000180", "00000000-0000-4000-8000-000000000181");
        let (odd, fits) = (not_had(&cat, "Lost Tapes", &[("release-group", odd_group)]), not_had(&cat, "Night Walks", &[("release-group", fits_group)]));
        for (record, ids) in [(odd, &[1, 2, 9][..]), (fits, &[3, 4][..])] {
            cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, record, "musicbrainz", &list(ids))).unwrap();
            cat.file().write_blocking(|cat_tx| cat.set_counting(cat_tx, record, Some("musicbrainz"), false)).unwrap();
        }
        let first = cratarr_catalogue::catalogue_ext::served::AlbumCopy { group: Some(odd_group.into()), ..arriving("Lost Tapes", &[1, 2], "Lost Tapes") };
        let second = cratarr_catalogue::catalogue_ext::served::AlbumCopy { group: Some(fits_group.into()), ..arriving("Night Walks", &[3, 4], "Night Walks") };
        cat.assign_records(&[first, second]).unwrap();
        assert_eq!((record_of(&cat, 1), record_of(&cat, 3)), (Some(odd), Some(fits)));
        // VR10, changed by design: no count is worked out, before the album came or after; the lists stay kept, none chosen.
        assert_eq!(cat.record(odd).unwrap().unwrap().counting, None, "a list of three against two files");
        assert_eq!(cat.record(fits).unwrap().unwrap().counting, None, "a list that agrees counts nothing either");
        assert_eq!(cat.reference_tracks(fits).unwrap().len(), 1, "its list kept");
    }

    /// R28 (N11): a record's names change on a real retag only: a build without the copy that named it (its library parked, an
    /// Incoming copy ranked first meanwhile) leaves them; a retag of that copy shows.
    #[test]
    fn a_copy_missing_for_one_build_keeps_the_records_names() {
        let cat = tracks(2);
        let tracks_of = [(1, "Track 1", 200_000), (2, "Track 2", 200_000)];
        let main = cratarr_catalogue::catalogue_ext::served::AlbumCopy { rank: 2, ..copy(None, "Glass Harbour", "Tide Tables", &tracks_of) };
        cat.assign_records(std::slice::from_ref(&main)).unwrap();
        let record = record_of(&cat, 1).unwrap();
        let title = || cat.record(record).unwrap().unwrap().title;
        assert_eq!(title(), "Tide Tables");
        let incoming = cratarr_catalogue::catalogue_ext::served::AlbumCopy { folder: cratarr_domain::ids::FolderKey::of_row(1), rank: 0, ..copy(None, "Glass Harbour", "Tide Tables (WEB)", &tracks_of) };
        cat.keep_files_names(&[incoming]).unwrap();
        assert_eq!(title(), "Tide Tables", "kept through a build without it");
        cat.keep_files_names(&[cratarr_catalogue::catalogue_ext::served::AlbumCopy { title: "Tide Tables (Remastered)".into(), ..main }]).unwrap();
        assert_eq!(title(), "Tide Tables (Remastered)", "a retag of the copy that counts");
    }

    /// R14 (F6): a had record's title and artist follow its first-ranked copy at each build: a retag shows.
    #[test]
    fn a_records_names_follow_a_retag() {
        let cat = tracks(2);
        cat.assign_records(&[album("Tide Tables", &[1, 2])]).unwrap();
        let record = record_of(&cat, 1).unwrap();
        cat.keep_files_names(&[copy(None, "Glass Harbour", "Tide Tables (Remastered)", &[(1, "Track 1", 200_000), (2, "Track 2", 200_000)])]).unwrap();
        let row = cat.record(record).unwrap().unwrap();
        assert_eq!((row.artist.as_str(), row.title.as_str()), ("Glass Harbour", "Tide Tables (Remastered)"));
    }

    /// C51b (F9): a download placed with its discs in folders of their own (`CD1`, `CD2`) joins the record expected for the
    /// download's folder.
    #[test]
    fn a_multi_disc_download_joins_its_expected_record() {
        let cat = tracks(2);
        let wanted = not_had(&cat, "Quiet Lanes", &[]);
        assert!(cat.file().write_blocking(|cat_tx| cat.expect_record(cat_tx, cratarr_domain::ids::FolderKey::of_row(0), "Orbit Lane/Quiet Lanes (2017)", wanted)).unwrap());
        let discs = cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: vec![(0, "Orbit Lane/Quiet Lanes (2017)/CD1/01.flac".into()), (0, "Orbit Lane/Quiet Lanes (2017)/CD2/01.flac".into())], ..album("Silent Roads", &[1, 2]) };
        cat.assign_records(&[discs]).unwrap();
        assert_eq!((record_of(&cat, 1), record_of(&cat, 2)), (Some(wanted), Some(wanted)));
        assert_eq!(cat.db().query_row("SELECT count(*) FROM expected", [], |r| r.get::<_, i64>(0)).unwrap(), 0, "used up");
    }

    /// C51b (F9): one record is expected in a folder: another's expectation there is refused while the first waits, and the album
    /// that arrives is the first's; the first said again (its last file landed) waits a week from then; one a week unclaimed
    /// waits no more.
    #[test]
    fn two_records_expected_in_one_folder_do_not_swap() {
        let cat = tracks(2);
        let (first, second) = (not_had(&cat, "Quiet Lanes", &[]), not_had(&cat, "Quiet Lanes (Deluxe)", &[]));
        let at = || cat.db().query_row("SELECT at FROM expected", [], |r| r.get::<_, i64>(0)).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.expect_record(cat_tx, cratarr_domain::ids::FolderKey::of_row(0), "Orbit Lane/Quiet Lanes", first)).unwrap());
        assert!(!cat.file().write_blocking(|cat_tx| cat.expect_record(cat_tx, cratarr_domain::ids::FolderKey::of_row(0), "Orbit Lane/Quiet Lanes", second)).unwrap(), "refused");
        cat.db().execute("UPDATE expected SET at = at - 3 * 86400", []).unwrap();
        let before = at();
        assert!(cat.file().write_blocking(|cat_tx| cat.expect_record(cat_tx, cratarr_domain::ids::FolderKey::of_row(0), "/Orbit Lane/Quiet Lanes/", first)).unwrap(), "its own, said again");
        assert!(at() > before);
        cat.assign_records(&[arriving("Silent Roads", &[1, 2], "Orbit Lane/Quiet Lanes")]).unwrap();
        assert_eq!((record_of(&cat, 1), cat.record(second).unwrap().unwrap().had), (Some(first), false));
        assert!(cat.file().write_blocking(|cat_tx| cat.expect_record(cat_tx, cratarr_domain::ids::FolderKey::of_row(0), "Orbit Lane/Undertow", first)).unwrap());
        cat.db().execute("UPDATE expected SET at = 0", []).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.expect_record(cat_tx, cratarr_domain::ids::FolderKey::of_row(0), "Orbit Lane/Undertow", second)).unwrap(), "one a week unclaimed");
    }

    /// C50: an album whose files name a release a record not had holds is that record; one naming its release group too.
    #[test]
    fn a_wanted_record_gets_its_tracks_by_reference() {
        let cat = tracks(4);
        let (release, group) = ("00000000-0000-4000-8000-000000000005", "00000000-0000-4000-8000-000000000105");
        let (by_release, by_group) = (not_had(&cat, "Late Train OST", &[("release", release)]), not_had(&cat, "Lost Tapes", &[("release-group", group)]));
        let first = cratarr_catalogue::catalogue_ext::served::AlbumCopy { facts: identity::RecordFacts { release: Some(release.into()), ..album("Late Train", &[1, 2]).facts }, ..arriving("Late Train", &[1, 2], "Late Train") };
        let second = cratarr_catalogue::catalogue_ext::served::AlbumCopy { group: Some(group.into()), ..arriving("Lost Tapes (Remaster)", &[3, 4], "Lost Tapes") };
        cat.assign_records(&[first, second]).unwrap();
        assert_eq!((record_of(&cat, 1), record_of(&cat, 3)), (Some(by_release), Some(by_group)));
    }

    /// C50: an album named as a record not had, whose kept tracklist agrees with its files, is that record; of the same names
    /// with a list that does not agree, a record of its own.
    #[test]
    fn a_wanted_record_gets_its_tracks_by_tracklist() {
        let cat = tracks(4);
        let list = |titles: &[&str]| -> Vec<cratarr_domain::facts::RefTrack> { titles.iter().zip(1..).map(|(t, position)| cratarr_domain::facts::RefTrack { side: None, disc: 1, position, title: t.to_string(), length_ms: Some(200_000), recording: None }).collect() };
        let agreeing = not_had(&cat, "Tide Tables", &[]);
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, agreeing, "discogs", &list(&["Track 1", "Track 2"]))).unwrap();
        let other = not_had(&cat, "Ferry Lights", &[]);
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, other, "musicbrainz", &list(&["Track 3", "Track 4 (Remastered)"]))).unwrap();
        cat.assign_records(&[arriving("Tide Tables", &[1, 2], "Tide Tables"), arriving("Ferry Lights", &[3, 4], "Ferry Lights")]).unwrap();
        assert_eq!(record_of(&cat, 1), Some(agreeing));
        assert_ne!(record_of(&cat, 3), Some(other), "its list does not agree: a name alone joins nothing");
        assert!(record_of(&cat, 3).is_some());
    }

    /// C50: a retired record is never joined: expected in a folder and holding the release the album names, still the album
    /// that arrives makes a record of its own (under OQ16 the retired record stays its group's record not had).
    #[test]
    fn a_retired_record_is_not_joined() {
        let cat = tracks(2);
        let release = "00000000-0000-4000-8000-000000000006";
        let gone = not_had(&cat, "Partial Shore", &[("release-group", "00000000-0000-4000-8000-000000000106")]);
        cat.db().execute("UPDATE records SET retired_at = 5 WHERE id = ?1", [gone]).unwrap();
        cat.file().write_blocking(|cat_tx| cat.expect_record(cat_tx, cratarr_domain::ids::FolderKey::of_row(0), "Partial Shore", gone)).unwrap();
        let back = cratarr_catalogue::catalogue_ext::served::AlbumCopy { group: Some("00000000-0000-4000-8000-000000000106".into()), facts: identity::RecordFacts { release: Some(release.into()), ..album("Partial Shore", &[1, 2]).facts }, ..arriving("Partial Shore", &[1, 2], "Partial Shore") };
        cat.assign_records(&[back]).unwrap();
        let record = record_of(&cat, 1).unwrap();
        assert_ne!(record, gone);
        assert!(cat.record(gone).unwrap().unwrap().retired_at.is_some(), "still retired");
    }

    /// Only a record tracks left retires for having none: one that never had any is one not had, whatever else a pass moves.
    #[test]
    fn a_record_that_never_had_tracks_is_not_retired() {
        let cat = tracks(4);
        cat.db().execute("INSERT INTO records (born, title) VALUES (1, 'Wanted')", []).unwrap();
        let wanted = cat.db().last_insert_rowid();
        cat.assign_records(&[album("Half", &[1, 2])]).unwrap();
        cat.assign_records(&[album("Half", &[1, 2, 3, 4])]).unwrap();
        assert!(!record_retired(&cat, wanted));
    }

    /// Gone before its last track moved on, a record stays gone from when it went.
    #[test]
    fn a_retired_record_keeps_its_date_when_a_returned_track_moves_on() {
        let cat = tracks(3);
        cat.assign_records(&[album("Single", &[1])]).unwrap();
        let old = record_of(&cat, 1).unwrap();
        retire(&cat, &[1]);
        cat.assign_records(&[]).unwrap();
        cat.db().execute("UPDATE records SET retired_at = 5 WHERE id = ?1", [old]).unwrap();
        come_back(&cat, &[1]);
        cat.assign_records(&[album("Best Of", &[1, 2, 3])]).unwrap();
        assert_ne!(record_of(&cat, 1), Some(old));
        let at: i64 = cat.db().query_row("SELECT retired_at FROM records WHERE id = ?1", [old], |r| r.get(0)).unwrap();
        assert_eq!(at, 5);
    }

    /// RF4 (the review of runs 11 and 12, RB4): a record every track of which moves on to another record's album (the same file rows,
    /// retagged) retires keeping where their files lay, gone when they moved on: what `went_of` reads for it. A record living on
    /// keeps nothing of the kind.
    #[test]
    fn a_record_whose_tracks_moved_on_keeps_where_they_lay() {
        let cat = tracks(5);
        let lying = |title: &str, dir: &str, ids: &[i64]| cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: ids.iter().map(|t| (1, format!("{dir}/{t:02}.flac"))).collect(), folder: cratarr_domain::ids::FolderKey::of_row(1), ..album(title, ids) };
        cat.assign_records(&[lying("First", "First", &[1, 2]), lying("Second", "Second", &[3, 4, 5])]).unwrap();
        let (first, second) = (record_of(&cat, 1).unwrap(), record_of(&cat, 3).unwrap());
        // Retagged: First's files, where they lie, are of Second's album now.
        let mut retagged = lying("Second", "Second", &[3, 4, 5, 1, 2]);
        retagged.files[3..].clone_from_slice(&[(1, "First/01.flac".to_string()), (1, "First/02.flac".to_string())]);
        cat.assign_records(&[retagged]).unwrap();
        assert_eq!((record_of(&cat, 1), record_of(&cat, 2)), (Some(second), Some(second)), "its tracks moved on");
        assert!(record_retired(&cat, first) && !record_retired(&cat, second));
        let at: i64 = cat.db().query_row("SELECT retired_at FROM records WHERE id = ?1", [first], |r| r.get(0)).unwrap();
        let went = cat.went_of(&[first, second]).unwrap();
        assert_eq!(went.get(&first).cloned(), Some(vec![cratarr_discography::discography_catalogue::records::Went { folder: cratarr_domain::ids::FolderKey::of_row(1), came: None, gone: Some(at), trashed: None }]), "where they lay, gone as they moved on");
        assert!(!went.contains_key(&second), "a record living on: nothing kept");
    }

    /// `tracks.record` is for life but for this: a track whose only file went to another record's album.
    #[test]
    fn a_track_moves_when_its_only_file_sits_in_another_records_album() {
        let cat = tracks(6);
        cat.assign_records(&[album("First", &[1, 2, 3]), album("Second", &[4, 5, 6])]).unwrap();
        let (first, second) = (record_of(&cat, 1), record_of(&cat, 4));
        assert_ne!(first, second);
        assert_eq!(cat.assign_records(&[album("First", &[1, 2]), album("Second", &[4, 5, 6, 3])]).unwrap(), 1);
        assert_eq!(record_of(&cat, 3), second);
        let number: i64 = cat.db().query_row("SELECT number FROM tracks WHERE id = 3", [], |r| r.get(0)).unwrap();
        assert_eq!(number, 4, "its place is in that record now");
        assert!(!record_retired(&cat, first.unwrap()), "two tracks are left in it");
    }

    /// A shared track has a copy's file in its own record's album: one file elsewhere does not take it away.
    #[test]
    fn a_track_with_a_file_in_its_own_album_stays_with_its_record() {
        let cat = tracks(6);
        cat.assign_records(&[album("First", &[1, 2, 3]), album("Second", &[4, 5, 6])]).unwrap();
        let first = record_of(&cat, 1);
        file_of_track(&cat, "First/03.flac", 3);
        file_of_track(&cat, "Second/03.flac", 3);
        assert_eq!(cat.assign_records(&[album("First", &[1, 2, 3]), album("Second", &[4, 5, 6, 3])]).unwrap(), 0);
        assert_eq!(record_of(&cat, 3), first);
    }

    /// Shared tracks cannot move, so an album of them with no vote must settle all the same, or a record is born for it at
    /// every build.
    #[test]
    fn an_album_of_shared_tracks_settles_once() {
        let cat = tracks(6);
        cat.assign_records(&[album("First", &[1, 2]), album("Second", &[3, 4])]).unwrap();
        for track in [1, 2, 3, 4] {
            file_of_track(&cat, &format!("Elsewhere/{track}.flac"), track);
            file_of_track(&cat, &format!("Together/{track}.flac"), track);
        }
        let made = records_made(&cat);
        let half_new = album("Half new", &[1, 2, 5, 6]);
        assert_eq!(cat.assign_records(&[half_new.clone()]).unwrap(), 2);
        assert_eq!(records_made(&cat), made + 1);
        assert_eq!(record_of(&cat, 5), record_of(&cat, 6));
        assert_eq!(cat.assign_records(&[half_new]).unwrap(), 0);
        assert_eq!(records_made(&cat), made + 1, "born once");
        assert_eq!(cat.assign_records(&[album("Mixed", &[1, 3])]).unwrap(), 0);
        assert_eq!(records_made(&cat), made + 1, "nothing here to give a record to");
    }

    /// What a few folders' albums settle alone is what their tracks say. Nothing moves there, nothing is born, and a vote
    /// counts as it does in a whole pass.
    #[test]
    fn a_join_gives_only_what_a_vote_says() {
        let cat = tracks(9);
        cat.assign_records(&[album("Grown", &[1, 2]), album("Other", &[3, 4, 5])]).unwrap();
        let made = records_made(&cat);
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.join_records(cat_tx, &[album("Grown", &[1, 2, 6])])).unwrap(), 1);
        assert_eq!(record_of(&cat, 6), record_of(&cat, 1));
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.join_records(cat_tx, &[album("New", &[7, 8])])).unwrap(), 0, "no vote: nothing given");
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.join_records(cat_tx, &[album("Other", &[3, 9, 7, 8])])).unwrap(), 0, "one of four is no vote");
        assert_eq!(record_of(&cat, 9), None);
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.join_records(cat_tx, &[album("Other", &[1, 3, 4, 5])])).unwrap(), 0, "a stray stays for the whole pass");
        assert_ne!(record_of(&cat, 1), record_of(&cat, 3));
        assert_eq!(records_made(&cat), made);
    }

    #[test]
    fn a_second_copy_takes_the_records_tracks() {
        let cat = tracks(6);
        let (kept, second, record) = two_copies(&cat);
        assert_eq!(second.tracks.iter().map(|t| t.0).collect::<Vec<_>>(), [1, 2, 3], "place by place");
        assert_eq!((1..=3).map(|t| cat.files_of(cratarr_domain::ids::TrackId::from_raw(t)).len()).collect::<Vec<_>>(), [2, 2, 2], "each track a file in each copy");
        assert_eq!(cat.moved_tracks().unwrap(), HashMap::from([(4, 1), (5, 2), (6, 3)]));
        assert_eq!(cat.tracks_to_follow().unwrap().len(), 3, "what names them is to follow");
        assert!((4..=6).all(|t| retired(&cat, t) && record_of(&cat, t).is_none()), "gone, its row kept, no track of any record");
        assert_eq!(record_of(&cat, 1), Some(record));
        assert_eq!(records_made(&cat), 1);
        assert!(!cat.records_unsettled());
        assert_eq!(cat.assign_records(&[kept, second]).unwrap(), 0, "settled");
    }

    /// Both new at once: the first album met is the record, and the other takes its tracks, whichever folder it lies in.
    #[test]
    fn two_new_copies_are_one_record_on_one_set_of_tracks() {
        let cat = tracks(6);
        let (a, b) = (lying_in(&cat, "A", three([1, 2, 3])), lying_in(&cat, "B", three([4, 5, 6])));
        cat.assign_records(&[a, b]).unwrap();
        assert_eq!(track_in_first(&cat, "B/5.flac"), Some(2));
        assert_eq!(records_made(&cat), 1);
        assert_eq!(cat.tracks_to_follow().unwrap().len(), 3);
    }

    /// A third copy takes what the second took, and an id two takes old still leads to the track that stands.
    #[test]
    fn a_line_of_takes_ends_at_the_track_that_stands() {
        let cat = tracks(9);
        let (kept, second, _) = two_copies(&cat);
        let third = lying_in(&cat, "Third", three([7, 8, 9]));
        cat.assign_records(&[kept, second, third]).unwrap();
        assert_eq!(track_in_first(&cat, "Third/8.flac"), Some(2));
        let moved = cat.moved_tracks().unwrap();
        assert_eq!((moved[&5], moved[&8]), (2, 2));
        let held = Held::read(&cat.db()).unwrap();
        let mut take = Take::default();
        take.pair(&held, 99, 4, 5);
        take.pair(&held, 99, 5, 6);
        assert_eq!((take.now(4), take.now(5)), (6, 6), "in one pass, read through to the end");
    }

    /// A track that took others can be taken itself, by an older track of the record: `track_moved` holds the end of the line,
    /// so what names an id two takes old finds a track, and it stays marked as what it was.
    #[test]
    fn an_id_taken_twice_leads_to_the_track_that_stands() {
        let cat = tracks(9);
        let kept = lying_in(&cat, "Kept", three([4, 5, 6]));
        cat.assign_records(std::slice::from_ref(&kept)).unwrap();
        let record = record_of(&cat, 4).unwrap();
        let second = lying_in(&cat, "Second", three([7, 8, 9]));
        cat.assign_records(&[kept.clone(), second.clone()]).unwrap();
        let followed = cat.tracks_to_follow().unwrap();
        cat.file().write_blocking(|cat_tx| cat.tracks_followed(cat_tx, &followed)).unwrap();
        cat.db().execute("UPDATE tracks SET record = ?1 WHERE id IN (1, 2, 3)", [record]).unwrap();
        let older = lying_in(&cat, "Older", three([1, 2, 3]));
        cat.assign_records(&[kept, as_it_stands(&cat, &second), older]).unwrap();
        let moved = cat.moved_tracks().unwrap();
        assert_eq!((moved[&4], moved[&7]), (1, 1), "the end of the line, for the id two takes old too");
        assert_eq!(track_in_first(&cat, "Second/7.flac"), Some(1));
        let waiting = cat.tracks_to_follow().unwrap();
        assert!(waiting.contains(&(4, 1)) && !waiting.iter().any(|(old, _)| *old == 7), "what named 7 moved to 4 already, and goes on with 4");
    }

    /// N1: an id that comes back and is taken has what it held. AudioMuse's row moves where the track that stays has none, and
    /// that track's own stands; the built-in source's link names one file a track, and goes.
    #[test]
    fn what_a_taken_track_held_goes_with_it() {
        let cat = tracks(6);
        let row = |track: i64, energy: f64| cratarr_analyses::analyses_catalogue::analyses::AudioMuseRow { track, energy: Some(energy), ..Default::default() };
        cat.file().write_blocking(|cat_tx| cat.replace_audiomuse(cat_tx, &[row(2, 0.2), row(4, 0.4), row(5, 0.5)])).unwrap();
        let link = "INSERT INTO source_ids (source, track_id, library, folder, rel, seen) VALUES (?1, ?2, 'l', 0, ?3, 1)";
        cat.db().execute(link, params!["cratarr", "tr-4", "Second/4.flac"]).unwrap();
        cat.db().execute(link, params!["jf", "j-4", "Second/4.flac"]).unwrap();
        two_copies(&cat);
        assert_eq!(cat.audiomuse_of(cratarr_domain::ids::TrackId::from_raw(1)).and_then(|r| r.energy), Some(0.4), "the track that stays had none");
        assert_eq!(cat.audiomuse_of(cratarr_domain::ids::TrackId::from_raw(2)).and_then(|r| r.energy), Some(0.2), "its own stands");
        assert!(cat.audiomuse_of(cratarr_domain::ids::TrackId::from_raw(4)).is_none() && cat.audiomuse_of(cratarr_domain::ids::TrackId::from_raw(5)).is_none());
        let links: Vec<String> = cat.db().prepare("SELECT track_id FROM source_ids").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(links, ["j-4"], "another server's item is a file, and stands");
    }

    /// A gone or trashed file of the id that goes comes along: back, it must not be a track of its own.
    #[test]
    fn every_file_of_a_taken_track_goes_to_the_track_that_stays() {
        let cat = tracks(6);
        file_of_track(&cat, "Second/old name.flac", 4);
        cat.db().execute("UPDATE files SET gone_at = 1 WHERE rel = 'Second/old name.flac'", []).unwrap();
        two_copies(&cat);
        let held: i64 = cat.db().query_row("SELECT track FROM files WHERE rel = 'Second/old name.flac'", [], |r| r.get(0)).unwrap();
        assert_eq!(held, 1);
    }

    fn two_folders_on_disk(name: &str) -> (PathBuf, PathBuf, Catalogue, i64, i64) {
        let (a, b) = (music(), music());
        let cat = walked_and_read(vec![a.clone(), b.clone()]);
        identified(&cat);
        let rel = "A - B (2020)/01 One.mp3";
        let (stays, goes) = (track_in_first(&cat, rel).unwrap(), cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), rel).unwrap());
        let album = |folder: i64, track: i64| cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: vec![(folder, rel.to_string())], ..copy(None, "A", name, &[(track, "One", 200_000)]) };
        cat.assign_records(&[album(0, stays), album(1, goes)]).unwrap();
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), rel), Some(stays), "taken");
        (a, b, cat, stays, goes)
    }

    /// N2: what fits what the taken id was gets an id of its own. Handed the old one, it would split the record again.
    #[test]
    fn a_taken_id_never_comes_back() {
        let (a, b, cat, stays, goes) = two_folders_on_disk("no-return");
        std::fs::create_dir_all(a.join("Later")).unwrap();
        std::fs::write(a.join("Later/01 One.mp3"), b"its name and its length").unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        identified(&cat);
        let later = track_in_first(&cat, "Later/01 One.mp3").unwrap();
        assert!(later != goes && later != stays, "{later}");
        assert!(retired(&cat, goes), "it stays gone");
        std::fs::remove_dir_all(&a).ok();
        std::fs::remove_dir_all(&b).ok();
    }

    /// CR4: an Undo from before the take names the id that went, by a file's place or a hand-over. Either lands on the
    /// record's track, or the record is two sets of tracks again.
    #[test]
    fn undo_from_before_the_move_keeps_the_record() {
        let (a, b, cat, stays, goes) = two_folders_on_disk("undo");
        let rel = "A - B (2020)/01 One.mp3";
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[((1, rel.to_string()), Some(goes))])).unwrap();
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), rel), Some(stays), "a Replace's Undo");
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[((1, rel.to_string()), None)])).unwrap();
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), rel), None, "letting go still lets go");
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[((1, rel.to_string()), Some(stays))])).unwrap();

        let back = b.join("A - B (2020)/01 Back.mp3");
        std::fs::write(&back, b"the file it was").unwrap();
        cat.file().write_blocking(|cat_tx| cat.hand_over(cat_tx, &back, &b.join(rel), goes)).unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        identified(&cat);
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)/01 Back.mp3"), Some(stays), "a better copy's Undo");
        assert!(retired(&cat, goes), "it stays gone");
        std::fs::remove_dir_all(&a).ok();
        std::fs::remove_dir_all(&b).ok();
    }

    /// A queue, a crate or an export can name an id long after it went: it plays what took it.
    #[test]
    fn a_taken_id_still_stands_for_its_track() {
        let (a, b, cat, stays, goes) = two_folders_on_disk("named");
        let own = cratarr_core::source::CRATARR;
        assert_eq!(cat.track_of_source(own, &cratarr_rules::ids::song(goes)), Some(cratarr_domain::ids::TrackId::from_raw(stays)));
        let files = cat.files_of_sources(&[(own, cratarr_rules::ids::song(goes).as_str())]);
        assert_eq!((files[0].0, files[0].1.len()), (stays, 2), "both copies to choose from");
        std::fs::remove_dir_all(&a).ok();
        std::fs::remove_dir_all(&b).ok();
    }

    /// The followed mark: a stop between the user data's move and the mark goes over it again, and one taken further since
    /// waits for its own turn.
    #[test]
    fn what_was_followed_is_not_followed_again() {
        let cat = tracks(6);
        two_copies(&cat);
        let moved = cat.tracks_to_follow().unwrap();
        assert_eq!(moved.len(), 3);
        cat.file().write_blocking(|cat_tx| cat.tracks_followed(cat_tx, &moved[..1])).unwrap();
        assert_eq!(cat.tracks_to_follow().unwrap().len(), 2);
        cat.file().write_blocking(|cat_tx| cat.tracks_followed(cat_tx, &moved)).unwrap();
        assert!(cat.tracks_to_follow().unwrap().is_empty());
        assert_eq!(cat.moved_tracks().unwrap().len(), 3, "kept for good");
    }

    /// N3: a file replaced outside Cratarr in one copy has a fresh id, and without this the record lists a track more.
    #[test]
    fn a_fresh_file_in_a_copy_takes_its_track() {
        let cat = tracks(7);
        let (kept, second, _) = two_copies(&cat);
        let replaced = second.files[2].1.clone();
        cat.db().execute("UPDATE files SET track = 7 WHERE rel = ?1", [&replaced]).unwrap();
        let now = as_it_stands(&cat, &second);
        assert_eq!(cat.assign_records(&[kept, now]).unwrap(), 1);
        assert_eq!(track_in_first(&cat, &replaced), Some(3));
        assert_eq!(cat.moved_tracks().unwrap()[&7], 3, "the fresh id goes, not the one that has the plays");
        assert!(retired(&cat, 7));
    }

    /// The same where it joined by its album's vote first: both hold the record, and the older id stays.
    #[test]
    fn a_fresh_file_that_joined_the_record_still_takes_its_track() {
        let cat = tracks(7);
        let (kept, second, record) = two_copies(&cat);
        let replaced = second.files[2].1.clone();
        cat.db().execute("UPDATE files SET track = 7 WHERE rel = ?1", [&replaced]).unwrap();
        cat.db().execute("UPDATE tracks SET record = ?1 WHERE id = 7", [record]).unwrap();
        let now = as_it_stands(&cat, &second);
        cat.assign_records(&[now, kept]).unwrap();
        assert_eq!(track_in_first(&cat, &replaced), Some(3), "first on the tie, the fresh file does not win");
        assert_eq!(record_of(&cat, 7), None, "no track of the record now, or it counts as one: a track back would need a vote more");
    }

    /// A fresh file with no number sorts last, so its album is not the same tracks place by place: its name and length say.
    #[test]
    fn a_fresh_file_takes_its_track_whatever_its_place() {
        let cat = tracks(7);
        let (kept, second, _) = two_copies(&cat);
        cat.db().execute("UPDATE files SET track = 7 WHERE rel = ?1", [&second.files[1].1]).unwrap();
        let mut now = copy(None, "A", "Three", &[(1, "One", 200_000), (3, "Three", 200_000), (7, "Two", 200_000)]);
        now.files = vec![second.files[0].clone(), second.files[2].clone(), second.files[1].clone()];
        cat.assign_records(&[kept, now.clone()]).unwrap();
        assert_eq!(track_in_first(&cat, &second.files[1].1), Some(2));
        assert_eq!(track_in_first(&cat, &second.files[0].1), Some(1), "the rest stay: it is still a copy");
    }

    /// A file of another record's track lying in a copy, where its name fits: that track has its own album, and a take would
    /// take its file there along, for good.
    #[test]
    fn a_track_of_another_record_is_not_taken_by_its_name() {
        let cat = tracks(7);
        let (kept, second, _) = two_copies(&cat);
        let other = lying_in(&cat, "Other", album("Other", &[7]));
        cat.assign_records(&[kept.clone(), second.clone(), other.clone()]).unwrap();
        let elsewhere = record_of(&cat, 7);
        cat.db().execute("UPDATE files SET track = 7 WHERE rel = ?1", [&second.files[2].1]).unwrap();
        let now = as_it_stands(&cat, &second);
        cat.assign_records(&[kept, now, other]).unwrap();
        assert!(!cat.moved_tracks().unwrap().contains_key(&7));
        assert_eq!((record_of(&cat, 7), track_in_first(&cat, "Other/7.flac")), (elsewhere, Some(7)));
    }

    /// Two fresh files that fit one track is a guess: neither takes it.
    #[test]
    fn a_fresh_file_that_could_be_two_takes_nothing() {
        let cat = tracks(9);
        let (kept, second, record) = two_copies(&cat);
        cat.db().execute("UPDATE tracks SET record = ?1 WHERE id IN (7, 8)", [record]).unwrap();
        cat.db().execute("UPDATE files SET track = 7 WHERE rel = ?1", [&second.files[1].1]).unwrap();
        cat.db().execute("UPDATE files SET track = 8 WHERE rel = ?1", [&second.files[2].1]).unwrap();
        let mut now = copy(None, "A", "Elsewhere", &[(1, "One", 200_000), (7, "Two", 200_000), (8, "Two", 200_000)]);
        now.files = second.files.clone();
        cat.assign_records(&[kept, now]).unwrap();
        assert!(!cat.moved_tracks().unwrap().contains_key(&7));
    }

    /// Q8, the owner: a track added to one of two copies splits them, as a deluxe edition is its own record, and the copy with
    /// more tracks keeps the record, its id and what points at it. Their tracks are shared by now, so the one that leaves
    /// takes tracks of its own: nothing moves but its files.
    #[test]
    fn a_track_added_to_one_of_two_copies_splits_them() {
        let cat = tracks(7);
        let (_, second, record) = two_copies(&cat);
        let grown = cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: vec![(0, "Kept/1.flac".into()), (0, "Kept/2.flac".into()), (0, "Kept/3.flac".into()), (0, "Kept/7.flac".into())], ..copy(None, "A", "Three", &[(1, "One", 200_000), (2, "Two", 200_000), (3, "Three", 200_000), (7, "Four", 200_000)]) };
        file_of_track(&cat, "Kept/7.flac", 7);
        let moved = cat.moved_tracks().unwrap();
        // Larger or first, the order of the albums says nothing.
        cat.assign_records(&[second.clone(), grown.clone()]).unwrap();
        assert!((1..=3).chain([7]).all(|t| record_of(&cat, t) == Some(record)), "the copy with more tracks keeps the record");
        assert!((1..=3).all(|t| cat.files_of(cratarr_domain::ids::TrackId::from_raw(t)).len() == 1), "and the tracks, on its files alone");
        let left = as_it_stands(&cat, &second);
        let ids: Vec<i64> = left.tracks.iter().map(|t| t.0).collect();
        assert!(ids.iter().all(|t| *t > 7), "tracks of its own: {ids:?}");
        let other = record_of(&cat, ids[0]).unwrap();
        assert_ne!(other, record);
        assert!(ids.iter().all(|t| record_of(&cat, *t) == Some(other)));
        assert_eq!(cat.moved_tracks().unwrap(), moved, "nothing to follow: what points at the record stays");
        let born = |t: i64| cat.db().query_row("SELECT born FROM tracks WHERE id = ?1", [t], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!(born(ids[0]), born(1), "as old as the file: it is no new music");
        assert_eq!(cat.assign_records(&[left, grown]).unwrap(), 0, "settled");
    }

    /// MTC-8: a record two untagged folders were glued into parts once each folder is an album of its own: the folder with more
    /// tracks keeps the record and its id, the other is a record with the next number never used, and every track keeps its
    /// id, so what names a track (plays, hearts, playlist lines) follows it. Red first: as one record's two copies.
    #[test]
    fn a_record_glued_from_two_folders_parts_and_the_larger_keeps_it() {
        let cat = tracks(5);
        let files = |a: &mut cratarr_catalogue::catalogue_ext::served::AlbumCopy, rels: &[&str]| {
            a.files = rels.iter().map(|r| (0, r.to_string())).collect();
        };
        let all = [(1, "Intro", 69_000), (2, "Scene", 200_000), (3, "Danseuses", 218_000), (4, "Voiles", 240_000), (5, "Brouillards", 180_000)];
        let mut glued = copy(None, "[Unknown Artist]", "[Unknown Album]", &all);
        let rels = ["Lagero/01.mp3", "Lagero/02.mp3", "Debussy/CD 1/01.flac", "Debussy/CD 1/02.flac", "Debussy/CD 2/01.flac"];
        files(&mut glued, &rels);
        for (rel, t) in rels.iter().zip(1..) {
            file_of_track(&cat, rel, t);
        }
        cat.assign_records(std::slice::from_ref(&glued)).unwrap();
        let record = record_of(&cat, 1).unwrap();
        assert!((1..=5).all(|t| record_of(&cat, t) == Some(record)), "glued: one record");
        let moved = cat.moved_tracks().unwrap();
        let mut lagero = copy(None, "[Unknown Artist]", "[Unknown Album]", &all[..2]);
        files(&mut lagero, &rels[..2]);
        let mut debussy = copy(None, "[Unknown Artist]", "[Unknown Album]", &all[2..]);
        files(&mut debussy, &rels[2..]);
        cat.assign_records(&[lagero.clone(), debussy.clone()]).unwrap();
        assert!((3..=5).all(|t| record_of(&cat, t) == Some(record)), "the folder with more tracks keeps the record");
        let other = record_of(&cat, 1).unwrap();
        assert!(other > record && record_of(&cat, 2) == Some(other), "the other a record of its own, a number never used");
        assert!((1..=5).all(|t| cat.files_of(cratarr_domain::ids::TrackId::from_raw(t)).len() == 1), "every track on its own file");
        assert_eq!(cat.moved_tracks().unwrap(), moved, "no track moved: each keeps its id");
        assert_eq!(cat.assign_records(&[lagero, debussy]).unwrap(), 0, "settled");
    }

    /// On an equal count the first album keeps it, as built, and only what the other shares with it lets go.
    #[test]
    fn of_two_copies_as_long_the_first_keeps_the_record() {
        let cat = tracks(9);
        let (kept, second, record) = two_copies(&cat);
        cat.db().execute("UPDATE files SET track = 7 WHERE rel = ?1", [&kept.files[2].1]).unwrap();
        cat.db().execute("UPDATE files SET track = 8 WHERE rel = ?1", [&second.files[2].1]).unwrap();
        let mut a = copy(None, "A", "Three", &[(1, "One", 200_000), (2, "Two", 200_000), (7, "Other", 200_000)]);
        a.files = kept.files.clone();
        let mut b = copy(None, "A", "Three", &[(1, "One", 200_000), (2, "Two", 200_000), (8, "Else", 200_000)]);
        b.files = second.files.clone();
        cat.assign_records(&[a, b.clone()]).unwrap();
        assert_eq!(record_of(&cat, 7), Some(record));
        let left = as_it_stands(&cat, &b);
        assert_ne!(left.tracks[0].0, 1);
        assert_eq!(left.tracks[2].0, 8, "its own track stays its own");
        assert_ne!(record_of(&cat, 8), Some(record), "and goes with it");
    }

    /// Where the other copy gained more than it held it has no majority, and something else holds the record, so the rule
    /// stands (m5): the record stays with the copy that is still it, though that is the smaller. This is where Q8 and m5 meet.
    #[test]
    fn a_copy_that_gained_more_than_it_held_leaves_the_record_to_the_other() {
        let cat = tracks(14);
        let (kept, second, record) = two_copies(&cat);
        for t in 7..=14 {
            file_of_track(&cat, &format!("Kept/{t}.flac"), t);
        }
        let list: Vec<(i64, String)> = (7..=14).map(|t| (t, format!("New {t}"))).collect();
        let names = [(1, "One".to_string()), (2, "Two".to_string()), (3, "Three".to_string())];
        let all: Vec<(i64, &str, i64)> = names.iter().chain(&list).map(|(t, n)| (*t, n.as_str(), 200_000)).collect();
        let mut grown = copy(None, "A", "Three", &all);
        grown.files = kept.files.iter().cloned().chain((7..=14).map(|t| (0, format!("Kept/{t}.flac")))).collect();
        cat.assign_records(&[grown.clone(), second.clone()]).unwrap();
        assert!((1..=3).all(|t| record_of(&cat, t) == Some(record)));
        assert_eq!(track_in_first(&cat, &second.files[0].1), Some(1), "the copy that is still the record");
        let now = as_it_stands(&cat, &grown);
        let new = record_of(&cat, 14).unwrap();
        assert_ne!(new, record);
        assert!(now.tracks.iter().all(|(t, _, _)| record_of(&cat, *t) == Some(new)), "all of it, or three files would never be listed");
        assert_eq!(cat.assign_records(&[now, second]).unwrap(), 0, "settled");
    }

    /// A copy leaving a record goes to the record it is the same as, if there is one, without touching what stays.
    #[test]
    fn a_copy_that_leaves_takes_the_tracks_of_the_record_it_is_the_same_as() {
        let cat = tracks(10);
        let (kept, second, record) = two_copies(&cat);
        let grown = cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: kept.files.iter().cloned().chain([(0, "Kept/7.flac".to_string())]).collect(), ..copy(None, "A", "Three", &[(1, "One", 200_000), (2, "Two", 200_000), (3, "Three", 200_000), (7, "Four", 200_000)]) };
        file_of_track(&cat, "Kept/7.flac", 7);
        let other = lying_in(&cat, "Other", copy(Some("r"), "A", "Three", &[(8, "One", 200_000), (9, "Two", 200_000), (10, "Three", 200_000)]));
        cat.assign_records(&[other.clone()]).unwrap();
        let elsewhere = record_of(&cat, 8);
        assert_ne!(elsewhere, Some(record));
        cat.assign_records(&[other, grown, second.clone()]).unwrap();
        assert_eq!(as_it_stands(&cat, &second).tracks.iter().map(|t| t.0).collect::<Vec<_>>(), [8, 9, 10]);
        assert_eq!(cat.files_of(cratarr_domain::ids::TrackId::from_raw(1)).len(), 1);
        assert!(!retired(&cat, 1), "the track that stays with its record is not taken");
    }

    /// A file gone a while is no copy lacking a track: a mount that blinks must not split a record, nor give a copy new ids.
    /// Gone for good a day later, what is left is not the same tracks, and leaves.
    #[test]
    fn a_file_gone_a_while_splits_nothing() {
        let cat = tracks(6);
        let (kept, second, record) = two_copies(&cat);
        let rel = second.files[2].1.clone();
        cat.db().execute("UPDATE files SET gone_at = 1 WHERE rel = ?1", [&rel]).unwrap();
        let lacking = cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: second.files[..2].to_vec(), ..copy(None, "A", "Three", &[(1, "One", 200_000), (2, "Two", 200_000)]) };
        assert_eq!(cat.assign_records(&[kept.clone(), lacking.clone()]).unwrap(), 0);
        assert_eq!(track_in_first(&cat, &second.files[0].1), Some(1));
        cat.db().execute("DELETE FROM files WHERE rel = ?1", [&rel]).unwrap();
        cat.assign_records(&[kept, lacking.clone()]).unwrap();
        let left = as_it_stands(&cat, &lacking);
        assert_ne!(left.tracks[0].0, 1);
        assert_ne!(record_of(&cat, left.tracks[0].0), Some(record));
        assert_eq!(cat.files_of(cratarr_domain::ids::TrackId::from_raw(3)).len(), 1);
    }

    /// A file that cannot be read is no gone file, and nothing reads it again until it changes. A tagger writing as a pass reads,
    /// or a mount dropped during a read, must not split a record: its copy lacks it for now, however long.
    #[test]
    fn a_file_not_read_splits_nothing() {
        let cat = tracks(6);
        let (kept, second, _) = two_copies(&cat);
        cat.db().execute("UPDATE files SET state = ?2 WHERE rel = ?1", params![second.files[2].1, FAILED]).unwrap();
        assert_eq!(cat.assign_records(&[kept, the_first(2, &second)]).unwrap(), 0);
        assert_eq!(track_in_first(&cat, &second.files[0].1), Some(1));
    }

    /// A disc gone whole leaves no file of the album in its folder, so the album's other folder has to say where it lay.
    #[test]
    fn a_disc_gone_a_while_splits_nothing() {
        let cat = tracks(6);
        let kept = lying_in(&cat, "Kept", three([1, 2, 3]));
        cat.assign_records(std::slice::from_ref(&kept)).unwrap();
        let mut second = three([4, 5, 6]);
        second.files = [(4, "Second/CD1/4.flac"), (5, "Second/CD1/5.flac"), (6, "Second/CD2/6.flac")].map(|(t, rel)| {
            file_of_track(&cat, rel, t);
            (0, rel.to_string())
        }).to_vec();
        cat.assign_records(&[kept.clone(), second.clone()]).unwrap();
        cat.db().execute("UPDATE files SET gone_at = 1 WHERE rel = 'Second/CD2/6.flac'", []).unwrap();
        assert_eq!(cat.assign_records(&[kept, the_first(2, &second)]).unwrap(), 0);
        assert_eq!(track_in_first(&cat, "Second/CD1/4.flac"), Some(1));
    }

    /// Each lacks what the other has, for now: that is no reason for one to leave.
    #[test]
    fn two_copies_each_lacking_a_file_for_now_stay_one() {
        let cat = tracks(6);
        let (kept, second, _) = two_copies(&cat);
        for rel in [&kept.files[2].1, &second.files[1].1] {
            cat.db().execute("UPDATE files SET gone_at = 1 WHERE rel = ?1", [rel]).unwrap();
        }
        let names = [(1, "One", 200_000), (3, "Three", 200_000)];
        let other = cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: vec![second.files[0].clone(), second.files[2].clone()], ..copy(None, "A", "Three", &names) };
        assert_eq!(cat.assign_records(&[the_first(2, &kept), other]).unwrap(), 0);
    }

    /// `by_name` is for a file replaced in a copy, and a take cannot be undone. Two discs of one record that part hold no such
    /// file: a title they share is two tracks, whose plays and entries stay on each.
    #[test]
    fn a_retagged_disc_keeps_a_title_it_shares_with_the_other_disc() {
        let cat = tracks(4);
        let names = [(1, "One", 200_000), (2, "Interlude", 60_000), (3, "Three", 200_000), (4, "Interlude", 61_500)];
        let whole = lying_in(&cat, "Box", copy(None, "A", "Box", &names));
        cat.assign_records(std::slice::from_ref(&whole)).unwrap();
        let first = cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: whole.files[..2].to_vec(), ..copy(None, "A", "Box", &names[..2]) };
        let other = cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: whole.files[2..].to_vec(), ..copy(None, "A", "Box", &names[2..]) };
        cat.assign_records(&[first, other]).unwrap();
        assert!(cat.moved_tracks().unwrap().is_empty());
        assert_ne!(record_of(&cat, 1), record_of(&cat, 3), "two albums, as a retag makes them");
    }

    /// `pair`'s own guard, by the way that has none before it: of two albums not the same, a fresh file whose name fits a track of
    /// another record that lies in the other album. The track stays that record's, and the file its own.
    #[test]
    fn a_track_of_another_record_is_not_taken_by_name_between_albums_that_differ() {
        let cat = tracks(9);
        let (kept, second, _) = two_copies(&cat);
        let other = lying_in(&cat, "Other", album("Other", &[7]));
        cat.assign_records(&[kept.clone(), second.clone(), other.clone()]).unwrap();
        let elsewhere = record_of(&cat, 7);
        cat.db().execute("UPDATE files SET track = 7 WHERE rel = ?1", [&kept.files[2].1]).unwrap();
        cat.db().execute("UPDATE files SET track = 9 WHERE rel = ?1", [&second.files[2].1]).unwrap();
        let mut renamed = as_it_stands(&cat, &second);
        renamed.facts.title = cratarr_domain::identity::fold("Another Name");
        cat.assign_records(&[as_it_stands(&cat, &kept), renamed, other]).unwrap();
        assert!(!cat.moved_tracks().unwrap().contains_key(&9));
        assert_eq!(record_of(&cat, 7), elsewhere);
    }

    /// CR19, the owner: a folder arriving file by file joins the record you hold. Each pass sees it short of the record, so it
    /// is a record of its own until its last file, and a young one is held against the others as a new folder is.
    #[test]
    fn a_folder_that_comes_in_over_three_passes_becomes_a_copy() {
        let cat = tracks(6);
        let kept = lying_in(&cat, "Kept", three([1, 2, 3]));
        cat.assign_records(std::slice::from_ref(&kept)).unwrap();
        let record = record_of(&cat, 1);
        let names = [(4, "One", 200_000), (5, "Two", 200_000), (6, "Three", 200_000)];
        let arriving = |n: usize| {
            let mut a = copy(None, "A", "Three", &names[..n]);
            a.files = names[..n].iter().map(|(t, _, _)| (0, format!("Copy/{t}.flac"))).collect();
            a
        };
        for n in 1..=3 {
            file_of_track(&cat, &format!("Copy/{}.flac", n + 3), n as i64 + 3);
            cat.assign_records(&[kept.clone(), arriving(n)]).unwrap();
        }
        assert_eq!(cat.moved_tracks().unwrap(), HashMap::from([(4, 1), (5, 2), (6, 3)]));
        assert_eq!(record_of(&cat, 1), record);
        assert_eq!(cat.assign_records(&[kept, as_it_stands(&cat, &arriving(3))]).unwrap(), 0, "settled");
        let young = cat.db().query_row("SELECT count(*) FROM records WHERE retired_at IS NULL", [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!(young, 1, "the record it was for a while went with its tracks");
    }

    /// Three tracks of the release in `Kept`, on tracks 1, 2 and 3, as the record stands: the copy, and the record.
    fn kept_of_the_release(cat: &Catalogue) -> (cratarr_catalogue::catalogue_ext::served::AlbumCopy, Option<i64>) {
        let kept = lying_in(cat, "Kept", of_the_release(&[(1, "One"), (2, "Two"), (3, "Three")]));
        cat.assign_records(std::slice::from_ref(&kept)).unwrap();
        let record = record_of(cat, 1);
        (kept, record)
    }

    /// One folder of the release as a pass reads it: these files, by name, on the tracks they hold now.
    fn as_read(cat: &Catalogue, dir: &str, names: &[&str]) -> cratarr_catalogue::catalogue_ext::served::AlbumCopy {
        let places: Vec<(i64, String)> = names.iter().map(|name| (0, format!("{dir}/{name}.flac"))).collect();
        let list: Vec<(i64, &str)> = places.iter().zip(names).map(|((folder, rel), name)| (cat.track_of(cratarr_domain::ids::FolderKey::of_row(*folder), rel).unwrap(), *name)).collect();
        cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: places, ..of_the_release(&list) }
    }

    /// The owner, 2026-11-07: a folder of the very same release is the record from its first file, and each file takes the track it
    /// is: the last track first here, which place by place would take the record's first. No record is born for it on the way.
    #[test]
    fn a_folder_of_the_very_same_release_joins_at_its_first_file() {
        let cat = tracks(6);
        let (kept, record) = kept_of_the_release(&cat);
        file_of_track(&cat, "Copy/Three.flac", 6);
        cat.assign_records(&[kept.clone(), as_read(&cat, "Copy", &["Three"])]).unwrap();
        assert_eq!(track_in_first(&cat, "Copy/Three.flac"), Some(3), "the track it is");
        assert_eq!(cat.files_of(cratarr_domain::ids::TrackId::from_raw(1)).len(), 1, "and no track it does not hold");
        assert_eq!(records_made(&cat), 1, "no record of its own");
        file_of_track(&cat, "Copy/One.flac", 4);
        cat.assign_records(&[kept.clone(), as_read(&cat, "Copy", &["One", "Three"])]).unwrap();
        assert_eq!(track_in_first(&cat, "Copy/One.flac"), Some(1));
        file_of_track(&cat, "Copy/Two.flac", 5);
        cat.assign_records(&[kept.clone(), as_read(&cat, "Copy", &["One", "Two", "Three"])]).unwrap();
        assert_eq!(cat.moved_tracks().unwrap(), HashMap::from([(4, 1), (5, 2), (6, 3)]));
        assert_eq!((record_of(&cat, 1), records_made(&cat)), (record, 1));
        assert_eq!(cat.assign_records(&[kept, as_read(&cat, "Copy", &["One", "Two", "Three"])]).unwrap(), 0, "settled");
    }

    /// While it is short it is settled too: nothing moves at the next build, and nothing of it leaves.
    #[test]
    fn a_folder_short_of_its_release_stays_as_it_is_between_files() {
        let cat = tracks(5);
        let (kept, record) = kept_of_the_release(&cat);
        file_of_track(&cat, "Copy/One.flac", 4);
        file_of_track(&cat, "Copy/Two.flac", 5);
        cat.assign_records(&[kept.clone(), as_read(&cat, "Copy", &["One", "Two"])]).unwrap();
        assert_eq!(cat.assign_records(&[kept, as_read(&cat, "Copy", &["One", "Two"])]).unwrap(), 0);
        assert_eq!((track_in_first(&cat, "Copy/Two.flac"), record_of(&cat, 2)), (Some(2), record));
    }

    /// Short of it, the tags no longer say what they did, and what the ids hold together stays together, as with a whole copy.
    #[test]
    fn a_copy_short_of_its_release_stays_whatever_the_tags_say_since() {
        let cat = tracks(4);
        let (kept, _) = kept_of_the_release(&cat);
        file_of_track(&cat, "Copy/One.flac", 4);
        cat.assign_records(&[kept.clone(), as_read(&cat, "Copy", &["One"])]).unwrap();
        let mut retagged = as_read(&cat, "Copy", &["One"]);
        retagged.facts.tracks[0] = identity::Listed::of("Uno", 200_000);
        assert_eq!(cat.assign_records(&[kept, retagged]).unwrap(), 0);
        assert_eq!(track_in_first(&cat, "Copy/One.flac"), Some(1));
    }

    /// Without that very release nothing changes: a folder short of a record is a record of its own until its last file (CR19).
    #[test]
    fn a_folder_with_no_release_or_another_waits_for_its_last_file() {
        for release in [None, Some("another")] {
            let cat = tracks(4);
            let (kept, record) = kept_of_the_release(&cat);
            file_of_track(&cat, "Copy/One.flac", 4);
            let first = cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: vec![(0, "Copy/One.flac".to_string())], ..copy(release, "A", "Three", &[(4, "One", 200_000)]) };
            cat.assign_records(&[kept, first]).unwrap();
            assert!(cat.moved_tracks().unwrap().is_empty(), "{release:?}");
            assert_ne!(record_of(&cat, 4), record, "{release:?}");
        }
    }

    /// A track the record does not list is no track of that release, whatever the folder says: nothing here joins.
    #[test]
    fn a_folder_with_a_track_the_record_does_not_list_stays_out() {
        let cat = tracks(5);
        let (kept, record) = kept_of_the_release(&cat);
        file_of_track(&cat, "Copy/One.flac", 4);
        file_of_track(&cat, "Copy/Bonus.flac", 5);
        let mine = cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: vec![(0, "Copy/One.flac".to_string()), (0, "Copy/Bonus.flac".to_string())], ..of_the_release(&[(4, "One"), (5, "Bonus")]) };
        cat.assign_records(&[kept, mine]).unwrap();
        assert!(cat.moved_tracks().unwrap().is_empty());
        assert_ne!(record_of(&cat, 4), record);
    }

    /// The other way round: the record is short of the folder, a whole copy landing beside a few tracks you hold. It is that record,
    /// and what it brings are tracks of it. Who keeps the record goes by kind still: Music's stays what it was.
    #[test]
    fn a_whole_folder_joins_a_record_short_of_it() {
        let cat = tracks(5);
        let kept = cratarr_catalogue::catalogue_ext::served::AlbumCopy { rank: 2, ..lying_in(&cat, "Kept", of_the_release(&[(1, "One"), (2, "Two")])) };
        cat.assign_records(std::slice::from_ref(&kept)).unwrap();
        cat.db().execute("UPDATE records SET born = born - ?1", [GONE_KEEP_SECS + 1]).unwrap();
        let record = record_of(&cat, 1);
        for (rel, track) in [("Copy/One.flac", 3), ("Copy/Two.flac", 4), ("Copy/Three.flac", 5)] {
            file_of_track(&cat, rel, track);
        }
        cat.assign_records(&[kept.clone(), as_read(&cat, "Copy", &["One", "Two", "Three"])]).unwrap();
        assert_eq!(cat.moved_tracks().unwrap(), HashMap::from([(3, 1), (4, 2)]));
        assert_eq!(record_of(&cat, 5), record, "a track of the record now");
        assert_eq!(cat.assign_records(&[kept, as_read(&cat, "Copy", &["One", "Two", "Three"])]).unwrap(), 0, "settled, the shorter staying");
    }

    /// Q8 stands where it is a copy that grew: a track new to the record parts two whole copies, of one release too, and the one that
    /// left does not come back as a folder short of it.
    #[test]
    fn a_track_new_to_the_record_parts_whole_copies_of_one_release() {
        let cat = tracks(7);
        let (kept, record) = kept_of_the_release(&cat);
        for (rel, track) in [("Copy/One.flac", 4), ("Copy/Two.flac", 5), ("Copy/Three.flac", 6)] {
            file_of_track(&cat, rel, track);
        }
        let second = as_read(&cat, "Copy", &["One", "Two", "Three"]);
        cat.assign_records(&[kept.clone(), second.clone()]).unwrap();
        file_of_track(&cat, "Kept/Four.flac", 7);
        let list = [(1, "One"), (2, "Two"), (3, "Three"), (7, "Four")];
        let grown = cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: [kept.files.clone(), vec![(0, "Kept/Four.flac".to_string())]].concat(), ..of_the_release(&list) };
        cat.assign_records(&[grown.clone(), as_read(&cat, "Copy", &["One", "Two", "Three"])]).unwrap();
        let left = as_read(&cat, "Copy", &["One", "Two", "Three"]);
        assert_eq!(record_of(&cat, 1), record, "the copy with more keeps it");
        assert_eq!(record_of(&cat, 7), record);
        assert_ne!(record_of(&cat, left.tracks[0].0), record, "the other leaves");
        assert_eq!(cat.assign_records(&[grown, left.clone()]).unwrap(), 0, "and stays out");
        assert_ne!(record_of(&cat, left.tracks[0].0), record);
    }

    /// A copy of the release that lost a file for good is short of it, as one arriving is: it stays, and its track stays the record's.
    #[test]
    fn a_copy_of_one_release_that_lost_a_file_for_good_stays_short_of_it() {
        let cat = tracks(6);
        let (kept, record) = kept_of_the_release(&cat);
        for (rel, track) in [("Copy/One.flac", 4), ("Copy/Two.flac", 5), ("Copy/Three.flac", 6)] {
            file_of_track(&cat, rel, track);
        }
        cat.assign_records(&[kept.clone(), as_read(&cat, "Copy", &["One", "Two", "Three"])]).unwrap();
        cat.db().execute("DELETE FROM files WHERE rel = 'Copy/Two.flac'", []).unwrap();
        assert_eq!(cat.assign_records(&[kept, as_read(&cat, "Copy", &["One", "Three"])]).unwrap(), 0);
        assert_eq!((track_in_first(&cat, "Copy/One.flac"), record_of(&cat, 2)), (Some(1), record));
    }

    /// Two folders arriving at once, the release in neither yet: the first met is the record, the other joins it file by file.
    #[test]
    fn two_folders_of_one_release_arriving_at_once_are_one_record() {
        let cat = tracks(3);
        let a = lying_in(&cat, "A", of_the_release(&[(1, "One"), (2, "Two")]));
        let b = lying_in(&cat, "B", of_the_release(&[(3, "Two")]));
        cat.assign_records(&[a, b]).unwrap();
        assert_eq!((track_in_first(&cat, "B/3.flac"), records_made(&cat)), (Some(2), 1));
    }

    /// Gaining more than it held takes a copy past any vote, and it is held against the others as a new folder is. It is no new folder:
    /// the record holds it already, and it grew, so it leaves as Q8 and m5 say, the record staying with the copy that is still it.
    #[test]
    fn a_copy_of_one_release_that_gained_more_than_it_held_still_leaves() {
        let cat = tracks(14);
        let (kept, record) = kept_of_the_release(&cat);
        for (rel, track) in [("Copy/One.flac", 4), ("Copy/Two.flac", 5), ("Copy/Three.flac", 6)] {
            file_of_track(&cat, rel, track);
        }
        cat.assign_records(&[kept.clone(), as_read(&cat, "Copy", &["One", "Two", "Three"])]).unwrap();
        (7..=14).for_each(|t| file_of_track(&cat, &format!("Kept/{t}.flac"), t));
        let names: Vec<String> = (7..=14).map(|t| format!("New {t}")).collect();
        let list: Vec<(i64, &str)> = [(1, "One"), (2, "Two"), (3, "Three")].into_iter().chain((7..=14).zip(names.iter().map(String::as_str))).collect();
        let grown = cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: kept.files.iter().cloned().chain((7..=14).map(|t| (0, format!("Kept/{t}.flac")))).collect(), ..of_the_release(&list) };
        cat.assign_records(&[grown, as_read(&cat, "Copy", &["One", "Two", "Three"])]).unwrap();
        assert_eq!(track_in_first(&cat, "Copy/One.flac"), Some(1), "the copy that is still the record");
        assert_ne!(record_of(&cat, 14), record, "what grew left with what it brought");
    }

    /// A folder held against a copy short of the record would keep tracks of its own for what the other copy has: it goes by the longest.
    #[test]
    fn a_folder_of_one_release_is_held_against_the_longest_copy_of_it() {
        let cat = tracks(6);
        let (kept, _) = kept_of_the_release(&cat);
        file_of_track(&cat, "Short/One.flac", 4);
        cat.assign_records(&[kept.clone(), as_read(&cat, "Short", &["One"])]).unwrap();
        file_of_track(&cat, "Copy/One.flac", 5);
        file_of_track(&cat, "Copy/Two.flac", 6);
        cat.assign_records(&[as_read(&cat, "Short", &["One"]), kept, as_read(&cat, "Copy", &["One", "Two"])]).unwrap();
        assert_eq!((track_in_first(&cat, "Copy/One.flac"), track_in_first(&cat, "Copy/Two.flac")), (Some(1), Some(2)), "each on the record's own");
    }

    /// CR19: only the young. Past a day a record has what names it, and nothing merges two records.
    #[test]
    fn a_record_past_its_first_day_joins_nothing() {
        let cat = tracks(6);
        let kept = lying_in(&cat, "Kept", three([1, 2, 3]));
        cat.assign_records(std::slice::from_ref(&kept)).unwrap();
        let mut older = lying_in(&cat, "Copy", three([4, 5, 6]));
        older.facts.title = cratarr_domain::identity::fold("For Now");
        cat.assign_records(&[kept.clone(), older.clone()]).unwrap();
        let record = record_of(&cat, 4);
        assert_ne!(record, record_of(&cat, 1));
        older.facts.title = cratarr_domain::identity::fold("Three");
        cat.db().execute("UPDATE records SET born = born - ?1", [GONE_KEEP_SECS + 1]).unwrap();
        cat.assign_records(&[kept.clone(), older.clone()]).unwrap();
        assert!(cat.moved_tracks().unwrap().is_empty());
        assert_eq!(record_of(&cat, 4), record);

        cat.db().execute("UPDATE records SET born = ?2 WHERE id = ?1", params![record, now()]).unwrap();
        cat.assign_records(&[kept, older]).unwrap();
        assert_eq!(cat.moved_tracks().unwrap().len(), 3, "the same album on its first day");
    }

    /// CR19: a record with a file of it elsewhere is a record of copies, though that file is gone for now.
    #[test]
    fn a_young_record_with_a_track_shared_joins_nothing() {
        let cat = tracks(6);
        let kept = lying_in(&cat, "Kept", three([1, 2, 3]));
        cat.assign_records(std::slice::from_ref(&kept)).unwrap();
        let mut young = lying_in(&cat, "Copy", three([4, 5, 6]));
        young.facts.title = cratarr_domain::identity::fold("For Now");
        cat.assign_records(&[kept.clone(), young.clone()]).unwrap();
        file_of_track(&cat, "Beside/4.flac", 4);
        cat.db().execute("UPDATE files SET gone_at = 1 WHERE rel = 'Beside/4.flac'", []).unwrap();
        young.facts.title = cratarr_domain::identity::fold("Three");
        let record = record_of(&cat, 1);
        cat.db().execute("UPDATE records SET born = born - ?2 WHERE id = ?1", params![record, GONE_KEEP_SECS + 1]).unwrap();
        cat.assign_records(&[kept, young]).unwrap();
        assert!(cat.moved_tracks().unwrap().is_empty());
    }

    /// CR19: nor is a record with a file in another folder a folder arriving: it is alone in none of them.
    #[test]
    fn a_young_record_in_two_folders_joins_nothing() {
        let cat = tracks(7);
        let kept = lying_in(&cat, "Kept", three([1, 2, 3]));
        cat.assign_records(std::slice::from_ref(&kept)).unwrap();
        let mut young = lying_in(&cat, "Copy", three([4, 5, 6]));
        young.facts.title = cratarr_domain::identity::fold("For Now");
        cat.assign_records(&[kept.clone(), young.clone()]).unwrap();
        let (record, other) = (record_of(&cat, 4), record_of(&cat, 1));
        let beside = lying_in(&cat, "Beside", album("For Now", &[7]));
        cat.db().execute("UPDATE tracks SET record = ?1 WHERE id = 7", [record]).unwrap();
        young.facts.title = cratarr_domain::identity::fold("Three");
        cat.db().execute("UPDATE records SET born = born - ?2 WHERE id = ?1", params![other, GONE_KEEP_SECS + 1]).unwrap();
        cat.assign_records(&[kept, young, beside]).unwrap();
        assert!(cat.moved_tracks().unwrap().is_empty());
    }

    /// CR19 goes by CR18's order: whichever came first, Music's stands.
    #[test]
    fn of_two_young_records_that_are_one_the_first_by_kind_stands() {
        let cat = tracks(6);
        let kept = cratarr_catalogue::catalogue_ext::served::AlbumCopy { rank: 2, ..lying_in(&cat, "Kept", three([1, 2, 3])) };
        let mut waiting = lying_in(&cat, "Copy", three([4, 5, 6]));
        waiting.facts.title = cratarr_domain::identity::fold("For Now");
        cat.assign_records(&[waiting.clone(), kept.clone()]).unwrap();
        let record = record_of(&cat, 1);
        waiting.facts.title = cratarr_domain::identity::fold("Three");
        cat.assign_records(&[waiting, kept]).unwrap();
        assert_eq!(cat.moved_tracks().unwrap(), HashMap::from([(4, 1), (5, 2), (6, 3)]));
        assert_eq!(record_of(&cat, 1), record);
    }

    /// The take goes by every row of a track, gone ones too, and a let-go must as well. Left on the record's track, a file back
    /// from a moment away is a file of the other record, in an album that goes by its own vote and never lists it.
    #[test]
    fn a_file_of_a_copy_that_left_comes_back_to_its_copy() {
        let cat = tracks(7);
        let (kept, second, _) = two_copies(&cat);
        let rel = second.files[2].1.clone();
        cat.db().execute("UPDATE files SET gone_at = 1 WHERE rel = ?1", [&rel]).unwrap();
        file_of_track(&cat, "Kept/7.flac", 7);
        let names = [(1, "One", 200_000), (2, "Two", 200_000), (3, "Three", 200_000), (7, "Four", 200_000)];
        let mut more = copy(None, "A", "Three", &names);
        more.files = [kept.files.clone(), vec![(0, "Kept/7.flac".to_string())]].concat();
        let lacking = the_first(2, &second);
        cat.assign_records(&[more.clone(), lacking.clone()]).unwrap();
        let left = as_it_stands(&cat, &lacking);
        assert_ne!(left.tracks[0].0, 1, "the copy left");

        cat.db().execute("UPDATE files SET gone_at = NULL WHERE rel = ?1", [&rel]).unwrap();
        let back = as_it_stands(&cat, &second);
        assert_ne!(back.tracks[2].0, 3, "on no track of the record it left");
        cat.assign_records(&[more, back.clone()]).unwrap();
        assert_eq!(record_of(&cat, back.tracks[2].0), record_of(&cat, left.tracks[0].0), "in its copy's record");
    }

    /// What stays of two copies' analyses must not hang on a map's order.
    #[test]
    fn of_two_copies_taken_at_once_the_older_id_keeps_its_audiomuse_row() {
        let cat = tracks(9);
        let kept = lying_in(&cat, "Kept", three([1, 2, 3]));
        cat.assign_records(std::slice::from_ref(&kept)).unwrap();
        let (second, third) = (lying_in(&cat, "Second", three([4, 5, 6])), lying_in(&cat, "Third", three([7, 8, 9])));
        cat.db().execute_batch("INSERT INTO audiomuse (track, energy) VALUES (4, 0.4), (7, 0.7);").unwrap();
        cat.assign_records(&[kept, second, third]).unwrap();
        let energy: f64 = cat.db().query_row("SELECT energy FROM audiomuse WHERE track = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(energy, 0.4);
    }

    /// Copies are held together by their ids once taken: a retag or a length fix in one is no reason to split them.
    #[test]
    fn copies_on_one_set_of_tracks_stay_copies_whatever_their_tags_say() {
        let cat = tracks(6);
        let (kept, second, record) = two_copies(&cat);
        let mut fixed = second.clone();
        fixed.facts.tracks[1].duration_ms = 90_000;
        fixed.facts.title = "another name".to_string();
        assert_eq!(cat.assign_records(&[kept, fixed]).unwrap(), 0);
        assert_eq!(track_in_first(&cat, &second.files[0].1), Some(1));
        assert_eq!(record_of(&cat, 1), Some(record));
    }

    #[test]
    fn crate_facts_hold_every_folder_in_use_each_track_by_its_line() {
        let (root, m, inc) = music_and_incoming();
        let (cat, _server) = catalogue_walked(vec![m.clone(), inc.clone()]);
        let facts = facts_as_read(&cat);
        let mut lines: Vec<(i64, &str)> = facts.iter().map(|f| (f.folders[0], f.rel.as_str())).collect();
        lines.sort();
        assert_eq!(lines, [(0, "A/01.mp3"), (1, "../lidarr-music/X/New/01.flac")], "Incoming's climb out of Music");
        // Out of use, a folder's files leave the crates.
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![m.clone()])).unwrap();
        assert_eq!(facts_as_read(&cat).iter().map(|f| f.rel.as_str()).collect::<Vec<_>>(), ["A/01.mp3"]);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_heard_track_reads_to_the_bit_as_the_library_made_it_and_is_one_vector_wherever_it_is_held() {
        let root = music();
        for n in 0..24 {
            std::fs::write(root.join(format!("A - B (2020)/{n:02}.mp3")), "a").unwrap();
        }
        let (cat, _server) = catalogue_walked(vec![root.clone()]);
        let heard = |track: i64| -> Vec<f32> {
            let mut r = cratarr_rules::Rng::seeded(track as u64);
            (0..200).map(|_| r.unit() as f32 - 0.5).collect()
        };
        for n in 0..24 {
            cat.db().execute("INSERT INTO tracks (id, born) VALUES (?1, 5)", [100 + n]).unwrap();
            cat.give_track_for_tests(cratarr_domain::ids::FolderKey::of_row(0), &format!("A - B (2020)/{n:02}.mp3"), 100 + n);
        }
        let rows: Vec<cratarr_analyses::analyses_catalogue::analyses::AudioMuseRow> =
            (100..124).map(|track| cratarr_analyses::analyses_catalogue::analyses::AudioMuseRow { track, embedding: Some(heard(track).iter().flat_map(|x| x.to_le_bytes()).collect()), ..cratarr_analyses::analyses_catalogue::analyses::AudioMuseRow::default() }).collect();
        cat.file().write_blocking(|cat_tx| cat.replace_audiomuse(cat_tx, &rows)).unwrap();
        let facts = facts_as_read(&cat);
        let held: Vec<&cratarr_rules::crates::Facts> = facts.iter().filter(|f| f.sound.is_some()).collect();
        assert_eq!(held.len(), 24);

        // Made so as the catalogue did, then as the library did what it was handed, when it kept a copy.
        let made_so = |v: &[f32]| -> Vec<f32> {
            let len = v.iter().map(|x| x * x).sum::<f32>().sqrt();
            v.iter().map(|x| x / len).collect()
        };
        let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<u32>>();
        for f in &held {
            let once = made_so(&heard(f.track.unwrap()));
            assert_eq!(bits(f.sound.as_ref().unwrap()), bits(&made_so(&once)), "{}", f.rel);
        }
        assert!(held.iter().any(|f| bits(f.sound.as_ref().unwrap()) != bits(&made_so(&heard(f.track.unwrap())))), "once is not twice, or this says nothing");

        let alike = cratarr_rules::crates::Alike::of(&facts, &HashMap::new(), &HashMap::new());
        let songs = facts.iter().map(|f| cratarr_rules::radio::Song { id: cratarr_rules::ids::song(f.track.unwrap_or_default()), ..Default::default() }).collect();
        let index = cratarr_rules::radio::Index::new(songs).with_facts(&facts);
        for (place, f) in facts.iter().enumerate() {
            let Some(sound) = &f.sound else { continue };
            assert!(alike.heard(place) && index.like.sound(place).is_some_and(|held| std::ptr::eq(held, &**sound)), "{}", f.rel);
            // S3.1 a2: the catalogue keeps the Alike's core with the facts, holding the same vector (an account's layer shares
            // the core's whole list, so adds none).
            assert_eq!(std::sync::Arc::strong_count(sound), 4, "{}: the facts, the kept core and the two libraries", f.rel);
        }
        std::fs::remove_dir_all(&root).ok();
    }

    /// GEN.5: a file's four words fields (GENRE, STYLE, MOOD, Grouping) split alike, by the one split, by the rules of the
    /// library that holds it (OQ-GEN-22: its folder's, through the folder rules): MUSIC with GEN.3's rules ("/", ";", ",";
    /// the canon-tags keep list), ARCHIVE with ";" alone.
    #[test]
    fn a_files_four_fields_split_by_its_librarys_rules() {
        let root = music();
        let (m, archive) = (root.join("Music"), root.join("Archive"));
        for dir in [&m, &archive] {
            std::fs::create_dir_all(dir.join("A")).unwrap();
            std::fs::write(dir.join("A/01.flac"), "a").unwrap();
        }
        let (cat, _server) = catalogue_walked(vec![m, archive]);
        for (folder, track) in [(0, 51), (1, 52)] {
            cat.db().execute("INSERT INTO tracks (id, born) VALUES (?1, 5)", params![track]).unwrap();
            cat.give_track_for_tests(cratarr_domain::ids::FolderKey::of_row(folder), "A/01.flac", track);
            cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(folder), "A/01.flac", &[("genre", "Electronic/Deep House"), ("style", "Cut-up/DJ; Abstract"), ("mood", "Techno, & melancholic"), ("grouping", "RnB/Swing")]);
        }
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        let music_rules = Encoding { genre_keep: s(&["Folk, World, & Country", "Funk / Soul"]), ..Encoding::default() };
        let archive_rules = Encoding { genre_separators: s(&[";"]), genre_keep: s(&["RnB/Swing"]), ..Encoding::default() };
        cat.set_folder_rules(FolderRules::new(Rules::default(), BTreeMap::from([(0, music_rules), (1, archive_rules)])));
        let facts = facts_as_read(&cat);
        let of = |track: i64| facts.iter().find(|f| f.track == Some(track)).unwrap();
        // (genres, styles, moods, grouping) as each file's library reads them, before the sort.
        let fields = |track: i64| {
            let f = of(track);
            let read = f.read_words.as_deref().cloned().unwrap_or_default();
            (f.genres.iter().map(|w| w.to_string()).collect::<Vec<_>>(), read.style, read.mood, f.tags.iter().map(|w| w.to_string()).collect::<Vec<_>>())
        };
        let (music_words, archive_words) = (fields(51), fields(52));
        assert_eq!(
            music_words,
            (s(&["Electronic", "Deep House"]), s(&["Turntablism", "Abstract"]), s(&["Techno", "melancholic"]), s(&["R&B", "New Jack Swing"])),
            "MUSIC's file: its four fields by its rules, the \",\" split dropping the \"&\""
        );
        assert_eq!(
            archive_words,
            (s(&["Electronic/Deep House"]), s(&["Turntablism", "Abstract"]), s(&["Techno, & melancholic"]), s(&["R&B", "New Jack Swing"])),
            "ARCHIVE's file: \";\" alone, the owner's exceptions first all the same"
        );
        // Never: "DJ", "Swing" or a leading "&" made in either; a file read by another library's rules.
        for (name, (genres, styles, moods, grouping)) in [("MUSIC", &music_words), ("ARCHIVE", &archive_words)] {
            for w in genres.iter().chain(styles).chain(moods).chain(grouping) {
                assert!(!["DJ", "Swing", "Cut-up", "RnB"].contains(&w.as_str()) && !w.starts_with('&'), "{name}: {w:?}");
            }
        }
        assert!(!archive_words.0.iter().any(|g| g == "Electronic" || g == "Deep House"), "never MUSIC's rules on ARCHIVE's file");
        assert!(!music_words.0.iter().any(|g| g == "Electronic/Deep House"), "never ARCHIVE's rules on MUSIC's file");
        // A change of a library's rules reads its files again at once (GEN.7): ARCHIVE's now "/" too.
        let archive_slash = Encoding { genre_separators: s(&[";", "/"]), ..Encoding::default() };
        cat.set_folder_rules(FolderRules::new(Rules::default(), BTreeMap::from([(0, Encoding::default()), (1, archive_slash)])));
        assert_eq!(facts_as_read(&cat).iter().find(|f| f.track == Some(52)).unwrap().genres, cratarr_rules::crates::word_list(["Electronic", "Deep House"]));
        std::fs::remove_dir_all(&root).ok();
    }

    /// GEN.26: AudioMuse's top five styles of a track, each with its score, lower-cased as `weighted` reads them; the sixth not
    /// kept, no score dropped.
    #[test]
    fn audiomuses_top_five_keep_their_scores() {
        let (root, cat) = one_track_twice();
        let line = "electronic:0.608,chillout:0.561,ambient:0.540,downtempo:0.512,House:0.497,jazz:0.301";
        cat.db().execute("INSERT INTO audiomuse (track, style) VALUES (77, ?1)", [line]).unwrap();
        let facts = facts_as_read(&cat);
        let heard: Vec<(String, i32)> = facts[0].read_words.as_deref().map(|r| r.heard.iter().map(|(n, s)| (n.clone(), (s * 1000.0).round() as i32)).collect()).unwrap_or_default();
        let want = [("electronic", 608), ("chillout", 561), ("ambient", 540), ("downtempo", 512), ("house", 497)];
        assert_eq!(heard, want.map(|(n, s)| (n.to_string(), s)));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_track_in_two_folders_is_one_fact() {
        let (root, cat) = one_track_twice();
        cat.db().execute("INSERT INTO audiomuse (track, energy) VALUES (77, 0.5)", []).unwrap();
        let facts = facts_as_read(&cat);
        assert_eq!(facts.len(), 1);
        let f = &facts[0];
        assert_eq!((f.rel.as_str(), f.lines.as_slice(), f.folders.as_slice()), ("A/01.mp3", ["../own/A/01.mp3".to_string()].as_slice(), [0, 1].as_slice()), "with no library: the first by folder");
        assert_eq!((f.track, f.genres.as_slice(), f.energy), (Some(77), cratarr_rules::crates::word_list(["Dub"]).as_slice(), Some(50.0)), "the facts of the one it is read from");
        // With a library, the row copy's, wherever that lies.
        let row = HashMap::from([(77, Some((1, "A/01.mp3".to_string())))]);
        let read = cratarr_analyses::analyses_catalogue::read_crate_facts(&cat.db(), &cat.folders(), &cat.folder_rules(), &row).unwrap();
        assert_eq!((read.len(), read[0].rel.as_str(), read[0].lines.as_slice(), read[0].folders.as_slice()), (1, "../own/A/01.mp3", ["A/01.mp3".to_string()].as_slice(), [1, 0].as_slice()));
        assert_eq!(read[0].genres, cratarr_rules::crates::word_list(["Jazz"]));
        // A row the catalogue no longer has: the first by folder, never nothing.
        let gone = HashMap::from([(77, Some((1, "Gone/01.mp3".to_string())))]);
        assert_eq!(cratarr_analyses::analyses_catalogue::read_crate_facts(&cat.db(), &cat.folders(), &cat.folder_rules(), &gone).unwrap()[0].rel, "A/01.mp3");
        // Two files of no track are two.
        cat.db().execute("UPDATE files SET track = NULL", []).unwrap();
        assert_eq!(cratarr_analyses::analyses_catalogue::read_crate_facts(&cat.db(), &cat.folders(), &cat.folder_rules(), &HashMap::new()).unwrap().len(), 2);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn two_copies_count_once_in_a_crate() {
        let (root, cat) = one_track_twice();
        let facts = facts_as_read(&cat);
        let membership = HashMap::new();
        let w = cratarr_rules::crates::World { membership: &membership, favourites: None, favourite_albums: None, uses: None, now: 0, fits: None };
        let dub = cratarr_rules::crates::Condition::new("genre", false, cratarr_rules::crates::Value::AnyOf { values: vec!["Dub".into()] });
        assert_eq!(cratarr_rules::crates::select(facts.iter(), &[dub], &w), ["A/01.mp3"]);
        let one: Vec<[&cratarr_rules::crates::Facts; 1]> = facts.iter().map(|f| [f]).collect();
        let items: Vec<&[&cratarr_rules::crates::Facts]> = one.iter().map(|f| f.as_slice()).collect();
        let genre = cratarr_rules::crates::list_axes(&items, &[], None, None, 0).into_iter().find(|a| a.key == "genre").unwrap();
        assert_eq!((genre.values, genre.counts), (vec!["Dub".to_string()], vec![1]));
        std::fs::remove_dir_all(&root).ok();
    }

    /// Decision 0083, as 3a-3 reads it (NAMES.11, CRED.26, F54.4 (3); changed by design): a file's credited artists are its song's in
    /// the library, by the catalogue's ids, main and featured, each once with its one name; never its tags' text cut at "feat." or a
    /// list's parts. Its tags' artists stay its own (a list's profile); a compilation's album artist is no one.
    #[test]
    fn a_files_credits_are_every_artist_it_names_featured_ones_too() {
        let d = music();
        let (cat, _server) = catalogue_walked(vec![d.clone()]);
        let one = "A - B (2020)/01 One.mp3".to_string();
        let db = cat.db();
        let tags = [(0, "artist", "Air feat. Beck"), (1, "albumartist", "Various Artists"), (2, "artists", "Air"), (3, "artists", "Jarvis Cocker")];
        for (n, name, value) in tags {
            db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, ?1, ?2, ?3, ?3, ?4)", params![one, n, name, value]).unwrap();
        }
        drop(db);
        let facts = facts_as_read(&cat);
        let f = facts.iter().find(|f| f.rel == one).unwrap();
        assert_eq!(f.artists, cratarr_rules::crates::word_list(["Air feat. Beck"]), "shown as tagged");
        assert!(f.credits.is_empty() && f.credit_names.is_empty(), "no credit cut from its tags: the library's credits say who");
        let mut made = vec![cratarr_rules::crates::Facts { rel: one.clone(), track: Some(7), ..Default::default() }];
        let credits = HashMap::from([(cratarr_rules::ids::song(7), vec![("ar-1".to_string(), "Air".to_string()), ("ar-2".to_string(), "Beck".to_string()), ("ar-1".to_string(), "Air".to_string())])]);
        crate::app::app_catalogue::with_credits(&mut made, &credits);
        assert_eq!((made[0].credits.clone(), made[0].credit_names.clone()), (cratarr_rules::crates::word_list(["ar-1", "ar-2"]), cratarr_rules::crates::word_list(["Air", "Beck"])), "by id, each once, as the Artist filter offers them");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_files_labels_are_its_label_tags_by_name_or_by_raw_key() {
        // 0.11, quick crates: lofty reads ID3v2 TPUB (and Vorbis PUBLISHER) as the publisher, kept by its raw key alone;
        // Vorbis LABEL as "label". Several in one value are several.
        let d = music();
        let (cat, _server) = catalogue_walked(vec![d.clone()]);
        let (one, two) = ("A - B (2020)/01 One.mp3".to_string(), "A - B (2020)/02 Two.flac".to_string());
        let db = cat.db();
        db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, ?1, 0, 'TPUB', NULL, 'Warp; Bleep')", params![one]).unwrap();
        db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, ?1, 0, 'LABEL', 'label', 'Ninja Tune')", params![two]).unwrap();
        db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, ?1, 1, 'ORGANIZATION', 'label', 'ninja tune')", params![two]).unwrap();
        drop(db);
        let facts = facts_as_read(&cat);
        let labels = |rel: &str| facts.iter().find(|f| f.rel == rel).unwrap().labels.clone();
        assert_eq!(labels(one.as_str()), cratarr_rules::crates::word_list(["Warp", "Bleep"]));
        assert_eq!(labels(two.as_str()), cratarr_rules::crates::word_list(["Ninja Tune"]), "one label once, in any case");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_write_to_every_table_the_facts_are_read_from_counts() {
        let d = music();
        let (cat, _server) = catalogue_walked(vec![d.clone()]);
        cat.pretend_read_for_tests();
        identified(&cat);
        let written = || cat.facts_written().load(Ordering::Relaxed);
        let rel = facts_as_read(&cat)[0].rel.clone();
        let shape = |table: &str| format!("INSERT INTO {table} (folder, rel, size, mtime, {}) VALUES (0, ?1, 1, 1, {})", if table == "analysis" { "version, analysed_at" } else { "beats, downbeats, at" }, if table == "analysis" { "1, 1" } else { "x'00', x'00', 1" });
        let sql = [
            "UPDATE files SET bitrate = 320 WHERE rel = ?1".to_string(),
            "INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, ?1, 0, 'GENRE', 'genre', 'Jazz')".to_string(),
            "DELETE FROM tags WHERE rel = ?1".to_string(),
            "UPDATE tracks SET born = 1 WHERE id = (SELECT track FROM files WHERE rel = ?1)".to_string(),
            shape("analysis"),
            "UPDATE analysis SET bpm = 120 WHERE rel = ?1".to_string(),
            shape("beat_this"),
            "DELETE FROM beat_this WHERE rel = ?1".to_string(),
            "INSERT INTO audiomuse (track, energy) SELECT track, 1 FROM files WHERE rel = ?1".to_string(),
        ];
        for q in &sql {
            let before = written();
            assert_eq!(cat.db().execute(q, [&rel]).unwrap(), 1, "{q}");
            assert!(written() > before, "{q}");
        }
        // AudioMuse is taken in whole: a DELETE with no WHERE, which SQLite would not go through row by row.
        let before = written();
        cat.file().write_blocking(|cat_tx| cat.replace_audiomuse(cat_tx, &[])).unwrap();
        assert!(written() > before, "the whole table emptied");
        std::fs::remove_dir_all(&d).ok();
    }

    /// A4: what no file answers for, each with where it lay and since when: a library out of use, a track with nothing but gone files,
    /// and one retired. A file gone beside another of its track is no track missing, and what a take took is not missing at all.
    #[test]
    fn the_missing_list_says_what_has_no_file_and_since_when() {
        let (a, b) = (music(), music());
        let cat = walked_and_read(vec![a.clone(), b.clone()]);
        identified(&cat);
        let rel = "A - B (2020)/01 One.mp3";
        let (gone, other) = (track_in_first(&cat, rel).unwrap(), track_in_first(&cat, "A - B (2020)/02 Two.flac").unwrap());
        cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), rel, &[("title", "One"), ("artist", "A"), ("album", "B")]);
        std::fs::remove_file(a.join(rel)).unwrap();
        cat.walk_all();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone()])).unwrap();
        let missing = cat.missing().unwrap();
        assert_eq!((missing.parked.len(), missing.parked[0].path.as_str(), missing.parked[0].files), (1, &*b.display().to_string(), 2));
        assert!(missing.parked[0].since.is_some(), "since when");
        assert_eq!(missing.gone.len(), 1);
        assert_eq!((missing.gone[0].track, missing.gone[0].title.as_deref(), missing.gone[0].album.as_deref(), missing.gone[0].rel.as_deref()), (gone, Some("One"), Some("B"), Some(rel)));
        assert!(missing.retired.is_empty());

        cat.gone_long_ago_for_tests();
        identified(&cat);
        let missing = cat.missing().unwrap();
        assert!(missing.gone.is_empty(), "its day over");
        assert_eq!(missing.retired.iter().map(|t| (t.track, t.title.as_deref())).collect::<Vec<_>>(), [(gone, Some("One"))], "it is remembered");
        cat.file().write_blocking(|cat_tx| cat.reconnect(cat_tx, gone, other)).unwrap();
        assert!(cat.missing().unwrap().retired.is_empty(), "what was taken is not missing");
        for d in [&a, &b] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// A gone file with another of its track still here plays from that one: nothing is missing.
    #[test]
    fn a_file_gone_beside_another_of_its_track_is_no_track_missing() {
        let cat = tracks(6);
        let (_, second, _) = two_copies(&cat);
        cat.db().execute("UPDATE files SET gone_at = 1 WHERE rel = ?1", [&second.files[0].1]).unwrap();
        assert!(cat.missing().unwrap().gone.is_empty());
    }

    /// A5: a person's word, as a take: the old id leads to the track chosen, for good, and what names it is there to follow.
    #[test]
    fn a_track_reconnected_by_hand_is_taken_by_the_one_chosen() {
        let cat = tracks(2);
        file_of_track(&cat, "A/2.flac", 2);
        cat.db().execute("UPDATE tracks SET retired_at = 5, was_title = 'Gone', record = NULL WHERE id = 1", []).unwrap();
        cat.file().write_blocking(|cat_tx| cat.reconnect(cat_tx, 1, 2)).unwrap();
        assert_eq!(cat.moved_tracks().unwrap(), HashMap::from([(1, 2)]));
        assert_eq!(cat.tracks_to_follow().unwrap(), [(1, 2)]);
        assert_eq!(cat.track_of_source(cratarr_core::source::CRATARR, "tr-1"), Some(cratarr_domain::ids::TrackId::from_raw(2)), "an old id plays what took it");
        assert_eq!(cat.remembered(1).unwrap().title.as_deref(), Some("Gone"), "what it was stays");
        assert!(retired(&cat, 1));
    }

    /// One gone a while has its file's row still: that goes too, and comes to nothing when its day is over.
    #[test]
    fn a_track_gone_a_while_can_be_reconnected_and_lets_go_of_its_file() {
        let cat = tracks(2);
        file_of_track(&cat, "A/1.flac", 1);
        file_of_track(&cat, "B/2.flac", 2);
        cat.db().execute("UPDATE files SET gone_at = 1 WHERE track = 1", []).unwrap();
        cat.db().execute("UPDATE tracks SET was_title = NULL WHERE id = 1", []).unwrap();
        cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), "A/1.flac", &[("title", "Was")]);
        cat.file().write_blocking(|cat_tx| cat.reconnect(cat_tx, 1, 2)).unwrap();
        assert!(retired(&cat, 1));
        assert_eq!(cat.remembered(1).unwrap().title.as_deref(), Some("Was"), "read before its file went to the other");
        assert_eq!(cat.files_of(cratarr_domain::ids::TrackId::from_raw(2)).len(), 1, "the one to play");
    }

    #[test]
    fn a_track_is_reconnected_only_from_nothing_to_something() {
        let cat = tracks(4);
        file_of_track(&cat, "A/1.flac", 1);
        file_of_track(&cat, "A/2.flac", 2);
        cat.db().execute("UPDATE tracks SET retired_at = 5 WHERE id IN (3, 4)", []).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.reconnect(cat_tx, 1, 2)).is_err(), "it has a file");
        assert!(cat.file().write_blocking(|cat_tx| cat.reconnect(cat_tx, 3, 3)).is_err(), "itself");
        assert!(cat.file().write_blocking(|cat_tx| cat.reconnect(cat_tx, 3, 4)).is_err(), "onto one that has none");
        assert!(cat.file().write_blocking(|cat_tx| cat.reconnect(cat_tx, 99, 2)).is_err(), "not known");
        cat.file().write_blocking(|cat_tx| cat.reconnect(cat_tx, 3, 2)).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.reconnect(cat_tx, 3, 1)).is_err(), "taken already: a take stands");
        assert_eq!(cat.moved_tracks().unwrap(), HashMap::from([(3, 2)]));
    }

    /// A record of tracks all gone on goes with the last of them, as a take leaves it.
    #[test]
    fn a_record_whose_last_track_was_reconnected_retires() {
        let cat = tracks(2);
        cat.assign_records(&[album("Gone", &[1])]).unwrap();
        let record = record_of(&cat, 1).unwrap();
        cat.db().execute("UPDATE tracks SET retired_at = NULL WHERE id = 1", []).unwrap();
        file_of_track(&cat, "A/2.flac", 2);
        cat.file().write_blocking(|cat_tx| cat.reconnect(cat_tx, 1, 2)).unwrap();
        assert!(record_retired(&cat, record));
    }

    /// The review of the 0.19 fixes (2026-12-03): a reconnect that takes a record's last live track retires the record though its
    /// other tracks stay as retired rows (the zero-track rule alone left it live, the same gap as the same-answers run's 8).
    #[test]
    fn a_record_whose_last_live_track_was_reconnected_retires_with_its_retired_ones() {
        let cat = tracks(3);
        records_follow(&cat);
        cat.assign_records(&[album("Gone", &[1, 3])]).unwrap();
        let record = record_of(&cat, 1).unwrap();
        cat.db().execute("UPDATE tracks SET retired_at = NULL WHERE id = 1", []).unwrap();
        cat.db().execute("UPDATE tracks SET retired_at = 5 WHERE id = 3", []).unwrap();
        file_of_track(&cat, "A/2.flac", 2);
        cat.file().write_blocking(|cat_tx| cat.reconnect(cat_tx, 1, 2)).unwrap();
        assert_eq!(record_of(&cat, 3), Some(record), "its retired track still holds it");
        assert!(record_retired(&cat, record), "no live track of it left: retired");
    }
}
