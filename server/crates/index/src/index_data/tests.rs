//! The tests of index's methods on the user data, moved with them.

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod offline_testing {
    use super::super::*;

    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    pub fn changes(s: Since) -> (i64, Vec<(i64, &'static str, String, &'static str)>, bool) {
        match s {
            Since::Changes { rev, changes, more } => (rev, changes.into_iter().map(|c| (c.rev, c.kind.as_str(), c.item, c.op.as_str())).collect(), more),
            Since::Reset { rev } => panic!("reset at {rev}"),
        }
    }
}

#[cfg(test)]
mod offline_tests {
    use super::super::*;
    use crate::change_log::item_id;
    use crate::index_data::IndexData;

    #[test]
    fn the_last_change_wins_by_its_time_per_account_and_item() {
        let u = UserData::open(None).unwrap();
        let fav = ChangeKind::Favourite;
        let item = item_id("track", "cratarr", "tr-1");
        assert!(!u.change_is_older(&AccountId::from_raw("me"), fav, &item, 100).unwrap(), "nothing kept: made");
        u.file().write_blocking(|ud_tx| u.mark_changed(ud_tx, &AccountId::from_raw("me"), fav, &item, Op::Changed, 200)).unwrap();
        assert!(u.change_is_older(&AccountId::from_raw("me"), fav, &item, 150).unwrap(), "older than the one kept: not made");
        assert!(!u.change_is_older(&AccountId::from_raw("me"), fav, &item, 200).unwrap(), "the same, sent again: made");
        assert!(!u.change_is_older(&AccountId::from_raw("me"), fav, &item, 250).unwrap());
        // An older one marked does not move the time back.
        u.file().write_blocking(|ud_tx| u.mark_changed(ud_tx, &AccountId::from_raw("me"), fav, &item, Op::Deleted, 120)).unwrap();
        assert!(u.change_is_older(&AccountId::from_raw("me"), fav, &item, 150).unwrap());
        assert!(!u.change_is_older(&AccountId::from_raw("you"), fav, &item, 150).unwrap(), "per account");
        assert!(!u.change_is_older(&AccountId::from_raw("me"), ChangeKind::Rating, &item, 150).unwrap(), "per kind");
        assert_eq!(ChangeKind::of("rating"), Some(ChangeKind::Rating));
        // The crates' kind (SCENARIOS-DC1b CT6) is one now, asked for by name; a name no kind has is none.
        assert_eq!(ChangeKind::of("crate"), Some(ChangeKind::Crate));
        assert_eq!(ChangeKind::of("queue"), None);
    }
}

#[cfg(test)]
mod preferences_tests {
    use serde_json::json;

    use super::super::*;
    use cratarr_domain::userdata::preferences::PreferenceChanged;
    use crate::index_data::IndexData;

    /// SCENARIOS-PB PB.9: the choice a Play's sheet remembers is the account's, so the page and the app read the same one:
    /// Ask, Keep or Clear, nothing else.
    #[test]
    fn what_a_play_does_with_tracks_added_by_hand_is_the_accounts() {
        for kept in ["ask", "keep", "clear"] {
            assert_eq!(preferences::refusal(preferences::ADDED_ON_PLAY, &json!(kept)), None, "{kept} kept");
        }
        for wrong in [json!("sometimes"), json!(true), json!(null), json!(["keep"])] {
            assert!(preferences::refusal(preferences::ADDED_ON_PLAY, &wrong).is_some(), "Ask, Keep or Clear only, not {wrong}");
        }
    }

    /// CU22: Basic or Advanced in Settings is the account's, a device's change kept and followed to its other devices. It was
    /// refused (no such key), so the page took the account's none and showed Advanced again after every switch to Basic (found
    /// 2026-12-03; the owner: 0.19's changes). It is a yes or a no, nothing else.
    #[test]
    fn basic_or_advanced_is_kept_on_the_account() {
        assert_eq!(preferences::refusal("settings_advanced", &json!(false)), None, "Basic kept");
        assert_eq!(preferences::refusal("settings_advanced", &json!(true)), None, "Advanced kept");
        for wrong in [json!("false"), json!(0), json!(null), json!({ "on": true })] {
            assert!(preferences::refusal("settings_advanced", &wrong).is_some(), "a yes or a no only, not {wrong}");
        }
    }

    /// 0101 point 6: someone's own music starts off for the others, beside what they have off; only at its making.
    #[test]
    fn a_library_switched_off_for_others_joins_what_they_have_off() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_preference(ud_tx, &AccountId::from_raw("ann"), preferences::HIDDEN_LIBRARIES, &json!(["cratarr/x"]), 1)).unwrap();
        u.file().write_blocking(|ud_tx| u.switch_library_off(ud_tx, &["ann".to_string(), "bo".to_string()].iter().map(AccountId::from_raw).collect::<Vec<_>>() /* I2: store next */, &["cratarr//own/cy".to_string()])).unwrap();
        assert_eq!(u.hidden_libraries(&AccountId::from_raw("ann")).unwrap(), ["cratarr/x", "cratarr//own/cy"]);
        assert_eq!(u.hidden_libraries(&AccountId::from_raw("bo")).unwrap(), ["cratarr//own/cy"]);
        let changed = u.preferences(&AccountId::from_raw("bo")).unwrap()[preferences::HIDDEN_LIBRARIES].changed;
        u.file().write_blocking(|ud_tx| u.switch_library_off(ud_tx, &["bo".to_string()].iter().map(AccountId::from_raw).collect::<Vec<_>>() /* I2: store next */, &["cratarr//own/cy".to_string()])).unwrap();
        assert_eq!(u.preferences(&AccountId::from_raw("bo")).unwrap()[preferences::HIDDEN_LIBRARIES].changed, changed, "already off: nothing changes");
    }

    /// Run 12's close (0101 point 6): libraries switched off together are every one of them off, for each account, as a stream
    /// reads them. One by one, each write after the first fell in the millisecond of the one before, and a tie keeps what is kept:
    /// root, new beside Ann's and Bob's own music, had Bob's on and heard his FLAC over Music's MP3.
    #[test]
    fn libraries_switched_off_together_are_all_off() {
        let u = UserData::open(None).unwrap();
        let own: Vec<String> = ["ann", "bob", "carl", "dee"].iter().map(|n| format!("cratarr//own/{n}")).collect();
        u.file().write_blocking(|ud_tx| u.switch_library_off(ud_tx, &["root".to_string(), "eve".to_string()].iter().map(AccountId::from_raw).collect::<Vec<_>>() /* I2: store next */, &own)).unwrap();
        for account in ["root", "eve"] {
            assert_eq!(u.hidden_libraries(&AccountId::from_raw(account) /* I2: store next */).unwrap(), own, "{account}");
            assert_eq!(*u.hidden_libraries_kept(&AccountId::from_raw(account) /* I2: store next */), own, "{account}, as a stream reads them");
        }
    }

    /// RF12 (the review of runs 11 and 12, RB11, RA14): a library switched off for an account is off however close its last change:
    /// one kept in the same millisecond, or dated ahead (a clock put back since), loses nothing. The write is stamped past the kept
    /// one, and a stream reads it at once.
    #[test]
    fn a_switch_off_is_kept_however_close_the_last_change() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_preference(ud_tx, &AccountId::from_raw("ann"), preferences::HIDDEN_LIBRARIES, &json!(["cratarr/x"]), 1)).unwrap();
        let ahead = crate::userdata::testing::now_ms() + 60_000;
        u.db().execute("UPDATE preference SET changed = ?1 WHERE account = 'ann'", [ahead]).unwrap();
        assert_eq!(*u.hidden_libraries_kept(&AccountId::from_raw("ann")), ["cratarr/x"], "kept, as a stream reads it");
        u.file().write_blocking(|ud_tx| u.switch_library_off(ud_tx, &["ann".to_string()].iter().map(AccountId::from_raw).collect::<Vec<_>>() /* I2: store next */, &["cratarr//own/bo".to_string()])).unwrap();
        assert_eq!(u.hidden_libraries(&AccountId::from_raw("ann")).unwrap(), ["cratarr/x", "cratarr//own/bo"], "off, beside what she had off");
        assert!(u.preferences(&AccountId::from_raw("ann")).unwrap()[preferences::HIDDEN_LIBRARIES].changed > ahead, "stamped past the kept change");
        assert_eq!(*u.hidden_libraries_kept(&AccountId::from_raw("ann")), ["cratarr/x", "cratarr//own/bo"], "a stream reads it at once");
    }

    /// RF12 (RB11, RA14): switches thrown on one account at once (own music made for two accounts back to back, an account new here,
    /// its own switch) all land: each a read and a write in one, so none reads a list another is writing over.
    #[test]
    fn switches_off_at_once_on_one_account_all_land() {
        let u = std::sync::Arc::new(UserData::open(None).unwrap());
        for round in 0..4 {
            let start = std::sync::Arc::new(std::sync::Barrier::new(8));
            let threads: Vec<_> = (0..8)
                .map(|n| {
                    let (u, start) = (u.clone(), start.clone());
                    std::thread::spawn(move || {
                        start.wait();
                        u.file().write_blocking(|ud_tx| u.switch_library_off(ud_tx, &["root".to_string()].iter().map(AccountId::from_raw).collect::<Vec<_>>() /* I2: store next */, &[format!("cratarr//own/r{round}-{n}")])).unwrap();
                    })
                })
                .collect();
            threads.into_iter().for_each(|t| t.join().unwrap());
            let off = u.hidden_libraries(&AccountId::from_raw("root")).unwrap();
            for n in 0..8 {
                assert!(off.contains(&format!("cratarr//own/r{round}-{n}")), "round {round}: {n} lost: {off:?}");
            }
        }
        assert_eq!(u.hidden_libraries(&AccountId::from_raw("root")).unwrap().len(), 32);
    }

    /// 0101 point 14: per preference the latest change wins, the whole value; a tie keeps what is kept; each account's
    /// own; a clock ahead counts as now; a kept change is told, a refused one is not.
    #[test]
    fn the_latest_change_of_a_preference_wins_whole() {
        let u = UserData::open(None).unwrap();
        let mut told = u.subscribe_preferences();
        let p = u.file().write_blocking(|ud_tx| u.set_preference(ud_tx, &AccountId::from_raw("ann"), "pinned", &json!(["a", "b"]), 1_000)).unwrap();
        assert_eq!(p, preferences::Preference { value: json!(["a", "b"]), changed: 1_000 });
        assert_eq!(told.try_recv().unwrap(), PreferenceChanged { account: AccountId::from_raw("ann"), key: "pinned".into() });
        // An older change (a device offline since) loses, and hears what is kept.
        assert_eq!(u.file().write_blocking(|ud_tx| u.set_preference(ud_tx, &AccountId::from_raw("ann"), "pinned", &json!(["old"]), 900)).unwrap().value, json!(["a", "b"]));
        assert_eq!(u.file().write_blocking(|ud_tx| u.set_preference(ud_tx, &AccountId::from_raw("ann"), "pinned", &json!(["tie"]), 1_000)).unwrap().value, json!(["a", "b"]), "a tie keeps it");
        assert!(told.try_recv().is_err(), "nothing kept, nothing told");
        // A later one wins whole: no merging of lists.
        assert_eq!(u.file().write_blocking(|ud_tx| u.set_preference(ud_tx, &AccountId::from_raw("ann"), "pinned", &json!(["c"]), 2_000)).unwrap(), preferences::Preference { value: json!(["c"]), changed: 2_000 });
        assert!(u.preferences(&AccountId::from_raw("bob")).unwrap().is_empty(), "each account's own");
        // A device whose clock runs a day ahead is taken as now: a change made a moment later still wins.
        let ahead = crate::userdata::testing::now_ms() + 86_400_000;
        let p = u.file().write_blocking(|ud_tx| u.set_preference(ud_tx, &AccountId::from_raw("ann"), "radio_last", &json!({"how": "similar"}), ahead)).unwrap();
        assert!(p.changed <= crate::userdata::testing::now_ms(), "dated now, not a day ahead");
        std::thread::sleep(std::time::Duration::from_millis(2));
        let later = crate::userdata::testing::now_ms();
        assert_eq!(u.file().write_blocking(|ud_tx| u.set_preference(ud_tx, &AccountId::from_raw("ann"), "radio_last", &json!({"how": "random"}), later)).unwrap().value, json!({"how": "random"}));
        let all = u.preferences(&AccountId::from_raw("ann")).unwrap();
        assert_eq!(all.keys().collect::<Vec<_>>(), ["pinned", "radio_last"]);
    }

    #[test]
    fn the_libraries_switched_off_are_a_list_and_unknown_keys_are_refused() {
        let u = UserData::open(None).unwrap();
        assert!(preferences::refusal("theme", &json!("dark")).is_some(), "a device's own setting is no preference");
        assert!(preferences::refusal(preferences::HIDDEN_LIBRARIES, &json!("cratarr/m")).is_some());
        assert!(preferences::refusal(preferences::HIDDEN_LIBRARIES, &json!(["cratarr/m", 3])).is_some());
        assert!(preferences::refusal("filters", &json!("x".repeat(preferences::MOST_BYTES + 1))).is_some(), "too big");
        assert_eq!(preferences::refusal(preferences::HIDDEN_LIBRARIES, &json!(["cratarr/m"])), None);
        assert_eq!(*u.hidden_libraries_kept(&AccountId::from_raw("ann")), Vec::<String>::new());
        assert_eq!(u.hidden_libraries(&AccountId::from_raw("ann")).unwrap(), Vec::<String>::new());
        u.file().write_blocking(|ud_tx| u.set_preference(ud_tx, &AccountId::from_raw("ann"), preferences::HIDDEN_LIBRARIES, &json!(["cratarr/m", "jf/x"]), 5)).unwrap();
        assert_eq!(u.hidden_libraries(&AccountId::from_raw("ann")).unwrap(), ["cratarr/m", "jf/x"]);
        assert_eq!(*u.hidden_libraries_kept(&AccountId::from_raw("ann")), ["cratarr/m", "jf/x"], "a stream hears of a switch at once");
    }
}
