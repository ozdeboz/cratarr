//! Tests moved up from incoming's files (the app split's phase 2): each runs the one path on the whole app (`App::new`,
//! or every_copy's records on it), so they go up to the top. By origin, their bodies as they were but for paths.

/// From `file_runs`' tests.
#[cfg(test)]
mod file_runs {
    use std::path::Path;
    use std::sync::Arc;

    use cratarr_file_changes::app::file_runs::testing::cut_after_the_first;
    use cratarr_file_changes::app::file_runs::testing::entry;
    use cratarr_file_changes::app::file_runs::testing::proposal;
    use cratarr_file_changes::app::file_runs::testing::s;
    use cratarr_file_changes::app::file_runs::testing::tag_write;
    use crate::app::file_runs::testing::Bare;
    use cratarr_file_changes::{
        app::file_runs::apply_one, app::file_runs::apply_whole, app::file_runs::busy, app::file_runs::CUT,
        app::file_runs::fields_of, app::file_runs::holds, app::file_runs::MOVE, app::file_runs::reached,
        app::file_runs::restore_whole, app::file_runs::RUN, app::file_runs::run, app::file_runs::RunEntry, app::file_runs::runs,
        app::file_runs::start, app::file_runs::undo,
    };
    use cratarr_base::app::file_runs_base::Proposal;
    use cratarr_catalogue::tags::fixtures::*;
    use cratarr_catalogue::catalogue_ext::CatalogueFolders;
    use cratarr_catalogue::catalogue_in_use::CatalogueInUse;

    /// An `App` with no server, for what asks it: its journal, the list of runs.
    async fn app(tag: &str) -> Arc<crate::app::App> {
        let d = dir(tag);
        std::fs::create_dir_all(d.join(cratarr_playlists::playlists::PLAYLIST_DIR)).unwrap();
        let cfg = cratarr_core::config::Config::from_lookup(|_| None).unwrap();
        let saved = cratarr_store::settings::Saved { music_folder: Some(d.to_string_lossy().into_owned()), ..Default::default() };
        crate::app::App::new(cfg, saved, cratarr_store::settings::Origin::Env, None, cratarr_discography::discography_catalogue::open_steps::testing::open_as_top(None), cratarr_store::userdata::open_steps::testing::for_tests()).await.unwrap()
    }

    #[tokio::test]
    async fn a_run_under_way_is_on_the_list_once_and_a_run_cut_off_is_on_it_with_its_undo() {
        let app = app("run-entry-list").await;
        let p = proposal(vec![tag_write("a", Path::new("/m/a.flac"), &["ep"])]);
        let e = RunEntry::begin(app.journal.clone(), &p, cratarr_core::app::moment::now_secs(), None, 1000);
        let id = e.id.unwrap();
        assert!(runs(&app, 0).unwrap().iter().all(|s| s.id != format!("{RUN}{id}")), "told as it goes: its entry waits for its end");
        // A restart: nothing is writing, and the entry is all that is left of it.
        app.journal.run_ended(id);
        let cut = runs(&app, 0).unwrap().into_iter().find(|s| s.id == format!("{RUN}{id}")).unwrap();
        assert_eq!(cut.undo, Some(format!("{RUN}{id}")));
        assert_eq!(cut.failed.iter().map(|f| f.why.as_str()).collect::<Vec<_>>(), [CUT]);
    }

    /// Two journals number their runs alike, each from 1: an Undo going in one is no run of the other's (the gate of
    /// 2026-11-16 saw another test's Undo on this list above). The one lock holds the Undo waiting while both lists are read.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests of a turn: one at a time by design")]
    async fn an_undo_under_way_is_on_its_own_journals_list_alone() {
        let (one, two) = (app("undo-own-one").await, app("undo-own-two").await);
        let p = proposal(vec![tag_write("a", Path::new("/m/a.flac"), &["ep"])]);
        let now = cratarr_core::app::moment::now_secs();
        let id = RunEntry::begin(one.journal.clone(), &p, now, None, 1000).id.unwrap();
        one.journal.run_ended(id);
        let held = one.incoming.turn().await;
        assert_eq!(undo(&one, &format!("{RUN}{id}"), None, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().state, cratarr_base::app::file_runs_base::RunState::Waiting);
        assert_eq!(RunEntry::begin(two.journal.clone(), &p, now, None, 1000).id, Some(id), "numbered alike");
        assert!(runs(&two, 0).unwrap().iter().all(|s| s.id != format!("{RUN}{id}")), "the other journal's Undo is none of this one's runs");
        assert!(runs(&one, 0).unwrap().iter().any(|s| s.id == format!("{RUN}{id}") && s.state == cratarr_base::app::file_runs_base::RunState::Waiting), "its own, waiting its turn");
        assert!(busy(&one.journal, "types") && !busy(&two.journal, "types"), "busy, as its own list says");
        drop(held);
    }

    /// Inside the second before the next save, so the entry still says the first album was not finished with.
    #[tokio::test]
    async fn a_run_cut_off_says_on_its_page_what_was_written_whatever_its_entry_got_to() {
        let app = app("run-entry-page").await;
        let d = dir("run-entry-page-files");
        let (one, two) = (flac(&d, "one"), flac(&d, "two"));
        let p = proposal(vec![tag_write("a", &one, &["ep"]), tag_write("b", &two, &["ep"])]);
        let mut e = RunEntry::begin(app.journal.clone(), &p, cratarr_core::app::moment::now_secs(), None, 1000);
        let first = p.files[0].clone();
        apply_one(&cratarr_base::turn::Turn::for_tests(), &first.path, &first.before, &first.after, "moved").unwrap();
        e.album_done("a", vec![first], &[]);

        let (_, sheet) = run(&app, &format!("{RUN}{}", e.id.unwrap())).await.unwrap();
        let written: Vec<(&str, Option<usize>)> = sheet.records.iter().map(|r| (r.album.as_str(), r.written)).collect();
        assert_eq!(written, [("a", Some(1)), ("b", Some(0))]);
        std::fs::remove_dir_all(&d).ok();
    }

    fn ep(path: &Path) -> bool {
        holds(&fields_of(path, &["releasetype"]).unwrap(), &[("releasetype".to_string(), s(&["ep"]))])
    }

    async fn until(what: &str, mut done: impl FnMut() -> bool) {
        for _ in 0..1000 {
            if done() {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("waited for {what}");
    }

    /// The finding's case, by the real write and the real Undo: a run stopped, the write tried again for what is left.
    #[tokio::test]
    async fn a_run_cut_off_claims_nothing_a_later_run_wrote_and_each_undoes_its_own() {
        let app = app("settle-later").await;
        let d = dir("settle-later-files");
        let (one, two) = (flac(&d, "one"), flac(&d, "two"));
        let p = proposal(vec![tag_write("a", &one, &["ep"]), tag_write("b", &two, &["ep"])]);
        let cut = cut_after_the_first(&app.journal, &p);

        start(&app, Proposal { kind: "settle-later".into(), ..proposal(vec![tag_write("b", &two, &["ep"])]) }, &cratarr_domain::serve::who::Acting::Cratarr);
        until("the second run", || !busy(&app.journal, "settle-later")).await;
        assert!(ep(&one) && ep(&two));
        let later = app.journal.file_runs_since(0).unwrap().into_iter().map(|(id, ..)| id).find(|id| *id != cut).unwrap();

        let (_, sheet) = run(&app, &format!("{RUN}{cut}")).await.unwrap();
        let written: Vec<(&str, Option<usize>)> = sheet.records.iter().map(|r| (r.album.as_str(), r.written)).collect();
        assert_eq!(written, [("a", Some(1)), ("b", Some(0))], "the second run's file is not said to be the first's");

        undo(&app, &format!("{RUN}{cut}"), None, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        until("the first's Undo", || app.journal.file_run(cut).unwrap().unwrap().2).await;
        assert!(!ep(&one), "what it wrote goes back");
        assert!(ep(&two), "and what it did not write stays");

        undo(&app, &format!("{RUN}{later}"), None, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        until("the second's Undo", || app.journal.file_run(later).unwrap().unwrap().2).await;
        assert!(!ep(&two), "the second run still undoes its own");
        std::fs::remove_dir_all(&d).ok();
    }

    /// Read under the lock, after the Undo was asked for: its entry is shorter than the one the Undo was started from.
    #[tokio::test]
    async fn an_undo_asked_of_a_run_not_read_yet_puts_back_what_it_wrote() {
        let app = app("settle-undo").await;
        let d = dir("settle-undo-files");
        let (one, two) = (flac(&d, "one"), flac(&d, "two"));
        // The file it did not reach first: the one it wrote is the second of the entry until the entry is read.
        let p = proposal(vec![tag_write("a", &two, &["ep"]), tag_write("a", &one, &["ep"])]);
        let e = RunEntry::begin(app.journal.clone(), &p, cratarr_core::app::moment::now_secs(), None, 1000);
        let id = e.id.unwrap();
        apply_one(&cratarr_base::turn::Turn::for_tests(), &one, &p.files[1].before, &p.files[1].after, "moved").unwrap();
        app.journal.run_ended(id);

        undo(&app, &format!("{RUN}{id}"), None, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        until("its Undo", || app.journal.file_run(id).unwrap().unwrap().2).await;
        assert!(!ep(&one));
        std::fs::remove_dir_all(&d).ok();
    }

    /// A stop between two copies: the first is in the entry with its Undo, and the second, not begun, is in neither.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_cover_stopped_between_its_copies_undoes_the_copy_it_reached() {
        use super::super::every_copy::{picture, two_copies};
        let c = two_copies("cover-cut", true);
        let p = cratarr_record_writes::app::covers::proposal(&c.serve.library, &c.serve.data_dir, &c.album, &picture(200), "uploaded").unwrap();
        let (_j, mut e) = entry(&p);
        assert!(e.run.files.is_empty(), "a cover is in it on its way, not before");
        let mut first = p.files[0].clone();
        apply_whole(&cratarr_base::turn::Turn::for_tests(), &Bare, &mut first, Path::new("unused"), 0, (None, None), |f| e.whole_file(f)).unwrap();
        assert_eq!(e.run.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(), [first.path.clone()]);
        assert!(reached(&e.run.files[0]).unwrap());
        assert!(first.path.join("cover.jpg").exists());
        let second = &p.files[1].path;
        assert!(!second.join("cover.jpg").exists(), "the second not begun");
        restore_whole(&cratarr_base::turn::Turn::for_tests(), &Bare, &first.path, first.whole.as_ref().unwrap()).unwrap();
        assert!(!first.path.join("cover.jpg").exists(), "the copy it reached put back");
    }

    /// An album action's page (decision 0092) holds its record with every file it moved, as the page shows a record and
    /// its Undo only for what was written. An add to someone's own music opened empty in 0.16.0: its record said none.
    #[tokio::test(flavor = "multi_thread")]
    async fn an_album_actions_page_holds_its_record_with_every_file_it_moved() {
        use cratarr_store::{journal::Event, journal::TrackMove};
        let app = super::super::every_copy::app("album-action-page").await;
        let root = app.library.catalogue().folders().get(cratarr_domain::ids::FolderKey::of_row(0)).cloned().expect("the music folder in use");
        let moved = |n: usize| (0..n).map(|i| TrackMove { track: Some(i as i64 + 1), from: (0, format!("in/Drift/{i}.flac")), to: (0, format!("A/Drift/{i}.flac")), was: None }).collect::<Vec<_>>();
        let adopted = Event::AlbumAdopted {
            source: "cratarr".into(),
            album_id: "al-1".into(),
            title: "Drift".into(),
            from_dir: (0, "in/Drift".into()),
            to_dir: (0, "A/Drift".into()),
            moves: moved(3),
            release_group: None,
            converted: Vec::new(),
        };
        let replaced = Event::AlbumReplaced {
            source: "cratarr".into(),
            album_id: "al-2".into(),
            title: "Drift".into(),
            from_dir: (0, "in/Drift".into()),
            to_dir: (0, "A/Drift".into()),
            moves: moved(2),
            replaced: moved(2),
            token: "1/A/Drift".into(),
            release_group: None,
            converted: Vec::new(),
        };
        let gone = root.join("in/Gone");
        std::fs::create_dir_all(gone.join("CD 2")).unwrap();
        for f in ["1.flac", "2.flac", "cover.jpg", "CD 2/1.flac"] {
            std::fs::write(gone.join(f), b"x").unwrap();
        }
        let token = cratarr_file_changes::trash::trash(&cratarr_base::turn::Turn::for_tests(), &root, "in/Gone", 1).unwrap();
        let rejected = Event::AlbumRejected { source: "cratarr".into(), album_id: "al-3".into(), title: "Gone".into(), folder: cratarr_domain::ids::FolderKey::of_row(0), dir: "in/Gone".into(), token, release_group: None };
        for (event, files) in [(adopted, 3), (replaced, 2), (rejected, 4)] {
            let id = app.journal.write_blocking(|tx| app.journal.intend(tx, 1, &event, None)).unwrap();
            app.journal.write_blocking(|tx| app.journal.applied(tx, id)).unwrap();
            let (status, sheet) = run(&app, &format!("{MOVE}{id}")).await.unwrap();
            assert_eq!(status.undo, Some(format!("{MOVE}{id}")), "{}", status.title);
            let records: Vec<(usize, Option<usize>)> = sheet.records.iter().map(|r| (r.files, r.written)).collect();
            assert_eq!(records, [(files, Some(files))], "{}", status.title);
        }
    }
}

/// From incoming's tests: where Incoming meets Requests, room counted and requests delivered, closed and opened again around
/// its Keeps, Deletes and Undos (OWN-1 base tier, row 18: a test going with its code, to the top where both are). Through
/// Incoming's service as before; their bodies as they were but for paths and Incoming's test reaches.
#[cfg(test)]
mod meets_requests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use cratarr_core::app::library::epoch_now;
    use cratarr_domain::ids::AccountId;
    use cratarr_incoming::app::incoming::IncomingService;
    use cratarr_incoming::app::incoming::testing::{copy_at, folder, in_both, lying, on_disk};
    use cratarr_store::journal::EventId;
    use cratarr_store::settings;
    use cratarr_requests::app::requests_data::UserDataRequests;
    use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueScan, CatalogueTracks};
    use cratarr_catalogue::catalogue_in_use::CatalogueInUse;

    /// The service told Requests of its arrivals, as the top hands it in (`App::new`), with Soulseek's fetching of its own.
    fn told(svc: IncomingService) -> IncomingService {
        told_with(svc, Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server()))
    }

    /// `told`, Requests forgetting a deleted record's Placed items on `soulseek`'s list, as the top's Soulseek (OWN-1 S1).
    fn told_with(svc: IncomingService, soulseek: Arc<cratarr_requests::app::soulseek::Soulseek>) -> IncomingService {
        let lib = svc.lib_for_tests().clone();
        svc.hear_arrivals(Arc::new(cratarr_requests::app::arrivals::LibraryArrivals { lib, journal: svc.journal_for_tests().clone(), soulseek }));
        svc
    }

    /// AL01.5's (e), as T1c has it (refused whole): root's Copy to of a 10-file album into bob's own music,
    /// every copy sharing Music's blocks; a cover fix rewrote 3 of the copies since, and a file was added to the folder. Bob's room
    /// counts the 3 rewritten (their own bytes now) and the added file, never the 7 still Music's bytes. Root's Undo is refused
    /// whole: all ten copies and the added file in place, nothing in the trash, his room as it was. Never a short album left in
    /// bob's music by the Undo.
    #[tokio::test]
    async fn a_copys_undo_refused_whole_leaves_room_counting_what_is_its_own() {
        let (music, inc, own) = (folder("al01-undo-music"), folder("al01-undo-inc"), folder("al01-undo-bob"));
        let svc = told(on_disk(&music, &inc).await);
        // Every copy said to share its original's blocks, as on the NAS's btrfs (AL01's rooms).
        let svc = svc.with_files_for_tests(Arc::new(cratarr_file_changes::ports::DiskWith {
            copy_all: Box::new(|turn, plan| cratarr_file_changes::moves::copy(turn, plan).map(|copied| vec![true; copied.len()])),
            ..Default::default()
        }));
        let c = svc.lib_for_tests().catalogue();
        c.file().write_blocking(|cat_tx| c.set_folders(cat_tx, vec![music.clone(), inc.clone(), own.clone()])).unwrap();
        std::fs::create_dir_all(music.join("A/Album")).unwrap();
        for n in 1..=10 {
            std::fs::write(music.join(format!("A/Album/{n:02}.flac")), format!("track {n}")).unwrap();
        }
        c.walk_all();
        c.pretend_read_for_tests();
        c.file().write_blocking(|cat_tx| c.identify(cat_tx)).unwrap();
        let at = svc.locate_listed_for_tests("cratarr", copy_at("al-1", 0, &music.to_string_lossy(), "A/Album")).await.unwrap();
        let undo = svc.copying_for_tests(&at, 2, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().undo.unwrap();
        let places = cratarr_catalogue::serve::library::Places { own: vec![(2, "bob".into())], main: vec![0], incoming: vec![1] };
        let bobs = || cratarr_requests::app::room::used_by(&c, &places, &std::collections::HashMap::new()).unwrap().get("bob").copied().unwrap_or(0);
        assert_eq!(lying(&own.join("A/Album")).len(), 10, "the ten copies");
        assert_eq!(bobs(), 0, "ten copies sharing Music's blocks: free");
        for n in [2, 5, 9] {
            std::fs::write(own.join(format!("A/Album/{n:02}.flac")), format!("track {n}, its cover fixed")).unwrap();
        }
        std::fs::write(own.join("A/Album/11.flac"), b"added since").unwrap();
        c.walk_all();
        let size = |n: &str| std::fs::metadata(own.join("A/Album").join(n)).unwrap().len();
        let its_own: u64 = ["02.flac", "05.flac", "09.flac", "11.flac"].iter().map(|n| size(n)).sum();
        assert_eq!(bobs(), its_own, "the rewritten three and the added file count; the seven still Music's bytes do not");
        let e = svc.undo(&undo, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap_err().to_string();
        assert!(e.contains("delete the copy"), "refused whole, saying so: {e}");
        assert_eq!(lying(&own.join("A/Album")).len(), 11, "all ten copies and the added file in place: no short album");
        assert!(lying(&own.join(cratarr_catalogue::catalogue_ext::folders::TRASH_DIR)).is_empty(), "nothing in the trash");
        assert_eq!(bobs(), its_own, "his room as before the Undo");
        for d in [music, inc, own] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// AL01.6 (INTERACTIONS top 10, I22): ann's room holds her own music and her arrival in Incoming, asked for by ann, then by bob.
    /// Ann's Keep of it into her own music, through the service, leaves her room as it was (the same files, counted from her own
    /// music now, no longer as an arrival); bob's room never counts the arrival, before or after. Never one copy in two accounts'
    /// room, nor counted twice.
    #[tokio::test]
    async fn an_arrival_is_counted_once() {
        use cratarr_requests::app::requests::requesters_in;
        use cratarr_domain::app::requests::APPROVED;
        let (music, inc, ann, bob) = (folder("al01-once-music"), folder("al01-once-inc"), folder("al01-once-ann"), folder("al01-once-bob"));
        let svc = told(on_disk(&music, &inc).await);
        let c = svc.lib_for_tests().catalogue();
        c.file().write_blocking(|cat_tx| c.set_folders(cat_tx, vec![music.clone(), inc.clone(), ann.clone(), bob.clone()])).unwrap();
        std::fs::create_dir_all(ann.join("Mine")).unwrap();
        std::fs::write(ann.join("Mine/1.flac"), "her own, held before").unwrap();
        std::fs::create_dir_all(inc.join("B/Album")).unwrap();
        std::fs::write(inc.join("B/Album/1.flac"), "arrived, one").unwrap();
        std::fs::write(inc.join("B/Album/2.flac"), "arrived, two").unwrap();
        c.walk_all();
        c.pretend_read_for_tests();
        c.file().write_blocking(|cat_tx| c.identify(cat_tx)).unwrap();
        assert!(c.track_of(cratarr_domain::ids::FolderKey::of_row(1), "B/Album/1.flac").is_some(), "the arrival's tracks");
        // Its record, as a build's record pass gives the arrival's tracks one.
        let record = c.record_for_tests("Album", 0);
        c.execute_for_tests(&format!("UPDATE tracks SET record = {record} WHERE id IN (SELECT track FROM files WHERE folder = 1)"));
        let ud = cratarr_store::userdata::UserData::open(None).unwrap();
        for (user, at) in [("ann", 1), ("bob", 2)] {
            let asked = cratarr_store::userdata::Request {
                id: 0,
                user: AccountId::from_raw(user) /* I2: incoming next */,
                album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("k-{user}")),
                artist_key: "b".into(),
                release_group: None,
                album: "Album".into(),
                artist: "B".into(),
                year: None,
                cover: None,
                at,
                status: APPROVED.into(),
                reason: None,
                decided_by: None,
                decided_at: None,
                fetched: None,
                record: Some(record),
            };
            ud.file().write_blocking(|ud_tx| ud.add_request(ud_tx, &asked)).unwrap();
        }
        let kinds = [(0, cratarr_domain::settings::LibraryKind::Main), (1, cratarr_domain::settings::LibraryKind::Incoming), (2, cratarr_domain::settings::LibraryKind::Own), (3, cratarr_domain::settings::LibraryKind::Own)];
        let places = cratarr_catalogue::serve::library::Places { own: vec![(2, "ann".into()), (3, "bob".into())], main: vec![0], incoming: vec![1] };
        let rooms = || {
            let used = cratarr_requests::app::room::used_by(&c, &places, &requesters_in(&c, &ud, &kinds)).unwrap();
            (used.get("ann").copied().unwrap_or(0), used.get("bob").copied().unwrap_or(0))
        };
        let size = |p: PathBuf| std::fs::metadata(p).unwrap().len();
        let held = size(ann.join("Mine/1.flac")) + size(inc.join("B/Album/1.flac")) + size(inc.join("B/Album/2.flac"));
        assert_eq!(rooms(), (held, 0), "her own music and her arrival; nothing of it bob's");
        let at = svc.locate_listed_for_tests("cratarr", copy_at(&format!("al-{record}"), 1, &inc.to_string_lossy(), "B/Album")).await.unwrap();
        svc.move_located_for_tests("cratarr", at, 2, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(!inc.join("B/Album/1.flac").exists(), "kept into her own music");
        assert_eq!(rooms(), (held, 0), "the same files, counted from her own music now: once");
        for d in [music, inc, ann, bob] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// A record of these files' tracks (catalogue folder `folder`, under `dir`), as a build's record pass gives an arrival's tracks
    /// one: its id.
    fn record_of_files(svc: &IncomingService, title: &str, folder: i64, dir: &str) -> i64 {
        let c = svc.lib_for_tests().catalogue();
        let record = c.record_for_tests(title, 0);
        c.execute_for_tests(&format!("UPDATE tracks SET record = {record} WHERE id IN (SELECT track FROM files WHERE folder = {folder} AND rel LIKE '{dir}/%')"));
        record
    }

    /// `user`'s approved request of `record`, asked at `at`, answered by root at `at + 50`, kept in the service's user data.
    fn approved_of(svc: &IncomingService, user: &str, record: i64, at: i64) -> cratarr_store::userdata::Request {
        let r = cratarr_store::userdata::Request {
            id: 0,
            user: AccountId::from_raw(user) /* I2: incoming next */,
            album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("k-{user}-{record}")),
            artist_key: "a".into(),
            release_group: None,
            album: "Album".into(),
            artist: "A".into(),
            year: None,
            cover: None,
            at,
            status: cratarr_domain::app::requests::APPROVED.into(),
            reason: None,
            decided_by: Some("root".into()),
            decided_at: Some(at + 50),
            fetched: Some(cratarr_requests::app::requests::SOULSEEK_SEARCHES.into()),
            record: Some(record),
        };
        cratarr_store::userdata::Request { id: { let ud = svc.lib_for_tests().playlists_db(); ud.file().write_blocking(|ud_tx| ud.add_request(ud_tx, &r)) }.unwrap(), ..r }
    }

    /// AL02.4 (Q1; the owner's "No approval per request"; the plan's `keep_over_room_is_refused`, replaced): adding is never refused
    /// for room. Ann at 99 of 100 GB, with her 3 GB arrival in Incoming and another of 0.5 GB (102.5 counted, over). Her Add to's
    /// sheet (the move's plan) has no refusal, and the Keep lands in her own music, her room as it was (the same files, counted once,
    /// from her own music now); Home Assistant's promote of her other arrival, a Keep naming no library, goes where the page's
    /// default does (her own music, its requester's) and lands; root's Copy to of Music's album into her own music while she is over
    /// is made, counted as R.0 has it (free where it shares Music's blocks). Never "over room" as a refusal of a Keep or of an
    /// administrator's Copy.
    #[tokio::test]
    async fn adding_is_never_refused_for_room() {
        use cratarr_requests::app::requests::requesters_in;
        use cratarr_store::{settings::Libraries, settings::LibrarySetting, settings::SourceConfig};
        const GB: u64 = 1_000_000_000;
        let top = folder("al02-add");
        let (music, inc, own) = (top.join("music"), top.join("inc"), top.join("own"));
        let ann = own.join("ann");
        for d in [&music, &inc, &ann] {
            std::fs::create_dir_all(d).unwrap();
        }
        let svc = told(on_disk(&music, &inc).await);
        let c = svc.lib_for_tests().catalogue();
        c.file().write_blocking(|cat_tx| c.set_folders(cat_tx, vec![music.clone(), inc.clone(), ann.clone()])).unwrap();
        for (root, dir, files) in [(&music, "A/Album", 2), (&ann, "Mine", 1), (&inc, "B/Album", 2), (&inc, "C/Album", 1)] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            for n in 1..=files {
                std::fs::write(root.join(dir).join(format!("{n}.flac")), format!("{dir} {n}")).unwrap();
            }
        }
        c.walk_all();
        c.pretend_read_for_tests();
        c.file().write_blocking(|cat_tx| c.identify(cat_tx)).unwrap();
        let (x, y) = (record_of_files(&svc, "Arrival", 1, "B/Album"), record_of_files(&svc, "Another Arrival", 1, "C/Album"));
        approved_of(&svc, "ann", x, 1);
        approved_of(&svc, "ann", y, 1);
        c.execute_for_tests(&format!("UPDATE files SET size = {} WHERE folder = 2", 99 * GB));
        c.execute_for_tests(&format!("UPDATE files SET size = {} WHERE folder = 1 AND rel LIKE 'B/%'", 3 * GB / 2));
        c.execute_for_tests(&format!("UPDATE files SET size = {} WHERE folder = 1 AND rel LIKE 'C/%'", GB / 2));
        let ud = svc.lib_for_tests().playlists_db().clone();
        let kinds = [(0, cratarr_domain::settings::LibraryKind::Main), (1, cratarr_domain::settings::LibraryKind::Incoming), (2, cratarr_domain::settings::LibraryKind::Own)];
        let places = cratarr_catalogue::serve::library::Places { own: vec![(2, "ann".into())], main: vec![0], incoming: vec![1] };
        let room = || cratarr_requests::app::room::used_by(&c, &places, &requesters_in(&c, &ud, &kinds)).unwrap().get("ann").copied().unwrap_or(0);
        let over = room();
        assert_eq!(over, 99 * GB + 3 * GB + GB / 2, "over her 100 GB");
        // Her Add to: its sheet, then the Keep.
        let at = svc.locate_listed_for_tests("cratarr", copy_at(&cratarr_domain::ids::served::record(x), 1, &inc.to_string_lossy(), "B/Album")).await.unwrap();
        let (_, sheet) = svc.plan_move_for_tests(&at, 2).await.unwrap();
        assert!(sheet.is_ok(), "the sheet has no refusal: {:?}", sheet.err());
        svc.move_located_for_tests("cratarr", at, 2, &cratarr_domain::serve::who::Acting::Cratarr).await.expect("her Keep, over room");
        assert!(ann.join("B/Album/1.flac").exists() && !inc.join("B/Album").exists(), "it lands in her own music");
        assert_eq!(room(), over, "counted once, from her own music now");
        // Home Assistant's promote of her other arrival: no library named, where the page's default goes.
        let placed = |p: &std::path::Path| cratarr_store::placement::PlacedLibrary {
            id: p.to_string_lossy().into_owned(),
            name: p.to_string_lossy().into_owned(),
            folders: vec![p.to_string_lossy().into_owned()],
            paths: Vec::new(),
            read_only: false,
        };
        let values = [(settings::OWN_MUSIC.to_string(), serde_json::json!(own.to_string_lossy())), (settings::OWN_MUSIC_OFF.to_string(), serde_json::json!([]))].into_iter().collect();
        let libraries = Libraries(vec![LibrarySetting::new(music.to_string_lossy().into_owned(), cratarr_domain::settings::LibraryKind::Main), LibrarySetting::new(inc.to_string_lossy().into_owned(), cratarr_domain::settings::LibraryKind::Incoming)]);
        let cfg = SourceConfig { id: "cratarr".into(), kind: cratarr_core::source::cratarr::KIND.id.into(), enabled: true, libraries, values };
        let placement = cratarr_store::placement::Placement { roots: Vec::new(), libraries: [&music, &inc, &ann].into_iter().map(|p| placed(p)).collect() };
        let a = cratarr_base::app::library::Active { cfg, source: None, placement, error: None };
        let other = copy_at(&cratarr_domain::ids::served::record(y), 1, &inc.to_string_lossy(), "C/Album");
        let asked = requesters_in(&c, &ud, &kinds);
        let requester = cratarr_base::app::albums_base::requester_of(&asked, &cratarr_core::source::Album { added: Some(epoch_now()), ..other.clone() }).cloned();
        assert_eq!(requester.as_deref(), Some("ann"), "her request's arrival");
        let to = cratarr_base::app::albums_base::default_target(&a, other.library.as_deref(), requester.as_deref()).expect("a default target");
        let target = c.folders().id_of(std::path::Path::new(&to)).expect("her own music's folder");
        assert_eq!(target, cratarr_domain::ids::FolderKey::of_row(2), "the promote goes into her own music: {to}");
        let at = svc.locate_listed_for_tests("cratarr", other).await.unwrap();
        svc.move_located_for_tests("cratarr", at, target.number(), &cratarr_domain::serve::who::Acting::Cratarr).await.expect("the promote, over room");
        assert!(ann.join("C/Album/1.flac").exists(), "it lands in her own music");
        assert_eq!(room(), over, "counted once");
        // Root's Copy to of Music's album into her own music, while she is over.
        let at = svc.locate_listed_for_tests("cratarr", copy_at("al-1", 0, &music.to_string_lossy(), "A/Album")).await.unwrap();
        let root = cratarr_domain::serve::who::Who { user: "root".into(), admin: true, scope: cratarr_domain::serve::who::Scope::Full, home: true };
        svc.copying_for_tests(&at, 2, &cratarr_domain::serve::who::Acting::of(&root)).await.expect("root's copy, she over room");
        assert_eq!(std::fs::read(ann.join("A/Album/1.flac")).unwrap(), b"A/Album 1", "made");
        let shared = c.writer_for_tests().query_row("SELECT min(shared) FROM files WHERE folder = 2 AND rel LIKE 'A/%'", [], |r| r.get::<_, i64>(0)).unwrap();
        let copied: u64 = ["1.flac", "2.flac"].iter().map(|n| std::fs::metadata(music.join("A/Album").join(n)).unwrap().len()).sum();
        assert_eq!(room(), over + if shared == 1 { 0 } else { copied }, "counted as R.0 has it");
        std::fs::remove_dir_all(&top).ok();
    }

    /// AL02.8 (OQ-D1): a Keep that makes requests done for their askers (into Music: done for everyone) delivers them at once and
    /// names them on its entry; its Undo opens them again as they were (approved, by whom and when), the album back in Incoming.
    #[tokio::test]
    async fn a_keeps_undo_reopens_the_requests_it_delivered() {
        use cratarr_requests::{app::requests::Closed, app::requests::DELIVERED, app::requests::DELIVERED_BY_KEEP};
        let (music, inc) = (folder("al02-undeliver-music"), folder("al02-undeliver-inc"));
        let svc = told(on_disk(&music, &inc).await);
        waiting(&svc, &inc);
        let c = svc.lib_for_tests().catalogue();
        // Its tags, as Music's names want them.
        let tags = [("albumartist", "Arp"), ("album", "Zebra"), ("artist", "Arp"), ("title", "One"), ("tracknumber", "1"), ("date", "2020")];
        for (n, (name, value)) in tags.iter().enumerate() {
            c.execute_for_tests(&format!("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (1, 'A/Album/1.flac', {n}, '{name}', '{name}', '{value}')"));
        }
        let record = record_of_files(&svc, "Album", 1, "A/Album");
        let rs = [approved_of(&svc, "ann", record, 100), approved_of(&svc, "bob", record, 110)];
        let ud = svc.lib_for_tests().playlists_db().clone();
        let before: Vec<_> = rs.iter().map(|r| answer(&ud, r.id)).collect();
        let at = svc.locate_listed_for_tests("cratarr", copy_at(&cratarr_domain::ids::served::record(record), 1, &inc.to_string_lossy(), "A/Album")).await.unwrap();
        let kept = svc.move_located_for_tests("cratarr", at, 0, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(rs.iter().map(|r| answer(&ud, r.id).0).collect::<Vec<_>>(), [DELIVERED, DELIVERED], "delivered at once");
        let id: EventId = kept.undo.clone().unwrap().parse().unwrap();
        let named: Vec<Closed> = serde_json::from_value(svc.journal_for_tests().result(id, DELIVERED_BY_KEEP).unwrap().expect("named on its entry")).unwrap();
        let mut ids: Vec<i64> = named.iter().map(|c| c.id).collect();
        ids.sort();
        assert_eq!(ids, [rs[0].id, rs[1].id]);
        svc.undo(&kept.undo.unwrap(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(inc.join("A/Album/1.flac").exists(), "the album back in Incoming");
        assert_eq!(rs.iter().map(|r| answer(&ud, r.id)).collect::<Vec<_>>(), before, "open again, as they were");
        for d in [music, inc] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// An album waiting in Incoming (catalogue folder 1), its one track walked, read and identified.
    fn waiting(svc: &IncomingService, inc: &std::path::Path) {
        std::fs::create_dir_all(inc.join("A/Album")).unwrap();
        std::fs::write(inc.join("A/Album/1.flac"), b"waiting").unwrap();
        let c = svc.lib_for_tests().catalogue();
        c.walk_all();
        c.pretend_read_for_tests();
        c.file().write_blocking(|cat_tx| c.identify(cat_tx)).unwrap();
    }

    /// `waiting`'s album, record 1, and an approved request of it by each of `users`, asked before it came and answered by root:
    /// what a Delete of the copy closes (Y4).
    fn waiting_with_requests(svc: &IncomingService, inc: &std::path::Path, users: &[&str]) -> Vec<cratarr_store::userdata::Request> {
        waiting(svc, inc);
        let ud = svc.lib_for_tests().playlists_db();
        let asked = |user: &&str| cratarr_store::userdata::Request {
            id: 0,
            user: AccountId::from_raw(user.to_string()) /* I2: incoming next */,
            album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("k-{user}")),
            artist_key: "a".into(),
            release_group: None,
            album: "Album".into(),
            artist: "A".into(),
            year: None,
            cover: None,
            at: 100,
            status: cratarr_domain::app::requests::APPROVED.into(),
            reason: None,
            decided_by: Some("root".into()),
            decided_at: Some(150),
            fetched: None,
            record: Some(1),
        };
        users.iter().map(asked).map(|r| cratarr_store::userdata::Request { id: ud.file().write_blocking(|ud_tx| ud.add_request(ud_tx, &r)).unwrap(), ..r }).collect()
    }

    /// A request's answer as it stands: status, why, by whom, when.
    fn answer(ud: &cratarr_store::userdata::UserData, id: i64) -> (String, Option<String>, Option<String>, Option<i64>) {
        let r = ud.request(id).unwrap().unwrap();
        (r.status, r.reason, r.decided_by, r.decided_at)
    }

    /// Y4 (the review's finding 4): the Undo of a requester's Delete opens again the request the Delete closed, as it was
    /// (approved, by whom and when), before Lidarr fetches again; and only that: the other asker's, never closed, and one a Delete
    /// closed before, are as they were.
    #[tokio::test]
    async fn undoing_a_delete_reopens_the_requests_it_closed() {
        use cratarr_requests::{app::requests::closed_by, app::requests::reject, app::requests::REJECTED};
        use cratarr_domain::app::requests::APPROVED;
        let (music, inc) = (folder("reopen-music"), folder("reopen-inc"));
        let svc = told(on_disk(&music, &inc).await);
        let rs = waiting_with_requests(&svc, &inc, &["ann", "bob", "carol"]);
        let ud = svc.lib_for_tests().playlists_db().clone();
        assert!(ud.file().write_blocking(|ud_tx| ud.set_request_status(ud_tx, rs[2].id, APPROVED, REJECTED, Some("Rejected"), None)).unwrap(), "Carol's closed by an earlier Delete");
        let before: Vec<_> = rs.iter().map(|r| answer(&ud, r.id)).collect();
        let deleted = svc.delete_listed("cratarr", copy_at("al-1", 1, &inc.to_string_lossy(), "A/Album"), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let undo = Some((svc.journal_for_tests().as_ref(), deleted.undo.parse().unwrap()));
        let closed = reject(None, &ud, &closed_by(rs.clone(), false, Some("ann")), undo).await;
        assert_eq!(closed.iter().map(|c| c.id).collect::<Vec<_>>(), [rs[0].id], "Ann's alone");
        assert_eq!(answer(&ud, rs[0].id).0, REJECTED);
        svc.undo(&deleted.undo, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(inc.join("A/Album/1.flac").exists(), "the album back");
        assert_eq!(rs.iter().map(|r| answer(&ud, r.id)).collect::<Vec<_>>(), before, "Ann's open again as it was; Bob's and Carol's as they were");
        for d in [music, inc] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// Y4: an administrator's Delete closes every asker's request, and its Undo opens them all again, each as it was.
    #[tokio::test]
    async fn an_administrators_delete_closes_every_request_and_its_undo_reopens_them() {
        use cratarr_requests::{app::requests::closed_by, app::requests::reject, app::requests::REJECTED};
        let (music, inc) = (folder("reopen-all-music"), folder("reopen-all-inc"));
        let svc = told(on_disk(&music, &inc).await);
        let rs = waiting_with_requests(&svc, &inc, &["ann", "bob"]);
        let ud = svc.lib_for_tests().playlists_db().clone();
        let before: Vec<_> = rs.iter().map(|r| answer(&ud, r.id)).collect();
        let deleted = svc.delete_listed("cratarr", copy_at("al-1", 1, &inc.to_string_lossy(), "A/Album"), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let undo = Some((svc.journal_for_tests().as_ref(), deleted.undo.parse().unwrap()));
        assert_eq!(reject(None, &ud, &closed_by(rs.clone(), true, Some("root")), undo).await.len(), 2, "every asker's");
        assert!(rs.iter().all(|r| answer(&ud, r.id).0 == REJECTED));
        svc.undo(&deleted.undo, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(rs.iter().map(|r| answer(&ud, r.id)).collect::<Vec<_>>(), before, "all open again, each as it was");
        for d in [music, inc] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// U3 (the review of 8c/8d, finding 3): a Delete through Incoming's own endpoint (an administrator's, before the next Soulseek
    /// round reads the folder) forgets the record's Placed Soulseek items, as App's Delete does: one left would keep the record's
    /// next request from Soulseek for good. Other records' items stay, and a Delete in a main library forgets nothing.
    #[tokio::test]
    async fn an_admin_delete_before_the_round_still_frees_the_record() {
        let (music, inc) = (folder("u3-music"), folder("u3-inc"));
        let soulseek = Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        let svc = told_with(on_disk(&music, &inc).await, soulseek.clone());
        in_both(&music, &inc);
        let c = svc.lib_for_tests().catalogue();
        // A record of its own: the other tests here delete record 1's copy, which forgets record 1's Placed items.
        c.file().write_blocking(|cat_tx| c.number_above(cat_tx, 9_300)).unwrap();
        c.walk_all();
        c.pretend_read_for_tests();
        c.file().write_blocking(|cat_tx| c.identify(cat_tx)).unwrap();
        cratarr_requests::app::soulseek::placed_for_tests(&soulseek, "ss-u3-placed", 9_301);
        cratarr_requests::app::soulseek::placed_for_tests(&soulseek, "ss-u3-other", 9_302);
        svc.delete_listed("cratarr", copy_at("al-9301", 0, &music.to_string_lossy(), "A/Album"), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(cratarr_requests::app::soulseek::listed_for_tests(&soulseek, "ss-u3-placed"), "a Delete in Music forgets nothing");
        svc.delete_listed("cratarr", copy_at("al-9301", 1, &inc.to_string_lossy(), "A/Album"), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(!cratarr_requests::app::soulseek::listed_for_tests(&soulseek, "ss-u3-placed"), "forgotten");
        assert!(cratarr_requests::app::soulseek::listed_for_tests(&soulseek, "ss-u3-other"), "another record's stays");
        cratarr_requests::app::soulseek::forget_placed(&soulseek, 9_302);
        for d in [music, inc] {
            std::fs::remove_dir_all(d).ok();
        }
    }
}

/// A test's folder for a server's start, by `name`: it, its data folder and its music folder (a playlists folder in it), made.
#[cfg(test)]
fn server_folders(name: &str) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let d = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&d).ok();
    let (data, music) = (d.join("data"), d.join("music"));
    std::fs::create_dir_all(&data).unwrap();
    std::fs::create_dir_all(music.join(cratarr_playlists::playlists::PLAYLIST_DIR)).unwrap();
    (d, data, music)
}

/// A server's start on its data folder `data` (`CRATARR_DATA_DIR`), its music in `music`: the app, and its server, over the app's
/// catalogue or over `apart`, one of the test's own.
#[cfg(test)]
async fn server_start(
    data: &std::path::Path,
    music: &std::path::Path,
    apart: Option<std::sync::Arc<cratarr_store::catalogue::Catalogue>>,
) -> (std::sync::Arc<crate::app::App>, std::sync::Arc<cratarr_served::serve::Serve>) {
    let dir = data.to_string_lossy().into_owned();
    let env = |k: &str| (k == "CRATARR_DATA_DIR").then(|| dir.clone());
    let catalogue = cratarr_discography::discography_catalogue::open_steps::testing::open_as_top(Some(&data.join("catalogue.sqlite")));
    let served = cratarr_served::serve::Serve::open_on(Some(data), &env, apart.unwrap_or_else(|| catalogue.clone())).unwrap();
    let cfg = cratarr_core::config::Config::from_lookup(env).unwrap();
    let saved = cratarr_store::settings::Saved { music_folder: Some(music.to_string_lossy().into_owned()), ..Default::default() };
    let app = crate::app::App::new(cfg, saved, cratarr_store::settings::Origin::Env, Some(served.clone()), catalogue, cratarr_store::userdata::open_steps::testing::for_tests()).await.unwrap();
    (app, served)
}

/// From the conversion queue's tests (`queue.rs`): its file as the app's start opens it, on the whole app.
#[cfg(test)]
mod queue {
    /// Server outside 7 (the audit of 2026-12-10): a conversion queue that cannot be read at a start is set aside whole, and
    /// Health says so, naming the file set aside. An install's: started once before (its first start over, kept in the user data
    /// of the data folder), its queue then cut off mid-write as by a power cut, and started again.
    #[tokio::test]
    async fn an_unreadable_conversion_queue_is_set_aside_and_said_on_health() {
        let (d, data, music) = super::server_folders("cratarr-app-queue-unreadable");
        // A start as a server's: its library on the data folder, the app on it.
        let start = || async { super::server_start(&data, &music, None).await.0 };
        drop(start().await);
        let cut = br#"{"next": 9, "list": [{"id": 8"#;
        std::fs::write(data.join("convert-queue.json"), cut).unwrap();
        let app = start().await;
        let report = app.health_report(&cratarr_domain::serve::who::Acting::Cratarr).await;
        let said: Vec<_> = report.findings.iter().filter(|f| f.key == "incoming:conversions-set-aside").collect();
        assert_eq!(said.len(), 1, "{:?}", report.findings.iter().map(|f| &f.key).collect::<Vec<_>>());
        let name = &said[0].items[0].title;
        assert!(name.starts_with("convert-queue.json.unreadable-"), "{name}");
        assert_eq!(std::fs::read(data.join(name)).unwrap(), cut, "whole");
        drop(app);
        std::fs::remove_dir_all(&d).ok();
    }
}

/// Server outside 2 (the audit of 2026-12-10): a track's Add (Missing tracks, Better copy, the bulk intake) on the whole app, its
/// files real, stopped where a stop or a journal error left the track placed with no run.
#[cfg(test)]
mod track_add {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use cratarr_domain::serve::who::Acting;
    use cratarr_domain::ids::FolderKey;
    use cratarr_file_changes::app::file_runs;
    use cratarr_requests::app::track_fetch;

    use super::super::every_copy::undone;
    use crate::app::app_serve::AppServe;

    const DIR: &str = "Glass Harbour/Deep Water";

    /// A server's app on a record of three tracks, 01, 02 and 04 in `DIR`: the app, its server, its library's folder, the record,
    /// and the test's own folder.
    async fn record(tag: &str) -> (Arc<crate::app::App>, Arc<cratarr_served::serve::Serve>, PathBuf, String, PathBuf) {
        let (d, data, music) = super::server_folders(&format!("cratarr-app-track-add-{tag}"));
        // The record's own catalogue, as the track fetch's tests make one: what the app reads besides stays out of it.
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![music.clone()]).unwrap());
        let (app, served) = super::server_start(&data, &music, Some(cat.clone())).await;
        served.library.set_kinds(vec![(0, cratarr_domain::settings::LibraryKind::Main)]);
        cratarr_served::serve::testing::add(&cat, &music, 0, &[("Glass Harbour/Deep Water/01 Breakwater.flac", "Breakwater"), ("Glass Harbour/Deep Water/02 Sea Wall.flac", "Sea Wall"), ("Glass Harbour/Deep Water/04 Undertow.flac", "Undertow")]);
        served.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let album = served.library.album_in(FolderKey::of_row(0), DIR).unwrap().expect("built");
        (app, served, music, album, d)
    }

    /// A fetch of the record's track at `position`, its file staged in a folder of its own as a fetch's is (an Add drops that
    /// folder with the fetch) and its check passed (`replace`: the track a better copy replaces): its id.
    fn passed(app: &crate::app::App, d: &Path, album: &str, position: u32, title: &str, replace: Option<String>) -> String {
        let stage = d.join(format!("stage-{position}"));
        std::fs::create_dir_all(&stage).unwrap();
        let staged = stage.join(format!("staged-{position}.mp3"));
        std::fs::write(&staged, b"the fetched bytes").unwrap();
        let track = track_fetch::track_for(1, position, title, "Glass Harbour", Some(200_000), &format!("rec-{position}"));
        track_fetch::passed_for_tests(&app.soulseek, album, track, replace, staged)
    }

    /// An Add of `fetch`, stopped before the commit that closes its run.
    async fn add_stopped(app: &Arc<crate::app::App>, fetch: &str) {
        cratarr_store::intake::cut_next_write();
        let r = track_fetch::add_with(app.clone(), fetch, None, &Acting::Cratarr, cratarr_core::run::job::ByHand::hand_edit().into()).await;
        assert!(r.is_err(), "stopped before its run was closed: {r:?}");
    }

    /// The track runs on the list, after the next turn has read what a stop cut off.
    async fn track_runs(app: &Arc<crate::app::App>) -> Vec<cratarr_base::app::file_runs_base::Status> {
        drop(app.incoming.turn().await);
        file_runs::runs(app, 0).unwrap().into_iter().filter(|s| s.what == "track").collect()
    }

    fn names_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
        names.sort();
        names
    }

    /// Every file in the library's trash, by name.
    fn trashed(music: &Path) -> Vec<String> {
        fn walk(dir: &Path, out: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if e.path().is_dir() {
                    walk(&e.path(), out);
                } else {
                    out.push(e.file_name().to_string_lossy().into_owned());
                }
            }
        }
        let mut out = Vec::new();
        walk(&music.join(cratarr_catalogue::catalogue_ext::folders::TRASH_DIR), &mut out);
        out.sort();
        out
    }

    /// A missing track: its Add stopped after its file was placed, before its run was closed (a stop inside that commit, as a stop
    /// or a journal error leaves it). At the next turn its run is on the list with its Undo, and the Undo takes the track out
    /// again. Never a track placed with no run to undo it by. Red first: the run was kept only after the file was placed, in that
    /// one commit, so the stop left none.
    #[tokio::test]
    async fn a_track_added_is_kept_for_its_undo_before_its_file_changes() {
        let (app, _served, music, album, d) = record("missing").await;
        let fetch = passed(&app, &d, &album, 3, "Night Pier", None);
        add_stopped(&app, &fetch).await;
        assert!(music.join(DIR).join("03 Night Pier.mp3").exists(), "the stop came after the file was placed");

        let runs = track_runs(&app).await;
        let token = runs.first().and_then(|r| r.undo.clone()).expect("a run kept for its Undo");
        undone(&app, &token, &Acting::Cratarr).await;
        assert_eq!(names_in(&music.join(DIR)), ["01 Breakwater.flac", "02 Sea Wall.flac", "04 Undertow.flac"], "the Undo took it out");
        std::fs::remove_dir_all(&d).ok();
    }

    /// A better copy, its Add stopped as above, and DS5 after it (the owner, 2026-12-16, by question: "Adopt the run"): the
    /// fetch's next Add, as the bulk intake's next turn or a second tap makes it, takes up the run the first left. The item's row is
    /// written with that run's Undo; nothing is placed or trashed again; one run. Its Undo puts the old track back. Never two runs
    /// for one fetch, nor the track just placed sent to the trash. Red first: the next Add replaced the track just placed.
    #[tokio::test]
    async fn a_second_add_of_a_track_cut_off_takes_up_the_run_the_first_left() {
        let (app, served, music, album, d) = record("better").await;
        let (tracks, ..) = cratarr_base::app::renumber_base::tracks_of_in(&served.library, &album).unwrap();
        let old = tracks.iter().find(|t| t.title == "Sea Wall").expect("the track it replaces").id.clone();
        let fetch = passed(&app, &d, &album, 2, "Sea Wall", Some(old));
        add_stopped(&app, &fetch).await;
        let placed = music.join(DIR).join("02 Sea Wall.mp3");
        assert_eq!(names_in(&music.join(DIR)), ["01 Breakwater.flac", "02 Sea Wall.mp3", "04 Undertow.flac"], "the stop came after the swap");

        let seen = Arc::new(Mutex::new(None::<String>));
        let row = seen.clone();
        let also: cratarr_store::intake::Also = Box::new(move |_, _, undo| {
            *row.lock().unwrap() = Some(undo.to_string());
            Ok(())
        });
        let status = track_fetch::add_with(app.clone(), &fetch, Some(also), &Acting::Cratarr, cratarr_core::run::job::ByHand::hand_edit().into()).await.expect("taken up");
        let runs = track_runs(&app).await;
        assert_eq!(runs.len(), 1, "one run for one fetch");
        let token = runs[0].undo.clone().expect("its Undo");
        assert_eq!((status.undo.as_deref(), seen.lock().unwrap().as_deref()), (Some(token.as_str()), Some(token.as_str())), "the item's row written with that run's Undo");
        assert_eq!(std::fs::read(&placed).unwrap(), b"the fetched bytes", "the track placed stays");
        assert_eq!(trashed(&music), ["02 Sea Wall.flac"], "only the track it replaced in the trash");

        undone(&app, &token, &Acting::Cratarr).await;
        assert_eq!(names_in(&music.join(DIR)), ["01 Breakwater.flac", "02 Sea Wall.flac", "04 Undertow.flac"], "the old track back");
        std::fs::remove_dir_all(&d).ok();
    }
}
