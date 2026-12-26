//! Listening history from ListenBrainz (decision 0064, amended 2026-10-23: the owner chose Jellyfin's history to fill
//! the log; Jellyfin kept none, and its ListenBrainz plugin sent every listen there). An account's listens are read
//! from ListenBrainz's public API (no token: a user's listens are public), each matched to a song of Cratarr's library
//! and logged as heard: finished, not counted (the plays they were reached the counts by Jellyfin's import already),
//! context `listenbrainz`. A listen's own id (its time and recording) makes an import safe to run again. One import
//! (decision 0067): found by the shared matcher (`app::import`), previewed before, undone as a whole (by its context).
//! It goes in by the one routine for listens (`import::into_history`): one the history has from anywhere is not added
//! twice, and that includes every listen Cratarr itself sent to ListenBrainz.

#[cfg(test)]
use cratarr_domain::ids::AccountId;
#[cfg(test)]
use std::sync::Arc;
#[cfg(test)]
use cratarr_listening::app::import::Matcher;

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_listening::app::listenbrainz::testing::love;
    use cratarr_store::catalogue::normalise::FolderRules;
    use cratarr_catalogue::catalogue_ext::served::ServedRow;
    use cratarr_discography::serve::served_library::FolderRows;
    use cratarr_store::userdata::parts::annotations::Heard;
    use cratarr_listening::app::listenbrainz::CONTEXT;
    use cratarr_listening::app::listenbrainz::Listen;
    use cratarr_listening::app::listenbrainz::SOURCE;
    use cratarr_listening::app::listenbrainz::into_log;
    use cratarr_listening::app::listenbrainz::loves_in;
    use cratarr_listening::app::listenbrainz::undo;
    use cratarr_listening::app::listenbrainz::undo_loves;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueTracks};
    use cratarr_listening::app::listening_data::{UserDataAnnotations, UserDataPlays};

    /// One song served, Hunter by Björk; its id and a matcher that knows it.
    fn one_song(name: &str) -> (std::path::PathBuf, Arc<cratarr_served::serve::Serve>, String, Matcher) {
        let d = std::env::temp_dir().join(format!("cratarr-listenbrainz-{name}-{}", std::process::id()));
        let file = "Björk/Homogenic (1997)/01 Hunter.mp3";
        std::fs::create_dir_all(d.join(file).parent().unwrap()).unwrap();
        std::fs::write(d.join(file), file).unwrap();
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap());
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let track = cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), file).unwrap();
        let serve = cratarr_served::serve::Serve::open_on(None, &|_| None, cat).unwrap();
        let tags = [("title", "Hunter"), ("artist", "Björk"), ("albumartist", "Björk"), ("album", "Homogenic"), ("date", "1997"), ("tracknumber", "1")];
        let row = ServedRow { rel: file.into(), track: Some(track), size: 1, mtime: 1, tags: tags.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..ServedRow::default() };
        cratarr_discography::serve::served_library::refresh(&serve.library, &[FolderRows { folder: cratarr_domain::ids::FolderKey::of_row(0), root: d.display().to_string(), rows: vec![row] }], &FolderRules::default()).unwrap();
        let song = cratarr_rules::ids::song(track);
        let mut songs = Matcher::default();
        songs.add(&song, "Hunter", Some("Björk"), "Homogenic", None, Some(250.0));
        (d, serve, song, songs)
    }

    fn listen(at: i64, msid: &str, player: Option<&str>) -> Listen {
        Listen { at, msid: msid.into(), recording: None, artist: "Björk".into(), title: "Hunter".into(), release: None, duration_ms: Some(250_000), player: player.map(Into::into) }
    }

    /// LF.8: loves become the import's stars, through the one routine Last.fm's import uses, under ListenBrainz's own source; a
    /// preview stars nothing; the undo takes them back.
    #[test]
    fn loved_feedback_becomes_the_imports_stars() {
        let (d, serve, song, songs) = one_song("loves");
        let loves = [love(5_000, None, "Björk", "Hunter", None), love(6_000, None, "Nobody", "Missing", None)];
        let said = loves_in(&serve.userdata, &songs, "me", "lb-user", &loves, true).unwrap();
        assert_eq!((said.items, said.found), (2, 1));
        assert!(serve.userdata.starred(&AccountId::from_raw("me"), cratarr_store::userdata::parts::annotations::Kind::Song).unwrap().is_empty(), "a preview stars nothing");
        loves_in(&serve.userdata, &songs, "me", "lb-user", &loves, false).unwrap();
        assert_eq!(serve.userdata.starred(&AccountId::from_raw("me"), cratarr_store::userdata::parts::annotations::Kind::Song).unwrap(), [song.clone()]);
        assert_eq!(undo_loves(&serve.userdata, "me", "lb-user").unwrap(), 1);
        assert!(serve.userdata.starred(&AccountId::from_raw("me"), cratarr_store::userdata::parts::annotations::Kind::Song).unwrap().is_empty());
        assert_eq!(SOURCE, "listenbrainz");
        let one = ["loves_into", "_stars("].concat();
        assert_eq!(cratarr_test_utils::code::production(include_str!("../../../listening/src/app/listenbrainz.rs")).matches(one.as_str()).count(), 1, "ListenBrainz's loves through it");
        assert_eq!(cratarr_test_utils::code::production(include_str!("../../../listening/src/app/lastfm.rs")).matches(one.as_str()).count(), 2, "its home, and Last.fm's loves through it");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_listen_cratarr_sent_comes_back_as_the_play_it_was_not_a_second_one() {
        let (d, serve, song, songs) = one_song("sent");
        let (pid, album, artists) = serve.library.play_targets(&song).unwrap().unwrap();
        // A live play: no event of ListenBrainz's to know it by, as `plays` is unique on nothing else.
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.record(ud_tx, &AccountId::from_raw("me"), (&song, &pid), &album, &artists, &Heard { event: Some("the-players-own".into()), ..Heard::counted(1_000) })).unwrap();
        let back = [listen(1_000, "m1", Some("Cratarr"))];
        let said = into_log(&serve.library, &serve.userdata, &songs, "me", &back, true).unwrap();
        assert_eq!((said.found, said.new), (1, 0), "the preview says it is there");
        let brought = into_log(&serve.library, &serve.userdata, &songs, "me", &back, false).unwrap();
        assert_eq!((brought.found, brought.new), (1, 0));
        let log = serve.userdata.heard_since(&AccountId::from_raw("me"), 0).unwrap();
        assert_eq!(log.len(), 1, "one row, Insights' plays and the taste as they were");
        assert_eq!(undo(&serve.userdata, "me").unwrap(), 0, "and nothing an Undo would take");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_listen_the_history_has_not_comes_in_once_however_often_it_is_imported() {
        let (d, serve, _, songs) = one_song("new");
        let old = [listen(1_000, "m1", Some("Jellyfin")), listen(9_000, "m2", None)];
        assert_eq!(into_log(&serve.library, &serve.userdata, &songs, "me", &old, true).unwrap().new, 2, "a preview writes nothing");
        assert!(serve.userdata.heard_since(&AccountId::from_raw("me"), 0).unwrap().is_empty());
        assert_eq!(into_log(&serve.library, &serve.userdata, &songs, "me", &old, false).unwrap().new, 2);
        assert_eq!(into_log(&serve.library, &serve.userdata, &songs, "me", &old, true).unwrap().new, 0, "run again it brings nothing");
        assert_eq!(into_log(&serve.library, &serve.userdata, &songs, "me", &old, false).unwrap().new, 0);
        let log = serve.userdata.heard_since(&AccountId::from_raw("me"), 0).unwrap();
        assert_eq!(log.iter().map(|l| (l.at, l.counted, l.context.as_deref())).collect::<Vec<_>>(), [(1_000, false, Some(CONTEXT)), (9_000, false, Some(CONTEXT))], "finished, not counted, its context how its Undo finds it");
        assert_eq!(undo(&serve.userdata, "me").unwrap(), 2);
        std::fs::remove_dir_all(&d).ok();
    }
}
