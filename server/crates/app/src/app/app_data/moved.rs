//! What the trait's methods from `store`'s `userdata::moved` read of their own file, as it held it.

#[cfg(test)]
use cratarr_domain::ids::AccountId;
use std::collections::HashMap;

use anyhow::Result;
#[cfg(test)]
use rusqlite::types::Value;
use rusqlite::Transaction;

#[cfg(test)]
use cratarr_index::change_log::{ChangeKind, Op};
use cratarr_index::change_log::item_id;
#[cfg(test)]
use cratarr_store::userdata::UserData;
use cratarr_store::userdata::moved::annotations;
use cratarr_store::userdata::moved::bookmarks;
use cratarr_store::userdata::moved::fold;
use cratarr_store::userdata::moved::hold;
use cratarr_store::userdata::moved::imports;
use cratarr_store::userdata::moved::last_change;
use cratarr_index::userdata::moved::log_moved;
use cratarr_store::userdata::moved::plain;
use cratarr_playing::userdata::moved::queues;
use cratarr_store::userdata::moved::words;

/// `UserData::move_tracks` in the caller's transaction, as the first start's is one for all of the user data.
pub(super) fn move_tracks(tx: &Transaction, moved: &[(i64, i64)]) -> Result<Vec<(&'static str, u64)>> {
    if moved.is_empty() {
        return Ok(Vec::new());
    }
    let song = cratarr_rules::ids::song;
    let songs: HashMap<String, String> = moved.iter().map(|(old, new)| (song(*old), song(*new))).collect();
    let own = cratarr_core::source::CRATARR;
    let items: HashMap<String, String> = songs.iter().map(|(old, new)| (item_id("track", own, old), item_id("track", own, new))).collect();
    let mut counts = vec![
        ("annotation", fold(tx, "annotation", "item", "kind = 'song'", &songs, annotations)?),
        ("imported", fold(tx, "imported", "item", "kind = 'song'", &songs, imports)?),
        ("bookmark", fold(tx, "bookmark", "item", "1", &songs, bookmarks)?),
        ("track_words", fold(tx, "track_words", "track", "1", &songs, words)?),
        ("change_at", fold(tx, "change_at", "item", "1", &items, last_change)?),
        ("change_log", log_moved(tx, &items)?),
        ("app_queue", queues(tx, &songs)?),
    ];
    hold(tx, &songs)?;
    for (table, column) in [("plays", "song"), ("scrobble_queue", "song"), ("playlist_item", "track"), ("visual_rating", "track")] {
        counts.push((table, plain(tx, table, column)?));
    }
    counts.retain(|(_, n)| *n > 0);
    Ok(counts)
}

/// What follows a song to its new id at a fresh start of the track ids (`UserData::follow_pids`, COU.9): its annotations, imports
/// and bookmarks fold into the new id's own by each table's rule, as a move's do (0101), and its play history and playlist lines,
/// with no key to meet under, name the new id. Its saved queues keep the old ids (T-COU-19). How many annotations moved.
pub(super) fn follow_songs(tx: &Transaction, pairs: &HashMap<String, String>) -> Result<u64> {
    if pairs.is_empty() {
        return Ok(0);
    }
    let moved = fold(tx, "annotation", "item", "kind = 'song'", pairs, annotations)?;
    fold(tx, "imported", "item", "kind = 'song'", pairs, imports)?;
    fold(tx, "bookmark", "item", "1", pairs, bookmarks)?;
    hold(tx, pairs)?;
    for (table, column) in [("plays", "song"), ("playlist_item", "track")] {
        plain(tx, table, column)?;
    }
    Ok(moved)
}

#[cfg(test)]
mod tests {
    use cratarr_store::userdata::parts::annotations::{Heard, Kind};
    use super::*;
    use crate::app::app_data::AppData;
    use cratarr_listening::app::listening_data::{UserDataAnnotations, UserDataPlays};
    use cratarr_playing::app::playing_data::PlayingData;
    use cratarr_index::index_data::IndexData;
    use cratarr_base::app::base_data::BaseData;

    /// A user data with these statements run: what tests below start from.
    fn with(sql: &str) -> UserData {
        let u = UserData::open(None).unwrap();
        u.db().execute_batch(sql).unwrap();
        u
    }

    fn one<T: rusqlite::types::FromSql>(u: &UserData, sql: &str) -> T {
        u.db().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    const EVERYWHERE: &str = "
      INSERT INTO annotation (user, item, kind, pid, play_count, play_date, rating, starred, starred_at, own_count, own_date) VALUES ('me', 'tr-1', 'song', 'p1', 3, 100, 4, 1, 50, 3, 100);
      INSERT INTO imported (account, source, server_user, kind, item, server_item, pid, plays, played, starred, rating, at) VALUES ('me', 'jf', 'u', 'song', 'tr-1', 'j-1', 'p1', 2, 90, 1, 3, 10);
      INSERT INTO bookmark (user, item, pid, position_ms, created, changed) VALUES ('me', 'tr-1', 'p1', 5000, 1, 1);
      INSERT INTO plays (user, song, pid, at, ended, counted, event) VALUES ('me', 'tr-1', 'p1', 100, 'finished', 1, 'e1');
      INSERT INTO plays (user, song, pid, at, ended, counted, event) VALUES ('you', 'tr-1', 'p1', 101, 'finished', 1, 'e2');
      INSERT INTO scrobble_queue (user, target, song, at) VALUES ('me', 'lastfm', 'tr-1', 100);
      INSERT INTO track_words (track, kind, words, at) VALUES ('tr-1', 'genre', '[\"Dub\"]', 1);
      INSERT INTO playlist (id, owner, name, created, changed) VALUES ('pl-1', '', 'One', 1, 1);
      INSERT INTO playlist_item (playlist, entry, n, line, track) VALUES ('pl-1', 'e', 0, 'A/1.flac', 'tr-1');
      INSERT INTO app_queue (user, client, songs, current, changed) VALUES ('me', 'App', 'tr-7,tr-1,tr-8', 1, 1);
      INSERT INTO visual_rating (user, at, a, b, choice, track) VALUES ('me', 1, '{}', '{}', 'a', 'tr-1');
      INSERT INTO change_at (account, kind, item, at) VALUES ('me', 'favourite', 'track:cratarr/tr-1', 7);
      INSERT INTO change_log (account, kind, item, op, at) VALUES ('me', 'favourite', 'track:cratarr/tr-1', 'changed', 7);
    ";

    /// `data §5`, table by table: nothing names the old id after, and every row came along.
    #[test]
    fn moved_tracks_keep_every_reference() {
        let u = with(EVERYWHERE);
        let counts: HashMap<&str, u64> = u.file().write_blocking(|ud_tx| u.move_tracks(ud_tx, &[(1, 2)])).unwrap().into_iter().collect();
        let tables = [("annotation", 1), ("imported", 1), ("bookmark", 1), ("plays", 2), ("scrobble_queue", 1), ("track_words", 1), ("playlist_item", 1), ("app_queue", 1), ("visual_rating", 1), ("change_at", 1), ("change_log", 1)];
        assert_eq!(counts, tables.into_iter().collect(), "the report's numbers");
        for (table, column) in [("annotation", "item"), ("imported", "item"), ("bookmark", "item"), ("plays", "song"), ("scrobble_queue", "song"), ("track_words", "track"), ("playlist_item", "track"), ("visual_rating", "track")] {
            assert_eq!(one::<i64>(&u, &format!("SELECT count(*) FROM {table} WHERE {column} = 'tr-1'")), 0, "{table}");
            assert!(one::<i64>(&u, &format!("SELECT count(*) FROM {table} WHERE {column} = 'tr-2'")) > 0, "{table}");
        }
        let a = u.get(&AccountId::from_raw("me"), Kind::Song, &["tr-2".to_string()]).unwrap().remove("tr-2").unwrap();
        assert_eq!((a.play_count, a.own_count, a.rating, a.starred_at), (3, 3, 4, Some(50)));
        assert_eq!(u.app_queues(&AccountId::from_raw("me")).unwrap()[0].songs, ["tr-7", "tr-2", "tr-8"]);
        assert_eq!(u.app_queues(&AccountId::from_raw("me")).unwrap()[0].current, Some(1), "its place is the place it was");
        assert_eq!(one::<i64>(&u, "SELECT count(*) FROM plays WHERE event IN ('e1', 'e2') AND song = 'tr-2'"), 2, "a play keeps its event: a report sent again stays one row");
        assert_eq!(one::<i64>(&u, "SELECT at FROM change_at WHERE item = 'track:cratarr/tr-2'"), 7);
        assert_eq!(one::<i64>(&u, "SELECT count(*) FROM change_at WHERE item = 'track:cratarr/tr-1'"), 0);
    }

    #[test]
    fn two_annotations_add_up_and_the_winners_pid_stays() {
        let u = with(
            "INSERT INTO annotation (user, item, kind, pid, play_count, play_date, rating, starred, starred_at, own_count, own_date) VALUES
               ('me', 'tr-1', 'song', 'old', 3, 100, 2, 1, 50, 1, 40),
               ('me', 'tr-2', 'song', 'new', 2, 200, 4, 1, 90, 2, 200),
               ('you', 'tr-1', 'song', 'old', 1, 10, 0, 0, NULL, 1, 10);",
        );
        u.file().write_blocking(|ud_tx| u.move_tracks(ud_tx, &[(1, 2)])).unwrap();
        let a = u.get(&AccountId::from_raw("me"), Kind::Song, &["tr-2".to_string()]).unwrap().remove("tr-2").unwrap();
        assert_eq!((a.play_count, a.play_date, a.own_count, a.own_date, a.rating, a.starred_at), (5, Some(200), 3, Some(200), 4, Some(50)));
        assert_eq!(one::<String>(&u, "SELECT pid FROM annotation WHERE user = 'me'"), "new");
        assert_eq!(one::<i64>(&u, "SELECT play_count FROM annotation WHERE user = 'you' AND item = 'tr-2'"), 1, "each account's own");
        assert_eq!(one::<i64>(&u, "SELECT count(*) FROM annotation"), 2);
    }

    /// Two old ids on one track: every copy's plays reach it, whichever row is met first.
    #[test]
    fn several_ids_onto_one_add_up() {
        let u = with("INSERT INTO annotation (user, item, kind, play_count, own_count) VALUES ('me', 'tr-1', 'song', 1, 1), ('me', 'tr-2', 'song', 2, 2), ('me', 'tr-3', 'song', 4, 4);");
        u.file().write_blocking(|ud_tx| u.move_tracks(ud_tx, &[(1, 3), (2, 3)])).unwrap();
        assert_eq!(one::<i64>(&u, "SELECT play_count FROM annotation WHERE item = 'tr-3'"), 7);
        assert_eq!(one::<i64>(&u, "SELECT count(*) FROM annotation"), 1);
        let u = with("INSERT INTO annotation (user, item, kind, play_count, own_count) VALUES ('me', 'tr-1', 'song', 1, 1), ('me', 'tr-2', 'song', 2, 2);");
        u.file().write_blocking(|ud_tx| u.move_tracks(ud_tx, &[(1, 3), (2, 3)])).unwrap();
        assert_eq!(one::<i64>(&u, "SELECT play_count FROM annotation WHERE item = 'tr-3'"), 3, "the new id with no row of its own");
    }

    /// A star with no date reads as 0, which says nothing of when: of two the earlier stands, and that is the one with a date.
    #[test]
    fn of_two_stars_a_date_stands_over_none() {
        for (first, second) in [("NULL", "90"), ("90", "NULL")] {
            let u = with(&format!("INSERT INTO annotation (user, item, kind, starred, starred_at) VALUES ('me', 'tr-1', 'song', 1, {first}), ('me', 'tr-2', 'song', 1, {second});"));
            u.file().write_blocking(|ud_tx| u.move_tracks(ud_tx, &[(1, 2)])).unwrap();
            assert_eq!(one::<i64>(&u, "SELECT starred_at FROM annotation WHERE item = 'tr-2'"), 90, "{first}, {second}");
        }
    }

    #[test]
    fn of_two_bookmarks_the_later_stays() {
        let u = with(
            "INSERT INTO bookmark (user, item, pid, position_ms, comment, created, changed) VALUES ('me', 'tr-1', 'p', 5, 'old place', 1, 300), ('me', 'tr-2', 'p', 9, 'new place', 2, 200);",
        );
        u.file().write_blocking(|ud_tx| u.move_tracks(ud_tx, &[(1, 2)])).unwrap();
        let kept = u.bookmarks(&AccountId::from_raw("me")).unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!((kept[0].item.as_str(), kept[0].position_ms, kept[0].comment.as_str()), ("tr-2", 5, "old place"), "the one last changed, under the id that stays");
    }

    #[test]
    fn two_imports_add_up_and_the_server_item_is_the_winners() {
        let u = with(
            "INSERT INTO imported (account, source, server_user, kind, item, server_item, pid, plays, played, starred, rating, at) VALUES
               ('me', 'jf', 'u', 'song', 'tr-1', 'j-1', 'old', 2, 90, 1, 3, 10),
               ('me', 'jf', 'u', 'song', 'tr-2', 'j-2', 'new', 5, 70, 0, 1, 20);",
        );
        u.file().write_blocking(|ud_tx| u.move_tracks(ud_tx, &[(1, 2)])).unwrap();
        let row: (String, String, i64, i64, i64, i64) = u
            .db()
            .query_row("SELECT server_item, pid, plays, played, starred, rating FROM imported", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))
            .unwrap();
        assert_eq!(row, ("j-2".to_string(), "new".to_string(), 7, 90, 1, 3));
    }

    #[test]
    fn of_two_tracks_words_the_later_stay() {
        let u = with(
            "INSERT INTO track_words (track, kind, words, at) VALUES ('tr-1', 'genre', '[\"Old\"]', 1), ('tr-2', 'genre', '[\"New\"]', 2), ('tr-1', 'mood', '[\"Warm\"]', 9), ('tr-2', 'mood', '[\"Cold\"]', 3);",
        );
        u.file().write_blocking(|ud_tx| u.move_tracks(ud_tx, &[(1, 2)])).unwrap();
        let kept: Vec<(String, String, String)> = u.db().prepare("SELECT track, kind, words FROM track_words ORDER BY kind").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect();
        assert_eq!(kept, [("tr-2".into(), "genre".into(), "[\"New\"]".into()), ("tr-2".into(), "mood".into(), "[\"Warm\"]".into())]);
    }

    #[test]
    fn of_two_last_changes_the_later_stands() {
        let u = with("INSERT INTO change_at (account, kind, item, at) VALUES ('me', 'favourite', 'track:cratarr/tr-1', 300), ('me', 'favourite', 'track:cratarr/tr-2', 200);");
        u.file().write_blocking(|ud_tx| u.move_tracks(ud_tx, &[(1, 2)])).unwrap();
        assert_eq!(one::<i64>(&u, "SELECT at FROM change_at"), 300);
        assert_eq!(one::<i64>(&u, "SELECT count(*) FROM change_at"), 1);
    }

    /// A device goes by the change log: told of a heart on the old id, it must hear that went, and that the new one has it.
    #[test]
    fn a_device_hears_a_favourite_went_to_the_track_that_took_it() {
        let u = with("");
        u.file().write_blocking(|ud_tx| u.mark_changed(ud_tx, &AccountId::from_raw("me"), ChangeKind::Favourite, "track:cratarr/tr-1", Op::Changed, 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.mark_changed(ud_tx, &AccountId::from_raw("me"), ChangeKind::Favourite, "track:cratarr/tr-3", Op::Deleted, 100)).unwrap();
        let since = u.change_rev().unwrap();
        u.file().write_blocking(|ud_tx| u.move_tracks(ud_tx, &[(1, 2), (3, 4)])).unwrap();
        let cratarr_index::change_log::Since::Changes { changes, .. } = u.changes_since(Some(since), &AccountId::from_raw("me"), "", &[ChangeKind::Favourite], 10).unwrap() else { panic!("a device up to date reads on") };
        let told: Vec<(&str, Op)> = changes.iter().map(|c| (c.item.as_str(), c.op)).collect();
        assert_eq!(told, [("track:cratarr/tr-1", Op::Deleted), ("track:cratarr/tr-2", Op::Changed)], "a heart taken off says nothing of the new id");
    }

    #[test]
    fn moving_twice_changes_nothing() {
        let dump = |u: &UserData| -> Vec<String> {
            let tables = ["annotation", "imported", "bookmark", "plays", "scrobble_queue", "track_words", "playlist_item", "app_queue", "visual_rating", "change_at", "change_log"];
            let db = u.db();
            tables
                .iter()
                .flat_map(|t| {
                    let mut st = db.prepare(&format!("SELECT * FROM {t}")).unwrap();
                    let n = st.column_count();
                    let rows: Vec<String> = st.query_map([], |r| Ok(format!("{t} {:?}", (0..n).map(|i| r.get::<_, Value>(i).unwrap()).collect::<Vec<_>>()))).unwrap().map(Result::unwrap).collect();
                    rows
                })
                .collect()
        };
        let u = with(EVERYWHERE);
        u.db().execute_batch("INSERT INTO annotation (user, item, kind, play_count, own_count) VALUES ('me', 'tr-2', 'song', 5, 5);").unwrap();
        assert!(!u.file().write_blocking(|ud_tx| u.move_tracks(ud_tx, &[(1, 2)])).unwrap().is_empty());
        let once = dump(&u);
        assert_eq!(u.file().write_blocking(|ud_tx| u.move_tracks(ud_tx, &[(1, 2)])).unwrap(), [], "nothing left to move");
        assert_eq!(dump(&u), once);
        assert_eq!(one::<i64>(&u, "SELECT play_count FROM annotation WHERE item = 'tr-2'"), 8, "counted once");
    }

    /// What is not the old id stays, and a kind of row that is no song is not a track's.
    #[test]
    fn nothing_else_moves() {
        let u = with(EVERYWHERE);
        u.file().write_blocking(|ud_tx| u.record(ud_tx, &AccountId::from_raw("me"), ("tr-9", "p9"), "al-1", &[], &Heard::counted(5))).unwrap();
        u.db().execute_batch("INSERT INTO annotation (user, item, kind, play_count) VALUES ('me', 'tr-1', 'album', 2);").unwrap();
        u.file().write_blocking(|ud_tx| u.move_tracks(ud_tx, &[(1, 2)])).unwrap();
        assert_eq!(one::<i64>(&u, "SELECT count(*) FROM annotation WHERE item = 'tr-1' AND kind = 'album'"), 1);
        assert_eq!(one::<i64>(&u, "SELECT count(*) FROM plays WHERE song = 'tr-9'"), 1);
        assert_eq!(one::<i64>(&u, "SELECT play_count FROM annotation WHERE item = 'tr-9'"), 1);
    }
}
