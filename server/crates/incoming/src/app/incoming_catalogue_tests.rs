//! The tests moved with the methods of `incoming_catalogue`.

#[cfg(test)]
mod backup_list {
    use std::path::{Path, PathBuf};

    use cratarr_base::app::backup_list_write::{LIST, paths, write};
    use cratarr_base::app::backup_list::testing::{KEPT, covered, five, original_in};
    use crate::app::incoming_catalogue::IncomingCatalogue;
    use cratarr_catalogue::catalogue_ext::CatalogueMoves;

    /// C41: a shared copy of an original in Music is listed; one not shared (written since, or copied byte by byte) is not; an
    /// original in Music's trash no longer covers it (T2b, which changed T2.3's "there still"), nor once it left Music: the copy
    /// is its own, and leaves the list.
    #[test]
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn a_copy_whose_original_left_is_its_own() {
        // Folder 2 is Incoming: out of the kept libraries (T2b: an original moved into anyone's own music still covers its copy).
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music"), PathBuf::from("/own"), PathBuf::from("/incoming")]).unwrap();
        let record = cat.record_for_tests("Tide Tables", 2);
        cat.copy_for_tests(record, cratarr_domain::ids::FolderKey::of_row(0));
        let rows: Vec<((i64, String), (i64, String), bool)> =
            [(1, true), (2, false)].iter().map(|(n, shared)| ((0, format!("copy-{record}/{n}.flac")), (1, format!("Own/{n}.flac")), *shared)).collect();
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &rows)).unwrap();
        let listed = || paths(&cat, 0, &[0, 1]).unwrap();
        assert_eq!(listed(), [PathBuf::from("/own/Own/1.flac")], "the shared copy alone");
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(0), &format!("copy-{record}"), &format!("100/copy-{record}")).unwrap();
        assert!(listed().is_empty(), "an original in Music's trash covers its copy no longer (T2b)");
        cat.move_files(0, &format!(".cratarr-trash/100/copy-{record}"), 2, "Elsewhere").unwrap();
        assert!(listed().is_empty(), "its original left the kept libraries: the copy is its own");
        let data = std::env::temp_dir().join(format!("cratarr-backup-list-{}", std::process::id()));
        std::fs::create_dir_all(&data).unwrap();
        assert_eq!(write(&cat, 0, &[0, 1], &data).unwrap(), 0);
        assert_eq!(std::fs::read_to_string(data.join(LIST)).unwrap(), "");
        std::fs::remove_dir_all(&data).ok();
    }

    /// T2b: an original in Incoming covers nothing (Incoming is not kept), nor one in a trash, nor one deleted and its trash
    /// emptied: the copy is its own and is backed up.
    #[test]
    fn a_copy_of_an_original_in_incoming_or_a_trash_is_its_own() {
        let cat = five();
        original_in(&cat, "Night Ferry", 2, &[(3, "Night Ferry/1.flac")]);
        assert!(covered(&cat).is_empty(), "an original waiting in Incoming covers nothing");
        let record = cat.record_for_tests("Drift", 1);
        cat.copy_for_tests(record, cratarr_domain::ids::FolderKey::of_row(4));
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((4, format!("copy-{record}/{record}.flac")), (3, "Drift/1.flac".into()), true)])).unwrap();
        assert_eq!(covered(&cat), [(3, "Drift/1.flac".to_string())], "covered while Bob's original is there");
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(4), &format!("copy-{record}"), "300/x").unwrap();
        assert!(covered(&cat).is_empty() && paths(&cat, 0, &KEPT).unwrap().is_empty(), "Bob deleted his: Ann's copy is her own, backed up");
        cat.unmark_trashed(cratarr_domain::ids::FolderKey::of_row(4), &format!("copy-{record}"), "300/x").unwrap();
        assert_eq!(covered(&cat).len(), 1, "his Undo covers it again");
    }

    /// T2b (two copies never cover each other on the list): Music's original M, Ann's copy A and Bob's copy B. M
    /// deleted and its trash emptied: A and B hold the same bytes, yet neither is an original, so neither covers the other and both
    /// are backed up.
    #[test]
    fn two_copies_never_cover_each_other() {
        let cat = five();
        let m = original_in(&cat, "Two Rooms", 0, &[(3, "Two Rooms/1.flac"), (4, "Two Rooms/1.flac")]);
        assert_eq!(paths(&cat, 0, &KEPT).unwrap().len(), 2, "both covered by M");
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(0), m.rsplit_once('/').unwrap().0, "400/x").unwrap();
        cat.execute_for_tests("DELETE FROM files WHERE trashed IS NOT NULL");
        assert!(covered(&cat).is_empty(), "neither A nor B covered");
        assert!(paths(&cat, 0, &KEPT).unwrap().is_empty(), "A and B both backed up");
    }

    /// C41: the list is written anew after a copy's Undo: the copy, its rows into its library's trash, leaves the list; written
    /// through a part, renamed, none left behind.
    #[test]
    fn the_list_is_written_anew_after_an_undo() {
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music"), PathBuf::from("/own")]).unwrap();
        let record = cat.record_for_tests("Tide Tables", 1);
        cat.copy_for_tests(record, cratarr_domain::ids::FolderKey::of_row(0));
        let track = 1; // The catalogue's first track: the record's one.
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((0, format!("copy-{record}/{track}.flac")), (1, "Own/1.flac".into()), true)])).unwrap();
        let data = std::env::temp_dir().join(format!("cratarr-backup-undo-{}", std::process::id()));
        std::fs::create_dir_all(&data).unwrap();
        assert_eq!(write(&cat, 0, &[0, 1], &data).unwrap(), 1);
        // Its library's folder and its place joined by the system's paths, as the list writes them.
        assert_eq!(std::fs::read_to_string(data.join(LIST)).unwrap(), format!("{}\n", Path::new("/own").join("Own/1.flac").display()));
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(1), "Own", "200/Own").unwrap();
        assert_eq!(write(&cat, 0, &[0, 1], &data).unwrap(), 0, "undone: in its library's trash");
        assert_eq!(std::fs::read_to_string(data.join(LIST)).unwrap(), "");
        assert!(!data.join(format!("{LIST}.part")).exists(), "no part left");
        std::fs::remove_dir_all(&data).ok();
    }
}

#[cfg(test)]
mod requests {
    use cratarr_store::userdata::Request;
    use cratarr_requests::app::requests::testing::asked_for;
    use cratarr_requests::app::requests::Holding;
    use cratarr_requests::app::requests::mark_gone_from_incoming;
    use cratarr_requests::app::requests::records_held;
    use crate::app::incoming_catalogue::IncomingCatalogue;

    /// U7 (the review of 8c/8d, finding 7): a record holding no copy says whether its last one went to an Incoming library's trash:
    /// deleted from Incoming, yes; kept into Music and deleted there later, no; never in a trash, no.
    #[test]
    fn a_record_says_whether_its_last_copy_went_from_incoming() {
        use cratarr_domain::settings::LibraryKind;
        let cat = cratarr_store::catalogue::Catalogue::open(None).unwrap();
        let (incoming, kept, never) = (cat.record_for_tests("Two Rooms", 2), cat.record_for_tests("Signal", 2), cat.record_for_tests("Lamplight", 0));
        for r in [incoming, kept] {
            cat.copy_for_tests(r, cratarr_domain::ids::FolderKey::of_row(1));
        }
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(1), &format!("copy-{incoming}"), &format!("100/copy-{incoming}")).unwrap();
        cat.move_files(1, &format!("copy-{kept}"), 0, &format!("copy-{kept}")).unwrap();
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(0), &format!("copy-{kept}"), &format!("200/copy-{kept}")).unwrap();
        let rs: Vec<Request> = [incoming, kept, never].into_iter().map(asked_for).collect();
        let kinds = [(0, LibraryKind::Main), (1, LibraryKind::Incoming)];
        let mut of = records_held(&cat, &rs, &kinds).unwrap();
        mark_gone_from_incoming(&cat, &mut of, &kinds).unwrap();
        let read: Vec<(Holding, bool)> = of.iter().map(|o| o.as_ref().map(|o| (o.holding, o.gone_from_incoming)).unwrap()).collect();
        assert_eq!(read, [(Holding::None, true), (Holding::None, false), (Holding::None, false)]);
    }
}

#[cfg(test)]
mod soulseek_tests {
    use anyhow::Result;
    use cratarr_base::app::soulseek_base::Word;
    use cratarr_requests::app::soulseek::{Kept, State, take_requests, words_in};
    use cratarr_requests::app::soulseek::testing::{asked, days_ago, of, round, two_tracks};
    use crate::app::incoming_catalogue::IncomingCatalogue;
    use cratarr_catalogue::catalogue_ext::CatalogueTracks;

    /// The places of a test copy's rows (`Catalogue::copy_for_tests`) of `record`, in order.
    fn rows_of(cat: &cratarr_store::catalogue::Catalogue, record: i64) -> Vec<String> {
        let db = cat.db_for_tests();
        let mut st = db.prepare("SELECT rel FROM files WHERE rel LIKE ?1 ORDER BY rel").unwrap();
        let rows: Vec<String> = st.query_map([format!("copy-{record}/%")], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        rows
    }

    /// T8.1, T8.2 (the review of run 10, finding 8): a copy Soulseek placed and a pass read, its files removed from Incoming on the NAS
    /// (gone, never in a trash), nothing of its record in a main library. Gone a while, they hold their record for their day (the had
    /// rule); once the catalogue retires them, the record says its last copy went from Incoming, its Placed item is let go and its
    /// approved request looked for again, never "fetching 100%". So too a copy fetched again after an older one went into Music's
    /// trash. U7's case stays: kept into Music and deleted there, into Music's trash or on the NAS; and so does one whose Incoming
    /// file went before its other file was kept into Music and deleted there, in Music's trash still.
    #[test]
    fn a_placed_copy_removed_from_incoming_by_hand_is_looked_for_again() {
        let _one = cratarr_store::app::switches::TEST_STATE.blocking_read(); // reads now(), the turns' clock (`moment::PINNED`), which TN's tests move
        use cratarr_requests::app::requests::Holding;
        use cratarr_requests::app::requests::request_state;
        use cratarr_base::app::requests_base::RequestState;
        let cat = cratarr_store::catalogue::Catalogue::open(None).unwrap();
        let records: Vec<i64> = ["By Hand", "Kept Then Trashed", "Kept Then Removed", "Kept After", "Fetched Again"].iter().map(|n| cat.record_for_tests(n, 2)).collect();
        let (by_hand, trashed, removed, after, again) = (records[0], records[1], records[2], records[3], records[4]);
        for r in &records {
            cat.copy_for_tests(*r, cratarr_domain::ids::FolderKey::of_row(1));
        }
        let rs: Vec<cratarr_store::userdata::Request> = records.iter().enumerate().map(|(n, r)| cratarr_store::userdata::Request { record: Some(*r), ..asked(n as i64 + 1, None) }).collect();
        // Each asked for, its item made, placed, and its folder read by a pass (Y10 let go of it).
        let mut k = Kept::default();
        take_requests(&mut k, &rs, &records.iter().map(|r| of(*r)).collect::<Vec<_>>(), &[]);
        assert_eq!(k.items.len(), 5);
        for i in k.items.iter_mut() {
            (i.state, i.folders, i.chosen) = (State::Placed, vec![two_tracks("a")], Some(0));
        }
        let gone = |folder: i64, rel: &str, at: i64| cat.execute_for_tests(&format!("UPDATE files SET gone_at = {at} WHERE folder = {folder} AND rel = '{rel}'"));
        let dir = |r: i64| format!("copy-{r}");
        // T8.1: removed from Incoming on the NAS two days ago.
        for rel in rows_of(&cat, by_hand) {
            gone(1, &rel, days_ago(2));
        }
        // T8.2, U7's case: kept into Music (its rows moved by Cratarr), then deleted there two days ago: into Music's trash, or on the NAS.
        for r in [trashed, removed] {
            cat.move_files(1, &dir(r), 0, &dir(r)).unwrap();
        }
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(0), &dir(trashed), &format!("{}/{}", days_ago(2), dir(trashed))).unwrap();
        for rel in rows_of(&cat, removed) {
            gone(0, &rel, days_ago(2));
        }
        // One file gone from Incoming three days ago (its other one kept into Music after the pass below).
        let after_rows = rows_of(&cat, after);
        gone(1, &after_rows[0], days_ago(3));
        // A file of it in Music's trash since three days ago; the copy fetched again into Incoming removed on the NAS two days ago.
        let rows = rows_of(&cat, again);
        cat.move_files(1, &rows[0], 0, &rows[0]).unwrap();
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(0), &rows[0], &format!("{}/{}", days_ago(3), rows[0])).unwrap();
        gone(1, &rows[1], days_ago(2));
        // Gone, its files hold the record no more (A3.1: only a present copy is had): its last copy went from Incoming, its item let go
        // at once; U7's, in Music's trash, holds none and did not go from Incoming.
        let read = round(&cat, &mut k, &rs);
        assert_eq!((read[0], read[1]), ((Holding::None, true), (Holding::None, false)));
        let placed = |request: i64| k.items.iter().filter(|i| i.record.request == request).all(|i| i.state == State::Placed);
        assert!(!placed(1) && placed(2) && placed(3) && placed(4), "gone from Incoming: let go; kept into Music and deleted there: never");
        // The catalogue's pass retires what went (a trash emptied too: no library here keeps one).
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        // Then the other file of "Kept After" is kept into Music and deleted there: in Music's trash still, after its Incoming one went.
        cat.move_files(1, &after_rows[1], 0, &after_rows[1]).unwrap();
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(0), &after_rows[1], &format!("{}/{}", days_ago(0), after_rows[1])).unwrap();
        let read = round(&cat, &mut k, &rs);
        assert_eq!(read, [(Holding::None, true), (Holding::None, false), (Holding::None, false), (Holding::None, false), (Holding::None, true)]);
        let states = |request: i64| k.items.iter().filter(|i| i.record.request == request).map(|i| i.state).collect::<Vec<_>>();
        assert_eq!((states(1), states(5)), (vec![State::Waiting], vec![State::Waiting]), "let go, and looked for again");
        for request in [2, 3, 4] {
            assert_eq!(states(request), [State::Placed], "kept into Music and deleted there: never looked for again ({request})");
        }
        let words = words_in(&k.items, &[(1, None)], cratarr_core::app::moment::now_secs());
        assert_eq!(words.get(&1), Some(&Word::Waiting { why: None }));
        let state = request_state(&rs[0], Holding::None, None, words.get(&1));
        assert!(matches!(state, RequestState::Wanted { soulseek: Some(Word::Waiting { .. }), .. }), "not fetching 100%: {state:?}");
    }
}

#[cfg(test)]
mod catalogue {
    use std::path::PathBuf;
    use cratarr_catalogue::catalogue_ext::folders::Roots;
    use cratarr_analyses::analyses_catalogue::testing::a_band_wave;
    use cratarr_analyses::analyses_catalogue::testing::heard;
    use cratarr_catalogue::catalogue::testing::one_track_twice;
    use cratarr_analyses::analyses_catalogue::testing::parts_at;
    use cratarr_analyses::analyses_catalogue::testing::read_file_in;
    use cratarr_store::catalogue::testing::GONE_KEEP_SECS;
    use cratarr_store::catalogue::testing::music;
    use cratarr_store::catalogue::testing::read_as_audio;
    use cratarr_store::catalogue::testing::retired;
    use crate::app::incoming_catalogue::IncomingCatalogue;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueLinks, CatalogueMoves, CatalogueTracks, CatalogueLines, CatalogueServedRows};
    use cratarr_analyses::analyses_catalogue::AnalysesCatalogue;
    use cratarr_playlists::app::playlists_catalogue::PlaylistsCatalogue;

    /// RF5: a copy is its album's only copy of its bytes once no original in a kept library holds them: Music's original holds
    /// them, and so does one moved into someone's own music; one moved into Incoming (not kept), rewritten, or in a trash does not,
    /// nor does another copy sharing their blocks (two copies never hold each other, as T2b). A file on no track (a cover) is never
    /// one.
    #[test]
    fn a_copys_bytes_are_held_while_an_original_in_a_kept_library_has_them() {
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music"), PathBuf::from("/incoming"), PathBuf::from("/own/ann"), PathBuf::from("/own/bob")]).unwrap();
        let record = cat.record_for_tests("Tide Tables", 2);
        cat.copy_for_tests(record, cratarr_domain::ids::FolderKey::of_row(0));
        let original = |n: i64| format!("copy-{record}/{n}.flac");
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[1, 2].map(|n| ((0, original(n)), (2, format!("Own/{n}.flac")), true)))).unwrap();
        let copies = ["Own/1.flac", "Own/2.flac", "Own/cover.jpg"].map(String::from);
        let only = || cat.only_copies(cratarr_domain::ids::FolderKey::of_row(2), &copies, &[0, 2, 3]).unwrap();
        assert!(only().is_empty(), "Music's originals hold them");
        cat.move_files(0, &format!("copy-{record}"), 3, "Moved").unwrap();
        assert!(only().is_empty(), "moved into Bob's own music: kept, and holding them still");
        cat.move_files(3, "Moved", 1, "Moved").unwrap();
        assert_eq!(only(), ["Own/1.flac", "Own/2.flac"], "moved into Incoming: no kept library holds them");
        cat.move_files(1, "Moved", 0, &format!("copy-{record}")).unwrap();
        assert!(only().is_empty(), "back in Music");
        cat.rewrite_for_tests(cratarr_domain::ids::FolderKey::of_row(0), &original(2), 2, 2);
        assert_eq!(only(), ["Own/2.flac"], "its original rewritten: other bytes");
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((0, original(1)), (3, "Bob/1.flac".to_string()), true)])).unwrap();
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(0), &original(1), &format!("100/{}", original(1))).unwrap();
        assert_eq!(only(), ["Own/1.flac", "Own/2.flac"], "its original in the trash; Bob's copy sharing its blocks holds nothing");
    }

    /// C39: a copy shares no more once its file is written (a tag write: a new size or time, read again or walked); it keeps its
    /// mark as it moves.
    #[test]
    fn a_written_file_stops_being_shared() {
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music"), PathBuf::from("/own")]).unwrap();
        read_file_in(&cat);
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((0, "A/1.flac".into()), (1, "A/1.flac".into()), true)])).unwrap();
        let shared = |rel: &str| cat.db().query_row("SELECT shared FROM files WHERE folder = 1 AND rel = ?1", [rel], |r| r.get::<_, i64>(0)).unwrap();
        cat.move_files(1, "A", 1, "B").unwrap();
        assert_eq!(shared("B/1.flac"), 1, "kept as it moves");
        cat.file().write_blocking(|cat_tx| cat.carry_over(cat_tx, cratarr_domain::ids::FolderKey::of_row(1), "B/1.flac", (10, 5), (12, 9))).unwrap();
        assert_eq!(shared("B/1.flac"), 0, "written: its own file");
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((0, "A/1.flac".into()), (1, "C/1.flac".into()), true)])).unwrap();
        cat.file().write_blocking(|cat_tx| cat.record_walk(cat_tx, cratarr_domain::ids::FolderKey::of_row(1), &[cratarr_catalogue::walk::Found { rel: "C/1.flac".into(), size: 11, mtime: 6 }], &[])).unwrap();
        assert_eq!(shared("C/1.flac"), 0, "walked with another size: its own file");
    }

    /// Beats left behind would list the file for hearing again, and a row a walk left in the way would break the shape's key.
    #[test]
    fn a_moved_file_keeps_its_beats_and_shape() {
        let d = music();
        let cat = cratarr_catalogue::catalogue::testing::walked_and_read(vec![d.clone()]);
        let (one, row) = heard(&cat, 0);
        let moved = one.replace("A - B (2020)", "A - B (2020) moved");
        cat.file().write_blocking(|cat_tx| cat.store_beat_this(cat_tx, &[cratarr_analyses::analyses_catalogue::analyses::BeatThisRow { rel: moved.clone(), beats: vec![9], ..row }])).unwrap();
        cat.db().execute("INSERT INTO analysis_shape (folder, rel) VALUES (0, ?1)", [&moved]).unwrap();
        cat.move_files(0, "A - B (2020)", 0, "A - B (2020) moved").unwrap();
        assert_eq!(cat.beat_this_of(cratarr_domain::ids::FolderKey::of_row(0), &moved).map(|(beats, _)| beats), Some(vec![0.5, 1.0]), "its own beats, not what stood there");
        assert_eq!(cat.analysis_of(cratarr_domain::ids::FolderKey::of_row(0), &moved).unwrap().waveform.len(), 512, "its shape came along");
        assert_eq!(cat.band_wave_of(cratarr_domain::ids::FolderKey::of_row(0), &moved), Some(Some(a_band_wave())), "its waveform in three bands too");
        assert_eq!(parts_at(&cat, 0, &one), (0, 0, 0), "nothing left behind");
        std::fs::remove_dir_all(&d).ok();
    }

    /// A copy keeps its own date (docs/explanation/records-and-copies.md): the row Cratarr moves, and a file that takes a gone row's
    /// place, whichever way. A date made anew, or read from the track, would be another copy's once tracks are shared.
    #[test]
    fn a_file_keeps_when_it_came_across_a_move() {
        let d = music();
        let cat = cratarr_catalogue::catalogue::testing::walked_and_read(vec![d.clone()]);
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let came = |rel: &str| cat.db().query_row("SELECT came FROM files WHERE folder = 0 AND rel = ?1", [rel], |r| r.get::<_, Option<i64>>(0)).unwrap();
        assert!(came("A - B (2020)/01 One.mp3").is_some_and(|at| at > 1_000_000_000), "a new file came now");
        // Long ago, and not when the track was born: a date made anew or read from the track would show.
        cat.db().execute_batch("UPDATE files SET came = 100; UPDATE tracks SET born = 50;").unwrap();
        let one = cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A - B (2020)/01 One.mp3").unwrap();
        // Renamed outside Cratarr: a new row pairs with the gone one.
        std::fs::rename(d.join("A - B (2020)"), d.join("A - B")).unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap(), (2, 0));
        assert_eq!(came("A - B/01 One.mp3"), Some(100), "renamed outside");
        // Moved by Cratarr: the same row.
        std::fs::rename(d.join("A - B"), d.join("Moved")).unwrap();
        cat.move_files(0, "A - B", 0, "Moved").unwrap();
        assert_eq!(came("Moved/01 One.mp3"), Some(100), "moved by Cratarr");
        // A better copy handed the track.
        std::fs::remove_file(d.join("Moved/01 One.mp3")).unwrap();
        std::fs::write(d.join("Moved/01 One.flac"), b"better").unwrap();
        cat.file().write_blocking(|cat_tx| cat.hand_over(cat_tx, &d.join("Moved/01 One.flac"), &d.join("Moved/01 One.mp3"), one)).unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap(), (1, 0));
        assert_eq!(came("Moved/01 One.flac"), Some(100), "handed its track");
        assert_eq!(cat.served_rows(cratarr_domain::ids::FolderKey::of_row(0)).unwrap().iter().find(|r| r.rel == "Moved/01 One.flac").and_then(|r| r.came), Some(100), "and served so");
        // Retired and back days later: its row went, so when the track was born stands in.
        std::fs::remove_file(d.join("Moved/01 One.flac")).unwrap();
        cat.walk_all();
        cat.db().execute("UPDATE files SET gone_at = gone_at - ?1 WHERE gone_at IS NOT NULL", [GONE_KEEP_SECS + 1]).unwrap();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        assert!(retired(&cat, one));
        std::fs::create_dir_all(d.join("Back")).unwrap();
        std::fs::write(d.join("Back/01 One.flac"), b"again").unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap(), (1, 0), "the retired track");
        assert_eq!(came("Back/01 One.flac"), Some(50), "back from retirement");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_line_on_any_copy_has_its_track() {
        let (root, cat) = one_track_twice();
        let own = cratarr_core::source::CRATARR;
        let song = Some("tr-77".to_string());
        let lines = ["A/01.mp3".to_string(), "../own/A/01.mp3".to_string(), "Nowhere/01.mp3".to_string()];
        assert_eq!(cat.line_track_ids(own, &lines).unwrap(), [song.clone(), song.clone(), None]);
        assert_eq!(cat.line_rows(own, &lines).unwrap().into_iter().map(|r| r.track_id).collect::<Vec<_>>(), [song.clone(), song.clone(), None]);
        assert_eq!(cat.track_ids(own, cratarr_domain::ids::FolderKey::of_row(1), &["A/01.mp3".to_string()]).unwrap(), [song]);
        // Another server's item is its own link to one file.
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "jf", "lib", &[("i1".to_string(), 0, "A/01.mp3".to_string())], 1)).unwrap();
        assert_eq!(cat.line_track_ids("jf", &lines).unwrap(), [Some("i1".to_string()), None, None]);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn server_paths_are_linked_to_files_and_unseen_links_forgotten() {
        let d = music();
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap();
        cat.walk_all();
        let mut roots = Roots::default();
        let a = roots.locate(&cat, "/data/media/Music/A - B (2020)/01 One.mp3").unwrap();
        assert_eq!(a, (0, "A - B (2020)/01 One.mp3".to_string()));
        assert_eq!(roots.0, vec![(0, "/data/media/Music/".to_string())], "the root is learnt once");
        assert!(roots.locate(&cat, "/data/media/lidarr-music/X/01.mp3").is_none());
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "jellyfin", "lib", &[("t1".into(), 0, a.1.clone())], 100)).unwrap();
        let ids = cat.track_ids("jellyfin", cratarr_domain::ids::FolderKey::of_row(0), &[a.1.clone(), "nope.mp3".into()]).unwrap();
        assert_eq!(ids, vec![Some("t1".to_string()), None]);
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_unseen(cat_tx, "jellyfin", "lib", 101)).unwrap(), 1);
        assert_eq!(cat.track_ids("jellyfin", cratarr_domain::ids::FolderKey::of_row(0), &[a.1]).unwrap(), vec![None]);
        std::fs::remove_dir_all(&d).ok();
    }
}

#[cfg(test)]
mod records {
    use cratarr_domain::ids::FolderKey;
    use cratarr_store::catalogue::Catalogue;
    use crate::app::incoming_catalogue::IncomingCatalogue;
    use cratarr_discography::discography_catalogue::CatalogueRecordRows;

    /// W4 (D1): a copy whose files are all in the trash makes no request had: the album deleted (rejected) is not "In the library"
    /// for the trash's days.
    #[test]
    fn a_copy_in_the_trash_does_not_make_a_request_had() {
        let cat = Catalogue::open(None).unwrap();
        let owned = cat.record_for_tests("Tide Tables", 2);
        cat.copy_for_tests(owned, FolderKey::of_row(1));
        let holder = || cat.requested(&[owned]).unwrap()[&owned].holder;
        assert_eq!(holder(), Some(owned));
        cat.mark_trashed(FolderKey::of_row(1), &format!("copy-{owned}"), "t1").unwrap();
        assert_eq!(holder(), None, "its only copy in the trash");
    }
}

#[cfg(test)]
mod signals {
    use cratarr_domain::ids::FolderKey;
    use cratarr_store::catalogue::signals::testing::{dir, kept_in_own_file};
    use cratarr_analyses::analyses_signals_store::testing::catalogue;
    use cratarr_analyses::analyses_signals_store::testing::signals;
    use crate::app::incoming_catalogue::IncomingCatalogue;
    use cratarr_analyses::analyses_catalogue::AnalysesCatalogue;
    use cratarr_catalogue::catalogue_ext::CatalogueTracks;

    /// AN2.5: a folder moved keeps its files' signals, by the new key; a file gone takes its signals with it at the library's next
    /// pass: the pass's own sweep, which the top runs after it, never the track ids' step (the analyses sit above the catalogue).
    #[test]
    fn signals_follow_a_move_and_go_at_the_passs_sweep() {
        let d = dir("follow");
        let file = catalogue(&d, 3, 0);
        let cat = cratarr_store::catalogue::Catalogue::open(Some(&file)).unwrap();
        for rel in ["A/0000.flac", "A/0001.flac"] {
            assert!(cat.store_signals(FolderKey::of_row(0), rel, 10, 5, &signals(2)).unwrap());
        }
        cat.move_files(0, "A", 0, "B").unwrap();
        assert!(cat.signals_of(FolderKey::of_row(0), "B/0000.flac").flatten().is_some(), "followed the move");
        assert_eq!(kept_in_own_file(&file), vec![(0, "B/0000.flac".to_string()), (0, "B/0001.flac".to_string())]);
        cat.db_for_tests().execute("DELETE FROM files WHERE rel = 'B/0001.flac'", []).unwrap();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        assert_eq!(kept_in_own_file(&file).len(), 2, "the track ids' step leaves the signals to the pass's sweep");
        assert_eq!(cat.sweep_signals(), 1);
        assert_eq!(kept_in_own_file(&file), vec![(0, "B/0000.flac".to_string())], "the gone file's signals swept");
    }

}
