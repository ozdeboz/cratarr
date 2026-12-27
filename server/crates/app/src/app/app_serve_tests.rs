//! The tests of app's methods on the serve, moved with them.

/// The tests' helpers, shared with those moved up out of this file (`served_tests_*`; test-utils for the crates above).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// The change log's writer over a test's server, as the top makes one (`App::new`).
    pub fn log_of(serve: &cratarr_served::serve::Serve) -> Arc<cratarr_discography::log::RecordLog> {
        Arc::new(cratarr_discography::log::RecordLog::new(serve.catalogue().clone(), serve.userdata.clone(), serve.library.clone()))
    }

    /// A server of its own (nothing on disk), over an empty catalogue of its own.
    pub fn with_empty_catalogue() -> std::sync::Arc<cratarr_served::serve::Serve> {
        cratarr_served::serve::Serve::open_on(None, &|_| None, std::sync::Arc::new(cratarr_discography::discography_catalogue::testing::open_with_owed(None, Vec::new()).unwrap())).unwrap()
    }

    /// The tests' learner, handed to records' judging beside its reader: the top's own (`told::RecordGlueLearns`).
    pub fn learns() -> std::sync::Arc<dyn cratarr_discography::serve::services::Learn> {
        std::sync::Arc::new(crate::serve::told::RecordGlueLearns)
    }

    use cratarr_domain::ids::AccountId;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;

    use cratarr_served::serve::Serve;
    use cratarr_domain::ids::served as ids;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_domain::settings::LibraryKind as Kind;
    use cratarr_store::userdata::parts::annotations::Kind as Item;
    use cratarr_index::serve::copies;
    use cratarr_served::serve::testing::add;
    use cratarr_catalogue::catalogue_ext::CatalogueChanges;
    use crate::app::app_serve::AppServe;
    use cratarr_listening::app::listening_data::UserDataAnnotations;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueArtistLists};

    /// A server on two kept folders with a catalogue of them, for a test named `name`; nothing builds its facts (OWN-1: app's
    /// `testing::on_two_folders_watched` does).
    pub fn on_two_folders(name: &str) -> ([PathBuf; 2], Arc<Catalogue>, Arc<Serve>) {
        let roots = [0, 1].map(|n| std::env::temp_dir().join(format!("cratarr-serve-{name}-{n}-{}", std::process::id())));
        for root in &roots {
            std::fs::remove_dir_all(root).ok();
            std::fs::create_dir_all(root).unwrap();
        }
        let cat = Arc::new(cratarr_discography::discography_catalogue::testing::open_with_owed(None, roots.to_vec()).unwrap());
        let serve = Serve::open_on(None, &|_| None, cat.clone()).unwrap();
        serve.library.set_kinds(vec![(0, Kind::Main), (1, Kind::Main)]);
        (roots, cat, serve)
    }

    /// A check that finds something new, a second after the last: the walk reads a file's time in whole seconds.
    pub fn checked_again(serve: &Arc<Serve>) {
        std::thread::sleep(Duration::from_millis(1100));
        serve.catalogue().changed_outside_pass();
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
    }

    pub fn plays_of(serve: &Serve, song: &str) -> u32 {
        serve.userdata.get(&AccountId::from_raw("me"), Item::Song, &[song.to_string()]).unwrap().get(song).map_or(0, |a| a.play_count)
    }

    /// The record a folder's album is, as the build gave it.
    pub fn record_in(serve: &Serve, folder: i64, dir: &str) -> i64 {
        ids::record_number(&serve.library.album_in(cratarr_domain::ids::FolderKey::of_row(folder), dir).unwrap().expect("built")).unwrap()
    }

    /// A record not had of `add`'s album's names ("Artist", "Album"), as a list keeps it: of `kind`, holding `refs`.
    pub fn listed(cat: &Catalogue, kind: &str, refs: &[(&str, &str, &str)]) -> i64 {
        use cratarr_discography::discography_catalogue::records::Listing;
        use cratarr_catalogue::catalogue::identity::Ref;
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Artist")).unwrap();
        let l = Listing { title: "Album".into(), artist: "Artist".into(), kind: Some(kind.into()), refs: refs.iter().map(|(s, k, v)| Ref::new(s, k, v)).collect(), ..Listing::default() };
        cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(cratarr_domain::ids::ArtistId::from_raw(artist)), &[l], "link")).unwrap()[0]
    }

    /// These files of folder `folder` (path, title) tagged as `add` tags them, each numbered by its place in the list.
    pub fn numbered(cat: &Catalogue, folder: i64, files: &[(&str, &str)]) {
        for (n, (rel, title)) in files.iter().enumerate() {
            let number = (n + 1).to_string();
            cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(folder), rel, &[("album", "Album"), ("albumartist", "Artist"), ("title", title), ("tracknumber", &number)]);
        }
    }

    /// RF2's shape: Music (catalogue folder 0, main) holds an untagged copy of `add`'s "Album" as MP3 at 320 kb/s, three numbered
    /// tracks; Incoming (folder 1) a copy of its names as FLAC under `B`, of `incoming`'s numbered tracks, each three seconds
    /// longer than Music's: a record of its own (the lengths tell two records, `identity::same_record`), as production's five
    /// are two only because Music's copy is untagged. The folders, the catalogue, the server, Music's record and the copy waiting.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    pub fn split_from_music(name: &str, incoming: &[(&str, &str)]) -> ([PathBuf; 2], Arc<Catalogue>, Arc<Serve>, i64, (String, copies::Copy)) {
        let (roots, cat, serve) = on_two_folders(name);
        serve.library.set_kinds(vec![(0, Kind::Main), (1, Kind::Incoming)]);
        let kept = [("A/01 One.mp3", "One"), ("A/02 Two.mp3", "Two"), ("A/03 Three.mp3", "Three")];
        add(&cat, &roots[0], 0, &kept);
        numbered(&cat, 0, &kept);
        cat.execute_for_tests("UPDATE files SET format = 'MP3', bitrate = 320 WHERE folder = 0");
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let music = record_in(&serve, 0, "A");
        add(&cat, &roots[1], 1, incoming);
        numbered(&cat, 1, incoming);
        cat.execute_for_tests("UPDATE files SET format = 'FLAC', bits = 16, rate = 44100, bitrate = 900, duration_ms = 203000 WHERE folder = 1");
        checked_again(&serve);
        let album = serve.library.album_in(cratarr_domain::ids::FolderKey::of_row(1), "B").unwrap().expect("built");
        let copy = serve.library.copies_of(&album).unwrap().into_iter().find(|c| c.folder == cratarr_domain::ids::FolderKey::of_row(1)).expect("its copy");
        (roots, cat, serve, music, (album, copy))
    }
}

#[cfg(test)]
mod tests {
    /// An account new here from the directory is told to what the top opened the server with, once, as it is made (0101 point 6; decision 0115 point 6).
    #[test]
    fn a_new_directory_account_is_told_to_the_top_once() {
        let told = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let t = told.clone();
        let new_account: cratarr_served::serve::NewAccount = Arc::new(move |_, _, _, a| t.lock().unwrap().push(a.to_string()));
        let catalogue = cratarr_discography::discography_catalogue::open_steps::testing::open_as_top(None);
        let s = cratarr_served::serve::Serve::open_made(None, &|_| None, cratarr_served::serve::Made { new_account, ..cratarr_served::serve::testing::made(None, catalogue) }).unwrap();
        let said = || Some(cratarr_accounts::serve::ldap::Said { admin: false, display_name: None });
        s.accounts.directory_account("robin", said());
        s.accounts.directory_account("robin", said());
        assert_eq!(*told.lock().unwrap(), ["robin"], "told once, as the account is made");
    }

    use super::super::*;
    use super::testing::*;
    use cratarr_domain::settings::LibraryKind as Kind;
    use cratarr_store::{userdata::parts::annotations::Heard, userdata::parts::annotations::Kind as Item};
        use cratarr_domain::serve::who;
        use cratarr_domain::ids::served as ids;
        use cratarr_index::serve::copies;
        use cratarr_discography::serve::library;
    use super::testing::{numbered, split_from_music};
    use cratarr_served::serve::Serve;
    use cratarr_served::serve::testing::add;
    use cratarr_core::serve::now;
    use cratarr_base::app::base_data::BaseData;
    use crate::app::app_serve::AppServe;
    use crate::app::app_catalogue::AppCatalogue;
    use cratarr_catalogue::catalogue_ext::{CatalogueChanges, CatalogueFolders, CatalogueScan, CatalogueLinks, CatalogueTracks};
    use cratarr_listening::app::listening_data::{UserDataAnnotations, UserDataPlays};
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueArtistLists, CatalogueRecordRows};
    use cratarr_discography::discography_data::UserDataOverrides;
    use cratarr_analyses::analyses_catalogue::AnalysesCatalogue;
    use cratarr_index::index_data::IndexData;

    /// A4: work an account asked for and Cratarr runs later acts as that account while it is kept and active; else as Cratarr.
    #[test]
    fn work_asked_for_by_an_account_acts_as_it_while_it_is_kept() {
        let serve = crate::serve::access::testing::served(true);
        assert!(matches!(serve.accounts.users.acting_as_stored(Some("me")), who::Acting::Account { ref account, home: false, .. } if account.as_str() == "me"));
        assert_eq!(serve.accounts.users.acting_as_stored(Some("gone")), who::Acting::Cratarr, "an account no longer kept");
        assert_eq!(serve.accounts.users.acting_as_stored(None), who::Acting::Cratarr, "none asked");
    }

    /// LV11 (kind 4): a change is logged once the store the view reads has it: the catalogue commits, and the record's row moves into
    /// the change log after the check that builds the library, then the pages are told (LV3). Never told before the library has
    /// it. Red first: no record kind (a build tells nothing of a record).
    #[test]
    fn a_change_is_told_once_its_store_has_it() {
        use cratarr_index::change_log::{ChangeKind, Since};
        let (roots, cat, serve) = on_two_folders("lv11");
        let mut told = serve.library.changes().subscribe_records();
        let logged = |s: &Serve| match s.userdata.changes_since(Some(0), &AccountId::from_raw("me"), "", &[ChangeKind::Record], 1_000).unwrap() {
            Since::Changes { changes, .. } => changes.into_iter().map(|c| c.item).collect::<Vec<_>>(),
            Since::Reset { .. } => panic!("a reset"),
        };
        add(&cat, &roots[0], 0, &[("A/01 One.flac", "One")]);
        assert!(logged(&serve).is_empty(), "the catalogue has it, the library not yet: nothing logged");
        assert!(told.try_recv().is_err(), "nothing told");
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let record = ids::record(record_in(&serve, 0, "A"));
        assert!(logged(&serve).contains(&record), "logged once built: {:?}", logged(&serve));
        let c = told.try_recv().expect("told");
        assert!(c.ids.iter().any(|i| i.id == record && i.op == "changed"), "{c:?}");
        // Nothing more owed: the next check logs nothing again.
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        assert!(told.try_recv().is_err());
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// The folder pass chained itself on production (2026-12-07, its log: woken passes back to back, each reading 0 files, a
    /// "library built again where it changed ... folders=0" between them): a pass's end tells the library to look again, the
    /// look judges the songs changed by the catalogue's fingerprint, the build changes no folder, and the build poked the
    /// catalogue for the next pass all the same. A build that built nothing has no new ids to link: it wakes no pass. One that
    /// built a folder, or the whole library, still does. Red first.
    #[test]
    fn a_build_that_built_no_folder_wakes_no_pass() {
        let (roots, cat, serve) = on_two_folders("no-chain");
        add(&cat, &roots[0], 0, &[("A/01 One.flac", "One")]);
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let before = cat.pokes_for_tests();
        crate::app::app_serve::LibraryBuilder::of_server(serve.clone()).built_now("files, tags or rules changed", false, 0, true, false).unwrap();
        assert_eq!(cat.pokes_for_tests(), before, "no folder built, nothing to link: no pass woken");
        crate::app::app_serve::LibraryBuilder::of_server(serve.clone()).built_now("files, tags or rules changed", false, 1, true, false).unwrap();
        assert_eq!(cat.pokes_for_tests(), before + 1, "a folder built: the pass links its ids");
        crate::app::app_serve::LibraryBuilder::of_server(serve.clone()).built_now("files, tags or rules changed", true, 0, true, false).unwrap();
        assert_eq!(cat.pokes_for_tests(), before + 2, "built whole: the pass links its ids");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// Issue #12: a build of no folder (36 of 79 passes one night, back to back) moves the library's built stamp and leaves what
    /// the crate facts are read from as it was, so they are not due (at once or spaced) and the checks behind their rebuilds get
    /// their turn. A folder built still moves them. Red first.
    #[test]
    fn a_build_of_no_folder_leaves_what_the_crate_facts_are_read_from() {
        let (roots, cat, serve) = on_two_folders("no-folder-facts");
        add(&cat, &roots[0], 0, &[("A/01 One.flac", "One")]);
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let facts: Arc<dyn cratarr_index::serve::view::ServeView> = crate::app::app_served::FactsView::of(&serve);
        let view = Arc::downgrade(&facts);
        let (before, built) = (cat.facts_stamps(&view).unwrap(), serve.library.built_at());
        crate::app::app_serve::LibraryBuilder::of_server(serve.clone()).built_now("files, tags or rules changed", false, 0, true, false).unwrap();
        assert!(serve.library.built_at() > built, "the library's built stamp moves");
        assert_eq!(cat.facts_stamps(&view).unwrap(), before, "a build of no folder: nothing the facts are read from changed");
        crate::app::app_serve::LibraryBuilder::of_server(serve.clone()).built_now("files, tags or rules changed", false, 1, true, false).unwrap();
        assert_ne!(cat.facts_stamps(&view).unwrap().built, before.built, "a folder built: due at once");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// S4.14's fallback (0.19.3's list, red first): a build that failed is not taken as checked. The next check builds again though
    /// the catalogue told of nothing since, so the library catches up once what refused it is gone.
    #[test]
    fn a_build_that_failed_is_built_again_at_the_next_check() {
        let (roots, cat, serve) = on_two_folders("failed-build");
        let job = || cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests());
        // Checked once, empty: what only a first check writes (the types kept on their records) is behind it.
        serve.refresh(job()).unwrap();
        add(&cat, &roots[0], 0, &[("A/01 One.flac", "One")]);
        cat.changed_outside_pass();
        // The build's first write refused, as a full disk refuses it (SE1's fault hook).
        cat.fail_write_at_for_tests(Some(1));
        let failed = serve.refresh(job());
        cat.fail_write_at_for_tests(None);
        assert!(failed.is_err(), "the build refused: {failed:?}");
        let again = serve.refresh(job());
        assert!(matches!(again, Ok(true)), "the next check builds again: {again:?}");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// N1: `identify` hands a new file an id retired before there were records, plays and all, and the take then takes it. The
    /// plays go to the record's track at the same build, and nothing is left to follow.
    #[test]
    fn a_retired_id_with_plays_keeps_them_when_taken() {
        let (roots, cat, serve) = on_two_folders("retired");
        add(&cat, &roots[0], 0, &[("A/01 One.flac", "One")]);
        add(&cat, &roots[1], 1, &[("Old/01 One.flac", "One"), ("Stays/09 Stays.flac", "Stays")]);
        cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(1), "Stays/09 Stays.flac", &[("album", "Another"), ("albumartist", "Artist"), ("title", "Stays")]);
        let old = cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "Old/01 One.flac").unwrap();
        let song = cratarr_rules::ids::song(old);
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.record(ud_tx, &AccountId::from_raw("me"), (&song, "p"), "al-x", &[], &Heard::counted(100))).unwrap();
        std::fs::remove_file(roots[1].join("Old/01 One.flac")).unwrap();
        cat.walk_all();
        cat.gone_long_ago_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        assert!(cat.track_of_source(cratarr_core::source::CRATARR, &song).is_none(), "retired");

        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let track = cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/01 One.flac").unwrap();
        let kept = cratarr_rules::ids::song(track);
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.record(ud_tx, &AccountId::from_raw("me"), (&kept, "q"), "al-x", &[], &Heard::counted(200))).unwrap();

        add(&cat, &roots[1], 1, &[("Back/01 One.flac", "One")]);
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "Back/01 One.flac"), Some(old), "its name and length: the old id, with what it held");
        checked_again(&serve);
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "Back/01 One.flac"), Some(track), "taken");
        let a = serve.userdata.get(&AccountId::from_raw("me"), Item::Song, &[kept.clone()]).unwrap().remove(&kept).unwrap();
        assert_eq!((a.play_count, a.play_date), (2, Some(200)), "both plays, once each");
        assert_eq!(plays_of(&serve, &song), 0, "none left on the id that went");
        assert!(cat.tracks_to_follow().unwrap().is_empty(), "followed");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// A5: a track on the Missing list is another by a person's word: its plays go to it at once, each once, and an old id in a queue
    /// plays what it chose.
    #[test]
    fn a_track_reconnected_by_hand_brings_its_plays_with_it() {
        let (roots, cat, serve) = on_two_folders("reconnected");
        add(&cat, &roots[0], 0, &[("A/01 One.flac", "One"), ("A/02 Two.flac", "Two")]);
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let (old, chosen) = (cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/01 One.flac").unwrap(), cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/02 Two.flac").unwrap());
        let (was, is) = (cratarr_rules::ids::song(old), cratarr_rules::ids::song(chosen));
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.record(ud_tx, &AccountId::from_raw("me"), (&was, "p"), "al-x", &[], &Heard::counted(100))).unwrap();
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.record(ud_tx, &AccountId::from_raw("me"), (&is, "q"), "al-x", &[], &Heard::counted(200))).unwrap();
        std::fs::remove_file(roots[0].join("A/01 One.flac")).unwrap();
        cat.walk_all();
        cat.gone_long_ago_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.reconnect(cat_tx, old, chosen)).unwrap();
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        assert_eq!((plays_of(&serve, &is), plays_of(&serve, &was)), (2, 0), "both plays on the one chosen, none left");
        assert!(cat.tracks_to_follow().unwrap().is_empty(), "followed");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// RF1 (RB5's first scenario): a record's type set by hand is the type it is had by. The owner's untagged eight versions of one
    /// song, built an album by the rule (eight tracks), set to Single in the Library: the build types it a single, the catalogue keeps
    /// that type on the record, and the Discogs list's single of its name reads had; MusicBrainz's album of the name, held while it
    /// was an album, is set apart from a single and reads missing. Never: the record's own files' rule winning over the hand.
    #[test]
    fn a_type_set_by_hand_is_the_type_a_record_is_had_by() {
        let (roots, cat, serve) = on_two_folders("rf1-set");
        let eight: Vec<(String, String)> = (1..=8).map(|n| (format!("A/0{n} Version {n}.flac"), format!("Version {n}"))).collect();
        add(&cat, &roots[0], 0, &eight.iter().map(|(rel, title)| (rel.as_str(), title.as_str())).collect::<Vec<_>>());
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let owned = record_in(&serve, 0, "A");
        let single = listed(&cat, "single", &[("discogs", "master", "6101")]);
        let album = listed(&cat, "album", &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000006102")]);
        let holders = || {
            let read = cat.requested(&[single, album]).unwrap();
            (read[&single].holder, read[&album].holder)
        };
        assert_eq!(cat.typed_for_tests(owned).as_deref(), Some("album"), "built an album by the rule");
        assert_eq!(holders(), (None, Some(owned)), "an album: the album had, the single not");
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_overrides(ud_tx, &[ids::record(owned)], &[("type".to_string(), Some(serde_json::json!("single")))], 100)).unwrap();
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        assert_eq!(cat.typed_for_tests(owned).as_deref(), Some("single"), "the type set by hand, kept on the record");
        assert_eq!(holders(), (Some(owned), None), "set to Single: the single had, the album set apart");
        assert_eq!(library::type_by_files("Album", &[], &[Some(200_000); 8]).as_deref(), Some("album"), "its files say an album still: the hand wins");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// F2.9-hand (the owner: "Your hand wins"): RB5 in the other order, the lists read before the files came: the same as when the
    /// files came first. Built an album by the rule, the album had and the single not; set to Single by hand, the single had and the
    /// album set apart, a Want of its group asking for it.
    #[test]
    fn a_type_set_by_hand_is_the_type_a_record_is_had_by_whichever_came_first() {
        let (roots, cat, serve) = on_two_folders("rf1-set-lists-first");
        let single = listed(&cat, "single", &[("discogs", "master", "6101")]);
        let album = listed(&cat, "album", &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000006102")]);
        let eight: Vec<(String, String)> = (1..=8).map(|n| (format!("A/0{n} Version {n}.flac"), format!("Version {n}"))).collect();
        add(&cat, &roots[0], 0, &eight.iter().map(|(rel, title)| (rel.as_str(), title.as_str())).collect::<Vec<_>>());
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let owned = record_in(&serve, 0, "A");
        let holders = || {
            let read = cat.requested(&[single, album]).unwrap();
            (read[&single].holder, read[&album].holder)
        };
        assert_eq!(cat.typed_for_tests(owned).as_deref(), Some("album"), "built an album by the rule");
        assert_eq!(holders(), (None, Some(owned)), "an album: the album had, the single not");
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_overrides(ud_tx, &[ids::record(owned)], &[("type".to_string(), Some(serde_json::json!("single")))], 100)).unwrap();
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        assert_eq!(cat.typed_for_tests(owned).as_deref(), Some("single"), "the type set by hand, kept on the record");
        assert_eq!(holders(), (Some(owned), None), "set to Single: the single had, the album set apart");
        let wanted = cratarr_discography::discography_catalogue::records::Wanted { group: Some("00000000-0000-4000-8000-000000006102".into()), artist: "Artist".into(), title: "Album".into(), ..Default::default() };
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &wanted)).unwrap(), album, "a Want of its group asks for it");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// OBJ5 (DC1b's OB3, moved) and NAMES.23 (its track-row half, the owner's move to DC1a.2): every track row the server sends
    /// carries one picture field, its record's by the one resolver (`ids::record_picture`), and its artists each by their id with
    /// one name, so each is its own link in the one track row; its `artist` string is the credit by the one formatter, never the
    /// file's ARTIST text raw ("Commodo / Alfa Mist" is "Commodo & Alfa Mist"). Red first: no picture on a row (the page's five
    /// resolvers), no artists, the raw ARTIST sent (library.rs's `artist_credit`).
    #[test]
    fn every_track_answer_carries_its_picture() {
        use cratarr_playlists::row::PlaylistRow;
        let (roots, cat, serve) = on_two_folders("obj5-picture");
        add(&cat, &roots[0], 0, &[("Deep Harbour/01 Hydra.flac", "Hydra"), ("Deep Harbour/02 Echo.flac", "Echo")]);
        for rel in ["Deep Harbour/01 Hydra.flac", "Deep Harbour/02 Echo.flac"] {
            cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), rel, &[("artist", "Commodo / Alfa Mist")]);
        }
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let album = ids::record(record_in(&serve, 0, "Deep Harbour"));
        let song_ids: Vec<String> = serve.library.songs_of_albums(std::slice::from_ref(&album)).unwrap().into_iter().map(|s| s.id).collect();
        assert_eq!(song_ids.len(), 2);
        let mut rows: Vec<PlaylistRow> = song_ids.iter().map(|id| PlaylistRow { id: Some(id.clone()), album_id: Some(album.clone()), ..Default::default() }).collect();
        cratarr_playlists::app::playlists::with_types(&serve.library, serve.catalogue(), &mut rows);
        for r in &rows {
            assert_eq!(r.picture.as_deref(), Some(format!("/api/cover/cratarr/{album}").as_str()), "the record's picture, by the one resolver");
            let names: Vec<&str> = r.artists.iter().map(|a| a.name.as_str()).collect();
            assert_eq!(names, ["Commodo", "Alfa Mist"], "each artist its own link");
            assert!(r.artists.iter().all(|a| a.id.starts_with("ar-")), "by id: {:?}", r.artists);
        }
        let served = serve.library.songs_by_id(&song_ids).unwrap();
        assert!(served.iter().all(|s| s.artist == "Commodo & Alfa Mist"), "the credit by credit_text: {:?}", served.iter().map(|s| &s.artist).collect::<Vec<_>>());
        assert!(served.iter().all(|s| !s.artist.contains(" / ")), "never the raw slash text");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// S6, P4: a playlist row's year is its record's, as the record's own page shows it (`album_years`: its build's year by the
    /// one rule), not its file's. Set by hand to 1999, its rows say 1999; before, Two, dated 2011 alone, says its record's 1973.
    #[test]
    fn a_playlist_row_s_year_is_its_record_s() {
        use cratarr_playlists::row::PlaylistRow;
        let (roots, cat, serve) = on_two_folders("row-year");
        add(&cat, &roots[0], 0, &[("A/01 One.flac", "One"), ("A/02 Two.flac", "Two")]);
        for (rel, title, dates) in [("A/01 One.flac", "One", vec![("date", "2011"), ("originaldate", "1973-03-01")]), ("A/02 Two.flac", "Two", vec![("date", "2011")])] {
            let mut tags = vec![("album", "Album"), ("albumartist", "Artist"), ("title", title)];
            tags.extend(dates);
            cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), rel, &tags);
        }
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let built = || serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        built();
        let album = ids::record(record_in(&serve, 0, "A"));
        let shown = || serve.library.album_years(&album).unwrap().and_then(|y| y.shown);
        let row_year = || {
            let mut rows = vec![PlaylistRow { album_id: Some(album.clone()), year: Some(2011), ..Default::default() }];
            cratarr_playlists::app::playlists::with_types(&serve.library, serve.catalogue(), &mut rows);
            rows[0].year
        };
        assert_eq!(shown(), Some(1973), "the record's page shows its original year");
        assert_eq!(row_year(), Some(1973), "Two's row shows its record's year, as the page does, not its file's 2011");
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_overrides(ud_tx, std::slice::from_ref(&album), &[("year".to_string(), Some(serde_json::json!(1999)))], 100)).unwrap();
        built();
        assert_eq!((shown(), row_year()), (Some(1999), Some(1999)), "set by hand: the page and each row say the hand's year");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// RF1 (RB1's third scenario, RB5's second): a copy of three of an album's eight tracks, untagged, is a single by its own files.
    /// GOTO.S1, S2, S4: a track carries its record's type as the Library list serves it: a had album's kept `release_type` and
    /// `secondary` (here set as a build keeps them), a record not had's kept kind, none for an album of no record; one read for all of
    /// an answer's rows; and the reader works nothing out: its body names none of the three classifiers.
    #[test]
    fn the_library_list_and_its_tracks_say_one_type() {
        use cratarr_playlists::row::PlaylistRow;
        let (roots, cat, serve) = on_two_folders("goto-types");
        add(&cat, &roots[0], 0, &[("A/01 One.flac", "One"), ("A/02 Two.flac", "Two")]);
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let had = ids::record(record_in(&serve, 0, "A"));
        serve.library.writer_for_tests().execute("UPDATE albums SET release_type = 'album', secondary = 'compilation' WHERE id = ?1", [&had]).unwrap();
        let not_had = {
            use cratarr_discography::discography_catalogue::records::Listing;
            use cratarr_catalogue::catalogue::identity::Ref;
            let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Artist")).unwrap();
            let l = Listing { title: "Slack Water".into(), artist: "Artist".into(), kind: Some("ep".into()), refs: vec![Ref::new("musicbrainz", "release-group", "00000000-0000-4000-8000-000000006301")], ..Listing::default() };
            ids::record(cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[l], "link")).unwrap()[0])
        };
        let types = cratarr_discography::facts::record_types(&serve.library, serve.catalogue(), &[had.clone(), not_had.clone(), "al-999999".to_string()]);
        assert_eq!(types[&had], (Some("album".to_string()), vec!["compilation".to_string()]), "the Library list's type and secondary");
        assert_eq!(types[&not_had], (Some("ep".to_string()), Vec::new()), "a record not had: its kept kind");
        assert!(!types.contains_key("al-999999"), "no record: none made up");
        let row = |album: &str| PlaylistRow { album_id: Some(album.into()), ..Default::default() };
        let mut rows = vec![row(&had), row(&not_had), row(&had)];
        cratarr_playlists::app::playlists::with_types(&serve.library, serve.catalogue(), &mut rows);
        let said: Vec<(Option<&str>, Vec<String>)> = rows.iter().map(|r| (r.album_type.as_deref(), r.album_secondary.clone())).collect();
        assert_eq!(said, [(Some("album"), vec!["compilation".to_string()]), (Some("ep"), Vec::new()), (Some("album"), vec!["compilation".to_string()])]);
        let shown = serde_json::to_value(&rows[0]).unwrap();
        assert_eq!((shown["album_type"].as_str(), shown["album_secondary"].clone()), (Some("album"), serde_json::json!(["compilation"])));
        let src = cratarr_test_utils::code::production(include_str!("../../../discography/src/facts.rs"));
        let at = src.find("pub fn record_types(").unwrap();
        let body = &src[at..at + src[at..].find("\n}\n").unwrap()];
        for classifier in ["release_type_of", "type_by_files", "type_by_rule"] {
            assert!(!body.contains(classifier), "GOTO.S4: no second classifier: {classifier}");
        }
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// RF2 (RB2's scenario, the census's five): Music's untagged MP3 and Lidarr's FLAC of the same three tracks are two records of one
    /// name. The copy waiting pairs with Music's track for track (`incoming::pair`, as 0.16's Replace paired them), so it stands against
    /// it as a copy of one record does: better, and Music's a main library's copy, so Replace's to take (the badge, Health's better
    /// copies, the card's line), saying why; Replace takes Music's copy's place. Default taken: an untagged Music copy of the same names,
    /// paired one for one, is an upgrade. Never: "another edition" with no action for one tracklist.
    #[test]
    fn a_tracklist_split_from_musics_record_by_missing_tags_is_an_upgrade() {
        let three = [("B/01 One.flac", "One"), ("B/02 Two.flac", "Two"), ("B/03 Three.flac", "Three")];
        let (roots, _cat, serve, music, (album, copy)) = split_from_music("rf2-same", &three);
        assert_ne!(ids::record_number(&album), Some(music), "two records of one name");
        let stood = cratarr_discography::stands::stands_of(&serve.library, serve.catalogue(), &[(album.clone(), copy.clone())], &[0]).unwrap();
        let (better, kept) = stood[0].clone().expect("stands against Music's copy");
        assert_eq!((better, kept.folder.number(), kept.dir.as_str()), (true, 0, "A"), "better than Music's copy");
        assert!(copies::replaces(better, kept.kind), "Replace's to take: Health's better copies, the badge");
        assert_eq!(copies::why(&copy, &kept), "lossless, yours is 320 kbps");
        let paired = cratarr_discography::stands::paired_editions(&serve.library, serve.catalogue(), &[(album.clone(), copy)], &[0]).unwrap();
        assert_eq!(paired.get(&album).map(|(of, c)| (of.clone(), c.folder.number(), c.dir.clone())), Some((ids::record(music), 0, "A".to_string())), "Replace takes Music's copy's place");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// RF2, OQ1 kept (the census's sixth, 10 tracks against 12): Lidarr's copy holds a fourth track Music's has not. Another tracklist
    /// is another record: the copy stands against nothing, Replace has no copy to take the place of, and Music has another edition,
    /// said so with no action.
    #[test]
    fn another_tracklist_stays_another_edition() {
        let four = [("B/01 One.flac", "One"), ("B/02 Two.flac", "Two"), ("B/03 Three.flac", "Three"), ("B/04 Four.flac", "Four")];
        let (roots, cat, serve, _music, (album, copy)) = split_from_music("rf2-other", &four);
        assert_eq!(cratarr_discography::stands::stands_of(&serve.library, serve.catalogue(), &[(album.clone(), copy.clone())], &[0]).unwrap(), [None], "no stand");
        assert!(cratarr_discography::stands::paired_editions(&serve.library, serve.catalogue(), &[(album.clone(), copy)], &[0]).unwrap().is_empty(), "nothing for Replace");
        assert_eq!(cat.other_edition_in(ids::record_number(&album).unwrap(), &[cratarr_domain::ids::FolderKey::of_row(0)]).unwrap(), Some(0), "Music has another edition");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// F11.1 (the owner: "One record, two copies"), as a copy arrives: RF2's shape, Music's untagged MP3 of three tracks, hearts on two
    /// of them, and Lidarr's FLAC of the same three arriving in Incoming, a heart and a play on one of its tracks before its first build.
    /// At the build it arrives in, it pairs one for one with Music's copy (`paired_editions`) and joins Music's record: built again, one
    /// record of two copies (Music's, Incoming's), the FLAC's files on Music's tracks; the hearts and the play on the record's tracks,
    /// none lost, none left on the ids that went; Incoming's badge still says Upgrade, and Replace still takes Music's copy's place. A
    /// fourth track (another tracklist) stays another record. Never a join across tracklists, a heart or a play lost.
    #[test]
    fn a_copy_arriving_with_one_tracklist_joins_the_record_of_its_names() {
        let (roots, cat, serve) = on_two_folders("f11-arrives");
        serve.library.set_kinds(vec![(0, Kind::Main), (1, Kind::Incoming)]);
        let kept = [("A/01 One.mp3", "One"), ("A/02 Two.mp3", "Two"), ("A/03 Three.mp3", "Three")];
        add(&cat, &roots[0], 0, &kept);
        numbered(&cat, 0, &kept);
        cat.execute_for_tests("UPDATE files SET format = 'MP3', bitrate = 320 WHERE folder = 0");
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let music = record_in(&serve, 0, "A");
        let mine: Vec<String> = kept.iter().map(|(rel, _)| cratarr_rules::ids::song(cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), rel).unwrap())).collect();
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_starred(ud_tx, &AccountId::from_raw("me"), Item::Song, &mine[..2], true)).unwrap();
        let three = [("B/01 One.flac", "One"), ("B/02 Two.flac", "Two"), ("B/03 Three.flac", "Three")];
        add(&cat, &roots[1], 1, &three);
        numbered(&cat, 1, &three);
        cat.execute_for_tests("UPDATE files SET format = 'FLAC', bits = 16, rate = 44100, bitrate = 900, duration_ms = 203000 WHERE folder = 1");
        let theirs = cratarr_rules::ids::song(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "B/01 One.flac").unwrap());
        assert_ne!(theirs, mine[0], "a track of its own as it arrives");
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_starred(ud_tx, &AccountId::from_raw("me"), Item::Song, std::slice::from_ref(&theirs), true)).unwrap();
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.record(ud_tx, &AccountId::from_raw("me"), (&theirs, "p"), "al-x", &[], &Heard::counted(100))).unwrap();
        checked_again(&serve);
        checked_again(&serve);
        assert_eq!(record_in(&serve, 1, "B"), music, "one record");
        let album = ids::record(music);
        let held = serve.library.copies_of(&album).unwrap();
        assert_eq!(held.iter().map(|c| (c.folder.number(), c.dir.as_str())).collect::<Vec<_>>(), [(0, "A"), (1, "B")], "two copies: Music's and Incoming's");
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "B/01 One.flac"), cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/01 One.mp3"), "its files on the record's tracks");
        let copy = held.iter().find(|c| c.folder == cratarr_domain::ids::FolderKey::of_row(1)).unwrap().clone();
        let (better, against) = cratarr_discography::stands::stands_of(&serve.library, serve.catalogue(), &[(album.clone(), copy)], &[0]).unwrap()[0].clone().expect("stands against Music's copy");
        assert_eq!((better, against.folder.number(), against.dir.as_str()), (true, 0, "A"), "better than Music's copy: the badge says Upgrade");
        assert!(copies::replaces(better, against.kind), "Replace's to take");
        let starred = serve.userdata.starred(&AccountId::from_raw("me"), Item::Song).unwrap();
        assert!(starred.contains(&mine[0]) && starred.contains(&mine[1]) && !starred.contains(&theirs), "the hearts on the record's tracks: {starred:?}");
        assert_eq!((plays_of(&serve, &mine[0]), plays_of(&serve, &theirs)), (1, 0), "the play followed, once");
        assert!(cat.tracks_to_follow().unwrap().is_empty(), "followed");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));

        let four = [("B/01 One.flac", "One"), ("B/02 Two.flac", "Two"), ("B/03 Three.flac", "Three"), ("B/04 Four.flac", "Four")];
        let (roots, _cat, serve, music, _) = split_from_music("f11-other", &four);
        checked_again(&serve);
        assert_ne!(record_in(&serve, 1, "B"), music, "another tracklist: another record");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// Q8: the copy with more tracks keeps what points at the record, even from a later folder. The two copies' songs are tagged
    /// alike, one persistent id, and a build must not move the plays to the copy that left by it.
    #[test]
    fn a_copy_that_leaves_takes_nothing_that_points_at_the_record() {
        let (roots, cat, serve) = on_two_folders("leaves");
        let two = [("A/01 One.flac", "One"), ("A/02 Two.flac", "Two")];
        add(&cat, &roots[0], 0, &two);
        add(&cat, &roots[1], 1, &two);
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let track = cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A/01 One.flac").unwrap();
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/01 One.flac"), Some(track));
        let song = cratarr_rules::ids::song(track);
        let (pid, _, _) = serve.library.play_targets(&song).unwrap().unwrap();
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.record(ud_tx, &AccountId::from_raw("me"), (&song, &pid), "al-x", &[], &Heard::counted(100))).unwrap();

        add(&cat, &roots[1], 1, &[("A/03 Three.flac", "Three")]);
        checked_again(&serve);
        let left = cratarr_rules::ids::song(cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/01 One.flac").unwrap());
        assert_ne!(left, song, "the first folder's copy left");
        assert_eq!((plays_of(&serve, &song), plays_of(&serve, &left)), (1, 0), "the play stays on the record's track");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// The same for copies tagged otherwise, each with a persistent id of its own: `pids` cannot tell them for one track, and the
    /// row copy's id goes with the copy that left. An id for life names its track, so what is on one no one lost stays.
    #[test]
    fn a_copy_tagged_otherwise_that_leaves_takes_nothing_that_points_at_the_record() {
        let (roots, cat, serve) = on_two_folders("leaves-tagged");
        let two = [("A/01 One.flac", "One"), ("A/02 Two.flac", "Two")];
        add(&cat, &roots[0], 0, &two);
        add(&cat, &roots[1], 1, &two);
        for (rel, title) in two {
            cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), rel, &[("album", "Album"), ("albumartist", "Artist"), ("title", title), ("date", "1999")]);
        }
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let track = cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A/01 One.flac").unwrap();
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/01 One.flac"), Some(track));
        let song = cratarr_rules::ids::song(track);
        let (pid, _, _) = serve.library.play_targets(&song).unwrap().unwrap();
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.record(ud_tx, &AccountId::from_raw("me"), (&song, &pid), "al-x", &[], &Heard::counted(100))).unwrap();

        add(&cat, &roots[1], 1, &[("A/03 Three.flac", "Three")]);
        checked_again(&serve);
        let left = cratarr_rules::ids::song(cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/01 One.flac").unwrap());
        assert_ne!(left, song, "the first folder's copy left");
        assert_eq!((plays_of(&serve, &song), plays_of(&serve, &left)), (1, 0), "the play stays on the record's track");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// What names a taken track moves once, whatever stops in between: the mark comes after, and going over it changes nothing.
    #[test]
    fn a_stop_before_the_mark_loses_nothing_and_counts_nothing_twice() {
        let (roots, cat, serve) = on_two_folders("mark");
        let one = [("A/01 One.flac", "One")];
        add(&cat, &roots[0], 0, &one);
        add(&cat, &roots[1], 1, &one);
        // Which of two new copies stays is the first album met, by its hash: both have a play to bring.
        for folder in [0, 1] {
            let song = cratarr_rules::ids::song(cat.track_of(cratarr_domain::ids::FolderKey::of_row(folder), "A/01 One.flac").unwrap());
            serve.userdata.file().write_blocking(|ud_tx| serve.userdata.record(ud_tx, &AccountId::from_raw("me"), (&song, "p"), "al-x", &[], &Heard::counted(100))).unwrap();
        }
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let stays = cratarr_rules::ids::song(cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/01 One.flac").unwrap());
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A/01 One.flac"), cratarr_rules::ids::track_of(&stays));
        assert_eq!(plays_of(&serve, &stays), 2);
        // Stopped before the mark: the user data moved, the catalogue says it has not. Nothing changed, so no build will ask.
        let moved = cat.moved_tracks().unwrap().into_iter().collect::<Vec<_>>();
        cat.not_followed_for_tests();
        assert_eq!(cat.tracks_to_follow().unwrap(), moved);
        assert!(!serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap(), "nothing to build");
        assert_eq!(plays_of(&serve, &stays), 2, "not a play more");
        assert!(cat.tracks_to_follow().unwrap().is_empty(), "the next check went over it");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// A library's folder renamed, every file as it was: only its path says the library is to be built again, and until it is
    /// nothing is listed there and no cover found, as both go by the folders it was built with.
    #[test]
    fn a_library_renamed_is_built_again_though_no_file_changed() {
        let (roots, cat, serve) = on_two_folders("renamed");
        add(&cat, &roots[1], 1, &[("A/01 One.flac", "One")]);
        checked_again(&serve);
        let renamed = roots[1].with_extension("renamed");
        std::fs::remove_dir_all(&renamed).ok();
        std::fs::rename(&roots[1], &renamed).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![roots[0].clone(), renamed.clone()])).unwrap();
        checked_again(&serve);
        assert!(serve.library.roots().contains(&(cratarr_domain::ids::FolderKey::of_row(1), renamed.display().to_string())), "{:?}", serve.library.roots());
        std::fs::remove_dir_all(&roots[0]).ok();
        std::fs::remove_dir_all(&renamed).ok();
    }

    /// Run 12's close (0101 point 6): an account new here has every other account's own music off, however many there are; never
    /// its own, nor a hidden folder.
    #[test]
    fn a_new_account_has_every_other_accounts_own_music_off() {
        let d = std::env::temp_dir().join(format!("cratarr-serve-others-own-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        let own = d.join("own");
        for name in ["ann", "bob", "carl", "dee", "root", ".cratarr-trash"] {
            std::fs::create_dir_all(own.join(name)).unwrap();
        }
        let source = serde_json::json!({ "id": "cratarr", "kind": "cratarr", "enabled": true, "libraries": [], "values": { "folders": [], "own_music": own.to_string_lossy() } });
        std::fs::write(d.join("settings.json"), serde_json::to_vec(&serde_json::json!({ "version": cratarr_store::settings::VERSION, "sources": [source] })).unwrap()).unwrap();
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let serve = Serve::open_on(Some(&d), &|_| None, cat.clone()).unwrap();
        crate::app::app_serve::others_own_off(Some(&d), &serve.userdata, &cat, "root");
        let mut off = serve.userdata.hidden_libraries(&AccountId::from_raw("root")).unwrap();
        off.sort();
        // By each folder's id for life (CU17, LI11), given as it is switched off.
        let ids = cat.ids_by_path().unwrap();
        let mut others: Vec<String> = ["ann", "bob", "carl", "dee"].iter().map(|n| format!("cratarr/{}", ids[&own.join(n).display().to_string()])).collect();
        others.sort();
        assert_eq!(off, others);
        drop(serve);
        std::fs::remove_dir_all(&d).ok();
    }

    /// Run 12's close (RF8, the review of runs 11 and 12, RA5): a change told in the second of the library's last look is built at its
    /// next look, not at the next pass five minutes on. RY01's Undo told the library at its first `set_tracks`, the library looked at
    /// once at half of it, and the rest was told within that second: Music's MP3 never came back (`undo_puts_musics_copy_back_end_to_end`).
    #[test]
    fn a_change_told_in_the_second_of_the_last_look_is_built_at_the_next() {
        let (roots, cat, serve) = on_two_folders("same-second");
        add(&cat, &roots[0], 0, &[("A/01 One.flac", "One")]);
        checked_again(&serve);
        // At the start of a second, so the look, the change and its telling all fall in it.
        let into = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_millis();
        std::thread::sleep(Duration::from_millis(u64::from(1020 - into)));
        let second = now();
        cat.changed_outside_pass();
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        add(&cat, &roots[1], 1, &[("B/01 Two.flac", "Two")]);
        cat.changed_outside_pass();
        assert_eq!(now(), second, "all in one second");
        assert!(serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap(), "built at the next look");
        assert!(serve.library.album_in(cratarr_domain::ids::FolderKey::of_row(1), "B").unwrap().is_some(), "what was told is listed");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    #[test]
    fn two_builds_inside_a_second_are_two_stamps() {
        let s = Serve::open(None, &|_| None).unwrap();
        let (first, second) = (s.library.build().end(false, 0, false), s.library.build().end(false, 0, false));
        assert!(second > first, "{first} then {second}");
        assert_eq!(s.library.built_at(), second);
    }
}

/// The path's own test kind (AP1): one record's picked picture, kept as a fact of the record's in the catalogue with the
/// Change that picked it, an administrators' command behind `decide()`, shared to undo. It needs only its kind, its command and
/// its `Undoable`, as AP01's pick will.
#[cfg(any(test, feature = "test-utils"))]
pub mod commands_testing {
    use cratarr_domain::ids::AccountId;
    use cratarr_store::journal::Journal;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use cratarr_domain::can::{Decision, Scope, Viewer, Why, said};
    use cratarr_domain::change::{Change, ChangeId, ChangeKind, Refusal};
    use serde::{Deserialize, Serialize};

    use cratarr_base::app::commands::{Applied, Boxed, Commands, Failed, Plan, Planned, Shows, Undoable, Undone};
    use cratarr_core::app::error::ToggleError;
    use cratarr_served::serve::Serve;
    use super::super::*;
    use std::collections::HashMap;
    use cratarr_domain::can::May;
    use cratarr_domain::change::UndoState;
    use cratarr_base::app::commands::testing::T0;
    use cratarr_base::app::commands::UndoAnswer;
    use cratarr_discography::discography_catalogue::{CatalogueOwed, CatalogueRecordRows};
    use cratarr_base::app::base_journal::BaseJournal;
    use cratarr_base::app::base_data::BaseData;

    /// Its fact's name in the catalogue: one row a record, its value the picture, its time the Change that picked it.
    const FACT: &str = "test-picture";
    const HAND: &str = "hand";

    /// An administrators' command, as AP01's pick is (`Action::ChangeCover`'s right).
    fn administers(v: &Viewer) -> Decision {
        if v.scope != Scope::Full {
            Decision::Deny(Why::Right(said::KEY))
        } else if v.role.administers() {
            Decision::Allow
        } else {
            Decision::Deny(Why::Right(said::ADMINISTRATORS))
        }
    }

    /// What a record's picture is now, and the Change that picked it.
    fn picked(serve: &Serve, record: i64) -> Result<Option<(String, i64)>, ToggleError> {
        let facts = serve.catalogue().facts_said(record)?;
        Ok(facts.into_iter().find(|f| f.fact == FACT && f.source == HAND).and_then(|f| Some((f.value?, f.at))))
    }

    /// Its picture set to `to` by Change `by`, or none.
    fn set(serve: &Serve, record: i64, to: Option<&(String, i64)>) -> Result<(), ToggleError> {
        let cat = serve.catalogue();
        match to {
            Some((picture, by)) => cat.file().write_blocking(|cat_tx| cat.said(cat_tx, record, FACT, HAND, "", Some(picture), *by))?,
            None => cat.execute_for_tests(&format!("DELETE FROM facts WHERE record = {record} AND fact = '{FACT}' AND source = '{HAND}'")),
        }
        Ok(())
    }

    /// What the Change keeps: the record, its picture before (and the Change that picked it), and the one picked.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct Data {
        record: i64,
        before: Option<(String, i64)>,
        after: String,
    }

    /// Pick `picture` for `record`.
    pub struct Pick {
        pub serve: Arc<Serve>,
        pub record: i64,
        pub picture: String,
    }

    impl cratarr_base::app::commands::Command for Pick {
        type Result = String;

        fn kind(&self) -> ChangeKind {
            ChangeKind::TestPicture
        }

        fn decide(&self, v: &Viewer) -> Decision {
            administers(v)
        }

        fn plan<'a>(&'a self, _v: &'a Viewer) -> Boxed<'a, Result<Plan<String>, ToggleError>> {
            Box::pin(async move {
                let before = picked(&self.serve, self.record)?;
                if before.as_ref().is_some_and(|(p, _)| *p == self.picture) {
                    return Ok(Plan::Nothing(self.picture.clone()));
                }
                let data = Data { record: self.record, before, after: self.picture.clone() };
                Ok(Plan::Change(Planned {
                    object: cratarr_domain::ids::served::record(self.record),
                    name: "Picture picked".into(),
                    data: serde_json::to_value(data).map_err(|e| anyhow::anyhow!("{e}"))?,
                }))
            })
        }

        fn apply<'a>(&'a self, _v: &'a Viewer, id: ChangeId, _planned: &'a Planned) -> Boxed<'a, Result<Applied<String>, ToggleError>> {
            Box::pin(async move {
                set(&self.serve, self.record, Some(&(self.picture.clone(), id.0)))?;
                Ok(Applied { result: self.picture.clone(), rev: None, records: vec![self.record] })
            })
        }
    }

    /// Its Undo: the picture before back, where the one it picked is still there.
    pub struct Picture {
        pub serve: Arc<Serve>,
        /// The next Undo fails on the way (a file held open), as CP3 (e)'s.
        pub fail_next: AtomicBool,
    }

    impl Picture {
        pub fn new(serve: Arc<Serve>) -> Arc<Self> {
            Arc::new(Self { serve, fail_next: AtomicBool::new(false) })
        }

        pub fn fail_next(&self) {
            self.fail_next.store(true, Ordering::SeqCst);
        }
    }

    fn data(c: &Change) -> Result<Data, ToggleError> {
        Ok(serde_json::from_str(&c.data).map_err(|e| anyhow::anyhow!("{e}"))?)
    }

    impl Undoable for Picture {
        fn kind(&self) -> ChangeKind {
            ChangeKind::TestPicture
        }

        fn may(&self, v: &Viewer, _c: &Change) -> Decision {
            administers(v)
        }

        fn shows<'a>(&'a self, c: &'a Change) -> Boxed<'a, Result<Shows, ToggleError>> {
            Box::pin(async move {
                let d = data(c)?;
                let now = picked(&self.serve, d.record)?;
                Ok(if now.is_some_and(|(_, by)| by == c.id.0) { Shows::Applied } else { Shows::NotApplied })
            })
        }

        fn undo<'a>(&'a self, _path: &'a Commands, c: &'a Change, _by: &'a Viewer, _parts: Option<&'a [String]>) -> Boxed<'a, Result<Undone, Failed>> {
            Box::pin(async move {
                let d = data(c).map_err(Failed::Error)?;
                let now = picked(&self.serve, d.record).map_err(Failed::Error)?;
                if !now.is_some_and(|(_, by)| by == c.id.0) {
                    return Err(Failed::Refused(Refusal::ChangedSince(None)));
                }
                // Another task may come in here (two Undos at once, CP3).
                tokio::task::yield_now().await;
                if self.fail_next.swap(false, Ordering::SeqCst) {
                    return Err(Failed::Error(ToggleError::Refused("The picture is held open.".into())));
                }
                set(&self.serve, d.record, d.before.as_ref()).map_err(Failed::Error)?;
                Ok(Undone { rev: None, redo: None, records: vec![d.record] })
            })
        }
    }

    pub struct World {
        pub serve: Arc<Serve>,
        pub journal: Arc<Journal>,
        pub path: Commands,
        pub kind: Arc<Picture>,
        pub record: i64,
    }

    impl World {
        pub fn pick(&self, picture: &str) -> Pick {
            Pick { serve: self.serve.clone(), record: self.record, picture: picture.into() }
        }

        pub fn picture(&self) -> Option<String> {
            self.serve.catalogue().facts_said(self.record).unwrap().into_iter().find(|f| f.fact == "test-picture").and_then(|f| f.value)
        }

        pub async fn undo(&self, v: &Viewer, token: &str) -> UndoAnswer {
            self.path.undo(v, &[token.to_string()], &HashMap::new()).await
        }

        pub fn state(&self, token: &str) -> UndoState {
            self.journal.change_entry(ChangeId::of(token).unwrap()).unwrap().unwrap().change.state
        }
    }

    /// Whether the change log since `since` names record `id`.
    pub fn change_log_names(serve: &Serve, since: i64, id: &str) -> bool {
        use cratarr_index::change_log::{ChangeKind as Logged, Since};
        match serve.userdata.changes_since(Some(since), &AccountId::from_raw("root"), "", &[Logged::Record], 100).unwrap() {
            Since::Changes { changes, .. } => changes.iter().any(|c| c.item == id),
            Since::Reset { .. } => false,
        }
    }

    /// The path as a start makes it, over the same journal and stores (a process started again).
    pub fn restart(serve: &Arc<Serve>, journal: &Arc<Journal>) -> (Commands, Arc<Picture>) {
        let path = Commands::new(journal.clone(), Some(crate::app::app_serve::testing::log_of(serve)), Arc::new(|| 14));
        path.set_clock(|| T0);
        let kind = Picture::new(serve.clone());
        path.register(kind.clone());
        (path, kind)
    }

    /// The path with the test kind registered, over a served library with one record (Night Ferry), its clock at t0.
    pub fn world() -> World {
        let serve = crate::app::app_serve::testing::with_empty_catalogue();
        let record = serve.catalogue().record_for_tests("Night Ferry", 2);
        // What making it owed is in the change log already: the tests' rows are their own.
        let owed = serve.catalogue().owed_records(100).unwrap();
        { let cat = serve.catalogue(); cat.file().write_blocking(|cat_tx| cat.owed_moved(cat_tx, &owed)) }.unwrap();
        let journal = Arc::new(Journal::open(None).unwrap());
        let (path, kind) = restart(&serve, &journal);
        World { serve, journal, path, kind, record }
    }

    pub fn dave() -> Viewer {
        Viewer::new("dave", true, None, May::default(), None)
    }

    pub fn refusal(a: &UndoAnswer) -> (u16, &str) {
        assert!(a.undone.is_empty(), "{a:?}");
        let r = &a.refused[0];
        (r.status, r.error.as_str())
    }
}

#[cfg(test)]
mod commands_tests {
    use cratarr_core::app::error::ToggleError;
    use std::collections::HashMap;

    use cratarr_domain::change::{ChangeId, ChangeKind, UndoState};

    use cratarr_base::app::commands::testing::T0;
    use cratarr_base::app::commands::testing::alice;
    use crate::app::app_serve::testing::change_log_names;
    use crate::app::app_serve::testing::restart;
    use cratarr_base::app::commands::testing::root;
    use crate::app::app_serve::testing::world;
    use crate::app::app_serve::testing::{dave, refusal};
    use cratarr_base::app::commands::Stop;
    use cratarr_index::index_data::IndexData;
    use cratarr_base::app::base_journal::BaseJournal;
    use cratarr_discography::discography_catalogue::{CatalogueOwed, CatalogueRecordRows};
    use crate::app::app_serve::AppServe;

    /// AP1: a new kind joins the path by its `Undoable` alone (its kind with its scope, its command, its Undo): no route,
    /// token, table, folder or rights rule of its own. Red first: new (no path on the base: five token shapes on two routes).
    #[tokio::test]
    async fn a_new_kind_joins_the_path_by_its_undoable_alone() {
        let w = world();
        // root picks with key K: `{ result, undo, rev }`, the token at once and the rev its own rows took.
        let first = w.path.run(&root(), Some("K"), &w.pick("sleeve.jpg")).await.unwrap();
        assert_eq!(first.result, "sleeve.jpg");
        let token = first.undo.clone().expect("a token at once");
        assert!(ChangeId::of(&token).is_some(), "one token kind: {token}");
        assert!(first.rev > 0 && first.rev == w.serve.userdata.change_rev().unwrap(), "its rev: {first:?}");
        // K sent again: the first answer, nothing made twice (ID2).
        assert_eq!(w.path.run(&root(), Some("K"), &w.pick("sleeve.jpg")).await.unwrap(), first);
        assert_eq!(w.journal.change_entry(ChangeId(ChangeId::of(&token).unwrap().0 + 1)).unwrap(), None, "one Change");
        // alice tries: refused by decide(), before anything is read.
        assert!(matches!(w.path.run(&alice(), None, &w.pick("other.jpg")).await, Err(ToggleError::Forbidden(_))));
        assert!(matches!(w.undo(&alice(), &token).await.refused[0].status, 403));
        assert_eq!(w.picture().as_deref(), Some("sleeve.jpg"), "refused: nothing changed");
        // root undoes: none again.
        let a = w.undo(&root(), &token).await;
        assert_eq!((a.undone.len(), a.undone[0].name.as_str(), a.undone[0].redo.clone()), (1, "Picture picked", None), "{a:?}");
        assert_eq!(w.picture(), None);
        assert!(matches!(w.state(&token), UndoState::Undone { by: Some(ref by), .. } if by == "root"));
        // root picks again, dave undoes it: shared, any administrator.
        let again = w.path.run(&root(), None, &w.pick("sleeve.jpg")).await.unwrap().undo.unwrap();
        assert_eq!(w.undo(&dave(), &again).await.undone.len(), 1);
        assert_eq!(w.picture(), None);
        // root picks, dave picks over it: root's Undo meets a change on top and changes nothing.
        let roots = w.path.run(&root(), None, &w.pick("sleeve.jpg")).await.unwrap().undo.unwrap();
        w.path.run(&dave(), None, &w.pick("inlay.jpg")).await.unwrap();
        assert_eq!(refusal(&w.undo(&root(), &roots).await), (409, "It changed since; nothing was undone."));
        assert_eq!(w.picture().as_deref(), Some("inlay.jpg"));
        assert_eq!(w.state(&roots), UndoState::Open, "refused: not undone, its claim handed back");
        // The window passes: no longer, its record kept (JS3).
        let daves = w.path.run(&dave(), None, &w.pick("back.jpg")).await.unwrap().undo.unwrap();
        w.path.set_clock(|| T0 + 25 * 3600);
        assert_eq!(refusal(&w.undo(&dave(), &daves).await), (409, "That can no longer be undone."));
        assert_eq!(w.journal.change_entry(ChangeId::of(&daves).unwrap()).unwrap().unwrap().change.name, "Picture picked", "kept for good");
        w.path.set_clock(|| T0);
        // A stop between the intent and the store's write: the start forgets the intent; nothing written.
        w.path.stop_at(Some(Stop::Intended));
        assert!(w.path.run(&root(), None, &w.pick("lost.jpg")).await.is_err());
        let (path, _) = restart(&w.serve, &w.journal);
        assert_eq!(path.settle().await.unwrap(), 1);
        assert_eq!(w.picture().as_deref(), Some("back.jpg"));
        // A stop between the store's write and `applied`: the start finds it written, applied with its Undo.
        path.stop_at(Some(Stop::Written));
        assert!(path.run(&root(), None, &w.pick("kept.jpg")).await.is_err());
        let written = w.journal.unsettled().unwrap()[0].change.id.token();
        let (path, _) = restart(&w.serve, &w.journal);
        assert_eq!(path.settle().await.unwrap(), 1);
        assert_eq!(w.journal.change_entry(ChangeId::of(&written).unwrap()).unwrap().unwrap().change.state, UndoState::Open);
        assert_eq!(path.undo(&root(), &[written], &HashMap::new()).await.undone.len(), 1);
        assert_eq!(w.picture().as_deref(), Some("back.jpg"));
        // A second page reads the rev: what its rows say at or after the answer's rev names the record.
        let rev = path.run(&root(), None, &w.pick("last.jpg")).await.unwrap().rev;
        let id = cratarr_domain::ids::served::record(w.record);
        assert!(change_log_names(&w.serve, rev - 1, &id), "the record at the answer's rev");
    }

    /// CP3 (on the test kind): an Undo is done once. Two at once, one applies and the other is a 409 having changed nothing; a
    /// second after the first likewise; one that fails on the way leaves the Change not undone, its claim handed back, and can be
    /// tried again. Red first: new (today two Undos of one album event at once both pass, correction 1).
    #[tokio::test]
    async fn an_undo_is_done_once() {
        let w = world();
        w.path.run(&dave(), None, &w.pick("before.jpg")).await.unwrap();
        let t = w.path.run(&root(), None, &w.pick("sleeve.jpg")).await.unwrap().undo.unwrap();
        let (by_root, by_dave) = (root(), dave());
        let (a, b) = tokio::join!(w.undo(&by_root, &t), w.undo(&by_dave, &t));
        assert_eq!(a.undone.len() + b.undone.len(), 1, "{a:?} {b:?}");
        let loser = if a.undone.is_empty() { &a } else { &b };
        assert_eq!(refusal(loser), (409, "That can no longer be undone."));
        assert_eq!(w.picture().as_deref(), Some("before.jpg"), "put back once");
        assert_eq!(refusal(&w.undo(&root(), &t).await), (409, "That can no longer be undone."), "a second, after");
        // (e): it fails on the way: not undone, the claim handed back, its why said; tried again, it goes.
        let t = w.path.run(&root(), None, &w.pick("sleeve.jpg")).await.unwrap().undo.unwrap();
        w.kind.fail_next();
        let failed = w.undo(&root(), &t).await;
        assert_eq!(refusal(&failed), (409, "The picture is held open."));
        assert_eq!((w.state(&t), w.picture().as_deref()), (UndoState::Open, Some("sleeve.jpg")));
        assert_eq!(w.undo(&root(), &t).await.undone.len(), 1);
        assert_eq!(w.picture().as_deref(), Some("before.jpg"));
    }

    /// CP4 (on the test kind): an Undo of several says what it did: a 200 naming each undone and each refused with its status and
    /// words; nothing undone lost from the answer; the refused stays not undone. Red first: new (today the first failure ends the
    /// answer, the earlier undone and their redos lost, api.rs:4500-4515).
    #[tokio::test]
    async fn an_undo_of_several_says_what_it_did() {
        let w = world();
        let first = w.path.run(&root(), None, &w.pick("one.jpg")).await.unwrap().undo.unwrap();
        let second = w.path.run(&root(), None, &w.pick("two.jpg")).await.unwrap().undo.unwrap();
        // Newest first: the second goes, then the first finds its picture back where it was, and goes too; an unknown token and a
        // 0.17 shape are refused.
        let a = w.path.undo(&root(), &["c12".to_string(), first.clone(), second.clone(), "j999".to_string()], &HashMap::new()).await;
        assert_eq!(a.undone.iter().map(|u| u.token.as_str()).collect::<Vec<_>>(), [second.as_str(), first.as_str()], "{a:?}");
        assert_eq!(a.refused.iter().map(|r| (r.token.as_str(), r.status, r.error.as_str())).collect::<Vec<_>>(), [
            ("j999", 409, "That can no longer be undone."),
            ("c12", 409, "That can no longer be undone.")
        ]);
        assert!(a.rev > 0);
    }

    /// CP8 (on the test kind): an Undo before its Change applied. Queued, not started: the Undo cancels it, 200 undone, the job
    /// never runs and nothing is written. Running: 409 "Still working; undo once it's done.", the job goes on; once applied, it is
    /// told, and its Undo works as any. Its start and an Undo at once: one outcome. Red first: new (a queued Keep answers
    /// `undo: None` today, incoming/src/app/incoming/queue.rs:386).
    #[tokio::test]
    async fn an_undo_before_its_change_applies_cancels_or_waits() {
        let w = world();
        let mut told = w.path.subscribe();
        // (a)–(c): queued, its token at once; undone before it starts.
        let q = w.path.queue(&root(), None, &w.pick("queued.jpg")).await.unwrap().unwrap();
        let token = q.answer.undo.clone().unwrap();
        assert_eq!(w.state(&token), UndoState::Waiting);
        let a = w.undo(&root(), &token).await;
        assert_eq!(a.undone.len(), 1, "{a:?}");
        assert!(w.path.start(&root(), q, &w.pick("queued.jpg")).await.unwrap().is_none(), "cancelled: it never runs");
        assert_eq!(w.picture(), None, "nothing applied");
        assert!(matches!(w.state(&token), UndoState::Undone { .. }));
        // (d)–(g): running; the route doesn't wait for it.
        let q = w.path.queue(&root(), None, &w.pick("running.jpg")).await.unwrap().unwrap();
        let token = q.answer.undo.clone().unwrap();
        assert!(w.journal.write_blocking(|tx| w.journal.start_change(tx, q.id)).unwrap(), "its job starts");
        assert_eq!(refusal(&w.undo(&root(), &token).await), (409, "Still working; undo once it's done."));
        // The job goes on and applies (as `start` would, its turn taken): told, and its Undo works.
        let planned = q.planned.clone();
        let applied = w.path.apply(&root(), q.id, &w.pick("running.jpg"), &planned).await.unwrap();
        assert_eq!(applied.undo.as_deref(), Some(token.as_str()));
        assert_eq!(w.picture().as_deref(), Some("running.jpg"));
        loop {
            let t = told.recv().await.unwrap();
            if t.token == token {
                assert!(!t.undone && t.kind == ChangeKind::TestPicture && t.who.as_deref() == Some("root"));
                break;
            }
        }
        assert_eq!(w.undo(&root(), &token).await.undone.len(), 1);
        assert_eq!(w.picture(), None);
        // Its start and an Undo at once: one outcome, never both. The Undo first: cancelled before its first step, and the job,
        // coming after, never runs; the job first: it applies, and the Undo after it undoes what it applied, never a job
        // finishing after its Undo said "undone".
        let q = w.path.queue(&root(), None, &w.pick("raced.jpg")).await.unwrap().unwrap();
        let token = q.answer.undo.clone().unwrap();
        let (root, raced) = (root(), w.pick("raced.jpg"));
        let (undone, started) = tokio::join!(w.undo(&root, &token), w.path.start(&root, q, &raced));
        assert_eq!((undone.undone.len(), started.unwrap().is_some(), w.picture()), (1, false, None));
        let q = w.path.queue(&root, None, &raced).await.unwrap().unwrap();
        let token = q.answer.undo.clone().unwrap();
        let (started, undone) = tokio::join!(w.path.start(&root, q, &raced), w.undo(&root, &token));
        assert_eq!((started.unwrap().is_some(), undone.undone.len(), w.picture()), (true, 1, None));
        assert!(matches!(w.state(&token), UndoState::Undone { .. }));
    }

    /// CP9 (on the test kind's catalogue write): the answer's rev already holds its own Change. Its record's row is in the change
    /// log at once, before any refresh, at a rev no higher than the answer's; the refresh's owed-move then logs it no second time;
    /// a change made outside any command is still owed and moved at the refresh. Red first: new (today a record's rows are moved
    /// only at `Serve::refresh`, after the answer; album actions answer no rev).
    #[tokio::test]
    async fn an_answer_carries_the_rev_of_its_own_change() {
        let w = world();
        let before = w.serve.userdata.change_rev().unwrap();
        let a = w.path.run(&root(), None, &w.pick("sleeve.jpg")).await.unwrap();
        let id = cratarr_domain::ids::served::record(w.record);
        assert!(a.rev > before && change_log_names(&w.serve, before, &id), "at once, before any refresh: {a:?}");
        assert!(w.serve.catalogue().owed_records(100).unwrap().is_empty(), "nothing left owed for the refresh");
        w.serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        assert_eq!(w.serve.userdata.change_rev().unwrap(), a.rev, "the refresh logged it no second time");
        // Outside any command: owed, and moved at the refresh, as LIVE has it.
        { let cat = w.serve.catalogue(); cat.file().write_blocking(|cat_tx| cat.said(cat_tx, w.record, "year", "musicbrainz", "", Some("2015"), 9)) }.unwrap();
        assert!(!change_log_names(&w.serve, a.rev, &id));
        w.serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        assert!(change_log_names(&w.serve, a.rev, &id), "moved at the refresh");
        // An Undo's rev likewise, and told on the records' stream at that rev (CP7: the pages read the record again).
        let mut told = w.serve.library.changes().subscribe_records();
        let u = w.undo(&root(), a.undo.as_ref().unwrap()).await;
        assert!(u.rev > a.rev && change_log_names(&w.serve, u.rev - 1, &id), "{u:?}");
        let seen = told.try_recv().expect("told at once");
        assert_eq!((seen.rev, seen.ids.iter().any(|c| c.id == id)), (u.rev, true), "{seen:?}");
    }
}

#[cfg(test)]
mod incomplete {
            use cratarr_domain::incomplete::Incomplete;
            use cratarr_discography::facts::still_short;
    use cratarr_records::app::incomplete::due_albums;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueTracks};
    use crate::app::app_serve::AppServe;
    use cratarr_discography::discography_data::UserDataReleaseMatches;

    /// A3.4.1, A3.4.2: a row "of 12, has 10" beside its album now holding 12 tracks (a Replace landed since its look) is read by nothing
    /// (`still_short`: Health's records missing tracks, a record's own health rows and their "Ask for the full album", the missing tracks'
    /// release), and the pass takes that album at once, before its 60 days; an album whose row still fits (10 tracks) is read as today
    /// and waits its 60 days. Never "2 tracks missing" beside a whole album.
    #[test]
    fn a_missing_tracks_row_that_no_longer_fits_is_not_read() {
        use cratarr_domain::settings::LibraryKind as Kind;
        let root = std::env::temp_dir().join(format!("cratarr-incomplete-fits-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        std::fs::create_dir_all(&root).unwrap();
        let cat = std::sync::Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![root.clone()]).unwrap());
        let serve = cratarr_served::serve::Serve::open_on(None, &|_| None, cat.clone()).unwrap();
        serve.library.set_kinds(vec![(0, Kind::Main)]);
        let albums = [("Whole Now", 12, "00000000-0000-4000-8000-0000000034a1"), ("Still Short", 10, "00000000-0000-4000-8000-0000000034a2")];
        let mut files = Vec::new();
        for (dir, n, release) in albums {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            for t in 1..=n {
                let rel = format!("{dir}/{t:02} Track {t}.flac");
                std::fs::write(root.join(&rel), &rel).unwrap();
                files.push((rel, dir, t, release));
            }
        }
        cat.walk_all();
        cat.pretend_read_for_tests();
        for (rel, dir, t, release) in &files {
            let (title, number) = (format!("Track {t}"), t.to_string());
            cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), rel, &[("album", *dir), ("albumartist", "Kite Theory"), ("title", title.as_str()), ("tracknumber", number.as_str()), ("musicbrainz_albumid", *release)]);
        }
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let in_library = |dir: &str| serve.library.album_in(cratarr_domain::ids::FolderKey::of_row(0), dir).unwrap().expect("built");
        let (whole, short) = (in_library("Whole Now"), in_library("Still Short"));
        let row = Incomplete {
            of: 12,
            has: 10,
            release: "Night Walks, 2020, CD".into(),
            release_group: None,
            release_id: Some("00000000-0000-4000-8000-0000000034b1".into()),
            missing: vec![(1, 11, "Track 11".into()), (1, 12, "Track 12".into())],
            length_ms: None,
            longest_ms: None,
        };
        let t = cratarr_core::app::moment::now_secs();
        for album in [&whole, &short] {
            serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_album_complete(ud_tx, album, Some(&serde_json::to_string(&row).unwrap()), Some(1), t)).unwrap();
        }
        let read: Vec<String> = still_short(&serve.library, &serve.userdata, None).unwrap().into_iter().map(|(a, _)| a).collect();
        assert_eq!(read, [short.clone()], "the row that no longer fits is read by nothing; the one that fits as today");
        let due: Vec<String> = due_albums(&serve.library, &serve.catalogue, &serve.userdata, t + 60).unwrap().into_iter().map(|(a, _)| a).collect();
        assert_eq!(due, [whole.clone()], "the album whose row no longer fits taken at once; the other waits its 60 days");
        for (file, src) in [("app_health.rs", cratarr_test_utils::code::production(include_str!("../../../app/src/app/app_health.rs"))), ("track_fetch.rs", cratarr_test_utils::code::production(concat!(include_str!("../../../file-changes/src/app/track_fetch.rs"), include_str!("../../../requests/src/app/track_fetch.rs"))))] {
            assert!(src.contains("cratarr_discography::facts::still_short(") && !src.contains("albums_incomplete("), "{file} reads the rows that fit alone");
        }
        std::fs::remove_dir_all(&root).ok();
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod track_fetch_testing {
    use std::path::Path;
    use std::sync::Arc;

    /// The catalogue of one main folder, `music`, and a server of its own over it (its data in `data`), as a start attaches them:
    /// what is in `music` now is what the catalogue finds.
    pub fn served_over(music: &Path, data: &Path) -> (Arc<cratarr_store::catalogue::Catalogue>, Arc<cratarr_served::serve::Serve>) {
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![music.to_path_buf()]).unwrap());
        let serve = cratarr_served::serve::Serve::open_on(Some(data), &|_| None, cat.clone()).unwrap();
        serve.library.set_kinds(vec![(0, cratarr_domain::settings::LibraryKind::Main)]);
        (cat, serve)
    }
}

#[cfg(test)]
mod track_fetch_tests {
    use std::path::Path;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;
    use cratarr_requests::app::track_fetch::*;

    /// WM.23's placing half (COU.18 (d), T-COU-17; C-WM-7): a fetched track is placed untouched, its bytes the staged file's
    /// (sha256 before and after), beside its neighbours under their naming, through a hidden name; the placement (its record, the
    /// track's place on the list) said to the catalogue before it appears; no cover written in or beside. Never a tag cleared, copied
    /// or set; never a file but the track written. Red first: the track was retagged from a neighbour and the cover put inside.
    #[tokio::test]
    async fn a_fetched_track_is_placed_untouched() {
        use sha2::Digest;
        let d = std::env::temp_dir().join(format!("cratarr-wm23-place-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        let (music, cat, serve) = library_with(&d, &[("Glass Harbour/Deep Water/01 Breakwater.flac", "Breakwater"), ("Glass Harbour/Deep Water/02 Sea Wall.flac", "Sea Wall"), ("Glass Harbour/Deep Water/04 Undertow.flac", "Undertow")]);
        let album = serve.library.album_in(cratarr_domain::ids::FolderKey::of_row(0), "Glass Harbour/Deep Water").unwrap().expect("built");
        let record = cratarr_domain::ids::served::record_number(&album).unwrap();
        let staged = d.join("a1b2c3.mp3");
        std::fs::write(&staged, b"the staged bytes, tags and all").unwrap();
        let before = sha2::Sha256::digest(std::fs::read(&staged).unwrap());
        let track = ReleaseTrack { disc: 1, position: 3, title: "Night Pier".into(), artist: "Glass Harbour".into(), length_ms: Some(200_000), recording: "rec-3".into(), have: None, track_id: "t-3".into(), artist_id: None, path: None, ..track_for(0, 0, "", "", None, "") };
        let wanted = Wanted { album: album.clone(), track, replace: None };
        let (dest, _undo) = place_track(&cratarr_base::turn::Turn::for_tests(), &serve.library, &serve.catalogue, &serve.outside, &serve.data_dir, &crate::app::app_serve::LibraryBuilder::of_server(serve.clone()), &wanted, &staged, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).expect("placed");
        assert_eq!(dest, music.join("Glass Harbour/Deep Water/03 Night Pier.mp3"), "named as its neighbours are");
        assert_eq!(sha2::Sha256::digest(std::fs::read(&dest).unwrap()), before, "its bytes the staged file's: no tag written, no cover inside");
        let mut names: Vec<String> = std::fs::read_dir(music.join("Glass Harbour/Deep Water")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names, ["01 Breakwater.flac", "02 Sea Wall.flac", "03 Night Pier.mp3", "04 Undertow.flac"], "nothing written beside it, no hidden name left");
        let placed: Option<(i64, u32, u32)> = cat
            .db_for_tests()
            .query_row("SELECT record, disc, number FROM placements WHERE folder = 0 AND path = ?1", ["Glass Harbour/Deep Water/03 Night Pier.mp3"], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .ok();
        assert_eq!(placed, Some((record, 1, 3)), "said to the catalogue as placed, at its place");
        std::fs::remove_dir_all(&d).ok();
    }

    /// COU.2's fetch half (T-COU-15): "Pier" `al-302`, a one-track single, its picture P302 inside its one file and no cover file
    /// beside. A better copy of its track is never refused for want of a neighbour: placed in the single's folder, named as the file it
    /// replaces was with its own extension, its bytes the staged file's; the replaced file to the trash; and before it goes, P302, the
    /// record's picture's source, kept in Cratarr's store as the record's (`kept`). Red first: "The album has no other track to take
    /// its tags from".
    #[tokio::test]
    async fn a_better_copy_of_a_one_track_record_is_placed_and_keeps_its_picture() {
        let d = std::env::temp_dir().join(format!("cratarr-cou2-place-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        let (music, data) = (d.join("music"), d.join("data"));
        std::fs::create_dir_all(&data).unwrap();
        let single = music.join("Glass Harbour/Pier (2018)");
        std::fs::create_dir_all(&single).unwrap();
        let old = cratarr_catalogue::tags::fixtures::flac(&single, "01 Pier");
        let p302: Vec<u8> = b"\x89PNG\r\n\x1a\nP302-picture".to_vec();
        assert!(cratarr_file_changes::covers_inside::replace(&cratarr_base::turn::Turn::for_tests(), std::slice::from_ref(&old), Some((&p302, "image/png"))).is_empty(), "P302 inside");
        let (cat, serve) = served_over(&music, &data);
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), "Glass Harbour/Pier (2018)/01 Pier.flac", &[("album", "Pier"), ("albumartist", "Glass Harbour"), ("title", "Pier"), ("tracknumber", "1")]);
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let album = serve.library.album_in(cratarr_domain::ids::FolderKey::of_row(0), "Glass Harbour/Pier (2018)").unwrap().expect("built");
        let record = cratarr_domain::ids::served::record_number(&album).unwrap();
        let (tracks, ..) = cratarr_base::app::renumber_base::tracks_of_in(&serve.library, &album).unwrap();
        assert_eq!(tracks.len(), 1, "a one-track single");
        let staged = d.join("a1b2c3.mp3");
        std::fs::write(&staged, b"the better copy's bytes").unwrap();
        let track = ReleaseTrack { disc: 1, position: 1, title: "Pier".into(), artist: "Glass Harbour".into(), length_ms: Some(200_000), recording: "rec-1".into(), have: None, track_id: "t-1".into(), artist_id: None, path: None, ..track_for(0, 0, "", "", None, "") };
        let wanted = Wanted { album: album.clone(), track, replace: Some(tracks[0].id.clone()) };
        let (dest, _undo) = place_track(&cratarr_base::turn::Turn::for_tests(), &serve.library, &serve.catalogue, &serve.outside, &serve.data_dir, &crate::app::app_serve::LibraryBuilder::of_server(serve.clone()), &wanted, &staged, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).expect("never refused for want of a neighbour");
        assert_eq!(dest, single.join("01 Pier.mp3"), "named as the file it replaces was, its own extension, in its folder");
        assert_eq!(std::fs::read(&dest).unwrap(), b"the better copy's bytes", "untouched");
        assert!(!old.exists(), "the replaced file to the trash");
        let kept = cat.kept_cover(record).unwrap().expect("its picture kept before the file went");
        assert_eq!((kept.bytes.as_slice(), kept.how.as_str()), (p302.as_slice(), cratarr_discography::discography_catalogue::covers::KEPT), "P302, kept as the record's");
        std::fs::remove_dir_all(&d).ok();
    }

    /// 0092's Undo for an added track: it takes out only the file it placed. A file at its place that is not that one any more (a
    /// person's own, a later Better copy's) is left as it is, and said. Red first: whatever lay at the added track's place went to
    /// the trash.
    #[tokio::test]
    async fn an_added_tracks_undo_leaves_a_file_changed_since_as_it_is() {
        let d = std::env::temp_dir().join(format!("cratarr-added-since-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        let (_, cat, serve) = library_with(&d, &[("Glass Harbour/Deep Water/01 Breakwater.flac", "Breakwater"), ("Glass Harbour/Deep Water/02 Sea Wall.flac", "Sea Wall")]);
        let album = serve.library.album_in(cratarr_domain::ids::FolderKey::of_row(0), "Glass Harbour/Deep Water").unwrap().expect("built");
        let staged = d.join("a1b2c3.mp3");
        std::fs::write(&staged, b"the staged bytes").unwrap();
        let track = ReleaseTrack { disc: 1, position: 3, title: "Night Pier".into(), artist: "Glass Harbour".into(), length_ms: Some(200_000), recording: "rec-3".into(), have: None, track_id: "t-3".into(), artist_id: None, path: None, ..track_for(0, 0, "", "", None, "") };
        let (dest, undo) = place_track(&cratarr_base::turn::Turn::for_tests(), &serve.library, &serve.catalogue, &serve.outside, &serve.data_dir, &crate::app::app_serve::LibraryBuilder::of_server(serve.clone()), &Wanted { album, track, replace: None }, &staged, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).expect("placed");
        std::fs::write(&dest, b"their own since").unwrap();

        let undone = cratarr_file_changes::track_undo::undo_at(&cratarr_base::turn::Turn::for_tests(), Some(&*cat), cratarr_core::app::moment::now_secs(), &undo, &dest);
        assert_eq!(std::fs::read(&dest).ok().as_deref(), Some(&b"their own since"[..]), "never taken");
        assert!(undone.is_err_and(|e| e.to_string().contains("changed since it was written")), "and said");
        std::fs::remove_dir_all(&d).ok();
    }

    /// A library of one main folder, `d`'s `music` (its data `d`'s `data`), with `tracks` added (`testing::add`) and built: the
    /// folder, its catalogue and its server, as a fetched track finds them.
    fn library_with(d: &Path, tracks: &[(&str, &str)]) -> (PathBuf, Arc<cratarr_store::catalogue::Catalogue>, Arc<cratarr_served::serve::Serve>) {
        let (music, data) = (d.join("music"), d.join("data"));
        std::fs::create_dir_all(&data).unwrap();
        let (cat, serve) = served_over(&music, &data);
        cratarr_served::serve::testing::add(&cat, &music, 0, tracks);
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        (music, cat, serve)
    }

    // ---- A file already on the server

            use cratarr_records::app::track_fetch_records::ReleaseTrack;
    use crate::app::app_serve::testing::served_over;
    use cratarr_requests::app::track_fetch::FetchJob;
    use cratarr_requests::app::track_fetch::FetchView;
    use cratarr_requests::app::track_fetch::Fetching;
    use cratarr_requests::app::track_fetch::Searching;
    use cratarr_requests::app::track_fetch::Wanted;
    use cratarr_requests::app::track_fetch::fetch_view;
    use cratarr_requests::app::track_fetch::gate;
    use cratarr_requests::app::track_fetch::gate_track;
    use cratarr_requests::app::track_fetch::gate_track_noted;
    use cratarr_requests::app::track_fetch::jobs;
    use cratarr_requests::app::track_fetch::looked_up;
    use cratarr_requests::app::track_fetch::place_track;
    use cratarr_requests::app::track_fetch::resume_through;
    use cratarr_requests::app::track_fetch::rows;
    use cratarr_requests::app::track_fetch::search_through;
    use cratarr_requests::app::track_fetch::search_view;
    use cratarr_requests::app::track_fetch::staged;
    use cratarr_requests::app::track_fetch::tidy;
    use cratarr_requests::app::track_fetch::track_for;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueTracks};
    use crate::app::app_serve::AppServe;
    use cratarr_discography::discography_catalogue::CatalogueCovers;

    /// CU15.1: the gate asks through the door. A stand-in door expecting the recordings of one print, answering 0.97 for recording
    /// `rec-r1`; a staged FLAC of a release track `rec-r1` of its length. Soulseek's gate (`gate_track`) and the single fetch's (`gate`)
    /// each ask the door once, with the file's print, and pass at 0.97; a track with no recording (Discogs' or Bandcamp's list) asks
    /// nothing (OQ9 (a)); the file deleted before the gate runs is refused as the file's, the door never asked. Never AcoustID asked
    /// but through the door; never a decode while there is no room (`memwatch::room`).
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn the_gate_asks_through_the_door() {
        // A Soulseek of a server of its own, which the test hands its stand-in door (G4).
        let served = crate::app::app_serve::with_catalogue_for_tests(Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap()));
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::of(&crate::app::app_base::own_stores(&served), &served.outside, &served.journal, &served.data_dir, &crate::app::discography_db::testing::of(&served), cratarr_requests::app::soulseek_list::SoulseekList::of(&served.outside, &served.data_dir)));
        use cratarr_records::{app::references_door::Asked, app::references_door::StandIn};
        use cratarr_outside::app::turn::class;
        use cratarr_domain::failures::Failure;
        let _one = cratarr_store::app::switches::TEST_STATE.read().await; // the gate reads background reading's switch, which TN's tests move
        let d = cratarr_catalogue::tags::fixtures::dir("gate-door");
        let tide = cratarr_requests::fixtures::gate::TIDE_TABLES;
        let file = d.join("02 Neap.flac");
        std::fs::copy(cratarr_requests::fixtures::gate::gate_cases_once().join(cratarr_requests::fixtures::gate::CLEAN).join(tide.folder()).join(tide.file(2)), &file).unwrap();
        let print = cratarr_outside::acoustid::print(&file).unwrap();
        let track = track_for(1, 2, "Neap", "Glass Harbour", Some(4_000), "rec-r1");
        let door = StandIn::new().recordings(vec![cratarr_outside::acoustid::Found { score: 0.97, recordings: vec![cratarr_outside::acoustid::Recording::of("rec-r1")] }]).hand(&served.outside);
        let soulseeks = gate_track(sk, &file, &track, cratarr_outside::app::outside::By::for_tests()).await;
        let single = gate(sk, &file, &track, cratarr_outside::app::outside::By::for_tests()).await;
        assert_eq!((soulseeks.unwrap(), single.unwrap()), (0.97, 0.97), "both pass at the door's 0.97");
        let asked = Asked::Recordings { fingerprint: print.fingerprint.clone(), duration_secs: print.duration_secs };
        assert_eq!(door.asked(), [asked.clone(), asked.clone()], "once a file, with its print");
        assert_eq!(gate(sk, &file, &track_for(1, 2, "Neap", "Glass Harbour", Some(4_000), ""), cratarr_outside::app::outside::By::for_tests()).await.unwrap(), 1.0, "no recording: judged by sound and length");
        assert_eq!(door.asked().len(), 2, "no recording, nothing asked");
        // No room: nothing decoded, nothing asked, while there is none.
        cratarr_core::memwatch::FULL.set(true);
        let waited = tokio::time::timeout(std::time::Duration::from_millis(300), gate(sk, &file, &track, cratarr_outside::app::outside::By::for_tests())).await;
        cratarr_core::memwatch::FULL.set(false);
        assert!(waited.is_err(), "it waits for room");
        assert_eq!(door.asked().len(), 2, "no decode while there is no room");
        // The variant: the staged file deleted before the gate runs.
        std::fs::remove_file(&file).unwrap();
        let gone = gate(sk, &file, &track, cratarr_outside::app::outside::By::for_tests()).await.unwrap_err();
        assert_eq!(class(&gone), Failure::File, "refused as the file's: {gone:#}");
        assert_eq!(door.asked().len(), 2, "the door never asked");
        assert!(door.violations().is_empty(), "{:?}", door.violations());
        std::fs::remove_dir_all(&d).ok();
    }

    /// SKR1.7 (SKR1.3, SKR1.5, SKR1.6): Soulseek's check and single-track fetch's gate judge by the one twin rule, AcoustID asked
    /// through the door. A twin by title and length passes both, Soulseek's saying so beside its notes. Another recording that is no
    /// twin: the requested recording's fingerprints asked once, the answer kept with the request (its track), never asked again; it
    /// has some, so the file is refused naming the other. A requested recording with none: judged as unknown, passing, saying why.
    /// 0.19.8 production, 2026-12-20 06:51–07:22 Amsterdam: Soulseek's check reads each file inside the background pace's turn, which
    /// took its room (the one place past the reserve, after its wait); its read waited for room again and, with memory above the
    /// reserve, never had it. The gate's one turn stayed held, and the folder pass's tag reads waited behind it ("Cratarr has stopped
    /// processing changes"). The check's read takes no second wait: with no room at all now, it still reads.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn the_checks_read_waits_for_no_room_its_turn_gave() {
        let served = crate::app::app_serve::with_catalogue_for_tests(Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap()));
        let (sk, by) = (&Arc::new(cratarr_requests::app::soulseek::Soulseek::of(&crate::app::app_base::own_stores(&served), &served.outside, &served.journal, &served.data_dir, &crate::app::discography_db::testing::of(&served), cratarr_requests::app::soulseek_list::SoulseekList::of(&served.outside, &served.data_dir))), cratarr_outside::app::outside::By::for_tests());
        let _one = cratarr_store::app::switches::TEST_STATE.read().await;
        let d = cratarr_catalogue::tags::fixtures::dir("gate-no-second-wait");
        let tide = cratarr_requests::fixtures::gate::TIDE_TABLES;
        let file = d.join("02 Neap.flac");
        std::fs::copy(cratarr_requests::fixtures::gate::gate_cases_once().join(cratarr_requests::fixtures::gate::CLEAN).join(tide.folder()).join(tide.file(2)), &file).unwrap();
        let track = track_for(1, 2, "Neap", "Glass Harbour", Some(4_000), "rec-none");
        let door = cratarr_records::app::references_door::StandIn::new().prints_of("rec-none", false).hand(&served.outside);
        cratarr_core::memwatch::FULL.set(true);
        let read = tokio::time::timeout(
            std::time::Duration::from_secs(30),
            gate_track_noted(&file, &track, |p| looked_up(sk, p, by.clone()), |r| cratarr_requests::app::track_fetch::asked_prints(sk, r, by.clone())),
        )
        .await;
        cratarr_core::memwatch::FULL.set(false);
        assert!(read.is_ok(), "the check's read waited for room its turn had given");
        drop(door);
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn every_gate_judges_by_the_one_twin_rule() {
        // A Soulseek of a server of its own, which the test hands its stand-in doors (G4).
        let served = crate::app::app_serve::with_catalogue_for_tests(Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap()));
        let (sk, by) = (&Arc::new(cratarr_requests::app::soulseek::Soulseek::of(&crate::app::app_base::own_stores(&served), &served.outside, &served.journal, &served.data_dir, &crate::app::discography_db::testing::of(&served), cratarr_requests::app::soulseek_list::SoulseekList::of(&served.outside, &served.data_dir))), cratarr_outside::app::outside::By::for_tests());
        use cratarr_records::app::references_door::{Asked, StandIn};
        use cratarr_outside::app::turn::class;
        use cratarr_domain::failures::Failure;
        let _one = cratarr_store::app::switches::TEST_STATE.read().await; // the gate reads background reading's switch, which TN's tests move
        let d = cratarr_catalogue::tags::fixtures::dir("gate-twin");
        let tide = cratarr_requests::fixtures::gate::TIDE_TABLES;
        let file = d.join("02 Neap.flac");
        std::fs::copy(cratarr_requests::fixtures::gate::gate_cases_once().join(cratarr_requests::fixtures::gate::CLEAN).join(tide.folder()).join(tide.file(2)), &file).unwrap();
        let named = |score: f32, id: &str, title: &str, secs: f64| cratarr_outside::acoustid::Found {
            score,
            recordings: vec![cratarr_outside::acoustid::Recording { id: id.into(), title: Some(title.into()), duration: Some(secs), releasegroups: Vec::new() }],
        };
        let asked_prints = |door: &Arc<cratarr_records::app::references_door::StandIn>| door.asked().iter().filter(|a| matches!(a, Asked::Prints(_))).count();

        // A twin by title and length: both gates pass it at its score; Soulseek's says it was taken as a twin.
        let track = track_for(1, 2, "Neap", "Glass Harbour", Some(4_000), "rec-asked");
        let door = StandIn::new().recordings(vec![named(0.95, "rec-twin", "Neap", 4.0)]).hand(&served.outside);
        assert_eq!(gate(sk, &file, &track, by.clone()).await.unwrap(), 0.95, "single-track fetch's gate passes the twin");
        let (score, notes) = gate_track_noted(&file, &track, |p| looked_up(sk, p, by.clone()), |r| cratarr_requests::app::track_fetch::asked_prints(sk, r, by.clone())).await.unwrap();
        assert_eq!(score, 0.95, "Soulseek's check passes the twin");
        assert!(notes.as_deref().is_some_and(|n| n.contains("twin") && n.contains("rec-twin")), "its judgement says so: {notes:?}");
        assert_eq!(asked_prints(&door), 0, "a twin asks nothing more");
        assert!(door.violations().is_empty(), "{:?}", door.violations());
        drop(door);

        // Another recording, no twin; the requested one has fingerprints: asked once, kept with the request, refused naming it.
        let door = StandIn::new().recordings(vec![named(0.97, "rec-other", "Spring Tide", 4.0)]).prints_of("rec-asked", true).hand(&served.outside);
        let refused = gate_track(sk, &file, &track, by.clone()).await.unwrap_err();
        assert_eq!(class(&refused), Failure::File, "the file's: {refused:#}");
        assert!(format!("{refused:#}").contains("Spring Tide"), "named: {refused:#}");
        assert_eq!(track.prints.get(), Some(true), "kept with the request");
        let again = track.clone();
        assert!(gate(sk, &file, &again, by.clone()).await.is_err(), "refused by the other gate alike");
        assert_eq!(asked_prints(&door), 1, "asked once for the request, never again");
        assert!(door.violations().is_empty(), "{:?}", door.violations());
        drop(door);

        // A requested recording with no fingerprints: judged as unknown, passing at 1.0 on both gates, saying why.
        let track = track_for(1, 2, "Neap", "Glass Harbour", Some(4_000), "rec-none");
        let door = StandIn::new().recordings(vec![named(0.97, "rec-other", "Spring Tide", 4.0)]).prints_of("rec-none", false).hand(&served.outside);
        let (score, notes) = gate_track_noted(&file, &track, |p| looked_up(sk, p, by.clone()), |r| cratarr_requests::app::track_fetch::asked_prints(sk, r, by.clone())).await.unwrap();
        assert_eq!(score, 1.0);
        assert!(notes.as_deref().is_some_and(|n| n.contains("no fingerprints")), "{notes:?}");
        assert_eq!(gate(sk, &file, &track, by).await.unwrap(), 1.0);
        assert_eq!(asked_prints(&door), 1, "once");
        assert!(door.violations().is_empty(), "{:?}", door.violations());
        drop(door);
        std::fs::remove_dir_all(&d).ok();
    }

    /// DQ5 (DI-Q3 (a)): root's single search for a track of `al-42`, five candidates; root's fetch of candidate 2 under way, slskd
    /// holding it at 40 %; a staged file of an earlier fetch that passed its gate, not yet added. After a restart: the search answers the
    /// same; the fetch reads 0 % until slskd is read, is followed by its batch (no second POST) and passes; the staged file still offers
    /// Add to album and the tidy leaves it. Never a 404 for a search made before the restart, a staged file a row names tidied away, nor
    /// the fetch asked twice.
    /// A4: a search keeps the account that started it on its row through its own task's updates (that task has no request: it
    /// wrote the row as Cratarr's, its asker lost).
    #[tokio::test]
    async fn a_search_keeps_its_asker_through_its_own_tasks_updates() {
        let d = std::env::temp_dir().join(format!("cratarr-asker-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        let journal = Arc::new(cratarr_store::journal::Journal::open(Some(&d.join("journal.sqlite"))).unwrap());
        let served = cratarr_served::serve::Serve::open_made(None, &|_| None, cratarr_served::serve::Made { journal: journal.clone(), ..cratarr_served::serve::testing::made(None, Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap())) }).unwrap();
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::of(&crate::app::app_base::own_stores(&served), &served.outside, &served.journal, &served.data_dir, &crate::app::discography_db::testing::of(&served), cratarr_requests::app::soulseek_list::SoulseekList::of(&served.outside, &served.data_dir)));
        let answer = serde_json::json!({ "username": "peer-a", "hasFreeUploadSlot": true, "queueLength": 0, "uploadSpeed": 100,
            "files": [{ "filename": r"x\Glass Harbour\04 Ferry Bell.flac", "size": 1000, "length": 100 }] });
        let slskd = cratarr_fetchers::slskd::scripted::Scripted::new().answers(vec![answer]).writes_to(&d, None);
        let track = track_for(1, 4, "Ferry Bell", "Glass Harbour", Some(100_000), "rec-4");
        let bob = cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("bob"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true };
        let sid = search_through(sk, "al-42", track, slskd.client(), &bob);
        for _ in 0..500 {
            if search_view(sk, &sid).is_some_and(|v| v.state != Searching::Searching) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(search_view(sk, &sid).unwrap().state, Searching::Done);
        let (row, _) = journal.intake_item(&sid).unwrap().unwrap();
        assert_eq!(row.asked_by.as_deref(), Some("bob"), "its row once its search answered");
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn a_single_search_and_fetch_survive_a_restart() {
        let d = std::env::temp_dir().join(format!("cratarr-dq5-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        let journal = Arc::new(cratarr_store::journal::Journal::open(Some(&d.join("journal.sqlite"))).unwrap());
        let served = cratarr_served::serve::Serve::open_made(None, &|_| None, cratarr_served::serve::Made { journal: journal.clone(), ..cratarr_served::serve::testing::made(None, Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap())) }).unwrap();
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::of(&crate::app::app_base::own_stores(&served), &served.outside, &served.journal, &served.data_dir, &crate::app::discography_db::testing::of(&served), cratarr_requests::app::soulseek_list::SoulseekList::of(&served.outside, &served.data_dir)));
        let answer = |user: &str| serde_json::json!({ "username": user, "hasFreeUploadSlot": true, "queueLength": 0, "uploadSpeed": 100,
            "files": [{ "filename": r"x\Glass Harbour\04 Ferry Bell.flac", "size": 1000, "length": 100 }] });
        let answers: Vec<serde_json::Value> = ["peer-a", "peer-b", "peer-c", "peer-d", "peer-e"].iter().map(|u| answer(u)).collect();
        // slskd holds root's fetch of candidate 2 from before the restart, its batch b-16 at 40 %.
        let slskd = cratarr_fetchers::slskd::scripted::Scripted::new().answers(answers).knows("b-16", "peer-c", &[r"x\Glass Harbour\04 Ferry Bell.flac".to_string()], 40.0).writes_to(&d, None);
        let track = track_for(1, 4, "Ferry Bell", "Glass Harbour", Some(100_000), "rec-4");
        let sid = search_through(sk, "al-42", track.clone(), slskd.client(), &cratarr_domain::serve::who::Acting::Cratarr);
        for _ in 0..500 {
            if search_view(sk, &sid).is_some_and(|v| v.state != Searching::Searching) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let found = search_view(sk, &sid).unwrap();
        assert_eq!((found.state.clone(), found.candidates.len()), (Searching::Done, 5));
        let passing = |_: PathBuf, _: ReleaseTrack| async { Ok::<f32, anyhow::Error>(0.97) };
        // Root's fetch of candidate 2, under way in slskd as b-16, kept as its row was written when it began.
        let fid = "f-16".to_string();
        jobs(sk, |j| {
            let f = FetchJob { wanted: Wanted { album: "al-42".into(), track: track.clone(), replace: None }, view: FetchView { state: Fetching::Downloading, percent: 40.0, why: None, score: None, failure: None }, staged: None, candidate: Some((found.candidates[2].clone(), "b-16".into())) , asked_by: None };
            rows::keep_fetch(sk, &fid, &f);
            j.fetches.insert(fid.clone(), f);
        });
        // An earlier fetch that passed its gate, staged, not added.
        let earlier = d.join("staging").join("f-earlier").join("04 Ferry Bell.flac");
        std::fs::create_dir_all(earlier.parent().unwrap()).unwrap();
        std::fs::write(&earlier, b"flac").unwrap();
        let candidate = found.candidates[0].clone();
        jobs(sk, |j| {
            let f = FetchJob { wanted: Wanted { album: "al-42".into(), track: track.clone(), replace: None }, view: FetchView { state: Fetching::Passed, percent: 100.0, why: None, score: Some(0.98), failure: None }, staged: Some(earlier.clone()), candidate: Some((candidate, "b-earlier".into())) , asked_by: None };
            rows::keep_fetch(sk, "f-earlier", &f);
            j.fetches.insert("f-earlier".into(), f);
        });
        let posts = slskd.posts().len();

        // The restart: the memory gone, the rows read back.
        restarted(sk, &[&sid, &fid, "f-earlier"]);
        let back = search_view(sk, &sid).expect("no 404 for a search made before the restart");
        assert_eq!((back.state, back.candidates.iter().map(|c| c.user.clone()).collect::<Vec<_>>()), (Searching::Done, found.candidates.iter().map(|c| c.user.clone()).collect::<Vec<_>>()));
        assert_eq!(back.candidates[2].offered.filename, found.candidates[2].offered.filename, "each candidate's file to ask for");
        assert_eq!(fetch_view(sk, &fid).map(|v| (v.state, v.percent)), Some((Fetching::Downloading, 0.0)), "0 % until slskd is read again");
        assert!(staged(sk, "f-earlier"), "the staged file still offers Add to album");
        tidy(sk, &d.join("staging"));
        assert!(earlier.exists(), "the tidy leaves what a row names");
        resume_through(sk, slskd.client(), d.clone(), d.join("staging"), passing);
        for b in slskd.going() {
            slskd.release(&b);
        }
        for _ in 0..1000 {
            if fetch_view(sk, &fid).is_some_and(|v| v.state == Fetching::Passed) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(fetch_view(sk, &fid).map(|v| v.state), Some(Fetching::Passed), "followed by its batch to its end");
        assert_eq!(slskd.posts().len(), posts, "no second POST");
        std::fs::remove_dir_all(&d).ok();
    }
}
