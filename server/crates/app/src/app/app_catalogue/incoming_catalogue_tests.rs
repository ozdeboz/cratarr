//! The tests moved with the methods of `incoming_catalogue`.

#[cfg(test)]
mod device_index {
    use cratarr_domain::settings::LibraryKind as CopyKind;
    use crate::app::device_index::testing::{device_of, in_step, with_album};
    use crate::app::device_index::testing::served;
    use cratarr_incoming::app::incoming_catalogue::IncomingCatalogue;
    use cratarr_catalogue::catalogue_ext::CatalogueTracks;

    #[test]
    fn a_keep_comes_by_the_feed() {
        let s = served("keep", &[CopyKind::Main, CopyKind::Incoming]);
        with_album(&s, 0, "A", "Stays", "Someone", &["One"]);
        with_album(&s, 1, "B", "Comes", "Someone", &["Two"]);
        s.built();
        let mut device = device_of(&s);
        let track = s.cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "B/00 Two.flac").unwrap();
        assert_eq!(device.track(track).unwrap().facts.folders, [1]);
        std::fs::create_dir_all(s.roots[0].join("B")).unwrap();
        std::fs::rename(s.roots[1].join("B/00 Two.flac"), s.roots[0].join("B/00 Two.flac")).unwrap();
        s.cat.move_files(1, "B", 0, "B").unwrap();
        s.built();
        in_step(&s, &mut device);
        assert_eq!(device.track(track).unwrap().facts.folders, [0], "the same track, in the library it was added to");
        assert_eq!(device.record(device.track(track).unwrap().record).unwrap().copies[0].library, 0);
    }

    #[test]
    fn a_delete_takes_its_track_its_record_and_who_only_it_named() {
        let s = served("delete", &[CopyKind::Main]);
        with_album(&s, 0, "A", "Stays", "Someone", &["One", "Three", "Four"]);
        with_album(&s, 0, "B", "Goes", "Another", &["Two"]);
        s.built();
        let mut device = device_of(&s);
        let track = s.cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "B/00 Two.flac").unwrap();
        let (record, artist) = (device.track(track).unwrap().record, device.track(track).unwrap().artist_ids[0]);
        s.cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(0), "B/00 Two.flac", "token").unwrap();
        s.built();
        in_step(&s, &mut device);
        assert!(device.track(track).is_none() && device.record(record).is_none() && device.artist(artist).is_none());
    }

    /// The other copy stays: its record is what changed, and no row of the track's own says so but its folders.
    #[test]
    fn one_of_two_copies_going_changes_its_track_and_its_record() {
        let s = served("copy", &[CopyKind::Main, CopyKind::Incoming]);
        with_album(&s, 0, "A", "Both", "Someone", &["One"]);
        with_album(&s, 1, "A", "Both", "Someone", &["One"]);
        with_album(&s, 0, "B", "Beside", "Someone", &["Two", "Three", "Four"]);
        s.built();
        let mut device = device_of(&s);
        let track = s.cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/00 One.flac").unwrap();
        let record = device.track(track).unwrap().record;
        assert_eq!(device.record(record).unwrap().copies.len(), 2);
        s.cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(1), "A/00 One.flac", "token").unwrap();
        s.built();
        in_step(&s, &mut device);
        let row = device.track(track).unwrap();
        assert_eq!((device.record(record).unwrap().copies.len(), row.facts.folders.as_slice(), row.facts.lines.len()), (1, &[0][..], 0));
    }
}

#[cfg(test)]
mod requests {
    use crate::app::app_base::own_stores;
    use cratarr_domain::ids::AccountId;
    use std::sync::Arc;
    use cratarr_store::userdata::parts::requests::Request;

    // AL02 (run 13): Wants and room, no approval per request (SCENARIOS-RUNS-13-14's AL02.1-AL02.10, the owner's "No approval per
    // request", Q1-Q3, (c), OQ-R4 answered "go ahead").

    use crate::app::room::testing::{ANN, Roomy};
    use crate::app::room::testing::{FOLDERS, LIDARR, MUSIC, gb, put_file, room_shape, total, used};
    use cratarr_base::app::requests_base::RequestState;
    use crate::app::app_catalogue::testing::{Logged, held_in, kept_request, now_of, state_of, stops_due, upgraded};
    use cratarr_domain::app::requests::APPROVED;
    use crate::app::app_catalogue::testing::Copies;
    use cratarr_requests::app::requests::DELIVERED;
    use cratarr_requests::app::requests::Hands;
    use cratarr_requests::app::room::Floor;
    use cratarr_requests::app::requests::Holding;
    use cratarr_requests::app::requests::LIST;
    use cratarr_requests::app::requests::SOULSEEK_SEARCHES;
    use crate::app::app_catalogue::testing::Strict;
    use cratarr_requests::app::requests::WAITS_FOR_ROOM;
    use crate::app::app_catalogue::testing::acting;
    use cratarr_requests::app::requests::ask_record_with;
    use cratarr_requests::app::requests::deliver_in;
    use cratarr_requests::app::requests::named;
    use crate::app::app_catalogue::testing::not_had;
    use cratarr_requests::app::requests::reject;
    use cratarr_requests::app::requests::ServedRequesters;
    use cratarr_requests::app::requests::round_with;
    use cratarr_requests::app::requests::undeliver;
    use crate::app::app_catalogue::testing::with_accounts;
    use cratarr_incoming::app::incoming_catalogue::IncomingCatalogue;
    use cratarr_requests::app::requests_data::UserDataRequests;

    /// AL02.3 (Q2, Q3): ann over room with three Wants waiting, asked at t1 < t2 < t3 (kept in another order). Once she is under, by
    /// (i) root raising her room, (ii) her deleting an album of hers into the trash, or (iii) an arrival of hers deleted (rejected),
    /// the round hands all three, oldest first, each once: their lines the hand-over's, each read wanted; the second round asks
    /// nothing. Never one handed while she is full, twice, or out of order.
    #[tokio::test]
    async fn waiting_wants_go_by_themselves_oldest_first() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        const G: [&str; 3] = ["00000000-0000-4000-8000-000000000404", "00000000-0000-4000-8000-000000000405", "00000000-0000-4000-8000-000000000406"];
        const A: &str = "00000000-0000-4000-8000-000000000407";
        for case in ["her room raised", "her album deleted", "her arrival rejected"] {
            let serve = room_shape();
            with_accounts(&serve);
            let cat = serve.catalogue().clone();
            put_file(&cat, ANN, "Mine/1.flac", None, gb(98.0), 10, false, 100);
            // Her arrival: a record she asked for, its copy of 5 GB come into Lidarr's Incoming after (98 + 5: over).
            let (arrival, _) = held_in(&serve, "Arrival", 1, A, LIDARR, gb(5.0), 600);
            let arrived = kept_request(&serve, "ann", arrival, A, 500, SOULSEEK_SEARCHES);
            let records: Vec<i64> = (0..3).map(|n| not_had(&serve, &format!("Want {n}"), G[n])).collect();
            let waiting: Vec<Request> = [2, 0, 1].into_iter().map(|n| kept_request(&serve, "ann", records[n], G[n], 1000 * (n as i64 + 1), WAITS_FOR_ROOM)).collect();
            let (strict, house) = (Strict::expecting_wants(&G), Copies::none());
            let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
            let now = cratarr_core::app::moment::now_secs();
            round_with(&h, &own_stores(&serve), now, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
            assert!(strict.wanted().is_empty(), "{case}: none handed while she is full");
            match case {
                "her room raised" => serve.accounts.users.set_room("ann", gb(200.0)).unwrap(),
                "her album deleted" => {
                    cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(ANN), "Mine", "100/Mine").unwrap();
                }
                _ => {
                    cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(LIDARR), &format!("copy-{arrival}"), "100/Arrival").unwrap();
                    assert_eq!(reject(None, &serve.userdata, std::slice::from_ref(&arrived), None).await.len(), 1);
                }
            }
            round_with(&h, &own_stores(&serve), now, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
            assert_eq!(strict.wanted(), G, "{case}: all three within the round, oldest first");
            for r in &waiting {
                assert_eq!(now_of(&serve, r.id).fetched.as_deref(), Some(format!("Lidarr is looking for it; {SOULSEEK_SEARCHES}").as_str()), "{case}: the hand-over's line");
                assert!(matches!(state_of(sk, &serve, r.id).await, RequestState::Wanted { lidarr: None, .. }), "{case}: wanted");
            }
            round_with(&h, &own_stores(&serve), now, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
            assert_eq!(strict.wanted(), G, "{case}: the second round asks nothing");
            assert!(strict.violations().is_empty(), "{case}: {:?}", strict.violations());
        }
    }

    /// AL02.8 ((c) "Closes when done"; INTERACTIONS top 3, top 12; AL01.7; OQ-D1). Ann's request of R (asked in January) arrived and
    /// was added to her own music whole; her R2 was delivered into Music. Within one round both are delivered, read so, and stay in
    /// her history. In May root's Lidarr brings a FLAC edition of R into Incoming: it is no one's request's (the delivered one has no
    /// say): its default target is Music, not ann's own music, and Home Assistant's promote goes there too; ann may neither add nor
    /// delete it; her room counts nothing of it, and no one's does (AL01.7). R2's Music copy deleted and the trash emptied: Soulseek
    /// makes no item of it, and it never reads wanted. Ann's new Want of R is a new request, the delivered one staying. A Keep's
    /// delivery, named on its entry, is opened again by its Undo as it was (OQ-D1). And 0.16's approved requests done in a library
    /// are delivered at the first round, their count in the log.
    #[tokio::test]
    async fn a_delivered_request_has_no_say_over_a_later_copy() {
        let sk = &Arc::new(cratarr_requests::app::soulseek::Soulseek::without_server());
        use cratarr_base::{
            app::albums_base::default_target, app::albums_base::may_add, app::albums_base::may_delete_waiting,
            app::albums_base::requester_of,
        };
        use cratarr_store::{settings::Libraries, settings::LibrarySetting, settings::SourceConfig};
        use cratarr_domain::settings::LibraryKind;
        const R: &str = "00000000-0000-4000-8000-000000000441";
        const R2: &str = "00000000-0000-4000-8000-000000000442";
        const R3: &str = "00000000-0000-4000-8000-000000000443";
        let serve = room_shape();
        with_accounts(&serve);
        let cat = serve.catalogue().clone();
        let (r, _) = held_in(&serve, "Two Rooms", 2, R, ANN, gb(1.0), 200);
        let (r2, _) = held_in(&serve, "Quiet Lanes", 2, R2, MUSIC, gb(1.0), 250);
        let rq = kept_request(&serve, "ann", r, R, 100, SOULSEEK_SEARCHES);
        let rq2 = kept_request(&serve, "ann", r2, R2, 150, SOULSEEK_SEARCHES);
        let held = used(&serve, "ann");
        assert_eq!(held, gb(2.0), "her own copy of R");
        let (strict, house) = (Strict::expecting_nothing(), Copies::none());
        let h = Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        for id in [rq.id, rq2.id] {
            assert_eq!(now_of(&serve, id).status, DELIVERED, "within one round");
            assert_eq!(state_of(sk, &serve, id).await, RequestState::Delivered, "read so");
        }
        let history: Vec<i64> = serve.userdata.requests(Some(&AccountId::from_raw("ann")), None, LIST).unwrap().iter().map(|r| r.id).collect();
        assert!(history.contains(&rq.id) && history.contains(&rq2.id), "in her history still");
        // May: root's Lidarr brings a FLAC edition of R into Incoming, after she asked.
        cat.copy_for_tests(r, cratarr_domain::ids::FolderKey::of_row(LIDARR));
        cat.execute_for_tests(&format!("UPDATE files SET size = {}, came = 5000 WHERE folder = {LIDARR}", gb(1.5)));
        let asked = ServedRequesters::new(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone()).read();
        assert!(!asked.contains_key(&r), "a delivered request is no one's say over a copy");
        let flac = cratarr_core::source::Album { id: cratarr_domain::ids::served::record(r), added: Some(5000), library: Some(FOLDERS[1].into()), ..Default::default() };
        let placed = |id: &str| cratarr_store::placement::PlacedLibrary { id: id.into(), name: id.into(), folders: vec![id.into()], paths: Vec::new(), read_only: false };
        let values = [(cratarr_store::settings::OWN_MUSIC.to_string(), serde_json::json!("/own")), (cratarr_store::settings::OWN_MUSIC_OFF.to_string(), serde_json::json!([]))].into_iter().collect();
        let libraries = Libraries(vec![LibrarySetting::new(FOLDERS[0], LibraryKind::Main), LibrarySetting::new(FOLDERS[1], LibraryKind::Incoming), LibrarySetting::new(FOLDERS[2], LibraryKind::Incoming)]);
        let cfg = SourceConfig { id: "cratarr".into(), kind: cratarr_core::source::cratarr::KIND.id.into(), enabled: true, libraries, values };
        let placement = cratarr_store::placement::Placement { roots: Vec::new(), libraries: FOLDERS.iter().map(|f| placed(f)).collect() };
        let a = cratarr_base::app::library::Active { cfg, source: None, placement, error: None };
        let requester = requester_of(&asked, &flac).map(String::as_str);
        assert_eq!(requester, None, "no requester: neither hers to add nor to delete");
        assert_eq!(default_target(&a, flac.library.as_deref(), requester).as_deref(), Some(FOLDERS[0]), "its default target the library's: Music");
        assert_eq!(default_target(&a, flac.library.as_deref(), Some("ann")).as_deref(), Some("/own/ann"), "as her open request's would have gone");
        assert!(!may_add(&a, false, Some("ann"), requester), "ann may not add it");
        // RM8: nor delete it, by the rule the Library's view gives each Incoming copy (an administrator may).
        assert!(!may_delete_waiting(false, Some("ann"), requester), "ann may not delete it");
        assert!(may_delete_waiting(true, Some("root"), requester), "root may");
        // Home Assistant's promote is a Keep with no library named: where the page's default goes.
        assert_eq!(default_target(&a, flac.library.as_deref(), requester).as_deref(), Some(FOLDERS[0]), "Home Assistant's promote: into Music");
        assert_eq!((used(&serve, "ann"), total(&serve)), (held, held), "AL01.7: her room counts nothing of it, and no one's does");
        // R2's Music copy deleted, the trash emptied: never searched again, never wanted.
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(MUSIC), &format!("copy-{r2}"), "300/Quiet Lanes").unwrap();
        cat.execute_for_tests(&format!("DELETE FROM files WHERE folder = {MUSIC}"));
        let (approved, of) = cratarr_requests::app::soulseek::requests_taken(&serve.userdata, &cat, &serve.library.kinds()).unwrap();
        assert!(!approved.iter().any(|a| a.id == rq2.id) && !cratarr_requests::app::soulseek::items_of(&approved, &of).contains(&r2), "Soulseek makes no item for R2");
        assert_eq!(state_of(sk, &serve, rq2.id).await, RequestState::Delivered, "R2 never reads wanted");
        // Ann's new Want of R: a new request; the delivered one stays.
        let again = acting("ann", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("ann"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_ne!(again.id, rq.id, "a new request");
        assert_eq!((now_of(&serve, rq.id).status.as_str(), now_of(&serve, again.id).status.as_str()), (DELIVERED, APPROVED));
        // OQ-D1: R3 approved, then a Keep into her own music delivers it, named on its entry; the Keep's Undo opens it again as it was.
        let r3 = not_had(&serve, "Signal", R3);
        let rq3 = kept_request(&serve, "ann", r3, R3, 300, SOULSEEK_SEARCHES);
        assert!(deliver_in(&serve.userdata, &cat, &serve.library.kinds(), Some(r3)).is_empty(), "not had: nothing to deliver");
        cat.execute_for_tests(&format!("INSERT INTO tracks (born, record, disc, number) VALUES (1, {r3}, 1, 1)"));
        cat.copy_for_tests(r3, cratarr_domain::ids::FolderKey::of_row(ANN));
        let delivered = deliver_in(&serve.userdata, &cat, &serve.library.kinds(), Some(r3));
        assert_eq!(delivered.iter().map(|c| c.id).collect::<Vec<_>>(), [rq3.id], "the Keep's: R3's alone");
        assert_eq!(now_of(&serve, rq3.id).status, DELIVERED);
        assert_eq!(undeliver(&serve.userdata, &delivered), [rq3.id]);
        let back = now_of(&serve, rq3.id);
        assert_eq!((back.status.as_str(), back.decided_by.as_deref(), back.decided_at), (APPROVED, Some("ann"), Some(300)), "as it was");
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
        // 0.16's approved requests done in a library: delivered at the first round, their count in the log. FX18 holds one
        // delivered already (an earlier round's), so the round's own are those delivered after it and not before.
        let (old, d) = upgraded("al02-delivered", "");
        let before: std::collections::BTreeSet<i64> = old.userdata.requests(None, Some(DELIVERED), LIST).unwrap().iter().map(|r| r.id).collect();
        assert!(!before.is_empty(), "FX18 holds a request delivered before");
        let approved = old.userdata.requests(None, Some(APPROVED), LIST).unwrap();
        let done: Vec<i64> = approved.iter().zip(named(&old.library, &old.catalogue, &approved).await).filter(|(_, o)| o.as_ref().is_some_and(|o| o.holding == Holding::Done)).map(|(r, _)| r.id).collect();
        assert!(!done.is_empty(), "0.16's data holds requests done");
        let strict = Strict::expecting_nothing().and_cancels(&stops_due(&old).await);
        let h = Hands { lidarr: Some(&strict), soulseek: false, house: &house, floor: Floor { data_dir: old.data_dir.as_deref(), disks: &Roomy } };
        let log = Logged::default();
        let writer = log.clone();
        // Beside a second dispatcher (`log_here`): alone, a test reaching the callsite first on another thread keeps it off here.
        let _logging = cratarr_core::diagnostics::testing::log_here(tracing_subscriber::fmt().with_writer(move || writer.clone()).with_ansi(false).with_max_level(tracing::Level::INFO).finish());
        round_with(&h, &own_stores(&old), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let delivered: std::collections::BTreeSet<i64> =
            old.userdata.requests(None, Some(DELIVERED), LIST).unwrap().iter().map(|r| r.id).filter(|id| !before.contains(id)).collect();
        assert_eq!(delivered, done.iter().copied().collect(), "delivered at the first round");
        let text = log.text();
        assert!(text.lines().any(|l| l.contains("requests delivered") && l.contains(&format!("count={}", done.len()))), "their count in the log: {text}");
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
        drop(old);
        std::fs::remove_dir_all(&d).ok();
    }
}

#[cfg(test)]
mod retention {
    use cratarr_domain::ids::ArtistId;
    use cratarr_domain::ids::served as ids;
    use cratarr_requests::app::retention::testing::{data_dir, references, tide_tables};
    use crate::app::retention::testing::build;
    use crate::app::retention::testing::logged_pass;
    use crate::app::retention::testing::shores;
    use cratarr_requests::app::retention::testing::FERRO_ID;
    use cratarr_requests::app::retention::testing::NOW;
    use cratarr_incoming::app::incoming_catalogue::IncomingCatalogue;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueReferences};
    use cratarr_catalogue::catalogue_ext::CatalogueTracks;

    /// Both Shores' folder.
    const BOTH_SHORES: &str = "Salt Meridian/Both Shores (2020)";

    /// RF16 (the review of run 13, SA1): a guest's album in a trash. Music holds Both Shores (its second track featuring Ferro Lane,
    /// credited nowhere else) and Tide Tables by Glass Harbour; Ferro Lane holds a MusicBrainz id by his files. Ann deletes Both Shores:
    /// its files go into Music's trash, and the next build leaves them out while it still credits Glass Harbour, so the library's credits
    /// are trusted. The day's pass keeps Ferro Lane and Salt Meridian, whom a live track's files in the trash credit (Nobody, with
    /// nothing, still goes). The Undo brings the album back: the same artist ids, credited again, and no reference deleted.
    #[test]
    fn a_guest_of_an_album_in_the_trash_is_kept_for_its_undo() {
        let dir = data_dir("guest-trash");
        let s = shores(&dir, 95_600);
        tide_tables(&s.cat, 0);
        s.cat.file().write_blocking(|cat_tx| s.cat.set_reference(cat_tx, &ids::artist(s.ferro), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", FERRO_ID), "files")).unwrap();
        build(&s.served);
        let refs = references(&s.cat, s.ferro);
        assert_eq!(refs, 1);
        let token = cratarr_file_changes::trash::token(NOW, BOTH_SHORES);
        assert!(s.cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(0), BOTH_SHORES, &token).unwrap() > 0, "Both Shores into Music's trash");
        build(&s.served);
        let credited = s.served.library.artists_credited().unwrap();
        assert!(!credited.contains(&s.ferro) && !credited.is_empty(), "the build leaves the trash out, and credits Glass Harbour: {credited:?}");
        let (done, _) = logged_pass(&s.served, NOW);
        assert!(!done.artists_wait && done.artists.contains(&ArtistId::from_raw(s.nobody)), "the pass forgets: {done:?}");
        for (artist, name) in [(s.ferro, "Ferro Lane"), (s.salt, "Salt Meridian")] {
            assert!(!done.artists.contains(&ArtistId::from_raw(artist)), "{name} kept: {done:?}");
            assert!(s.cat.forgotten_at(&ids::artist(artist)).unwrap().is_none(), "{name}: no tombstone");
        }
        assert_eq!(references(&s.cat, s.ferro), refs, "no reference deleted");
        assert!(s.cat.unmark_trashed(cratarr_domain::ids::FolderKey::of_row(0), BOTH_SHORES, &token).unwrap() > 0, "the Undo");
        build(&s.served);
        let credited = s.served.library.artists_credited().unwrap();
        assert!(credited.contains(&s.ferro) && credited.contains(&s.salt), "credited again: {credited:?}");
        assert_eq!((s.cat.artist_of("Ferro Lane").unwrap(), s.cat.artist_of("Salt Meridian").unwrap()), (Some(s.ferro), Some(s.salt)), "the same ids");
        assert_eq!(references(&s.cat, s.ferro), refs, "his reference with him");
        drop(s);
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod room {
    use crate::app::app_base::own_stores;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_domain::ids::AccountId;
    use cratarr_requests::app::requests::{CANCELLED, DECLINED, DELIVERED, REJECTED};
    use cratarr_domain::app::requests::APPROVED;
    use std::path::PathBuf;
    use crate::app::room::testing::{FOLDERS, LIDARR, MUSIC, gb, put_file, room_shape, rows_of, total, used};
    use crate::app::room::testing::{EVE, ROOT, asking};
    use crate::app::room::testing::ANN;
    use crate::app::room::testing::BOB;
    use crate::app::room::testing::Stand;
    use cratarr_requests::app::room::room_of;
    use cratarr_requests::app::room::rooms;
    use cratarr_requests::app::room::Floor;
    use crate::app::room::testing::user;
    use cratarr_incoming::app::incoming_catalogue::IncomingCatalogue;
    use cratarr_requests::app::requests_data::UserDataRequests;
    use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueMoves};

    /// AL01.1: the rule's cases, each on its own rows (`room_shape`), 1 GB = 10^9 bytes. Never one file in two accounts' room nor
    /// twice in one's (`total`), nor Music's, a trash's or a parked folder's bytes counted.
    #[test]
    fn room_counts_by_the_one_rule() {
        // 1, 2, 3: ann's own file, no twin; then ann's copy of Music's M (same track, size and time, shared); then M rewritten.
        let serve = room_shape();
        let cat = serve.catalogue();
        put_file(cat, ANN, "A/1.flac", Some(1), gb(2.0), 10, false, 100);
        assert_eq!(used(&serve, "ann"), gb(2.0), "1: her own, no twin");
        put_file(cat, MUSIC, "M/1.flac", Some(2), gb(2.0), 20, false, 100);
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((MUSIC, "M/1.flac".into()), (ANN, "M/1.flac".into()), true)])).unwrap();
        assert_eq!(used(&serve, "ann"), gb(2.0), "2: her copy of Music's M is free");
        assert_eq!(total(&serve), gb(2.0), "Music's bytes counted for no one");
        cat.rewrite_for_tests(cratarr_domain::ids::FolderKey::of_row(MUSIC), "M/1.flac", gb(2.1), 30);
        assert_eq!(used(&serve, "ann"), gb(4.0), "3, Q5: in full from then");

        // 4: as 2, M into Music's trash, then back (its Undo).
        let serve = room_shape();
        let cat = serve.catalogue();
        put_file(cat, MUSIC, "M/1.flac", Some(2), gb(2.0), 20, false, 100);
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((MUSIC, "M/1.flac".into()), (ANN, "M/1.flac".into()), true)])).unwrap();
        assert_eq!(used(&serve, "ann"), 0, "4: free");
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(MUSIC), "M", "100/M").unwrap();
        assert_eq!(used(&serve, "ann"), gb(2.0), "4: M in Music's trash: in full");
        assert_eq!(total(&serve), gb(2.0), "the trash's bytes counted for no one");
        cat.unmark_trashed(cratarr_domain::ids::FolderKey::of_row(MUSIC), "M", "100/M").unwrap();
        assert_eq!(used(&serve, "ann"), 0, "4: M back: free again");

        // 5: bob's own original B and Music's copy of it (RY01, or a Copy to into Music).
        let serve = room_shape();
        let cat = serve.catalogue();
        put_file(cat, BOB, "B/1.flac", Some(3), gb(2.0), 20, false, 100);
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((BOB, "B/1.flac".into()), (MUSIC, "B/1.flac".into()), true)])).unwrap();
        assert_eq!(used(&serve, "bob"), 0, "5, Q9: Bob's original is free once Music holds a copy of it");
        assert_eq!(total(&serve), 0);

        // 6, 7: bob's B and ann's copy of it (T5); then B into bob's trash.
        let serve = room_shape();
        let cat = serve.catalogue();
        put_file(cat, BOB, "B/1.flac", Some(3), gb(2.0), 20, false, 100);
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((BOB, "B/1.flac".into()), (ANN, "B/1.flac".into()), true)])).unwrap();
        assert_eq!((used(&serve, "bob"), used(&serve, "ann")), (gb(2.0), 0), "6: the original pays, the copy is free");
        assert_eq!(total(&serve), gb(2.0), "one set of bytes, paid once");
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(BOB), "B", "300/B").unwrap();
        assert_eq!((used(&serve, "bob"), used(&serve, "ann")), (0, gb(2.0)), "7: B in bob's trash: ann's copy pays");
        assert_eq!(total(&serve), gb(2.0));

        // 8: ann's and eve's copies of Music's M, ann's first; then M gone.
        let serve = room_shape();
        let cat = serve.catalogue();
        put_file(cat, MUSIC, "M/1.flac", Some(2), gb(2.0), 20, false, 100);
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((MUSIC, "M/1.flac".into()), (ANN, "M/1.flac".into()), true), ((MUSIC, "M/1.flac".into()), (EVE, "M/1.flac".into()), true)])).unwrap();
        cat.came_for_tests(cratarr_domain::ids::FolderKey::of_row(ANN), 200);
        cat.came_for_tests(cratarr_domain::ids::FolderKey::of_row(EVE), 300);
        assert_eq!((used(&serve, "ann"), used(&serve, "eve")), (0, 0), "8: both free while Music holds M");
        cat.execute_for_tests("UPDATE files SET gone_at = 400 WHERE folder = 0");
        assert_eq!((used(&serve, "ann"), used(&serve, "eve")), (gb(2.0), 0), "8, OQ-R1: the copy that came first pays, the other is free");
        assert_eq!(total(&serve), gb(2.0), "nobody free because each sees the other, nor both paying for one set");

        // 9: ann's copy of B made on a disk that could not share.
        let serve = room_shape();
        let cat = serve.catalogue();
        put_file(cat, BOB, "B/1.flac", Some(3), gb(2.0), 20, false, 100);
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((BOB, "B/1.flac".into()), (ANN, "B/1.flac".into()), false)])).unwrap();
        assert_eq!((used(&serve, "bob"), used(&serve, "ann")), (gb(2.0), gb(2.0)), "9: both in full");

        // 10: ann's own folder parked, its rows kept.
        let serve = room_shape();
        let cat = serve.catalogue();
        put_file(cat, ANN, "A/1.flac", Some(1), gb(2.0), 10, false, 100);
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, FOLDERS.iter().filter(|f| **f != "/own/ann").map(PathBuf::from).collect())).unwrap();
        assert_eq!(used(&serve, "ann"), 0, "10: a parked folder's bytes count nothing");
        assert_eq!(total(&serve), 0);
        let kept = cat.writer_for_tests().query_row("SELECT count(*) FROM files WHERE folder < 0 AND rel = 'A/1.flac'", [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!(kept, 1, "10: its rows kept");

        // 11, 12: ann's request R (approved, asked at 1000) and a copy of R of three files in Lidarr's Incoming, come at 2000.
        let serve = room_shape();
        let cat = serve.catalogue();
        let r = cat.record_for_tests("Night Ferry", 3);
        cat.copy_for_tests(r, cratarr_domain::ids::FolderKey::of_row(LIDARR));
        cat.execute_for_tests(&format!("UPDATE files SET size = {}, came = 2000 WHERE folder = {LIDARR}", gb(1.0)));
        let id = serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &asking("ann", r, 1000, None))).unwrap();
        assert_eq!(used(&serve, "ann"), gb(3.0), "11: the copy's bytes");
        cat.came_for_tests(cratarr_domain::ids::FolderKey::of_row(LIDARR), 500);
        assert_eq!(used(&serve, "ann"), 0, "11: a copy there before she asked is no requester's (R32)");
        cat.came_for_tests(cratarr_domain::ids::FolderKey::of_row(LIDARR), 2000);
        for status in [DELIVERED, DECLINED, CANCELLED, REJECTED] {
            assert!(serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_request_status(ud_tx, id, APPROVED, status, None, None)).unwrap());
            assert_eq!(used(&serve, "ann"), 0, "11: {status}");
            assert!(serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_request_status(ud_tx, id, status, APPROVED, None, None)).unwrap());
        }
        assert_eq!(used(&serve, "ann"), gb(3.0));
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &asking("bob", r, 1500, None))).unwrap();
        assert_eq!((used(&serve, "ann"), used(&serve, "bob")), (gb(3.0), 0), "12: the first asker's alone");
        assert_eq!(total(&serve), gb(3.0));
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(LIDARR), &format!("copy-{r}"), "100/R").unwrap();
        assert_eq!((used(&serve, "ann"), total(&serve)), (0, 0), "11: the copy in the trash");

        // 14: root holds 300 GB of own music, and has no room.
        let serve = room_shape();
        let cat = serve.catalogue();
        put_file(cat, ROOT, "R/1.flac", Some(9), gb(300.0), 10, false, 100);
        let root = user("root", true);
        assert_eq!(room_of(&root, used(&serve, "root")), None, "14: no room, whatever he holds");
        assert!(rooms(&serve.library, &serve.catalogue, &cratarr_requests::app::requests::ServedRequesters::new(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone()), &[root]).unwrap().is_empty());
    }

    /// AL01.3 (Q5, Q9, (d); INTERACTIONS I19), through the writers: root's Copy to of Music's "Two Rooms" into ann's own music,
    /// sharing its blocks, is free; Music's copy rewritten (a tag write's row): ann's in full; replaced by a FLAC (the track to the
    /// new file, the old one into Music's trash, as Replace's rows): in full; the Replace undone: free again; RY01's rows (bob's own
    /// FLAC copied into Music): bob's FLAC free, his `shared` still 0. Never room read from `files.shared` alone (ann's flag stays
    /// 1 throughout), nor a row of ann's or bob's written by any of this.
    #[test]
    fn a_free_copy_pays_when_its_twin_changes_or_leaves_and_is_free_again() {
        // Music's "Two Rooms", one track (the catalogue's first), and root's Copy to into ann's own music.
        let copied = || {
            let serve = room_shape();
            let cat = serve.catalogue().clone();
            cat.record_for_tests("Two Rooms", 1);
            put_file(&cat, MUSIC, "Two Rooms/1.flac", Some(1), gb(2.0), 20, false, 100);
            cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((MUSIC, "Two Rooms/1.flac".into()), (ANN, "Two Rooms/1.flac".into()), true)])).unwrap();
            assert_eq!(used(&serve, "ann"), 0, "after the copy: free");
            (serve, cat)
        };
        let flag = |cat: &Catalogue| cat.writer_for_tests().query_row("SELECT shared FROM files WHERE folder = 3", [], |r| r.get::<_, i64>(0)).unwrap();

        // (i) Music's copy rewritten in place.
        let (serve, cat) = copied();
        let hers = rows_of(&cat, ANN);
        cat.rewrite_for_tests(cratarr_domain::ids::FolderKey::of_row(MUSIC), "Two Rooms/1.flac", gb(2.1), 30);
        assert_eq!(used(&serve, "ann"), gb(2.0), "(i) in full");
        assert_eq!((flag(&cat), rows_of(&cat, ANN)), (1, hers), "(i) her flag still 1, her rows as they were");

        // (ii) Replace: a FLAC takes the track, the old file into Music's trash; (iii) its Undo.
        let (serve, cat) = copied();
        let hers = rows_of(&cat, ANN);
        put_file(&cat, MUSIC, "Two Rooms (FLAC)/1.flac", None, gb(3.0), 40, false, 200);
        cat.move_into_trash((MUSIC, "Two Rooms/1.flac"), (MUSIC, ".cratarr-trash/100/Two Rooms/1.flac"), "100").unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[((MUSIC, ".cratarr-trash/100/Two Rooms/1.flac".into()), None), ((MUSIC, "Two Rooms (FLAC)/1.flac".into()), Some(1))])).unwrap();
        assert_eq!(used(&serve, "ann"), gb(2.0), "(ii) in full");
        assert_eq!((flag(&cat), rows_of(&cat, ANN)), (1, hers.clone()), "(ii) her flag still 1, her rows as they were");
        cat.move_files(MUSIC, ".cratarr-trash/100/Two Rooms/1.flac", MUSIC, "Two Rooms/1.flac").unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[((MUSIC, "Two Rooms (FLAC)/1.flac".into()), None), ((MUSIC, "Two Rooms/1.flac".into()), Some(1))])).unwrap();
        assert_eq!(used(&serve, "ann"), 0, "(iii) the Replace undone: free again");
        assert_eq!(rows_of(&cat, ANN), hers);

        // (iv) RY01's rows: bob's own FLAC copied into Music in place of Music's MP3.
        use cratarr_store::{journal::Event, journal::TrackMove};
        let serve = room_shape();
        let cat = serve.catalogue();
        let record = cat.record_for_tests("Drift", 1);
        put_file(cat, MUSIC, "Drift/1.mp3", Some(1), gb(0.1), 10, false, 100);
        put_file(cat, BOB, "Bob/Drift/1.flac", Some(1), gb(2.0), 30, false, 50);
        assert_eq!(used(&serve, "bob"), gb(2.0), "his FLAC, its own bytes");
        let his = rows_of(cat, BOB);
        let event = Event::AlbumReplacedFromCopy {
            source: "cratarr".into(),
            album_id: format!("al-{record}"),
            title: "Drift".into(),
            from_dir: (BOB, "Bob/Drift".into()),
            to_dir: (MUSIC, "Drift".into()),
            copies: vec![TrackMove { track: Some(1), from: (BOB, "Bob/Drift/1.flac".into()), to: (MUSIC, "Drift/1.flac".into()), was: None }],
            stamps: Vec::new(),
            replaced: vec![TrackMove { track: Some(1), from: (MUSIC, "Drift/1.mp3".into()), to: (MUSIC, ".cratarr-trash/100/Drift/1.mp3".into()), was: None }],
            token: "100/Drift".into(),
        };
        cratarr_base::app::replace_base::rows_of_copy(cat, &event, &[true]).unwrap();
        assert_eq!(used(&serve, "bob"), 0, "(iv), Q9: his FLAC free once Music holds its bytes");
        assert_eq!(rows_of(cat, BOB), his, "(iv) his rows, his shared flag 0 among them, as they were (OQ-E)");
        assert_eq!(total(&serve), 0, "Music's bytes are no one's");
    }

    /// AL01.4 (T5; INTERACTIONS I20): bob's own "No Papers" (2 GB, an original) copied for ann's Want into her own music, sharing
    /// its blocks: bob pays, ann not; bob's delete (his own music's trash): bob 0 and ann 2 GB at once; his Undo: as before; ann's
    /// tag write on her copy (her flag let go, another size): both pay, two sets of bytes. Never nobody paying for bytes held only in
    /// own music, nor both paying for one set.
    #[test]
    fn two_accounts_on_one_set_of_bytes_pay_once() {
        let serve = room_shape();
        let cat = serve.catalogue();
        let papers = "Salt Meridian/No Papers/1.mp3";
        put_file(cat, BOB, papers, Some(1), gb(2.0), 20, false, 100);
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((BOB, papers.into()), (ANN, papers.into()), true)])).unwrap();
        let both = || (used(&serve, "bob"), used(&serve, "ann"));
        assert_eq!(both(), (gb(2.0), 0), "Bob's original pays, Ann's copy is free");
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(BOB), "Salt Meridian/No Papers", "300/No Papers").unwrap();
        assert_eq!(both(), (0, gb(2.0)), "Bob deleted his: Ann's counts in full at once");
        cat.unmark_trashed(cratarr_domain::ids::FolderKey::of_row(BOB), "Salt Meridian/No Papers", "300/No Papers").unwrap();
        assert_eq!(both(), (gb(2.0), 0), "his Undo");
        cat.rewrite_for_tests(cratarr_domain::ids::FolderKey::of_row(ANN), papers, gb(2.1), 40);
        assert_eq!(both(), (gb(2.0), gb(2.1)), "two sets of bytes now: both pay");
    }

    /// AL03.5 (Q4: the trash gives room back at once, and the disk when it is emptied): the disk 5 GB below the floor, ann over her
    /// room by her own music, her Want waiting for room. Her delete of 20 GB into her own music's trash: her room down at once and
    /// under (AL01.5), but the disk holds the trash, so the floor still reads below and her Want waits on, for space now, Lidarr asked
    /// nothing; Health's item says the trash holds 20 GB. The trash emptied (the purge, the disk 20 GB freer): no longer short, her
    /// Want goes at the round, and Health says nothing of space.
    #[tokio::test]
    async fn the_trash_frees_room_at_once_and_the_disk_when_emptied() {
        use crate::app::app_catalogue::testing::{Copies, Strict, acting, not_had, with_accounts};
        use cratarr_requests::{
            app::requests::ask_record_with, app::requests::Hands, app::requests::Holding, app::requests::request_state,
            app::requests::round_with, app::requests::WAITS_FOR_ROOM, app::requests::WAITS_FOR_SPACE,
        };
        use cratarr_base::app::requests_base::RequestState;
        const G: &str = "00000000-0000-4000-8000-000000000471";
        let serve = room_shape();
        with_accounts(&serve);
        let cat = serve.catalogue();
        put_file(cat, ANN, "Big/1.flac", Some(1), gb(20.0), 10, false, 100);
        put_file(cat, ANN, "Rest/1.flac", Some(2), gb(85.0), 10, false, 100);
        let stand = Stand::of(&[(FOLDERS[1], 195.0), (FOLDERS[2], 195.0)]);
        let (strict, house) = (Strict::expecting_wants(&[G]), Copies::none());
        let floor = Floor { data_dir: None, disks: &stand };
        let h = Hands { lidarr: Some(&strict), soulseek: false, house: &house, floor };
        let r = not_had(&serve, "Night Ferry", G);
        let asked = acting("ann", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("ann"), r, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("ann"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        let row = || serve.userdata.request(asked.id).unwrap().unwrap();
        assert_eq!((row().fetched.as_deref(), used(&serve, "ann")), (Some(WAITS_FOR_ROOM), gb(105.0)), "over her room: it waits for room");
        // Her delete, into her own music's trash.
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(ANN), "Big", "100/Big").unwrap();
        assert_eq!(used(&serve, "ann"), gb(85.0), "her room down at once, under");
        assert!(floor.short(&serve.library, &serve.catalogue, &serve.userdata), "the disk holds the trash: still below the floor");
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(row().fetched.as_deref(), Some(WAITS_FOR_SPACE), "her Want waits on, for space now");
        assert_eq!(request_state(&row(), Holding::None, None, None), RequestState::WaitingForSpace);
        assert!(strict.wanted().is_empty(), "Lidarr asked nothing while short");
        let f = cratarr_requests::app::health_requests::short_of_space(&serve.library, &serve.catalogue, &serve.userdata, &floor).expect("Health says it");
        let detail = f.detail.clone().unwrap_or_default();
        assert!(detail.contains("195 GB free, below the floor of 200 GB") && detail.contains("The trash holds 20 GB: emptying it frees that"), "{detail}");
        // The purge: the trash emptied, the disk 20 GB freer, its rows gone at the next pass.
        cat.execute_for_tests("DELETE FROM files WHERE trashed IS NOT NULL");
        for d in [FOLDERS[1], FOLDERS[2]] {
            stand.set(d, Some(215.0));
        }
        assert!(!floor.short(&serve.library, &serve.catalogue, &serve.userdata), "the disk recovered");
        round_with(&h, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(strict.wanted(), [G], "her Want goes at the round");
        assert!(row().fetched.as_deref().is_some_and(|f| f.contains("Lidarr is looking for it")), "{:?}", row());
        assert!(cratarr_requests::app::health_requests::short_of_space(&serve.library, &serve.catalogue, &serve.userdata, &floor).is_none(), "Health says nothing of space");
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
    }
}

#[cfg(test)]
mod soulseek_tests {
    use crate::app::app_base::own_stores;
    use anyhow::Result;
    use cratarr_domain::ids::AccountId;
    use cratarr_base::app::soulseek_base::Word;
    use cratarr_requests::app::soulseek::{Kept, State, items_of, requests_taken, take_requests, words_in};
    use cratarr_requests::app::soulseek::testing::{asked, days_ago, of, round, two_tracks};
    use cratarr_incoming::app::incoming_catalogue::IncomingCatalogue;
    use cratarr_requests::app::requests_data::UserDataRequests;
    use crate::app::app_catalogue::AppCatalogue;
    use cratarr_catalogue::catalogue_ext::CatalogueTracks;

    /// T8.3, rebuilt by RF4 (the review of runs 11 and 12, RB4): a copy Soulseek placed in Incoming and a pass read, then read as
    /// another record's: retagged, its file rows keep their places and their tracks, and those tracks move on to the record their
    /// album now is (`assign_records`: a track whose only file sits in another record's album). The placed record, every track of it
    /// moved on, retires keeping where they lay: its item is let go and its request looked for again, never "fetching 100%"; the
    /// other record holds the folder. Kept into Music first and retagged there, it is not looked for again (U7's rule). T8.3's first
    /// shape stays: its own files gone, and new rows on the other record's tracks in the folder, once the catalogue retires them.
    #[test]
    fn a_placed_copy_read_as_another_record_frees_its_item() {
        let _one = cratarr_store::app::switches::TEST_STATE.blocking_read(); // reads now(), the turns' clock (`moment::PINNED`), which TN's tests move
        use cratarr_requests::app::requests::Holding;
        use cratarr_requests::app::requests::request_state;
        use cratarr_base::app::requests_base::RequestState;
        use cratarr_catalogue::catalogue_ext::served::AlbumCopy;
        use cratarr_catalogue::catalogue::identity;
        for (case, kept) in [("retagged in Incoming", false), ("kept into Music, retagged there", true)] {
            let cat = cratarr_store::catalogue::Catalogue::open(None).unwrap();
            let (placed, other) = (cat.record_for_tests("Two Rooms", 2), cat.record_for_tests("Other Shore", 3));
            // Where the copy lies when it is retagged: Incoming (1), or Music (0) after a Keep; the other record's copy beside it.
            let folder = if kept { 0 } else { 1 };
            cat.copy_for_tests(placed, cratarr_domain::ids::FolderKey::of_row(1));
            cat.copy_for_tests(other, cratarr_domain::ids::FolderKey::of_row(folder));
            let rs = [cratarr_store::userdata::parts::requests::Request { record: Some(placed), ..asked(1, None) }];
            let mut k = Kept::default();
            take_requests(&mut k, &rs, &[of(placed)], &[]);
            (k.items[0].state, k.items[0].folders, k.items[0].chosen) = (State::Placed, vec![two_tracks("a")], Some(0));
            let dir = format!("copy-{placed}");
            if kept {
                cat.move_files(1, &dir, 0, &dir).unwrap();
            }
            // A copy's rows as they lie: each one's path, track, and the track's record.
            let rows = |record: i64| -> Vec<(String, i64, Option<i64>)> {
                let db = cat.db_for_tests();
                let mut st = db.prepare("SELECT f.rel, f.track, t.record FROM files f JOIN tracks t ON t.id = f.track WHERE f.rel LIKE ?1 ORDER BY f.rel").unwrap();
                let rows: Vec<(String, i64, Option<i64>)> = st.query_map([format!("copy-{record}/%")], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect();
                rows
            };
            let before = rows(placed);
            assert!(before.len() == 2 && before.iter().all(|(_, _, r)| *r == Some(placed)), "{case}: {before:?}");
            // Retagged as the other record's album: one album of its files and the placed copy's, where they lie.
            let lying: Vec<(String, i64)> = rows(other).into_iter().chain(before.clone()).map(|(rel, track, _)| (rel, track)).collect();
            let album = AlbumCopy {
                facts: identity::RecordFacts {
                    release: None,
                    artist: cratarr_domain::identity::fold("Glass Harbour"),
                    title: cratarr_domain::identity::fold("Other Shore"),
                    tracks: (1..=lying.len()).map(|n| identity::Listed::of(&format!("Track {n}"), 200_000)).collect(),
                },
                title: "Other Shore".into(),
                artist: "Glass Harbour".into(),
                tracks: lying.iter().enumerate().map(|(n, (_, track))| (*track, Some(1), Some(n as u32 + 1))).collect(),
                files: lying.iter().map(|(rel, _)| (folder, rel.clone())).collect(),
                folder: cratarr_domain::ids::FolderKey::of_row(folder),
                ..Default::default()
            };
            cat.assign_records(&[album]).unwrap();
            let after = rows(placed);
            let places = |rows: &[(String, i64, Option<i64>)]| rows.iter().map(|(rel, track, _)| (rel.clone(), *track)).collect::<Vec<_>>();
            assert_eq!(places(&after), places(&before), "{case}: the same rows, on the same tracks");
            assert!(after.iter().all(|(_, _, r)| *r == Some(other)), "{case}: their tracks the other record's now: {after:?}");
            let read = round(&cat, &mut k, &rs);
            if kept {
                assert_eq!(read, [(Holding::None, false)], "{case}: its last copy went from Music");
                assert_eq!(k.items.iter().map(|i| i.state).collect::<Vec<_>>(), [State::Placed], "{case}: never looked for again");
                continue;
            }
            assert_eq!(read, [(Holding::None, true)], "{case}: its last copy went from Incoming");
            assert_eq!(k.items.iter().map(|i| (i.record.request, i.record.record, i.state)).collect::<Vec<_>>(), [(1, placed, State::Waiting)], "{case}: let go, and looked for again");
            let words = words_in(&k.items, &[(1, None)], cratarr_core::app::moment::now_secs());
            let state = request_state(&rs[0], Holding::None, None, words.get(&1));
            assert!(matches!(state, RequestState::Wanted { soulseek: Some(Word::Waiting { .. }), .. }), "{case}: not fetching 100%: {state:?}");
            let theirs = [cratarr_store::userdata::parts::requests::Request { record: Some(other), ..asked(2, None) }];
            assert_eq!(round(&cat, &mut Kept::default(), &theirs), [(Holding::Arrived, false)], "{case}: the other record holds the folder");
        }
        // T8.3's first shape.
        let cat = cratarr_store::catalogue::Catalogue::open(None).unwrap();
        let (placed, other) = (cat.record_for_tests("Two Rooms", 2), cat.record_for_tests("Other Shore", 2));
        cat.copy_for_tests(placed, cratarr_domain::ids::FolderKey::of_row(1));
        let rs = [cratarr_store::userdata::parts::requests::Request { record: Some(placed), ..asked(1, None) }];
        let mut k = Kept::default();
        take_requests(&mut k, &rs, &[of(placed)], &[]);
        (k.items[0].state, k.items[0].folders, k.items[0].chosen) = (State::Placed, vec![two_tracks("a")], Some(0));
        let dir = format!("copy-{placed}");
        cat.execute_for_tests(&format!(
            "UPDATE files SET gone_at = {gone} WHERE rel LIKE '{dir}/%';
             INSERT INTO files (folder, rel, size, mtime, track, came) SELECT 1, '{dir}/other-' || id || '.flac', 1, 1, id, {gone} FROM tracks WHERE record = {other};",
            gone = days_ago(2)
        ));
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let read = round(&cat, &mut k, &rs);
        assert_eq!(read, [(Holding::None, true)], "its last copy went from Incoming");
        assert_eq!(k.items.iter().map(|i| (i.record.request, i.record.record, i.state)).collect::<Vec<_>>(), [(1, placed, State::Waiting)], "let go, and looked for again");
        let words = words_in(&k.items, &[(1, None)], cratarr_core::app::moment::now_secs());
        let state = request_state(&rs[0], Holding::None, None, words.get(&1));
        assert!(matches!(state, RequestState::Wanted { soulseek: Some(Word::Waiting { .. }), .. }), "not fetching 100%: {state:?}");
        let theirs = [cratarr_store::userdata::parts::requests::Request { record: Some(other), ..asked(2, None) }];
        assert_eq!(round(&cat, &mut Kept::default(), &theirs), [(Holding::Arrived, false)], "the other record holds the folder");
    }

    /// AL02.8 ((c); INTERACTIONS top 12, I09): ann's request of R2, delivered into Music, closes at the requests' round. Months later
    /// root deletes R2 from Music and the trash is emptied: R2 holds no copy, and no Placed item stands in the way. Soulseek's list,
    /// kept by the requests it reads (`requests_taken`, `take_requests`), makes no item for R2: a delivered request is never
    /// searched again, and never reads wanted.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn a_delivered_album_deleted_from_a_kept_library_is_not_searched_again() {
        let _one = cratarr_store::app::switches::TEST_STATE.read().await; // reads now(), the turns' clock (`moment::PINNED`), which TN's tests move
        use crate::app::app_catalogue::testing::{Copies, Strict, with_accounts};
        use cratarr_requests::{app::requests::DELIVERED, app::requests::Hands, app::requests::round_with, app::room::Floor};
        use cratarr_base::app::requests_base::RequestState;
        use crate::app::room::testing::{MUSIC, room_shape};
        use crate::app::room::testing::Roomy;
        let serve = room_shape();
        with_accounts(&serve);
        let cat = serve.catalogue().clone();
        let r2 = cat.record_for_tests("Quiet Lanes", 2);
        cat.copy_for_tests(r2, cratarr_domain::ids::FolderKey::of_row(MUSIC));
        cat.came_for_tests(cratarr_domain::ids::FolderKey::of_row(MUSIC), 250);
        let asked = cratarr_store::userdata::parts::requests::Request {
            id: 0,
            user: AccountId::from_raw("ann"),
            album_key: cratarr_domain::ids::AlbumKey::from_raw("k-r2"),
            artist_key: "glass harbour".into(),
            release_group: None,
            album: "Quiet Lanes".into(),
            artist: "Glass Harbour".into(),
            year: None,
            cover: None,
            at: 150,
            status: cratarr_domain::app::requests::APPROVED.into(),
            reason: None,
            decided_by: Some("ann".into()),
            decided_at: Some(150),
            fetched: Some(cratarr_requests::app::requests::SOULSEEK_SEARCHES.into()),
            record: Some(r2),
        };
        let id = serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &asked)).unwrap();
        let (strict, house) = (Strict::expecting_nothing(), Copies::none());
        round_with(&Hands { lidarr: Some(&strict), soulseek: true, house: &house, floor: Floor { data_dir: None, disks: &Roomy } }, &own_stores(&serve), cratarr_core::app::moment::now_secs(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(serve.userdata.request(id).unwrap().unwrap().status, DELIVERED, "delivered into Music");
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(MUSIC), &format!("copy-{r2}"), "300/Quiet Lanes").unwrap();
        cat.execute_for_tests(&format!("DELETE FROM files WHERE folder = {MUSIC}"));
        let (approved, of) = requests_taken(&serve.userdata, &cat, &serve.library.kinds()).unwrap();
        assert!(!approved.iter().any(|r| r.id == id), "not among the requests Soulseek reads");
        assert!(!items_of(&approved, &of).contains(&r2), "no item for R2");
        let now = serve.userdata.request(id).unwrap().unwrap();
        let held = cratarr_requests::app::requests::records_held(&cat, std::slice::from_ref(&now), &serve.library.kinds()).unwrap().pop().flatten().map_or_else(Default::default, |o| o.holding);
        assert_eq!(cratarr_requests::app::requests::request_state(&now, held, None, None), RequestState::Delivered, "never wanted");
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
    }
}

#[cfg(test)]
mod index_log {

    use crate::app::app_catalogue::testing::index_log_library;
    use crate::app::app_catalogue::testing::just;
    use cratarr_incoming::app::incoming_catalogue::IncomingCatalogue;

    /// Keep moves an album's rows into another library with their track ids.
    #[test]
    fn a_keep_logs_every_track_it_moves() {
        let l = index_log_library("keep", None, 2);
        let (a, b) = (l.track(0), l.track(1));
        let logged = l.logged_by(|cat| {
            cat.move_files(0, "A", 1, "B").unwrap();
        });
        let mut tracks = logged["track"].clone();
        tracks.sort_unstable();
        assert_eq!(tracks, [a.min(b), a.max(b)]);
        assert_eq!(logged.len(), 1, "{logged:?}");
    }

    /// A delete goes to the trash and retires when it is emptied: its tracks log both, and what retires names its record too.
    #[test]
    fn a_delete_logs_its_tracks_and_their_record_as_they_retire() {
        let l = index_log_library("delete", None, 2);
        let (a, record) = (l.track(0), l.record(0));
        let logged = l.logged_by(|cat| {
            cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(0), "A/00.flac", "token").unwrap();
        });
        assert_eq!(logged, just(&[("track", &[a])]), "in the trash it leaves the index");
        let logged = l.logged_by(|cat| {
            cat.db().execute("UPDATE tracks SET retired_at = 1, record = NULL WHERE id = ?1", [a]).unwrap();
        });
        assert_eq!(logged, just(&[("record", &[record]), ("track", &[a])]), "the record it left is another row now");
        let logged = l.logged_by(|cat| {
            cat.db().execute("DELETE FROM files WHERE track = ?1", [a]).unwrap();
        });
        assert_eq!(logged, just(&[("track", &[a])]));
    }
}

#[cfg(test)]
mod catalogue {
    use cratarr_store::catalogue::testing::tracks;
    use cratarr_analyses::analyses_catalogue::testing::an_analysis;
    use crate::app::app_catalogue::testing::catalogue_walked;
    use crate::app::app_catalogue::testing::copy;
    use crate::app::app_catalogue::testing::two_copies;
    use crate::app::app_catalogue::testing::the_first;
    use crate::app::app_catalogue::testing::facts_as_read;
    use cratarr_store::catalogue::testing::music;
    use cratarr_store::catalogue::testing::read_as_audio;
    use cratarr_incoming::app::incoming_catalogue::IncomingCatalogue;
    use cratarr_catalogue::serve::served_catalogue::ServedCatalogue;
    use cratarr_analyses::analyses_catalogue::AnalysesCatalogue;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueMoves, CatalogueTracks, CatalogueServedRows};
    use crate::app::app_catalogue::AppCatalogue;
    use cratarr_discography::discography_catalogue::CatalogueRecordRows;
    use cratarr_playing::app::playing_catalogue::PlayingCatalogue;

    #[test]
    fn an_analysis_serves_while_its_file_is_as_it_was_and_follows_a_move() {
        let d = music();
        let (cat, _server) = catalogue_walked(vec![d.clone()]);
        cat.attach_gains(std::sync::Arc::new(cratarr_analyses::analyses_catalogue::analyses::Gains));
        read_as_audio(&cat);
        let todo = cat.unanalysed(10).unwrap();
        assert_eq!(todo.len(), 2);
        let (folder, one, path, size, mtime) = todo.iter().find(|t| t.1.ends_with("One.mp3")).unwrap().clone();
        assert_eq!(path, d.join(&one));
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime, &an_analysis(-3.0, 500))).unwrap();
        let back = cat.analysis_of(cratarr_domain::ids::FolderKey::of_row(folder), &one).unwrap();
        assert_eq!((back.track_gain_db, back.bpm, back.waveform.len(), back.blocks.0.clone()), (-3.0, Some(120.0), 512, vec![(500, 40)]));
        assert_eq!(back.complete, Some(true));
        // Not known, as for an analysis from before it was recorded, stays not known.
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime, &cratarr_analyses::analysis::Analysis { complete: None, ..an_analysis(-3.0, 500) })).unwrap();
        assert_eq!(cat.analysis_of(cratarr_domain::ids::FolderKey::of_row(folder), &one).unwrap().complete, None);
        assert_eq!(cat.analysis_counts().unwrap(), (1, 2));
        // The crates' BPM range finds it by its analysis (the file has no BPM tag).
        assert_eq!(facts_as_read(&cat).iter().find(|f| f.rel == one).unwrap().bpm, Some(120.0));
        assert!(cat.album_gains(cratarr_domain::ids::FolderKey::of_row(folder)).unwrap().is_empty(), "the album waits for its last track");
        let two = cat.unanalysed(10).unwrap().remove(0);
        assert!(two.1.ends_with("Two.flac"));
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(two.0), &two.1, two.3, two.4, &an_analysis(-5.0, 480))).unwrap();
        assert!(cat.unanalysed(10).unwrap().is_empty());
        assert!(cat.album_gains(cratarr_domain::ids::FolderKey::of_row(folder)).unwrap().contains_key("A - B (2020)"));
        // An analysis of only part of its track: no BPM from it, and its album waits as for a track without one.
        let partial = cratarr_analyses::analysis::Analysis { complete: Some(false), ..an_analysis(-5.0, 480) };
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(two.0), &two.1, two.3, two.4, &partial)).unwrap();
        assert_eq!(facts_as_read(&cat).iter().find(|f| f.rel == two.1).unwrap().bpm, None);
        assert!(cat.album_gains(cratarr_domain::ids::FolderKey::of_row(folder)).unwrap().is_empty(), "a partial track holds its album back");
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(two.0), &two.1, two.3, two.4, &an_analysis(-5.0, 480))).unwrap();
        assert!(cat.album_gains(cratarr_domain::ids::FolderKey::of_row(folder)).unwrap().contains_key("A - B (2020)"));
        // A file changed since is analysed again, and its old analysis no longer serves.
        std::fs::write(d.join(&one), b"changed, so analysed again").unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        assert!(cat.analysis_of(cratarr_domain::ids::FolderKey::of_row(folder), &one).is_none());
        assert_eq!(cat.unanalysed(10).unwrap().len(), 1);
        // It follows its file.
        cat.move_files(folder, "A - B (2020)", folder, "A - B (2020) moved").unwrap();
        assert!(cat.analysis_of(cratarr_domain::ids::FolderKey::of_row(folder), &two.1.replace("A - B (2020)", "A - B (2020) moved")).is_some());
        std::fs::remove_dir_all(&d).ok();
    }

    /// A Keep across a mount lands a file at a time, and `identify` pairs what has arrived with its gone row, so nothing says it
    /// lacks anything for now. While an album action is open no copy leaves: what is half way is no copy that stopped being one.
    #[test]
    fn a_copy_half_way_through_a_move_keeps_its_tracks() {
        let cat = tracks(6);
        let (kept, second, _) = two_copies(&cat);
        cat.db().execute("UPDATE files SET rel = 'Third/4.flac' WHERE rel = ?1", [&second.files[0].1]).unwrap();
        let left = cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: second.files[1..].to_vec(), ..copy(None, "A", "Three", &[(2, "Two", 200_000), (3, "Three", 200_000)]) };
        let arrived = cratarr_catalogue::catalogue_ext::served::AlbumCopy { files: vec![(0, "Third/4.flac".to_string())], ..copy(None, "A", "Three", &[(1, "One", 200_000)]) };
        let moving = cat.copies_moving();
        assert_eq!(cat.assign_records(&[kept.clone(), left.clone(), arrived.clone()]).unwrap(), 0);
        assert_eq!((cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "Third/4.flac"), cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), &second.files[1].1)), (Some(1), Some(2)));
        drop(moving);
        assert!(cat.assign_records(&[kept, left, arrived]).unwrap() > 0, "with none open, what is apart is apart");
    }

    /// A read takes seconds, and an action can end inside it: what was read is half way all the same.
    #[test]
    fn albums_read_half_way_let_nothing_leave_though_the_move_has_ended() {
        let cat = tracks(6);
        let (kept, second, _) = two_copies(&cat);
        let left = the_first(2, &second);
        let moving = cat.copies_moving();
        cat.reading_albums();
        drop(moving);
        assert_eq!(cat.assign_records(&[kept.clone(), left.clone()]).unwrap(), 0);
        cat.reading_albums();
        assert!(cat.assign_records(&[kept, left]).unwrap() > 0, "read with none open, what is apart is apart");
    }

    #[test]
    fn moves_and_replacements_made_by_cratarr_keep_track_ids() {
        let (a, b) = (music(), music());
        let cat = cratarr_catalogue::catalogue::testing::walked_and_read(vec![a.clone(), b.clone()]);
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let one = cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)/01 One.mp3").unwrap();
        // Adopt: the album moves from folder 1 to folder 0 under a new name.
        std::fs::rename(b.join("A - B (2020)"), a.join("A - B (2020) adopted")).unwrap();
        assert_eq!(cat.move_files(1, "A - B (2020)", 0, "A - B (2020) adopted").unwrap(), 2);
        cat.walk_all();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap(), (0, 0), "nothing new, nothing recognised: the rows moved");
        assert_eq!(cat.file_of(cratarr_domain::ids::TrackId::from_raw(one)), Some((0, "A - B (2020) adopted/01 One.mp3".to_string())));
        // Moved again, and a walk saw the files at their new place before the rows followed: the rows it made there
        // give way, and the track keeps its id.
        std::fs::rename(a.join("A - B (2020) adopted"), a.join("A - B (2020) kept")).unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        assert_eq!(cat.move_files(0, "A - B (2020) adopted", 0, "A - B (2020) kept").unwrap(), 2);
        assert_eq!(cat.file_of(cratarr_domain::ids::TrackId::from_raw(one)), Some((0, "A - B (2020) kept/01 One.mp3".to_string())));
        std::fs::rename(a.join("A - B (2020) kept"), a.join("A - B (2020) adopted")).unwrap();
        assert_eq!(cat.move_files(0, "A - B (2020) kept", 0, "A - B (2020) adopted").unwrap(), 2);
        // Replace: a new file takes the old one's id.
        std::fs::write(a.join("A - B (2020) adopted/01 One.flac"), b"flac now").unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        let (old, new) = ((0, "A - B (2020) adopted/01 One.mp3".to_string()), (0, "A - B (2020) adopted/01 One.flac".to_string()));
        let own = cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), &new.1);
        assert_eq!(cat.last_pass(), None, "no background pass in a test");
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[(old.clone(), None), (new.clone(), Some(one))])).unwrap();
        assert!(cat.last_pass().is_some(), "the library is told at once, not at its next check");
        assert_eq!(cat.file_of(cratarr_domain::ids::TrackId::from_raw(one)), Some(new.clone()));
        // Undo: each its own again.
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[(new.clone(), own), (old.clone(), Some(one))])).unwrap();
        assert_eq!(cat.file_of(cratarr_domain::ids::TrackId::from_raw(one)), Some(old));
        std::fs::remove_dir_all(&a).ok();
        std::fs::remove_dir_all(&b).ok();
    }
}
