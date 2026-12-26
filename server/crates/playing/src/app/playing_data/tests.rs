//! The tests of playing's methods on the user data, moved with them.

#[cfg(test)]
mod tests {
    use super::super::*;
    use cratarr_store::userdata::testing::fresh;
    use cratarr_store::userdata::SCHEMA;
    use cratarr_store::userdata::UserData;
    use crate::app::playing_data::PlayingData;
    use cratarr_catalogue::catalogue_data::CatalogueData;

    /// 0101: what the user data remembers, and where it names tracks (a fresh start's report and its floor).
    #[test]
    fn it_remembers_and_finds_where_it_names_tracks() {
        let u = UserData::open(None).unwrap();
        assert_eq!(u.meta("catalogue").unwrap(), None);
        u.file().write_blocking(|ud_tx| u.set_meta(ud_tx, "catalogue", "g1")).unwrap();
        assert_eq!(u.meta("catalogue").unwrap().as_deref(), Some("g1"));
        {
            let db = u.db();
            db.execute("INSERT INTO annotation (user, item, kind) VALUES ('a', 'tr-7', 'song'), ('a', 'al-x', 'album')", []).unwrap();
            db.execute("INSERT INTO app_queue (user, client, songs, changed) VALUES ('a', 'p', 'tr-3,tr-40', 0)", []).unwrap();
        }
        let (rows, top) = u.track_references().unwrap();
        assert_eq!(rows, vec![("annotation", 1), ("app_queue", 1)], "an album's id is no track's");
        assert_eq!(top, 40);
    }

    /// CR3: every kind of place an album id for life is written, so none is left to name another album after a fresh start.
    #[test]
    fn the_highest_album_id_is_found_wherever_the_user_data_names_one() {
        let u = UserData::open(None).unwrap();
        assert_eq!(u.top_named().unwrap(), 0);
        let named = |sql: &str, top: i64| {
            u.db().execute(sql, []).unwrap();
            assert_eq!(u.top_named().unwrap(), top, "{sql}");
        };
        named("INSERT INTO annotation (user, item, kind) VALUES ('a', 'al-5vcUvYmuWJAgyxLXEUmaPz', 'album')", 0);
        named("INSERT INTO annotation (user, item, kind) VALUES ('a', 'al-12', 'album')", 12);
        named("INSERT INTO album_tags (album, tag, at) VALUES ('al-20', 't', 0)", 20);
        named("INSERT INTO record_overrides (album, field, value, at) VALUES ('al-30', 'year', '1', 0)", 30);
        named("INSERT INTO release_types (key, secondary, at) VALUES ('dc:al-40', '', 0)", 40);
        named("INSERT INTO words_asked (subject, source, at, ok) VALUES ('album:al-50', 's', 0, 1)", 50);
        named("INSERT INTO change_at (account, kind, item, at) VALUES ('a', 'favourite', 'album:cratarr/al-60', 0)", 60);
        named("INSERT INTO annotation (user, item, kind) VALUES ('a', 'ar-70', 'artist')", 70);
        named(r#"INSERT INTO related_artists (artist, at, found) VALUES ('mbid', 0, '{"artists":[{"id":"ar-80"}]}')"#, 80);
    }

    #[test]
    fn a_queue_kept_before_moves_to_its_app() {
        let (dir, file) = fresh("userdata-queue");
        {
            let conn = Connection::open(&file).unwrap();
            conn.execute_batch(SCHEMA).unwrap();
            conn.execute(
                "INSERT INTO play_queue (user, songs, current, position_ms, changed, changed_by) VALUES ('me', 'tr-1,tr-2', 'tr-2', 1500, 9, 'Feishin')",
                [],
            )
            .unwrap();
        }
        let u = UserData::open(Some(&file)).unwrap();
        let moved = AppQueue { client: "Feishin".into(), songs: vec!["tr-1".into(), "tr-2".into()], current: Some(1), position_ms: 1500, changed: 9 };
        assert_eq!(u.app_queues(&AccountId::from_raw("me")).unwrap(), vec![moved.clone()]);
        drop(u);
        assert_eq!(UserData::open(Some(&file)).unwrap().app_queues(&AccountId::from_raw("me")).unwrap(), vec![moved], "moved once");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_app_keeps_its_own_play_queue() {
        let u = UserData::open(None).unwrap();
        let q = |client: &str, current| AppQueue {
            client: client.into(),
            songs: vec!["tr-1".into(), "tr-2".into(), "tr-1".into()],
            current,
            position_ms: 1500,
            changed: 9,
        };
        u.file().write_blocking(|ud_tx| u.save_app_queue(ud_tx, &AccountId::from_raw("me"), &q("Feishin", Some(2)))).unwrap();
        u.file().write_blocking(|ud_tx| u.save_app_queue(ud_tx, &AccountId::from_raw("me"), &q("DSub", Some(0)))).unwrap();
        u.file().write_blocking(|ud_tx| u.save_app_queue(ud_tx, &AccountId::from_raw("me"), &q("Feishin", Some(1)))).unwrap();
        let mut got = u.app_queues(&AccountId::from_raw("me")).unwrap();
        got.sort_by(|a, b| a.client.cmp(&b.client));
        assert_eq!(got, vec![q("DSub", Some(0)), q("Feishin", Some(1))], "one per app, the last save kept");
        assert!(u.app_queues(&AccountId::from_raw("you")).unwrap().is_empty());
        u.file().write_blocking(|ud_tx| u.save_app_queue(ud_tx, &AccountId::from_raw("me"), &AppQueue { client: "DSub".into(), ..AppQueue::default() })).unwrap();
        assert_eq!(u.app_queues(&AccountId::from_raw("me")).unwrap(), vec![q("Feishin", Some(1))], "a save without songs clears");
        u.file().write_blocking(|ud_tx| u.set_added(ud_tx, "al-x", 200, "jellyfin")).unwrap();
        u.file().write_blocking(|ud_tx| u.set_added(ud_tx, "al-x", 100, "jellyfin")).unwrap();
        u.file().write_blocking(|ud_tx| u.set_added(ud_tx, "al-x", 300, "jellyfin")).unwrap();
        assert_eq!(u.added().unwrap()["al-x"], 100, "the earliest stays");
        assert_eq!(u.import_choice("jellyfin").unwrap(), None);
        u.file().write_blocking(|ud_tx| u.set_import_choice(ud_tx, "jellyfin", "{}")).unwrap();
        assert_eq!(u.import_choice("jellyfin").unwrap().as_deref(), Some("{}"));
    }

    #[test]
    fn snapshots_are_kept_per_user_newest_first() {
        let u = UserData::open(None).unwrap();
        let settings = serde_json::json!({ "v": 1, "flash": 0.5, "routes": { "beat|-|size": 0.08 } });
        let a = u.file().write_blocking(|ud_tx| u.add_snapshot(ud_tx, &AccountId::from_raw("me"), "Oyster Cove", &settings, Some("data:image/jpeg;base64,AAAA"))).unwrap();
        let b = u.file().write_blocking(|ud_tx| u.add_snapshot(ud_tx, &AccountId::from_raw("me"), "Puds", &serde_json::json!({ "v": 1 }), None)).unwrap();
        u.file().write_blocking(|ud_tx| u.add_snapshot(ud_tx, &AccountId::from_raw("you"), "Theirs", &settings, None)).unwrap();
        assert_ne!(a.id, b.id);
        let mine = u.snapshots(&AccountId::from_raw("me"), None).unwrap();
        assert_eq!(mine.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Puds", "Oyster Cove"], "the newest first, only mine");
        assert_eq!(mine[1].settings, settings, "kept as sent");
        assert_eq!(mine[1].picture.as_deref(), Some("data:image/jpeg;base64,AAAA"));
        assert_eq!(mine[0].picture, None);
        let renamed = u.file().write_blocking(|ud_tx| u.change_snapshot(ud_tx, &AccountId::from_raw("me"), &a.id, Some("Golden hour"), None, None)).unwrap().unwrap();
        assert_eq!((renamed.name.as_str(), renamed.created), ("Golden hour", a.created));
        assert_eq!(renamed.picture.as_deref(), Some("data:image/jpeg;base64,AAAA"), "a rename keeps the picture");
        let pictured = u.file().write_blocking(|ud_tx| u.change_snapshot(ud_tx, &AccountId::from_raw("me"), &b.id, None, Some("data:image/png;base64,BBBB"), None)).unwrap().unwrap();
        assert_eq!((pictured.name.as_str(), pictured.picture.as_deref()), ("Puds", Some("data:image/png;base64,BBBB")));
        assert!(u.file().write_blocking(|ud_tx| u.change_snapshot(ud_tx, &AccountId::from_raw("you"), &a.id, Some("Mine now"), None, None)).unwrap().is_none(), "another user's is not theirs to rename");
        assert!(!u.file().write_blocking(|ud_tx| u.delete_snapshot(ud_tx, &AccountId::from_raw("you"), &a.id)).unwrap(), "another user's is not theirs to delete");
        let over = serde_json::json!({ "v": 2, "flash": 1.2 });
        let saved = u.file().write_blocking(|ud_tx| u.change_snapshot(ud_tx, &AccountId::from_raw("me"), &b.id, None, Some("data:image/png;base64,DDDD"), Some(&over))).unwrap().unwrap();
        assert_eq!((saved.name.as_str(), saved.created, &saved.settings), ("Puds", b.created, &over), "saved over: its name and time kept");
        assert_eq!(saved.picture.as_deref(), Some("data:image/png;base64,DDDD"));
        assert!(u.file().write_blocking(|ud_tx| u.change_snapshot(ud_tx, &AccountId::from_raw("you"), &b.id, None, None, Some(&over))).unwrap().is_none(), "another user's is not theirs to save over");
        assert!(u.file().write_blocking(|ud_tx| u.delete_snapshot(ud_tx, &AccountId::from_raw("me"), &a.id)).unwrap());
        assert_eq!(u.snapshots(&AccountId::from_raw("me"), None).unwrap().len(), 1);
    }

    #[test]
    fn the_owners_snapshots_are_every_accounts_library() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.add_snapshot(ud_tx, &AccountId::from_raw("owner"), "Preset", &serde_json::json!({ "v": 4 }), None)).unwrap();
        u.file().write_blocking(|ud_tx| u.add_snapshot(ud_tx, &AccountId::from_raw("guest"), "Own", &serde_json::json!({ "v": 4 }), None)).unwrap();
        let guest = u.snapshots(&AccountId::from_raw("guest"), Some("owner")).unwrap();
        assert_eq!(guest.iter().map(|s| (s.name.as_str(), s.shared)).collect::<Vec<_>>(), [("Own", false), ("Preset", true)], "its own first, then the owner's, marked shared");
        let owner = u.snapshots(&AccountId::from_raw("owner"), Some("owner")).unwrap();
        assert_eq!(owner.iter().map(|s| (s.name.as_str(), s.shared)).collect::<Vec<_>>(), [("Preset", false)], "the owner's own, not shared to itself");
        assert!(u.file().write_blocking(|ud_tx| u.change_snapshot(ud_tx, &AccountId::from_raw("guest"), &guest[1].id, Some("Mine now"), None, None)).unwrap().is_none(), "the owner's stays the owner's");
        assert!(!serde_json::to_string(&owner[0]).unwrap().contains("shared"), "only a shared one says so");
    }

    #[test]
    fn snapshots_saved_before_pictures_get_the_column() {
        let file = std::env::temp_dir().join(format!("cratarr-snapshots-{}.sqlite", std::process::id()));
        let _ = std::fs::remove_file(&file);
        {
            let c = Connection::open(&file).unwrap();
            c.execute_batch(
                "CREATE TABLE visual_snapshot (user TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL, settings TEXT NOT NULL,
                   created INTEGER NOT NULL, PRIMARY KEY (user, id));
                 INSERT INTO visual_snapshot VALUES ('me', 'a1', 'Kartlav', '{\"v\":1}', 5);",
            )
            .unwrap();
        }
        let u = UserData::open(Some(&file)).unwrap();
        let mine = u.snapshots(&AccountId::from_raw("me"), None).unwrap();
        assert_eq!((mine[0].name.as_str(), mine[0].picture.as_deref()), ("Kartlav", None));
        assert!(u.file().write_blocking(|ud_tx| u.change_snapshot(ud_tx, &AccountId::from_raw("me"), "a1", None, Some("data:image/jpeg;base64,CC"), None)).unwrap().unwrap().picture.is_some());
        drop(u);
        UserData::open(Some(&file)).unwrap();
        let _ = std::fs::remove_file(&file);
    }

    /// What an earlier version learned (0057: read, never written now) is each account's own.
    #[test]
    fn learned_limits_are_read_each_users_own() {
        let u = UserData::open(None).unwrap();
        assert_eq!(u.learned(&AccountId::from_raw("me")).unwrap(), None);
        u.exec_for_tests(r#"INSERT INTO visual_limits (user, version, limits, at) VALUES ('me', 7, '{"motion":{"value":0.57}}', 3)"#);
        let limits = serde_json::json!({ "motion": { "value": 0.57 } });
        assert_eq!(u.learned(&AccountId::from_raw("me")).unwrap(), Some(crate::app::playing_data::visuals::Learned { version: 7, limits, at: 3 }));
        assert_eq!(u.learned(&AccountId::from_raw("you")).unwrap(), None, "each user's own");
    }

    #[test]
    fn ratings_are_kept_per_user_in_order() {
        let u = UserData::open(None).unwrap();
        let r = |at: i64, choice: &str| crate::app::playing_data::visuals::Rating {
            at,
            a: serde_json::json!({ "seed": 1 }),
            b: serde_json::json!({ "seed": 2 }),
            choice: choice.to_string(),
            track: Some("cratarr/tr-1".into()),
            context: serde_json::json!({ "secs": 20 }),
        };
        u.file().write_blocking(|ud_tx| u.add_rating(ud_tx, &AccountId::from_raw("me"), &r(2, "b"))).unwrap();
        u.file().write_blocking(|ud_tx| u.add_rating(ud_tx, &AccountId::from_raw("me"), &r(1, "a"))).unwrap();
        u.file().write_blocking(|ud_tx| u.add_rating(ud_tx, &AccountId::from_raw("you"), &r(3, "same"))).unwrap();
        let mine = u.ratings(&AccountId::from_raw("me")).unwrap();
        assert_eq!(mine.iter().map(|x| (x.at, x.choice.as_str())).collect::<Vec<_>>(), [(1, "a"), (2, "b")]);
        assert_eq!(mine[0].a, serde_json::json!({ "seed": 1 }));
        assert_eq!(mine[0].context, serde_json::json!({ "secs": 20 }));
    }
}
