//! The tests of app's methods on the user data, moved with them.

#[cfg(test)]
mod userdata_tests {
    use super::super::*;
    use cratarr_store::userdata::testing::key;
    use cratarr_listening::app::listening_data::testing::my_songs;
    use cratarr_store::userdata::Followed;
    use cratarr_store::userdata::UserData;
    use cratarr_index::index_data::IndexData;
    use cratarr_listening::app::listening_data::{UserDataAnnotations, UserDataPlays, UserDataLeftOut, UserDataImports, UserDataScrobbles};
    use crate::app::app_data::AppData;
    use cratarr_playing::app::playing_data::PlayingData;
    use cratarr_crates::app::crates_data::CratesData;
    use cratarr_discover::discover_data::DiscoverData;

    #[test]
    fn tracking_off_reads_no_plays_and_deleting_the_history_keeps_what_was_said() {
        let u = UserData::open(None).unwrap();
        assert!(u.tracking(&AccountId::from_raw("me")), "on unless set off");
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-1", "p1"), "al-1", &[], 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-2", "p2"), "al-1", &[], 200)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_starred(ud_tx, &AccountId::from_raw("me"), Kind::Song, &["tr-2".to_string()], true)).unwrap();
        assert_eq!(u.heard_since(&AccountId::from_raw("me"), 0).unwrap().len(), 2);
        u.file().write_blocking(|ud_tx| u.put_settings(ud_tx, &AccountId::from_raw("me"), 0, &serde_json::json!({ "tracking": false }))).unwrap().ok().unwrap();
        assert!(!u.tracking(&AccountId::from_raw("me")));
        assert!(u.heard_since(&AccountId::from_raw("me"), 0).unwrap().is_empty());
        assert!(u.used(&AccountId::from_raw("me"), Kind::Song).unwrap().values().all(|a| a.play_count == 0), "no counts read");
        assert_eq!(u.file().write_blocking(|ud_tx| u.forget_history(ud_tx, &AccountId::from_raw("me"))).unwrap(), 2);
        assert_eq!(my_songs(&u), ["tr-2".to_string()], "the favourite stays");
        let (version, _) = u.settings_of(&AccountId::from_raw("me")).unwrap();
        u.file().write_blocking(|ud_tx| u.put_settings(ud_tx, &AccountId::from_raw("me"), version, &serde_json::json!({ "tracking": true }))).unwrap().ok().unwrap();
        assert!(u.heard_since(&AccountId::from_raw("me"), 0).unwrap().is_empty(), "the history gone");
    }

    #[test]
    fn a_play_heard_while_following_is_logged_sent_and_counted_but_not_as_ones_own() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_scrobble_target(ud_tx, &AccountId::from_raw("me"), "listenbrainz", "me", "{}")).unwrap();
        let along = Heard { event: Some("f1".into()), followed: true, ..Heard::counted(500) };
        assert!(u.file().write_blocking(|ud_tx| u.record(ud_tx, &AccountId::from_raw("me"), ("tr-1", "pid1"), "al-1", &["ar-1".to_string()], &along)).unwrap());
        let log = u.heard_since(&AccountId::from_raw("me"), 0).unwrap();
        assert_eq!(log.iter().map(|l| (l.song.as_str(), l.counted, l.followed)).collect::<Vec<_>>(), [("tr-1", true, true)], "in the history");
        assert_eq!(u.due_scrobbles(i64::MAX, 10).unwrap().len(), 1, "scrobbled");
        assert_eq!(u.play_stats(&AccountId::from_raw("me"), &["tr-1".to_string()]).unwrap().get("tr-1"), Some(&(1, Some(500))), "counted on the song");
        let counts = |kind, item: &str| {
            let a = u.get(&AccountId::from_raw("me"), kind, &[item.to_string()]).unwrap().remove(item).unwrap_or_default();
            (a.play_count, a.play_date, a.own_count, a.own_date)
        };
        for (kind, item) in [(Kind::Song, "tr-1"), (Kind::Album, "al-1"), (Kind::Artist, "ar-1")] {
            assert_eq!(counts(kind, item), (1, Some(500), 0, None), "{item}: in the play count, not one's own");
        }
        assert!(u.own_song_plays(&AccountId::from_raw("me")).unwrap().is_empty(), "nothing played as one's own");
        // One's own play adds to both; the followed one stays out of the own count and its date.
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-1", "pid1"), "al-1", &["ar-1".to_string()], 400)).unwrap();
        assert_eq!(counts(Kind::Song, "tr-1"), (2, Some(500), 1, Some(400)));
        assert_eq!(counts(Kind::Artist, "ar-1"), (2, Some(500), 1, Some(400)));
        assert_eq!(u.own_song_plays(&AccountId::from_raw("me")).unwrap().get("tr-1"), Some(&(1, Some(400))));
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-2", "pid2"), "al-1", &[], 600)).unwrap();
        assert!(!u.heard_since(&AccountId::from_raw("me"), 0).unwrap()[2].followed);
        assert_eq!(counts(Kind::Song, "tr-2"), (1, Some(600), 1, Some(600)), "one's own: both");
        assert_eq!(u.file().write_blocking(|ud_tx| u.forget_history(ud_tx, &AccountId::from_raw("me"))).unwrap(), 3);
        assert!(u.get(&AccountId::from_raw("me"), Kind::Song, &["tr-1".into()]).unwrap().is_empty(), "both counts gone with the history");
    }

    #[test]
    fn data_follows_a_song_to_its_new_id() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-1", "pid1"), "al-x", &[], 100)).unwrap();
        assert_eq!(u.file().write_blocking(|ud_tx| u.follow_pids(ud_tx, &[("pid1".into(), "tr-9".into())], &Default::default())).unwrap(), Followed { moved: 1, apart: 0 });
        assert_eq!(u.get(&AccountId::from_raw("me"), Kind::Song, &["tr-9".into()]).unwrap()["tr-9"].play_count, 1);
    }

    /// Changed by design (COU.9, T-COU-18): a key two songs have moves no row to either, counted; before, to the first song.
    #[test]
    fn a_key_two_songs_have_moves_nothing_and_is_counted() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-1", "pid1"), "al-x", &[], 100)).unwrap();
        let both = [("pid1".to_string(), "tr-5".to_string()), ("pid1".to_string(), "tr-8".to_string())];
        let followed = u.file().write_blocking(|ud_tx| u.follow_pids(ud_tx, &both, &Default::default())).unwrap();
        assert_eq!(followed.moved, 0, "moved to neither");
        assert!(followed.apart > 0, "counted");
        assert_eq!(u.get(&AccountId::from_raw("me"), Kind::Song, &["tr-1".into()]).unwrap()["tr-1"].play_count, 1, "left where it was");
        assert!(!u.get(&AccountId::from_raw("me"), Kind::Song, &["tr-5".into(), "tr-8".into()]).unwrap().values().any(|a| a.play_count > 0));
    }

    /// COU.9 with 0101's fold: where the new id already has rows of its own, the old id's fold into them by each table's rule,
    /// and none stays on the old id.
    #[test]
    fn rows_following_a_song_to_a_new_id_with_its_own_fold_into_them() {
        let u = UserData::open(None).unwrap();
        let me = AccountId::from_raw("me");
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &me, ("tr-1", "p"), "al-x", &[], 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &me, ("tr-1", "p"), "al-x", &[], 200)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_starred(ud_tx, &me, Kind::Song, &["tr-1".into()], true)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_bookmark(ud_tx, &me, "tr-1", Some("p"), 5_000, "", None)).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &me, ("tr-9", "p"), "al-x", &[], 300)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_bookmark(ud_tx, &me, "tr-9", Some("p"), 9_000, "", None)).unwrap();
        u.file().write_blocking(|ud_tx| u.follow_pids(ud_tx, &[("p".into(), "tr-9".into())], &std::collections::HashSet::from(["tr-9".to_string()]))).unwrap();
        let a = u.get(&me, Kind::Song, &["tr-1".into(), "tr-9".into()]).unwrap();
        assert!(!a.contains_key("tr-1"), "no annotation left on the old id: {a:?}");
        assert_eq!((a["tr-9"].play_count, a["tr-9"].play_date, a["tr-9"].starred_at.is_some()), (3, Some(300), true), "plays added up, the later date, the star kept");
        let marks: Vec<String> = u.bookmarks(&me).unwrap().into_iter().map(|b| b.item).collect();
        assert_eq!(marks, ["tr-9"], "one bookmark, on the new id");
    }

    #[test]
    fn imported_plays_add_to_the_song_its_album_and_artists_and_are_remembered() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-1", "p"), "al-x", &["ar-a".into()], 500)).unwrap();
        let change = ImportChange {
            kind: Kind::Song,
            item: "tr-1".into(),
            pid: Some("p".into()),
            add_plays: 7,
            played: Some(100),
            album: Some("al-x".into()),
            artists: vec!["ar-a".into()],
            star: Some((true, Some(5))),
            rating: Some(4),
            now: Imported { server_item: Some("s1".into()), plays: 7, played: Some(100), starred: true, rating: 4 },
        };
        u.file().write_blocking(|ud_tx| u.apply_import(ud_tx, key(), &[change.clone()])).unwrap();
        let a = &u.get(&AccountId::from_raw("me"), Kind::Song, &["tr-1".into()]).unwrap()["tr-1"];
        assert_eq!((a.play_count, a.play_date, a.starred_at, a.rating), (8, Some(500), Some(5), 4), "added to Cratarr's own play");
        assert_eq!((a.own_count, a.own_date), (8, Some(500)), "imported plays are one's own");
        assert_eq!(u.get(&AccountId::from_raw("me"), Kind::Album, &["al-x".into()]).unwrap()["al-x"].play_count, 8);
        let artist = &u.get(&AccountId::from_raw("me"), Kind::Artist, &["ar-a".into()]).unwrap()["ar-a"];
        assert_eq!((artist.play_count, artist.own_count), (8, 8));
        assert_eq!(u.imported(key(), Kind::Song, &["tr-1".into(), "tr-2".into()]).unwrap(), [("tr-1".to_string(), change.now.clone())].into());
        assert_eq!(u.imported_starred(key(), Kind::Song).unwrap(), vec![("tr-1".to_string(), change.now.clone())]);
        let other = ImportKey { account: &AccountId::from_raw("you"), ..key() };
        assert!(u.imported(other, Kind::Song, &["tr-1".into()]).unwrap().is_empty(), "per Cratarr account");
        // Unstarring takes the star and its time away; a later star gets the time given.
        let off = ImportChange { star: Some((false, None)), add_plays: 0, played: None, rating: None, ..change.clone() };
        u.file().write_blocking(|ud_tx| u.apply_import(ud_tx, key(), &[off])).unwrap();
        assert_eq!(u.get(&AccountId::from_raw("me"), Kind::Song, &["tr-1".into()]).unwrap()["tr-1"].starred_at, None);
        // The record follows the song to a new id with its annotation.
        u.file().write_blocking(|ud_tx| u.follow_pids(ud_tx, &[("p".into(), "tr-9".into())], &Default::default())).unwrap();
        assert!(u.imported(key(), Kind::Song, &["tr-9".into()]).unwrap().contains_key("tr-9"));
        assert_eq!(u.get(&AccountId::from_raw("me"), Kind::Song, &["tr-9".into()]).unwrap()["tr-9"].play_count, 8);
    }

    #[test]
    fn an_artist_excluded_everywhere_is_kept_once_per_account_apart_from_discovers_no() {
        // Decision 0083.
        let u = UserData::open(None).unwrap();
        assert!(u.file().write_blocking(|ud_tx| u.exclude_artist(ud_tx, &AccountId::from_raw("me"), "air", "Air")).unwrap(), "new");
        assert!(!u.file().write_blocking(|ud_tx| u.exclude_artist(ud_tx, &AccountId::from_raw("me"), "air", "AIR")).unwrap(), "once");
        let listed = u.excluded_artist_list(&AccountId::from_raw("me")).unwrap();
        assert_eq!(listed.iter().map(|a| (a.key.as_str(), a.name.as_str())).collect::<Vec<_>>(), [("air", "AIR")], "the name last said");
        assert!(u.excluded_artists(&AccountId::from_raw("you")).unwrap().is_empty(), "each account its own");
        // Discover's Not interested in an artist stays Discover's, and the everywhere list is not Discover's.
        u.file().write_blocking(|ud_tx| u.answer_discover(ud_tx, &AccountId::from_raw("me"), "artist:bonobo", "bonobo", "artist")).unwrap();
        assert_eq!(u.excluded_artists(&AccountId::from_raw("me")).unwrap().into_iter().collect::<Vec<_>>(), ["air"]);
        assert_eq!(u.discover_answered(&AccountId::from_raw("me")).unwrap().1.into_iter().collect::<Vec<_>>(), ["bonobo"]);
        assert_eq!(u.discover_exclusions(&AccountId::from_raw("me")).unwrap().len(), 1);
        assert!(u.file().write_blocking(|ud_tx| u.include_artist(ud_tx, &AccountId::from_raw("me"), "air")).unwrap(), "taken back");
        assert!(!u.file().write_blocking(|ud_tx| u.include_artist(ud_tx, &AccountId::from_raw("me"), "air")).unwrap(), "gone already");
        assert!(u.excluded_artists(&AccountId::from_raw("me")).unwrap().is_empty());
        assert_eq!(u.discover_answered(&AccountId::from_raw("me")).unwrap().1.len(), 1, "Discover's untouched");
    }

    #[test]
    fn bookmarks_are_kept_per_song_and_follow_it() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_bookmark(ud_tx, &AccountId::from_raw("me"), "tr-1", Some("p1"), 135_000, "", Some(&AccountId::from_raw("Symfonium")))).unwrap();
        u.file().write_blocking(|ud_tx| u.set_bookmark(ud_tx, &AccountId::from_raw("me"), "tr-1", None, 140_000, "chorus", None)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_bookmark(ud_tx, &AccountId::from_raw("you"), "tr-2", Some("p2"), 5, "", None)).unwrap();
        let mine = u.bookmarks(&AccountId::from_raw("me")).unwrap();
        assert_eq!(mine.len(), 1, "one per song: the second replaced the first");
        assert_eq!((mine[0].position_ms, mine[0].comment.as_str()), (140_000, "chorus"));
        u.file().write_blocking(|ud_tx| u.follow_pids(ud_tx, &[("p1".into(), "tr-9".into())], &Default::default())).unwrap();
        assert_eq!(u.bookmarks(&AccountId::from_raw("me")).unwrap()[0].item, "tr-9", "kept its persistent id through the update");
        u.file().write_blocking(|ud_tx| u.delete_bookmark(ud_tx, &AccountId::from_raw("me"), "tr-9")).unwrap();
        assert!(u.bookmarks(&AccountId::from_raw("me")).unwrap().is_empty());
        assert_eq!(u.bookmarks(&AccountId::from_raw("you")).unwrap().len(), 1);
    }
}

#[cfg(test)]
mod offline_tests {
    use super::super::*;
    use cratarr_index::change_log::RECORDS_MOST;
    use cratarr_index::index_data::testing::changes;
    use cratarr_store::userdata::offline::testing::key;
    use cratarr_store::userdata::offline::KEEP_SECS;
    use cratarr_store::userdata::offline::now;
    use cratarr_listening::app::listening_data::UserDataPlays;
    use crate::app::app_data::AppData;
    use cratarr_playlists::app::playlists_data::PlaylistsData;
    use cratarr_base::app::base_data::BaseData;

    #[test]
    fn plays_counted_are_kept_and_forgotten_after_thirty_days() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.add_plays_seen(ud_tx, &[("p1".into(), 1_000), ("p2".into(), 1_000 + KEEP_SECS)])).unwrap();
        u.file().write_blocking(|ud_tx| u.add_plays_seen(ud_tx, &[("p1".into(), 5_000)])).unwrap();
        let ids = ["p1".to_string(), "p2".to_string(), "p3".to_string()];
        assert_eq!(u.plays_seen(&ids).unwrap(), ["p1".to_string(), "p2".to_string()].into());
        assert_eq!(u.file().write_blocking(|ud_tx| u.forget_old_offline(ud_tx, 1_001 + KEEP_SECS)).unwrap(), 1, "p1 came first, at 1000: it goes");
        assert_eq!(u.plays_seen(&ids).unwrap(), ["p2".to_string()].into());
    }

    #[test]
    fn the_change_log_is_pruned_by_age_and_a_rev_from_before_it_reads_everything_again() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.excluded_changed(ud_tx, &AccountId::from_raw("me"), "tracks")).unwrap(); // 1
        u.file().write_blocking(|ud_tx| u.excluded_changed(ud_tx, &AccountId::from_raw("me"), "artists")).unwrap(); // 2
        // Thirty days and a minute on, both are past their time.
        let later = now() + KEEP_SECS + 60;
        assert!(u.file().write_blocking(|ud_tx| u.forget_old_offline(ud_tx, later)).unwrap() >= 2);
        assert_eq!(u.changes_since(Some(1), &AccountId::from_raw("me"), "", &ChangeKind::ALL, 10).unwrap(), Since::Reset { rev: 2 });
        assert_eq!(changes(u.changes_since(Some(2), &AccountId::from_raw("me"), "", &ChangeKind::ALL, 10).unwrap()), (2, Vec::new(), false));
        // The counter goes on, never handing out a rev again.
        u.file().write_blocking(|ud_tx| u.excluded_changed(ud_tx, &AccountId::from_raw("me"), "tracks")).unwrap();
        assert_eq!(changes(u.changes_since(Some(2), &AccountId::from_raw("me"), "", &ChangeKind::ALL, 10).unwrap()).1[0].0, 3);
    }

    /// LV12 (kind 4): a burst of records keeps the log and the devices whole. Red first: pruned with the rest, past `LOG_MOST`
    /// record rows took the app's playlist rows and raised the one floor, and the app read everything again.
    #[test]
    fn a_burst_of_records_resets_no_device() {
        let u = UserData::open(None).unwrap();
        let app_kinds = ChangeKind::ALL;
        let mine = u.file().write_blocking(|ud_tx| u.create_playlist(ud_tx, &AccountId::from_raw(""), "Evening", &[], &Default::default())).unwrap().unwrap();
        u.file().write_blocking(|ud_tx| u.playlist_changed(ud_tx, &key(&mine), Op::Changed, false)).unwrap(); // 1
        u.file().write_blocking(|ud_tx| u.excluded_changed(ud_tx, &AccountId::from_raw("me"), "tracks")).unwrap(); // 2
        let read_at = 2;
        // The fold and a record pass touch 11,000 records twice, then a library's worth more past the records' cap.
        let burst = |from: i64, to: i64| -> Vec<(String, Op, Option<String>)> { (from..to).map(|n| (format!("al-{n}"), Op::Changed, None)).collect() };
        u.file().write_blocking(|ud_tx| cratarr_index::change_log::log_for_everyone(ud_tx, ChangeKind::Record, &burst(0, 11_000))).unwrap();
        u.file().write_blocking(|ud_tx| cratarr_index::change_log::log_for_everyone(ud_tx, ChangeKind::Record, &burst(0, 11_000))).unwrap();
        let rows: i64 = u.db().query_row("SELECT count(*) FROM change_log WHERE kind = 'record'", [], |r| r.get(0)).unwrap();
        assert_eq!(rows, 11_000, "one row a record, its latest");
        u.file().write_blocking(|ud_tx| cratarr_index::change_log::log_for_everyone(ud_tx, ChangeKind::Record, &burst(11_000, 11_000 + RECORDS_MOST))).unwrap();
        u.file().write_blocking(|ud_tx| u.forget_old_offline(ud_tx, now())).unwrap();
        // The app reading 0087's kinds from where it was: no reset, its rows all there.
        let (_, got, _) = changes(u.changes_since(Some(read_at), &AccountId::from_raw("me"), "", &app_kinds, 10).unwrap());
        assert!(got.is_empty(), "nothing of its kinds since: {got:?}");
        let (_, got, _) = changes(u.changes_since(Some(0), &AccountId::from_raw("me"), "", &app_kinds, 10).unwrap());
        assert_eq!(got.iter().map(|c| c.0).collect::<Vec<_>>(), [1, 2], "no row of another kind pruned by the burst");
        // Records asked for from before what they kept: read again.
        assert!(matches!(u.changes_since(Some(read_at), &AccountId::from_raw("me"), "", &[ChangeKind::Record], 10).unwrap(), Since::Reset { .. }));
        let left: i64 = u.db().query_row("SELECT count(*) FROM change_log WHERE kind = 'record'", [], |r| r.get(0)).unwrap();
        assert_eq!(left, RECORDS_MOST, "the records' rows kept to their cap");
    }
}

#[cfg(test)]
mod preferences_tests {
    use serde_json::json;

    use super::super::*;
    use cratarr_index::index_data::IndexData;
    use crate::app::app_data::AppData;

    /// A device's copy of a filter holds the old ids and an older time. The latest change wins, so the move is dated now, or
    /// the copy wins and the old ids come back; one that holds nothing to move keeps its time.
    #[test]
    fn a_filter_that_moved_is_the_latest_change() {
        let u = UserData::open(None).unwrap();
        let album = |id: &str| json!({ "albums": { "on": [], "conditions": [{ "axis": "album", "not": false, "value": { "kind": "any_of", "values": [id] } }] } });
        u.file().write_blocking(|ud_tx| u.set_preference(ud_tx, &AccountId::from_raw("ann"), "filters", &album("al-old"), 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_preference(ud_tx, &AccountId::from_raw("bob"), "filters", &album("al-5"), 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_preference(ud_tx, &AccountId::from_raw("ann"), "pinned", &json!(["al-old"]), 100)).unwrap();
        let moved = cratarr_store::moved::Moved { ids: [("al-old".to_string(), "al-7".to_string())].into(), ..Default::default() };
        let report = u.file().write_blocking(|ud_tx| u.move_filters(ud_tx, &moved)).unwrap();
        let kept = |who: &str, key: &str| u.preferences(&AccountId::from_raw(who) /* I2: store next */).unwrap().remove(key).unwrap();
        assert_eq!(kept("ann", "filters").value, album("al-7"));
        assert!(kept("ann", "filters").changed > 100);
        assert_eq!(kept("bob", "filters").changed, 100, "nothing moved, nothing changed");
        assert_eq!(kept("ann", "pinned").value, json!(["al-old"]), "another preference is no filter");
        assert_eq!(u.file().write_blocking(|ud_tx| u.set_preference(ud_tx, &AccountId::from_raw("ann"), "filters", &album("al-old"), 200)).unwrap().value, album("al-7"), "the device's copy loses");
        let t = report.table_named("preference: filters").unwrap();
        assert_eq!((t.before, t.moved), (2, 1));
    }
}
