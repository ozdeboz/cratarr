//! Reads over the library through the router `main` serves: its genres with the other names they go by, and an account's taste
//! profile. The world is SCENARIOS-DC1b LC11's (`lists_dc1b`): Night Ferry's track 3 by Glass Harbour in MUSIC (and IN), Two
//! Rooms' track 1 by Kite Theory. No outside service is asked. Each test reaches routes no test had reached (0.20's gate:
//! routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::lists_dc1b::{send, world};
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueTracks};
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use cratarr_app::app::app_serve::AppServe;

/// The library's genres with their aliases (the hand-kept list): Night Ferry's file tagged "R&B", which goes by "Rhythm and
/// Blues" and "RnB"; a genre with none is left out.
#[tokio::test]
async fn the_librarys_genres_are_told_with_their_aliases() {
    let l = world("genre-aliases").await;
    let cat = l.w.app.library.catalogue();
    let music = cat.folders().first().expect("MUSIC").0;
    let tags = [("album", "Night Ferry"), ("albumartist", "Glass Harbour"), ("artist", "Glass Harbour"), ("title", "Track 3"), ("tracknumber", "3"), ("genre", "R&B")];
    cat.tag_for_tests(music, &l.night, &tags);
    // As a pass reads it again: a file's new tags come with its new time, which the library and the crates' facts go by.
    let read = cat.db_for_tests().execute("UPDATE files SET mtime = mtime + 1 WHERE folder = ?1 AND rel = ?2", rusqlite::params![music.number(), l.night]).unwrap();
    assert_eq!(read, 1, "Night Ferry's file");
    cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
    l.w.served.refresh(crate::run::job::Builder::Job(crate::run::job::Job::for_tests())).unwrap();
    let (status, aliases) = send(&l.w, &l.w.session("alice"), Method::GET, "/api/genres/aliases", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{aliases}");
    assert_eq!(aliases, json!({ "R&B": ["Rhythm and Blues", "RnB"] }));
}

/// alice's taste profile: her heart on Night Ferry's track 3 and her "Late" (it and Two Rooms' track 1) make it; nothing avoided.
#[tokio::test]
async fn an_accounts_taste_profile_counts_its_sources() {
    let l = world("taste").await;
    l.made(Some("alice"), "Late", &[l.night.clone(), l.two.clone()]).await;
    let alice = l.w.session("alice");
    let (status, _) = send(&l.w, &alice, Method::POST, &format!("/api/track/cratarr/{}/favorite?on=true", l.night_song), Value::Null).await;
    assert!(status.is_success(), "{status}");
    let (status, profile) = send(&l.w, &alice, Method::GET, "/api/history/profile", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{profile}");
    let taste = &profile["taste"];
    assert_eq!((&taste["sources"]["favourites"], &taste["sources"]["playlists"], &taste["tracks"]), (&json!(1), &json!(2), &json!(2)), "{profile}");
    assert_eq!(profile["avoid"]["tracks"], 0, "{profile}");
}
