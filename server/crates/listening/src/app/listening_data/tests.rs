//! The tests of listening's methods on the user data, moved with them.

#[cfg(test)]
mod tests {
    use super::super::*;
    use cratarr_store::userdata::words::RawWord;
    use cratarr_index::index_data::IndexData;
    use crate::app::listening_data::ListeningData;
    use cratarr_base::app::base_data::BaseData;
    use cratarr_catalogue::catalogue_data::CatalogueData;

    /// The owner, 2026-12-07: a person's own words rebuild the crate facts at once, the services' harvested words spaced. So they are
    /// two stamps: `words_stamp` moves with a service's words alone; `hand_words_stamp` with a track's words set by hand, the
    /// household's album tags and the Catalogue sheet's `words:` choices (writing, sources off, aliases), and with no service's. Red
    /// first: one stamp held both.
    #[test]
    fn a_persons_own_words_and_the_services_are_stamped_apart() {
        let u = UserData::open(None).unwrap();
        let stamps = |u: &UserData| (u.words_stamp().unwrap(), u.hand_words_stamp().unwrap());
        let moved = |u: &UserData, was: (i64, i64)| {
            let now = stamps(u);
            (now.0 != was.0, now.1 != was.1)
        };
        let w = |word: &str| RawWord { word: word.into(), kind: "genre".into(), weight: 1.0 };
        let was = stamps(&u);
        u.file().write_blocking(|ud_tx| u.set_words(ud_tx, "album:al-1", "discogs", &[w("Dub")], true, 10)).unwrap();
        assert_eq!(moved(&u, was), (true, false), "a service's words");
        for (what, write) in [
            ("a track's words by hand", Box::new(|u: &UserData| u.file().write_blocking(|ud_tx| u.set_track_words(ud_tx, "tr-1", "genre", Some(&["Jazz".to_string()][..]))).unwrap()) as Box<dyn Fn(&UserData)>),
            ("a household's album tag", Box::new(|u: &UserData| assert!(u.file().write_blocking(|ud_tx| u.add_tag(ud_tx, "al-1", "evening")).unwrap()))),
            ("the Catalogue sheet: a kind written", Box::new(|u: &UserData| u.file().write_blocking(|ud_tx| u.set_import_choice(ud_tx, "words:write:style", "1")).unwrap())),
            ("the Catalogue sheet: a source off", Box::new(|u: &UserData| u.file().write_blocking(|ud_tx| u.set_import_choice(ud_tx, "words:off:genre", "lastfm")).unwrap())),
            ("the Catalogue sheet: aliases", Box::new(|u: &UserData| u.file().write_blocking(|ud_tx| u.set_import_choice(ud_tx, "words:aliases:genre", "[]")).unwrap())),
        ] {
            let was = stamps(&u);
            write(&u);
            assert_eq!(moved(&u, was), (false, true), "{what}");
        }
    }
}

#[cfg(test)]
mod turn {
    use std::time::Duration;
    use cratarr_store::intake::Pause;
    use cratarr_store::journal::Journal;
    use tokio::time::Instant;
    use std::sync::Arc;

    use cratarr_outside::app::turn::ACOUSTID;
    use cratarr_outside::app::turn::BANDCAMP;
    use cratarr_outside::app::turn::MUSICBRAINZ;
    use cratarr_outside::app::turn::Paused;
    use cratarr_outside::app::turn::Turn;
    use crate::app::listening_data::UserDataImports;

    /// DS3 (DI01's `a_pause_reads_back_after_reopening`): AcoustID held until t0+600, Bandcamp for its bot check's day (its own
    /// deadline), MusicBrainz until t0+30, each in its `source_pauses` row as the turn sets it, a shorter hold later leaving the longer.
    /// The server stops and starts at t0+60 (the journal's file opened again): AcoustID holds to t0+600, MusicBrainz to nothing,
    /// Bandcamp to its day, and nothing is asked before its kept deadline. Bandcamp switched on again: its row is gone, in memory and in
    /// the file. One kept while the clock ran ahead is cut to its `longest`, never lengthened. Never a row for slskd, nor a hold in the
    /// user data (R4: one place says a source's hold).
    #[tokio::test(start_paused = true)]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn a_pause_reads_back_after_reopening() {
        let _one = cratarr_store::app::switches::TEST_STATE.read().await;
        let t0 = 1_800_000_000;
        let clock = cratarr_core::run::clock::Clock::at(t0);
        let d = std::env::temp_dir().join(format!("cratarr-turn-ds3-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("journal.sqlite");
        // R4: the user data the switches keep, row by row, as the holds begin (K6: read as values).
        let switches = cratarr_store::app::switches::user_data_for_tests();
        let choices = switches.import_choices("").unwrap();
        let made = |journal: &Arc<Journal>| {
            let turns = (Turn::with_clock(ACOUSTID, clock), Turn::with_clock(BANDCAMP, clock), Turn::with_clock(MUSICBRAINZ, clock));
            for turn in [&turns.0, &turns.1, &turns.2] {
                turn.keep(journal.clone());
            }
            turns
        };
        let start = Instant::now();
        {
            let journal = Arc::new(Journal::open(Some(&file)).unwrap());
            let (acoustid, bandcamp, musicbrainz) = made(&journal);
            acoustid.heard(true, Some(Duration::from_secs(600)));
            bandcamp.hold_until(t0 + 86_400, None);
            musicbrainz.heard(true, Some(Duration::from_secs(30)));
            acoustid.heard(true, Some(Duration::from_secs(100)));
            let rows = journal.pauses().unwrap();
            let read: Vec<(&str, i64, bool)> = rows.iter().map(|p| (p.source.as_str(), p.until, p.own)).collect();
            // O4: a second limit answer in the run doubles the wait it held, to its most (600 s, then 900 s), never below what it said.
            assert_eq!(read, [("acoustid", t0 + 900, false), ("bandcamp", t0 + 86_400, true), ("musicbrainz", t0 + 30, false)], "the run's doubled wait, to its most");
            assert_eq!(rows[0].why.as_deref(), Some("AcoustID asked Cratarr to wait"));
        }

        // The server stops and starts at t0+60: the journal's file opened again, each turn made anew.
        tokio::time::advance(Duration::from_secs(60)).await;
        let journal = Arc::new(Journal::open(Some(&file)).unwrap());
        let (acoustid, bandcamp, musicbrainz) = made(&journal);
        assert_eq!([acoustid.paused_until(), bandcamp.paused_until(), musicbrainz.paused_until()], [Some(t0 + 900), Some(t0 + 86_400), None]);
        assert_eq!(acoustid.take_within(false, Duration::from_secs(10)).await, Err(Paused { source: "acoustid", until: t0 + 900, unreachable: false }), "not asked before its deadline");
        musicbrainz.turn().await;
        assert!(Instant::now() - start < Duration::from_secs(61), "MusicBrainz's hold is past: asked at once");
        acoustid.turn().await;
        assert!(Instant::now() - start >= Duration::from_secs(900), "AcoustID asked at {:?}", Instant::now() - start);

        // Bandcamp switched off and on again (V8): its hold lifted in memory and in the file; a restart takes up nothing.
        bandcamp.lift(None);
        assert_eq!((bandcamp.paused_until(), journal.pause("bandcamp").unwrap()), (None, None), "its row gone");
        assert_eq!(Turn::with_clock(BANDCAMP, clock).take_up(&journal), None);

        // Kept while the clock ran ahead: cut to its longest as it is taken up, in its row too, never lengthened.
        let now = clock.now_secs();
        journal.write_blocking(|tx| journal.set_pause(tx, &Pause { source: "bandcamp".into(), until: now + 30 * 86_400, why: None, own: true })).unwrap();
        let again = Turn::with_clock(BANDCAMP, clock);
        assert_eq!(again.take_up(&journal), Some(now + 86_400));
        assert_eq!(journal.pause("bandcamp").unwrap().map(|p| p.until), Some(now + 86_400), "cut in its row");

        assert!(journal.pauses().unwrap().iter().all(|p| p.source != "slskd"), "no row for slskd: its 429 is busy, never a pause");
        assert_eq!(switches.import_choices("").unwrap(), choices, "no hold kept in the user data: its rows as they were");
        drop(journal);
        std::fs::remove_dir_all(&d).ok();
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod userdata_testing {
    use cratarr_domain::ids::AccountId;
    use super::super::*;
    use cratarr_store::userdata::UserData;
    use crate::app::listening_data::UserDataAnnotations;

    /// The songs `me` starred.
    pub fn my_songs(u: &UserData) -> Vec<String> {
        u.starred(&AccountId::from_raw("me"), Kind::Song).unwrap()
    }
}

#[cfg(test)]
mod userdata_tests {
    use cratarr_domain::ids::AccountId;
    use rusqlite::Connection;
    use super::super::*;
    use cratarr_store::userdata::testing::ANNOTATION_BEFORE;
    use cratarr_store::userdata::testing::fresh;
    use cratarr_store::userdata::testing::key;
    use crate::app::listening_data::testing::my_songs;
    use cratarr_store::userdata::Starred;
    use cratarr_store::userdata::UserData;
    use crate::app::listening_data::{UserDataAnnotations, UserDataPlays, UserDataImports, UserDataScrobbles};

    #[test]
    fn play_stats_are_a_users_count_and_last_play() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-1", "pid1"), "al-1", &[], 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-1", "pid1"), "al-1", &[], 200)).unwrap();
        let s = u.play_stats(&AccountId::from_raw("me"), &["tr-1".to_string(), "tr-2".to_string()]).unwrap();
        assert_eq!(s.get("tr-1"), Some(&(2, Some(200))));
        assert!(!s.contains_key("tr-2"), "never played");
    }

    #[test]
    fn every_track_heard_is_logged_once_and_only_a_counted_one_counts() {
        let u = UserData::open(None).unwrap();
        assert_eq!(u.heard_from(&AccountId::from_raw("me")).unwrap(), None, "the log starts empty");
        let skip = Heard { ended: Ended::Skipped, counts: false, heard_secs: Some(12.0), length_secs: Some(240.0), event: Some("e1".into()), ..Heard::counted(100) };
        assert!(u.file().write_blocking(|ud_tx| u.record(ud_tx, &AccountId::from_raw("me"), ("tr-1", "pid1"), "al-1", &[], &skip)).unwrap());
        assert!(!u.file().write_blocking(|ud_tx| u.record(ud_tx, &AccountId::from_raw("me"), ("tr-1", "pid1"), "al-1", &[], &skip)).unwrap(), "the same report again: one row");
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-2", "pid2"), "al-1", &[], 200)).unwrap();
        let log = u.heard_since(&AccountId::from_raw("me"), 0).unwrap();
        assert_eq!(log.iter().map(|l| (l.song.as_str(), l.ended, l.counted)).collect::<Vec<_>>(), [("tr-1", Ended::Skipped, false), ("tr-2", Ended::Finished, true)]);
        assert_eq!(log[0].heard_secs, Some(12.0));
        let s = u.play_stats(&AccountId::from_raw("me"), &["tr-1".to_string(), "tr-2".to_string()]).unwrap();
        assert!(!s.contains_key("tr-1"), "a skip is no play");
        assert_eq!(s.get("tr-2"), Some(&(1, Some(200))));
        assert_eq!(u.heard_from(&AccountId::from_raw("me")).unwrap(), Some(100));
        let imported = Heard { counts: false, context: Some("listenbrainz".into()), event: Some("lb".into()), ..Heard::counted(10) };
        u.file().write_blocking(|ud_tx| u.record(ud_tx, &AccountId::from_raw("me"), ("tr-1", "pid1"), "al-1", &[], &imported)).unwrap();
        assert_eq!(u.heard_from(&AccountId::from_raw("me")).unwrap(), Some(100), "an import's older rows are no live history");
        assert!(u.heard_since(&AccountId::from_raw("me"), 150).unwrap().len() == 1 && u.heard_since(&AccountId::from_raw("you"), 0).unwrap().is_empty());
    }

    /// The owner, 2026-12-20 ("Count, scrobble past floor"): a play cut short by a tap after a second counts in the history, as
    /// played for the time it got (2026-11-02), but is not scrobbled; one heard past the services' floor is. Red first: both went.
    #[test]
    fn a_play_cut_after_a_second_counts_but_never_scrobbles() {
        let u = UserData::open(None).unwrap();
        let me = AccountId::from_raw("me");
        u.file().write_blocking(|ud_tx| u.set_scrobble_target(ud_tx, &me, "listenbrainz", "me", "{}")).unwrap();
        let cut = Heard { event: Some("c1".into()), heard_secs: Some(1.0), length_secs: Some(209.0), ended: Ended::Stopped, ..Heard::counted(500) };
        assert!(u.file().write_blocking(|ud_tx| u.record(ud_tx, &me, ("tr-1", "pid1"), "al-1", &[], &cut)).unwrap());
        assert_eq!(u.heard_since(&me, 0).unwrap().iter().map(|l| l.counted).collect::<Vec<_>>(), [true], "counted in the history");
        assert!(u.due_scrobbles(i64::MAX, 10).unwrap().is_empty(), "never scrobbled");
        let heard = Heard { event: Some("c2".into()), heard_secs: Some(120.0), length_secs: Some(209.0), ended: Ended::Stopped, ..Heard::counted(800) };
        assert!(u.file().write_blocking(|ud_tx| u.record(ud_tx, &me, ("tr-1", "pid1"), "al-1", &[], &heard)).unwrap());
        assert_eq!(u.due_scrobbles(i64::MAX, 10).unwrap().len(), 1, "heard past half: scrobbled");
    }

    #[test]
    fn counts_from_before_are_ones_own() {
        let (dir, file) = fresh("own-counts");
        // The annotation table as it was before one's own plays were kept apart.
        let old = Connection::open(&file).unwrap();
        old.execute_batch(&format!(
            "{ANNOTATION_BEFORE}
             INSERT INTO annotation (user, item, kind, pid, play_count, play_date) VALUES ('me', 'tr-1', 'song', 'p1', 5, 300);
             INSERT INTO annotation (user, item, kind, rating) VALUES ('me', 'al-1', 'album', 4);"
        ))
        .unwrap();
        drop(old);
        let u = UserData::open(Some(&file)).unwrap();
        let a = &u.get(&AccountId::from_raw("me"), Kind::Song, &["tr-1".into()]).unwrap()["tr-1"];
        assert_eq!((a.play_count, a.play_date, a.own_count, a.own_date), (5, Some(300), 5, Some(300)), "filled from the counts");
        let b = &u.get(&AccountId::from_raw("me"), Kind::Album, &["al-1".into()]).unwrap()["al-1"];
        assert_eq!((b.own_count, b.own_date, b.rating), (0, None, 4));
        // Opened again after a followed play: nothing filled twice.
        let along = Heard { event: Some("f1".into()), followed: true, ..Heard::counted(400) };
        u.file().write_blocking(|ud_tx| u.record(ud_tx, &AccountId::from_raw("me"), ("tr-1", "p1"), "al-1", &[], &along)).unwrap();
        drop(u);
        let u = UserData::open(Some(&file)).unwrap();
        let a = &u.get(&AccountId::from_raw("me"), Kind::Song, &["tr-1".into()]).unwrap()["tr-1"];
        assert_eq!((a.play_count, a.play_date, a.own_count, a.own_date), (6, Some(400), 5, Some(300)));
        drop(u);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_week_before_the_log_is_written_once_from_the_last_plays_and_counted_nothing_again() {
        let u = UserData::open(None).unwrap();
        let day = 86_400;
        let first = 30 * day;
        // Last plays: one in the week before the log, one before that, one after the log began (told by a player too).
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-1", "pid1"), "al-1", &[], first - 2 * day)).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-2", "pid2"), "al-1", &[], first - 9 * day)).unwrap();
        u.db().execute("DELETE FROM plays", []).unwrap();
        let told = Heard { event: Some("e1".into()), ..Heard::counted(first) };
        u.file().write_blocking(|ud_tx| u.record(ud_tx, &AccountId::from_raw("me"), ("tr-3", "pid3"), "al-1", &[], &told)).unwrap();
        u.backfill_week().unwrap();
        u.backfill_week().unwrap();
        let log = u.heard_since(&AccountId::from_raw("me"), 0).unwrap();
        assert_eq!(log.iter().map(|l| (l.song.as_str(), l.at, l.context.as_deref())).collect::<Vec<_>>(), [("tr-1", first - 2 * day, Some("backfill:annotation")), ("tr-3", first, None)], "once, only the week before");
        assert!(log[0].counted && log[0].ended == Ended::Finished);
        assert_eq!(u.heard_from(&AccountId::from_raw("me")).unwrap(), Some(first), "the log as told still begins with the player's row");
        let s = u.play_stats(&AccountId::from_raw("me"), &["tr-1".to_string()]).unwrap();
        assert_eq!(s.get("tr-1"), Some(&(1, Some(first - 2 * day))), "counted nothing again");
    }

    #[test]
    fn the_albums_used_are_those_played_or_rated() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-1", "pid1"), "al-1", &[], 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_rating(ud_tx, &AccountId::from_raw("me"), Kind::Album, "al-2", 4)).unwrap();
        let mut told = u.subscribe_starred();
        u.file().write_blocking(|ud_tx| u.set_starred(ud_tx, &AccountId::from_raw("me"), Kind::Album, &["al-3".to_string()], true)).unwrap();
        // Every change told, whoever made it (the live channel passes it on to the account's pages).
        assert_eq!(told.try_recv().unwrap(), Starred { user: AccountId::from_raw("me"), kind: "album", items: vec!["al-3".into()], on: true });
        let used = u.used(&AccountId::from_raw("me"), Kind::Album).unwrap();
        assert_eq!((used["al-1"].play_count, used["al-1"].play_date, used["al-1"].rating), (1, Some(100), 0));
        assert_eq!((used["al-2"].play_count, used["al-2"].rating), (0, 4));
        assert!(!used.contains_key("al-3"), "only starred: not used");
        assert!(u.used(&AccountId::from_raw("you"), Kind::Album).unwrap().is_empty(), "per user");
    }

    #[test]
    fn stars_keep_their_first_time_and_go_on_unstar() {
        let u = UserData::open(None).unwrap();
        let ids = vec!["tr-1".to_string()];
        u.file().write_blocking(|ud_tx| u.set_starred(ud_tx, &AccountId::from_raw("me"), Kind::Song, &ids, true)).unwrap();
        let first = u.get(&AccountId::from_raw("me"), Kind::Song, &ids).unwrap()["tr-1"].starred_at;
        assert!(first.is_some());
        u.file().write_blocking(|ud_tx| u.set_starred(ud_tx, &AccountId::from_raw("me"), Kind::Song, &ids, true)).unwrap();
        assert_eq!(u.get(&AccountId::from_raw("me"), Kind::Song, &ids).unwrap()["tr-1"].starred_at, first);
        assert_eq!(my_songs(&u), ids);
        u.file().write_blocking(|ud_tx| u.set_starred(ud_tx, &AccountId::from_raw("me"), Kind::Song, &ids, false)).unwrap();
        assert!(my_songs(&u).is_empty());
        assert!(u.get(&AccountId::from_raw("you"), Kind::Song, &ids).unwrap().is_empty(), "per user");
    }

    #[test]
    fn a_play_counts_on_song_album_and_artists() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-1", "pid1"), "al-x", &["ar-a".into()], 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-1", "pid1"), "al-x", &["ar-a".into()], 50)).unwrap();
        let song = &u.get(&AccountId::from_raw("me"), Kind::Song, &["tr-1".into()]).unwrap()["tr-1"];
        assert_eq!((song.play_count, song.play_date), (2, Some(100)), "the latest play stays the last played");
        assert_eq!(u.get(&AccountId::from_raw("me"), Kind::Album, &["al-x".into()]).unwrap()["al-x"].play_count, 2);
        assert_eq!(u.get(&AccountId::from_raw("me"), Kind::Artist, &["ar-a".into()]).unwrap()["ar-a"].play_count, 2);
    }

    #[test]
    fn the_panels_album_hearts_become_album_stars() {
        let (dir, file) = fresh("hearts");
        let u = UserData::open(Some(&file)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_starred(ud_tx, &AccountId::from_raw("me"), Kind::Song, &["al-x".into(), "tr-1".into()], true)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_starred(ud_tx, &AccountId::from_raw("me"), Kind::Song, &["al-y".into()], true)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_starred(ud_tx, &AccountId::from_raw("me"), Kind::Album, &["al-y".into()], true)).unwrap();
        drop(u);
        let u = UserData::open(Some(&file)).unwrap();
        let mut albums = u.starred(&AccountId::from_raw("me"), Kind::Album).unwrap();
        albums.sort();
        assert_eq!(albums, ["al-x", "al-y"]);
        assert_eq!(my_songs(&u), ["tr-1"]);
        drop(u);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_import_undone_takes_back_its_plays_stars_and_ratings_where_they_are_still_its_own() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-1", "p"), "al-x", &["ar-a".into()], 500)).unwrap();
        let change = |item: &str, star: bool, rating: u8| ImportChange {
            kind: Kind::Song,
            item: item.into(),
            pid: None,
            add_plays: 7,
            played: Some(100),
            album: Some("al-x".into()),
            artists: vec!["ar-a".into()],
            star: Some((star, Some(5))),
            rating: Some(rating),
            now: Imported { server_item: Some("s".into()), plays: 7, played: Some(100), starred: star, rating },
        };
        u.file().write_blocking(|ud_tx| u.apply_import(ud_tx, key(), &[change("tr-1", true, 4), change("tr-2", true, 3)])).unwrap();
        // Since the import: tr-2's rating changed in Cratarr, so it stays.
        u.file().write_blocking(|ud_tx| u.apply_import(ud_tx, key(), &[ImportChange { add_plays: 0, played: None, star: None, rating: Some(5), now: Imported { rating: 3, ..change("tr-2", true, 3).now }, ..change("tr-2", true, 3) }])).unwrap();
        let undone = u.undo_import(key(), |_| Some(("al-x".into(), vec!["ar-a".into()]))).unwrap();
        assert_eq!(undone, Undone { items: 2, plays: 14, unstarred: 2, unrated: 1 });
        let get = |kind, item: &str| u.get(&AccountId::from_raw("me"), kind, &[item.to_string()]).unwrap().remove(item).unwrap_or_default();
        assert_eq!((get(Kind::Song, "tr-1").play_count, get(Kind::Song, "tr-1").rating), (1, 0), "Cratarr's own play stays");
        assert_eq!(get(Kind::Song, "tr-1").own_count, 1, "and as one's own");
        assert_eq!(get(Kind::Song, "tr-2").rating, 5, "a rating changed since is the user's");
        assert_eq!((get(Kind::Album, "al-x").play_count, get(Kind::Artist, "ar-a").play_count), (1, 1));
        assert_eq!((get(Kind::Album, "al-x").own_count, get(Kind::Artist, "ar-a").own_count), (1, 1));
        assert!(get(Kind::Song, "tr-1").starred_at.is_none());
        assert!(u.imported(key(), Kind::Song, &["tr-1".into()]).unwrap().is_empty(), "forgotten: the next import starts afresh");
    }

    /// SE1 (a write that isn't atomic in effect): an import of the same key landing between the undo's read and its transaction
    /// (`groups` asks the library there, outside the writer) is never forgotten unundone: its plays are taken back, or its row
    /// is kept for a later undo. RED before the fix: the undo deletes every row of the key, the new one's too, and its plays
    /// stay for good.
    #[test]
    fn se1_an_import_landing_during_an_undo_is_never_forgotten_unundone() {
        let u = UserData::open(None).unwrap();
        let change = |item: &str| ImportChange {
            kind: Kind::Song,
            item: item.into(),
            pid: None,
            add_plays: 2,
            played: Some(100),
            album: None,
            artists: Vec::new(),
            star: None,
            rating: None,
            now: Imported { server_item: None, plays: 2, played: Some(100), starred: false, rating: 0 },
        };
        u.file().write_blocking(|ud_tx| u.apply_import(ud_tx, key(), &[change("tr-1")])).unwrap();
        let landed = std::cell::Cell::new(false);
        u.undo_import(key(), |_| {
            if !landed.replace(true) {
                u.file().write_blocking(|ud_tx| u.apply_import(ud_tx, key(), &[change("tr-2")])).unwrap();
            }
            None
        })
        .unwrap();
        assert!(landed.get(), "the second import landed during the undo");
        let plays = |item: &str| u.get(&AccountId::from_raw("me"), Kind::Song, &[item.to_string()]).unwrap().remove(item).unwrap_or_default().play_count;
        assert_eq!(plays("tr-1"), 0, "what the undo read is taken back");
        let kept = !u.imported(key(), Kind::Song, &["tr-2".into()]).unwrap().is_empty();
        assert!(plays("tr-2") == 0 || kept, "tr-2's plays taken back, or its row kept for a later undo: never neither");
    }

    #[test]
    fn a_counted_play_is_queued_for_each_service_and_an_imported_listen_never() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_scrobble_target(ud_tx, &AccountId::from_raw("me"), "listenbrainz", "me-lb", "{}")).unwrap();
        u.file().write_blocking(|ud_tx| u.set_scrobble_target(ud_tx, &AccountId::from_raw("me"), "lastfm", "me-fm", "{}")).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-1", "p"), "al-x", &[], 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("you"), ("tr-1", "p"), "al-x", &[], 100)).unwrap();
        let imported = Heard { counts: false, context: Some("lastfm".into()), event: Some("e".into()), ..Heard::counted(200) };
        u.file().write_blocking(|ud_tx| u.record(ud_tx, &AccountId::from_raw("me"), ("tr-2", "p2"), "al-x", &[], &imported)).unwrap();
        let due = u.due_scrobbles(1_000, 10).unwrap();
        let mut got: Vec<(String, String)> = due.iter().map(|q| (q.target.clone(), q.song.clone())).collect();
        got.sort();
        assert_eq!(got, [("lastfm".to_string(), "tr-1".to_string()), ("listenbrainz".to_string(), "tr-1".to_string())]);
        assert!(due.iter().all(|q| q.user == AccountId::from_raw("me") && q.song == "tr-1"), "the other user has no service; the import is never sent");
        // Failing waits; a refused login stops the service until it is connected again.
        let fm: Vec<i64> = due.iter().filter(|q| q.target == "lastfm").map(|q| q.id).collect();
        u.file().write_blocking(|ud_tx| u.scrobbles_wait(ud_tx, &fm, 5_000, "offline")).unwrap();
        assert_eq!(u.due_scrobbles(1_000, 10).unwrap().len(), 1, "lastfm waits until 5000");
        u.file().write_blocking(|ud_tx| u.scrobble_broken(ud_tx, &AccountId::from_raw("me"), "listenbrainz", "token refused")).unwrap();
        assert!(u.due_scrobbles(10_000, 10).unwrap().iter().all(|q| q.target == "lastfm"), "a stopped service sends nothing");
        let t = u.scrobble_targets(&AccountId::from_raw("me")).unwrap();
        assert_eq!((t[0].target.as_str(), t[0].queued, t[0].waiting.as_deref()), ("lastfm", 1, Some("offline")));
        assert_eq!(t[1].broken.as_deref(), Some("token refused"));
        u.file().write_blocking(|ud_tx| u.set_scrobble_target(ud_tx, &AccountId::from_raw("me"), "listenbrainz", "me-lb", "{}")).unwrap();
        assert_eq!(u.due_scrobbles(1_000, 10).unwrap().len(), 1, "connected again: what waited goes");
        let due = u.due_scrobbles(10_000, 10).unwrap().iter().map(|q| q.id).collect::<Vec<_>>();
        u.file().write_blocking(|ud_tx| u.scrobbled(ud_tx, &due)).unwrap();
        assert!(u.due_scrobbles(10_000, 10).unwrap().is_empty());
        u.file().write_blocking(|ud_tx| u.forget_scrobble_target(ud_tx, &AccountId::from_raw("me"), "lastfm")).unwrap();
        assert_eq!(u.scrobble_targets(&AccountId::from_raw("me")).unwrap().len(), 1);
    }

    /// H1 (SCENARIOS-S3: reads on readers, by type; U1's four pins): the user data's reads go to its kept readers, its writes to
    /// its writer. On a file of its own each: a store in memory keeps no readers (`Turn::Writer`), so only a file shows where a
    /// read goes. A thread lent a reader holds it for a set time, never until the test's own thread says so, so a test that
    /// fails still ends.
    mod h1 {
        use cratarr_domain::ids::AccountId;
        use cratarr_store::userdata::parts::annotations::Kind;
        use cratarr_store::userdata::UserData;
        use cratarr_store::userdata::testing::fresh;
        use crate::app::listening_data::testing::my_songs;
        use cratarr_domain::store::{PATIENCE_MS, readers};
        use std::sync::Barrier;
        use std::time::{Duration, Instant};
        use crate::app::listening_data::UserDataAnnotations;

        /// A user data on a file of its own, in a folder of its own (`name`), and the folder, removed at the end.
        fn on_file(name: &str) -> (UserData, std::path::PathBuf) {
            let (dir, file) = fresh(&format!("h1-{name}"));
            (UserData::open(Some(&file)).unwrap(), dir)
        }

        fn star(u: &UserData, item: &str) {
            u.file().write_blocking(|ud_tx| u.set_starred(ud_tx, &AccountId::from_raw("me"), Kind::Song, &[item.to_string()], true)).unwrap();
        }

        /// Its kept readers: the store's set for the user data on a file (four).
        fn kept() -> usize {
            readers(cratarr_domain::store::StoreName::Userdata, false)
        }

        /// `read`, run while each kept reader is lent to a read of its own on another thread: every one lent first, each given
        /// back after `ms`.
        fn with_every_reader_lent<T>(u: &UserData, ms: u64, read: impl FnOnce() -> T) -> T {
            let lent = Barrier::new(kept() + 1);
            std::thread::scope(|s| {
                for _ in 0..kept() {
                    s.spawn(|| {
                        let _r = u.reader().unwrap();
                        lent.wait();
                        std::thread::sleep(Duration::from_millis(ms));
                    });
                }
                lent.wait();
                read()
            })
        }

        /// H1, pin 1 (green before U1 and after): a write, then a read in one request, sees the write. `set_starred` commits
        /// before it returns, so the read sees it whether the writer reads it (before U1) or a reader does (after).
        #[test]
        fn a_read_after_a_write_sees_it() {
            let (u, dir) = on_file("read-after-write");
            star(&u, "tr-1");
            assert_eq!(my_songs(&u), ["tr-1"]);
            drop(u);
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// H1, pin 2 (green before U1 and after): a long read on a reader holds no write up. A reader kept with its read open for
        /// 1.5 s on another thread, a star is written and committed at once.
        #[test]
        fn a_long_read_holds_no_write_up() {
            let (u, dir) = on_file("long-read");
            let began = Barrier::new(2);
            std::thread::scope(|s| {
                s.spawn(|| {
                    let r = u.reader().unwrap();
                    r.execute_batch("BEGIN").unwrap();
                    let _: i64 = r.query_row("SELECT count(*) FROM annotation", [], |row| row.get(0)).unwrap();
                    began.wait();
                    std::thread::sleep(Duration::from_millis(1_500));
                    r.execute_batch("COMMIT").unwrap();
                });
                began.wait();
                let t = Instant::now();
                star(&u, "tr-2");
                assert!(t.elapsed() < Duration::from_millis(500), "the write waited {:?} for a read", t.elapsed());
            });
            drop(u);
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// H1's red (SCENARIOS-S3 H1: "a request reading its stars answers within 50 ms while a stand-in job holds userdata's
        /// writer"; 500 ms here, against the job's 1.5 s, so a slow machine can't fail it). RED before U1: `starred` takes the
        /// writer and waits the job out. Green with U1, which moves `starred` onto a reader: it answers with what was committed.
        #[test]
        fn a_read_answers_while_a_job_holds_the_writer() {
            let (u, dir) = on_file("writer-held");
            star(&u, "tr-3");
            cratarr_core::db::testing::read_while_written(|| u.db(), || assert_eq!(my_songs(&u), ["tr-3"]));
            drop(u);
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// H1, pin 3, Wait (`Turn::Wait`). RED before U1: `starred` takes the writer, which no reader holds, so it answers at
        /// once. With U1: its four kept readers lent to four reads for 600 ms, the stars read waits its turn and answers once one
        /// is given back, within its patience.
        #[test]
        fn a_read_waits_its_turn_when_every_reader_is_lent() {
            let (u, dir) = on_file("wait");
            star(&u, "tr-4");
            let waited = with_every_reader_lent(&u, 600, || {
                let t = Instant::now();
                assert_eq!(my_songs(&u), ["tr-4"]);
                t.elapsed()
            });
            assert!(waited >= Duration::from_millis(400), "it took no turn: answered in {waited:?} with every reader lent");
            assert!(waited < Duration::from_millis(PATIENCE_MS), "it waited past its patience: {waited:?}");
            drop(u);
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// H1, pin 3, Late (`Turn::Late`; about 2.6 s). RED before U1, as Wait's. With U1: the readers lent past the read's
        /// patience (`PATIENCE_MS`), it goes on waiting (the log says "store late" once) and answers when one is given back,
        /// never an error and never the writer.
        #[test]
        fn a_read_past_its_patience_goes_on_waiting_and_answers() {
            let (u, dir) = on_file("late");
            star(&u, "tr-5");
            let waited = with_every_reader_lent(&u, PATIENCE_MS + 600, || {
                let t = Instant::now();
                assert_eq!(my_songs(&u), ["tr-5"]);
                t.elapsed()
            });
            assert!(waited >= Duration::from_millis(PATIENCE_MS), "it gave up its turn: answered in {waited:?}");
            drop(u);
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// H1, pin 3, Extra (`Turn::Extra`, ST1c1). RED before U1: `starred` asks for the writer this thread already holds, and the
        /// writer's own assert stops it ("the writer asked for … by the thread that holds it"). With U1: the four readers lent
        /// elsewhere and this thread holding the writer (a job's write in progress), its read is given one more reader at once,
        /// as waiting could wait on itself.
        #[test]
        fn a_thread_holding_the_writer_reads_on_an_extra_reader() {
            let (u, dir) = on_file("extra");
            star(&u, "tr-6");
            with_every_reader_lent(&u, 1_000, || {
                let mine = u.db();
                let t = Instant::now();
                assert_eq!(my_songs(&u), ["tr-6"]);
                assert!(t.elapsed() < Duration::from_millis(300), "it waited {:?} on itself", t.elapsed());
                drop(mine);
            });
            drop(u);
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// H1, pin 4 (green before U1 and after): a user data in memory keeps no readers (`Turn::Writer`): its reads go on the
        /// writer, and no reader is ever opened.
        #[test]
        fn in_memory_the_writer_reads() {
            let u = UserData::open(None).unwrap();
            star(&u, "tr-7");
            assert_eq!(my_songs(&u), ["tr-7"]);
            assert_eq!(u.userdata_file().readers_opened(), 0, "a store in memory opened a reader");
        }
    }

    /// Writes in separate holds of the writer (`set_scrobble_target`: the target, then its queue told). RED before SE1: the
    /// target stands and its queue was never told.
    #[test]
    fn a_scrobble_target_set_part_way_leaves_nothing() {
        let u = UserData::open(None).unwrap();
        u.userdata_file().fail_write_at_for_tests(Some(2));
        assert!(u.file().write_blocking(|ud_tx| u.set_scrobble_target(ud_tx, &AccountId::from_raw("me"), "lastfm", "someone", "{}")).is_err(), "its second write was failed");
        u.userdata_file().fail_write_at_for_tests(None);
        assert!(u.scrobble_targets(&AccountId::from_raw("me")).unwrap().is_empty(), "no target without its queue told");
    }
}
