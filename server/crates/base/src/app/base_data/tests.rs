//! The tests of base's methods on the user data, moved with them.

#[cfg(test)]
mod offline_tests {
    use super::super::*;
    use cratarr_index::index_data::testing::changes;
    use cratarr_discography::discography_data::UserDataOverrides;
    use crate::app::base_data::BaseData;

    /// LV1's user data half: a record's facts set by hand, its arrival's review and a check heard are logged for everyone by the
    /// tables' own triggers, at a new rev each, its latest row alone; an update that changes nothing logs nothing.
    #[test]
    fn record_views_written_here_are_logged() {
        let u = UserData::open(None).unwrap();
        let rows = |u: &UserData| -> Vec<(i64, String, String)> {
            let db = u.db();
            let mut st = db.prepare("SELECT rev, account, item FROM change_log WHERE kind = 'record' ORDER BY rev").unwrap();
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap()
        };
        u.file().write_blocking(|ud_tx| u.set_overrides(ud_tx, &["al-42".to_string()], &[("year".into(), Some(serde_json::json!(2014)))], 100)).unwrap();
        assert_eq!(rows(&u), vec![(1, String::new(), "al-42".to_string())], "a type or a year set by hand");
        u.db().execute("INSERT INTO intake_heard (album, folder, at, heard) VALUES ('al-9', 1, 1, '{}')", []).unwrap();
        u.db().execute("UPDATE intake_heard SET heard = '{\"ok\":true}' WHERE album = 'al-9'", []).unwrap();
        u.db().execute("UPDATE intake_heard SET heard = heard WHERE album = 'al-9'", []).unwrap();
        assert_eq!(rows(&u), vec![(1, String::new(), "al-42".to_string()), (3, String::new(), "al-9".to_string())], "a check heard: its latest row");
        let (_, got, _) = changes(u.changes_since(Some(1), &AccountId::from_raw("bob"), "", &[ChangeKind::Record], 10).unwrap());
        assert_eq!(got, vec![(3, "record", "al-9".to_string(), "changed")], "for every account");
    }
}

#[cfg(test)]
mod words_tests {
    use super::super::*;
    use cratarr_store::userdata::words::RawWord;
    use crate::app::base_data::BaseData;
    use cratarr_index::index_data::IndexData;

    #[test]
    fn a_source_s_words_replace_its_own_and_an_unanswered_ask_keeps_them() {
        let u = UserData::open(None).unwrap();
        let w = |word: &str| RawWord { word: word.into(), kind: "tag".into(), weight: 0.5 };
        u.file().write_blocking(|ud_tx| u.set_words(ud_tx, "album:al-1", "lastfm", &[w("chill"), w("dub")], true, 10)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_words(ud_tx, "album:al-1", "discogs", &[w("Dub")], true, 10)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_words(ud_tx, "album:al-1", "lastfm", &[w("dub")], true, 20)).unwrap();
        let mut all: Vec<(String, String)> = u.all_words().unwrap().into_iter().map(|(_, s, w, _, _)| (s, w)).collect();
        all.sort();
        assert_eq!(all, [("discogs".to_string(), "Dub".to_string()), ("lastfm".into(), "dub".into())]);
        let before = u.words_stamp().unwrap();
        u.file().write_blocking(|ud_tx| u.set_words(ud_tx, "album:al-1", "lastfm", &[], false, 30)).unwrap();
        assert_eq!(u.all_words().unwrap().len(), 2, "no answer: what it said stands");
        assert_eq!(u.words_asked_at("lastfm").unwrap()["album:al-1"], 30, "but it was asked");
        assert_eq!(u.words_stamp().unwrap(), before);
    }
}
