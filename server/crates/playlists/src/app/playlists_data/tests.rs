//! The tests of playlists's methods on the user data, moved with them.

#[cfg(test)]
mod offline_tests {
    use super::super::*;
    use cratarr_index::change_log::item_id;
    use cratarr_index::index_data::testing::changes;
    use cratarr_store::userdata::offline::testing::key;
    use cratarr_base::app::base_data::BaseData;
    use cratarr_index::index_data::IndexData;
    use crate::app::playlists_data::PlaylistsData;

    #[test]
    fn the_change_log_gives_each_account_its_own_changes_and_the_playlists_it_sees() {
        let u = UserData::open(None).unwrap();
        let all = ChangeKind::ALL;
        assert_eq!(u.changes_since(None, &AccountId::from_raw("me"), "", &all, 10).unwrap(), Since::Reset { rev: 0 }, "asked without a rev: read everything");
        let fav = item_id("track", "cratarr", "tr-1");
        u.file().write_blocking(|ud_tx| u.mark_changed(ud_tx, &AccountId::from_raw("me"), ChangeKind::Favourite, &fav, Op::Changed, 100)).unwrap(); // 1
        u.file().write_blocking(|ud_tx| u.mark_changed(ud_tx, &AccountId::from_raw("you"), ChangeKind::Favourite, &fav, Op::Changed, 100)).unwrap(); // 2
        let evening = u.file().write_blocking(|ud_tx| u.create_playlist(ud_tx, &AccountId::from_raw(""), "Evening", &[], &Default::default())).unwrap().unwrap();
        let morning = u.file().write_blocking(|ud_tx| u.create_playlist(ud_tx, &AccountId::from_raw("you"), "Morning", &[], &Default::default())).unwrap().unwrap();
        u.file().write_blocking(|ud_tx| u.playlist_changed(ud_tx, &key(&evening), Op::Changed, false)).unwrap(); // 3: the first administrator's
        u.file().write_blocking(|ud_tx| u.playlist_changed(ud_tx, &key(&morning), Op::Changed, false)).unwrap(); // 4
        u.file().write_blocking(|ud_tx| u.excluded_changed(ud_tx, &AccountId::from_raw("me"), "tracks")).unwrap(); // 5
        let (rev, got, more) = changes(u.changes_since(Some(0), &AccountId::from_raw("me"), "", &all, 10).unwrap());
        assert_eq!(rev, 5);
        assert!(!more);
        assert_eq!(
            got,
            vec![(1, "favourite", fav.clone(), "changed"), (3, "playlist", evening.clone(), "changed"), (5, "excluded", "tracks".into(), "changed")]
        );
        // Shared, another's playlist is seen; its sharing taken back is seen too, once.
        u.file().write_blocking(|ud_tx| u.set_playlist_shared(ud_tx, &key(&morning), true)).unwrap(); // 6
        let (_, got, _) = changes(u.changes_since(Some(5), &AccountId::from_raw("me"), "", &all, 10).unwrap());
        assert_eq!(got, vec![(6, "playlist", morning.clone(), "changed")]);
        // Only the latest change of an item is kept: unstarred, the star's row goes.
        u.file().write_blocking(|ud_tx| u.mark_changed(ud_tx, &AccountId::from_raw("me"), ChangeKind::Favourite, &fav, Op::Deleted, 200)).unwrap(); // 7
        let (rev, got, _) = changes(u.changes_since(Some(0), &AccountId::from_raw("me"), "", &[ChangeKind::Favourite], 10).unwrap());
        assert_eq!((rev, got), (7, vec![(7, "favourite", fav.clone(), "deleted")]));
        // At most `most` at once; the rest from the last one's rev.
        let (rev, got, more) = changes(u.changes_since(Some(0), &AccountId::from_raw("me"), "", &all, 2).unwrap());
        assert_eq!((rev, got.len(), more), (5, 2, true));
        let (rev, got, more) = changes(u.changes_since(Some(rev), &AccountId::from_raw("me"), "", &all, 2).unwrap());
        assert_eq!((rev, got.iter().map(|c| c.0).collect::<Vec<_>>(), more), (7, vec![6, 7], false));
        // From ahead of the counter: read everything again.
        assert_eq!(u.changes_since(Some(99), &AccountId::from_raw("me"), "", &all, 10).unwrap(), Since::Reset { rev: 7 });
    }

    #[test]
    fn a_shared_playlist_gone_from_sight_is_deleted_for_each_other_account_alone() {
        let u = UserData::open(None).unwrap();
        let all = ChangeKind::ALL;
        let morning = u.file().write_blocking(|ud_tx| u.create_playlist(ud_tx, &AccountId::from_raw("you"), "Morning", &[], &Default::default())).unwrap().unwrap();
        u.file().write_blocking(|ud_tx| u.set_playlist_shared(ud_tx, &key(&morning), true)).unwrap(); // 1
        // Unshared: its owner sees it changed; "me" and "them" each see it deleted, under its own row.
        assert!(u.file().write_blocking(|ud_tx| u.set_playlist_shared(ud_tx, &key(&morning), false)).unwrap()); // 2: the owner's
        u.file().write_blocking(|ud_tx| u.playlist_gone_for(ud_tx, &key(&morning), Some(&AccountId::from_raw("you")), &["me".to_string(), "them".to_string()])).unwrap(); // 3, 4
        let (_, got, _) = changes(u.changes_since(Some(0), &AccountId::from_raw("me"), "", &all, 10).unwrap());
        assert_eq!(got, vec![(3, "playlist", morning.clone(), "deleted")]);
        let (_, got, _) = changes(u.changes_since(Some(0), &AccountId::from_raw("you"), "you", &all, 10).unwrap());
        assert_eq!(got, vec![(2, "playlist", morning.clone(), "changed")]);
        // Edited since, unshared: the others' deletes stay.
        u.file().write_blocking(|ud_tx| u.playlist_changed(ud_tx, &key(&morning), Op::Changed, false)).unwrap(); // 5
        let (_, got, _) = changes(u.changes_since(Some(0), &AccountId::from_raw("them"), "them", &all, 10).unwrap());
        assert_eq!(got, vec![(4, "playlist", morning.clone(), "deleted")]);
        assert!(!u.file().write_blocking(|ud_tx| u.set_playlist_shared(ud_tx, &key(&morning), false)).unwrap(), "not shared: nothing to stop");
    }

    /// The change log never reads the playlists' table (OWN-1: the playlists sit above it): the owner its caller read is the
    /// one its going is logged under, the playlist's row gone or not.
    #[test]
    fn a_playlists_going_is_logged_under_the_owner_its_caller_read() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.playlist_gone_for(ud_tx, &key("purged-1"), Some(&AccountId::from_raw("you")), &["me".to_string()])).unwrap();
        let under: String = u.reader().unwrap().query_row("SELECT account FROM change_log WHERE item = 'purged-1'", [], |r| r.get(0)).unwrap();
        assert_eq!(under, "you");
    }

    #[test]
    fn a_refused_operation_is_kept_with_why() {
        let u = UserData::open(None).unwrap();
        let ops = [("op-1".to_string(), None), ("op-2".to_string(), Some("not found".to_string()))];
        u.file().write_blocking(|ud_tx| u.create_playlist(ud_tx, &AccountId::from_raw(""), "Evening", &[], &Default::default())).unwrap();
        u.file().write_blocking(|ud_tx| u.write_playlist_entries(ud_tx, &AccountId::from_raw(""), "Evening", &[], &cratarr_domain::playlist_ops::Entries::default(), &AccountId::from_raw("me"), &ops, &Default::default())).unwrap();
        let got = u.ops_applied(&AccountId::from_raw("me"), &["op-1".into(), "op-2".into(), "op-3".into()]).unwrap();
        assert_eq!(got, [("op-1".to_string(), None), ("op-2".to_string(), Some("not found".to_string()))].into());
        assert!(u.ops_applied(&AccountId::from_raw("you"), &["op-1".to_string()]).unwrap().is_empty(), "per account");
    }

    /// LV9's server half (DC1-F): records are a kind the log answers, to every account, by name only; a merged one names where it
    /// went. 0087's kinds answer as before (LV13).
    #[test]
    fn records_are_a_kind_the_log_answers() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.excluded_changed(ud_tx, &AccountId::from_raw("me"), "tracks")).unwrap(); // 1
        let rev = u.file().write_blocking(|ud_tx| cratarr_index::change_log::log_for_everyone(ud_tx, ChangeKind::Record, &[("al-42".into(), Op::Changed, None), ("al-21".into(), Op::Deleted, Some("al-20".into()))])).unwrap();
        assert_eq!(rev, 3);
        assert_eq!(ChangeKind::of("record"), Some(ChangeKind::Record));
        assert!(!ChangeKind::ALL.contains(&ChangeKind::Record), "asked by name alone");
        for user in ["me", "you"] {
            let (_, got, _) = changes(u.changes_since(Some(0), &AccountId::from_raw(user) /* I2: store next */, "", &[ChangeKind::Record], 10).unwrap());
            assert_eq!(got, vec![(2, "record", "al-42".to_string(), "changed"), (3, "record", "al-21".to_string(), "deleted")], "{user}");
        }
        let Since::Changes { changes: merged, .. } = u.changes_since(Some(2), &AccountId::from_raw("me"), "", &[ChangeKind::Record], 10).unwrap() else { panic!("a reset") };
        assert_eq!(merged[0].into.as_deref(), Some("al-20"));
        let (_, got, _) = changes(u.changes_since(Some(0), &AccountId::from_raw("me"), "", &ChangeKind::ALL, 10).unwrap());
        assert_eq!(got, vec![(1, "excluded", "tracks".to_string(), "changed")], "0087's kinds as before");
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod playlists_testing {
    use super::super::*;

    /// Lines that name no track.
    pub fn none() -> playlists::Tracks {
        playlists::Tracks::new()
    }
}

#[cfg(test)]
mod playlists_tests {
    use super::super::*;
    use super::playlists_testing::none;
    use cratarr_store::userdata::playlists::testing::v;
    use cratarr_domain::userdata::playlists::is_id;
    use crate::app::playlists_data::PlaylistsData;

    #[test]
    fn an_entry_is_its_track_kept_when_its_file_goes_and_led_to_where_it_is_now() {
        let u = UserData::open(None).unwrap();
        let tracks: playlists::Tracks = [("A/1.mp3".to_string(), Some("tr-1".to_string()))].into();
        u.file().write_blocking(|ud_tx| u.create_playlist(ud_tx, &AccountId::from_raw(""), "Evening", &v(&["A/1.mp3", "B/2.mp3"]), &tracks)).unwrap();
        let tracked = |u: &UserData| u.tracked_entries(&AccountId::from_raw("")).unwrap().into_iter().map(|(n, _, l, t)| (n, l, t)).collect::<Vec<_>>();
        assert_eq!(tracked(&u), [("Evening".to_string(), "A/1.mp3".to_string(), "tr-1".to_string())], "a line with no track's file is none's");
        // Its file gone (its line names no track now): still that track's.
        u.file().write_blocking(|ud_tx| u.write_playlist(ud_tx, &AccountId::from_raw(""), "Evening", None, &v(&["A/1.mp3", "B/2.mp3", "C/3.mp3"]), &none())).unwrap();
        let kept = u.tracked_entries(&AccountId::from_raw("")).unwrap();
        assert_eq!(kept.len(), 1, "it keeps its track");
        // Its track's file found elsewhere: the entry leads there, its playlist changed once.
        let changed = u.file().write_blocking(|ud_tx| u.relink_playlists(ud_tx, &AccountId::from_raw(""), &[("Evening".into(), kept[0].1.clone(), "A2/1.mp3".into())])).unwrap();
        assert_eq!(changed, [("Evening".to_string(), v(&["A2/1.mp3", "B/2.mp3", "C/3.mp3"]))]);
        assert_eq!(tracked(&u)[0].1, "A2/1.mp3");
    }

    #[test]
    fn a_write_keeps_each_entrys_id_and_date_and_is_logged() {
        let u = UserData::open(None).unwrap();
        let id = u.file().write_blocking(|ud_tx| u.create_playlist(ud_tx, &AccountId::from_raw(""), "Evening", &v(&["a", "b"]), &none())).unwrap().unwrap();
        assert!(is_id(&id), "{id}");
        assert!(u.file().write_blocking(|ud_tx| u.create_playlist(ud_tx, &AccountId::from_raw(""), "evening", &[], &none())).unwrap().is_none(), "one name per owner, whatever the case");
        assert!(u.file().write_blocking(|ud_tx| u.create_playlist(ud_tx, &AccountId::from_raw("ann"), "Evening", &[], &none())).unwrap().is_some(), "another's is another");
        let (first, dates) = u.playlist_entries(&AccountId::from_raw(""), "Evening").unwrap().unwrap();
        assert_eq!((first.lines(), dates.iter().all(Option::is_some)), (v(&["a", "b"]), true));
        // b first, a gone, c new: b keeps its id and its date.
        assert_eq!(u.file().write_blocking(|ud_tx| u.write_playlist(ud_tx, &AccountId::from_raw(""), "Evening", Some(&v(&["a", "b"])), &v(&["b", "c"]), &none())).unwrap(), playlists::Written::Done { before: v(&["a", "b"]) });
        let (again, _) = u.playlist_entries(&AccountId::from_raw(""), "Evening").unwrap().unwrap();
        assert_eq!(again.live[0].id, first.live[1].id);
        assert!(again.gone.contains_key(&first.live[0].id), "a is remembered as removed");
        assert_eq!(u.file().write_blocking(|ud_tx| u.write_playlist(ud_tx, &AccountId::from_raw(""), "Evening", Some(&v(&["a"])), &[], &none())).unwrap(), playlists::Written::Stale, "not over an edit it has not seen");
        assert_eq!(u.file().write_blocking(|ud_tx| u.write_playlist(ud_tx, &AccountId::from_raw(""), "Morning", None, &[], &none())).unwrap(), playlists::Written::Unknown);
        let logged: i64 = u.db().query_row("SELECT count(*) FROM change_log WHERE item = ?1 AND account = ''", [&id], |r| r.get(0)).unwrap();
        assert_eq!(logged, 1, "its change logged by its id, once, under its owner");
    }

    #[test]
    fn renamed_deleted_and_brought_back_it_keeps_its_id_and_entries() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.create_playlist(ud_tx, &AccountId::from_raw(""), "Evening", &v(&["a"]), &none())).unwrap();
        u.file().write_blocking(|ud_tx| u.create_playlist(ud_tx, &AccountId::from_raw(""), "Morning", &[], &none())).unwrap();
        let id = u.playlist(&AccountId::from_raw(""), "Evening").unwrap().unwrap().0.id;
        let key = PlaylistKey::Id(PlaylistId::from_raw(id.clone()));
        assert_eq!(u.file().write_blocking(|ud_tx| u.rename_playlist(ud_tx, &AccountId::from_raw(""), "Evening", "MORNING")).unwrap(), playlists::Named::Taken);
        assert_eq!(u.file().write_blocking(|ud_tx| u.rename_playlist(ud_tx, &AccountId::from_raw(""), "Evening", "EVENING")).unwrap(), playlists::Named::Done(v(&["a"])), "its own name in other capitals");
        assert_eq!(u.playlist(&AccountId::from_raw(""), "EVENING").unwrap().unwrap().0.id, id);
        assert!(u.file().write_blocking(|ud_tx| u.set_playlist_shared(ud_tx, &key, true)).unwrap());
        assert_eq!(u.shared_playlists().unwrap(), [id.clone()].into());
        assert_eq!(u.file().write_blocking(|ud_tx| u.delete_playlist(ud_tx, &AccountId::from_raw(""), "EVENING")).unwrap(), Some((v(&["a"]), true)));
        assert!(u.is_playlist_shared(&key).unwrap(), "it went shared");
        let left = (u.playlist(&AccountId::from_raw(""), "EVENING").unwrap(), u.playlist_by_id(&PlaylistId::from_raw(id.clone())).unwrap());
        assert!(matches!(left, (None, None)), "set aside: found by neither its name nor its id");
        assert_eq!(u.playlist_id(&AccountId::from_raw(""), "EVENING").unwrap(), Some(PlaylistId::from_raw(id.clone())), "the one set aside");
        u.file().write_blocking(|ud_tx| u.create_playlist(ud_tx, &AccountId::from_raw(""), "EVENING", &[], &none())).unwrap();
        assert_eq!(u.file().write_blocking(|ud_tx| u.restore_playlist_id(ud_tx, &AccountId::from_raw(""), &PlaylistId::from_raw(id.clone()))).unwrap(), ("EVENING".to_string(), playlists::Named::Taken), "another has the name: none brought back over it");
        u.file().write_blocking(|ud_tx| u.delete_playlist(ud_tx, &AccountId::from_raw(""), "EVENING")).unwrap();
        assert_eq!(u.file().write_blocking(|ud_tx| u.restore_playlist_id(ud_tx, &AccountId::from_raw(""), &PlaylistId::from_raw(id.clone()))).unwrap(), ("EVENING".to_string(), playlists::Named::Done(v(&["a"]))));
        assert_eq!(u.playlist(&AccountId::from_raw(""), "EVENING").unwrap().unwrap().0.id, id, "the same playlist back");
        // There again, so not set aside; and one no playlist was ever set aside by.
        let again = [id.as_str(), "pl-never"].map(|i| u.file().write_blocking(|ud_tx| u.restore_playlist_id(ud_tx, &AccountId::from_raw(""), &PlaylistId::from_raw(i))).unwrap().1);
        assert_eq!(again, [playlists::Named::Unknown, playlists::Named::Unknown], "neither is set aside");
    }
}

#[cfg(test)]
mod import_tests {
    use super::super::*;
    use super::super::testing::none;
    use cratarr_store::userdata::playlists::testing::v;
    use crate::app::playlists_data::PlaylistsData;
    use cratarr_base::app::base_data::BaseData;
    use cratarr_index::index_data::testing::changes;

    /// The files can come in once a device has read the log (the Music folder named later): each playlist is then a change
    /// like any other, by its id, so the device reads what came, and what was logged before stays.
    #[test]
    fn a_playlist_brought_in_is_told_as_any_change() {
        let u = UserData::open(None).unwrap();
        let ann = AccountId::from_raw("ann");
        u.file().write_blocking(|ud_tx| log(ud_tx, &ann, ChangeKind::Excluded, "tracks", Op::Changed, false)).unwrap(); // 1
        let found = [("Evening", 50), ("Night", 60)].map(|(name, at)| ("ann".to_string(), name.to_string(), v(&["A/1.mp3"]), at));
        assert_eq!(u.file().write_blocking(|ud_tx| u.import_playlists(ud_tx, &found, &none())).unwrap(), 2);
        let ids = ["Evening", "Night"].map(|name| u.playlist(&ann, name).unwrap().unwrap().0.id);
        let since = u.changes_since(Some(1), &ann, "ann", &ChangeKind::ALL, 10).unwrap();
        assert!(matches!(since, Since::Changes { .. }), "what came, not all read again: {since:?}");
        assert_eq!(changes(since).1, [(2, "playlist", ids[0].clone(), "changed"), (3, "playlist", ids[1].clone(), "changed")]);
        let all = changes(u.changes_since(Some(0), &ann, "ann", &ChangeKind::ALL, 10).unwrap()).1;
        assert_eq!(all.len(), 3, "the change before them still told: {all:?}");
    }

    #[test]
    fn the_folders_files_are_brought_in_once() {
        let u = UserData::open(None).unwrap();
        let ann = AccountId::from_raw("ann");
        u.file().write_blocking(|ud_tx| log(ud_tx, &ann, ChangeKind::Playlist, "pl-gone", Op::Deleted, false)).unwrap(); // 1
        let file = |owner: &str, name: &str, lines: &[&str], at| (owner.to_string(), name.to_string(), v(lines), at);
        let found = [file("ann", "Evening", &["A/1.mp3", "B/2.mp3"], 50), file("", "Chill", &["A/1.mp3"], 60), file("ann", "EVENING", &["C/3.mp3"], 70)];
        assert_eq!(u.file().write_blocking(|ud_tx| u.import_playlists(ud_tx, &found, &none())).unwrap(), 2, "a name another has but for the case is left out");
        assert_eq!(u.file().write_blocking(|ud_tx| u.import_playlists(ud_tx, &found, &none())).unwrap(), 0, "once");
        let (evening, lines) = u.playlist(&ann, "Evening").unwrap().unwrap();
        assert_eq!((evening.shared, evening.created, evening.changed, lines), (false, 50, 50, v(&["A/1.mp3", "B/2.mp3"])), "its file's time");
        let (e, dates) = u.playlist_entries(&ann, "Evening").unwrap().unwrap();
        assert_eq!((e.live.len(), dates), (2, vec![None, None]), "when a line came, its file does not say");
        let (chill, _) = u.playlist(&AccountId::from_raw(""), "Chill").unwrap().unwrap();
        assert_eq!((chill.created, chill.shared), (60, false));
        // The log as the import leaves it: what it held, and ann's that came; another account's is not told to ann.
        let told = changes(u.changes_since(Some(0), &ann, "ann", &ChangeKind::ALL, 10).unwrap()).1;
        assert_eq!(told, [(1, "playlist", "pl-gone".to_string(), "deleted"), (2, "playlist", evening.id.clone(), "changed")]);
        // The names they go by in their files lead to them.
        let moved = u.playlists_moved().unwrap();
        assert_eq!((moved["Chill"].as_str(), moved["ann/Evening"].as_str(), moved.len()), (chill.id.as_str(), evening.id.as_str(), 2));
    }
}
