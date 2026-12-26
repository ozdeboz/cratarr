//! The library's own routes through the router `main` serves, on Cratarr's own library: its health, a track found by words (the
//! administrators'), the household's tags and their records, a record's resume point forgotten, and a track's file served in
//! ranges. The world is SCENARIOS-DC1b LC11's (`lists_dc1b`): Night Ferry's track 3 by Glass Harbour, in MUSIC. No outside service
//! is asked. Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::lists_dc1b::{send, world};
use cratarr_playing::app::playing_data::PlayingData;
use cratarr_catalogue::catalogue_ext::CatalogueChanges;

/// The library's health: both its databases answer, with the songs and records it serves counted.
#[tokio::test]
async fn the_librarys_health_counts_its_songs_and_records() {
    let l = world("lib-health").await;
    let (status, health) = send(&l.w, &l.w.session("alice"), Method::GET, "/api/library/health", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{health}");
    let (songs, albums) = l.w.served.library.health().unwrap();
    assert_eq!((health["songs"].as_u64(), health["albums"].as_u64()), (Some(songs), Some(albums)), "{health}");
    assert!(songs > 0 && albums > 0, "{health}");
}

/// A track of the library found by words, with the line a playlist would write for it: the administrators' (a playlist's repair).
#[tokio::test]
async fn a_track_is_found_by_words() {
    let l = world("lib-find").await;
    let (status, _) = send(&l.w, &l.w.session("alice"), Method::GET, "/api/library/find?q=night%20ferry", Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "an account's own: refused");
    let (status, found) = send(&l.w, &l.w.session("me"), Method::GET, "/api/library/find?q=night%20ferry", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{found}");
    let track = found.as_array().expect("a list").iter().find(|t| t["id"] == l.night_song.as_str()).unwrap_or_else(|| panic!("Night Ferry's track 3: {found}"));
    assert_eq!((track["title"].as_str(), track["album"].as_str(), track["artist"].as_str()), (Some("Track 3"), Some("Night Ferry"), Some("Glass Harbour")), "{found}");
    assert!(track["line"].as_str().is_some_and(|line| !line.is_empty()), "{found}");
}

/// The household's tags listed with how many records each carries, and the records a tag carries; read by every account.
#[tokio::test]
async fn the_households_tags_are_listed_with_their_records() {
    let l = world("lib-tags").await;
    let record = l.night_ferry();
    let (status, tagged) = send(&l.w, &l.w.session("me"), Method::POST, &format!("/api/library/albums/{record}/tags/late%20night"), Value::Null).await;
    assert!(status.is_success(), "tagged by the administrator: {status} {tagged}");
    let alice = l.w.session("alice");
    let (status, tags) = send(&l.w, &alice, Method::GET, "/api/library/tags", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{tags}");
    assert_eq!(tags["tags"], json!([{ "tag": "late night", "albums": 1 }]), "{tags}");
    let (status, records) = send(&l.w, &alice, Method::GET, "/api/library/tags/late%20night", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{records}");
    assert_eq!(records["albums"], json!([{ "id": record, "name": "Night Ferry", "album_artist": "Glass Harbour" }]), "{records}");
}

/// A record's resume point forgotten: alice's place in Night Ferry gone, her bookmark with it.
#[tokio::test]
async fn a_records_resume_point_is_forgotten() {
    let l = world("lib-resume").await;
    let alice = cratarr_domain::ids::AccountId::from_raw("alice");
    l.w.served.userdata.file().write_blocking(|ud_tx| l.w.served.userdata.set_bookmark(ud_tx, &alice, &l.night_song, None, 90_000, "", None)).unwrap();
    let (cookie, path) = (l.w.session("alice"), format!("/api/library/albums/{}/resume", l.night_ferry()));
    let (status, left) = send(&l.w, &cookie, Method::GET, &path, Value::Null).await;
    assert_eq!((status, left["track"].as_str(), left["position_secs"].as_f64()), (StatusCode::OK, Some(l.night_song.as_str()), Some(90.0)), "{left}");
    let (status, _) = send(&l.w, &cookie, Method::DELETE, &path, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, gone) = send(&l.w, &cookie, Method::GET, &path, Value::Null).await;
    assert_eq!((status, &gone["track"]), (StatusCode::OK, &Value::Null), "{gone}");
    assert!(l.w.served.userdata.bookmarks(&alice).unwrap().is_empty(), "her bookmark gone");
}

/// A track's own file served to a player in byte ranges: the range asked, of the file's whole length.
#[tokio::test]
async fn a_tracks_file_is_served_in_ranges() {
    let l = world("lib-file").await;
    let req = axum::http::Request::builder()
        .uri(format!("/api/library/tracks/{}/file", l.night_song))
        .header("cookie", l.w.session("alice"))
        .header(axum::http::header::RANGE, "bytes=0-99")
        .body(axum::body::Body::empty())
        .unwrap();
    let r = tower::ServiceExt::oneshot(l.w.router.clone(), req).await.unwrap();
    assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
    let file = cratarr_discography::serve::listener::song_path(&l.w.served.library, l.w.served.catalogue(), &l.night_song, l.w.app.library.listener(Some("alice"))).await.unwrap().expect("its file");
    let whole = std::fs::metadata(file).unwrap().len();
    let range = r.headers().get(axum::http::header::CONTENT_RANGE).and_then(|v| v.to_str().ok()).map(str::to_string);
    assert_eq!(range, Some(format!("bytes 0-99/{whole}")));
    assert_eq!(axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap().len(), 100);
}

/// A device's covers and its sounds asked for what changed since the rev it holds: nothing where it stands where the library does
/// (204), and start again where it holds a rev the library never reached (410, with the rev to start from).
#[tokio::test]
async fn a_devices_covers_and_sounds_ask_what_changed() {
    let l = world("lib-index-changes").await;
    let alice = l.w.session("alice");
    let rev = l.w.served.catalogue().index_rev().unwrap();
    for kind in ["covers", "sounds"] {
        let (status, same) = send(&l.w, &alice, Method::GET, &format!("/api/index/{kind}/changes?since={rev}"), Value::Null).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{kind}: {same}");
        let (status, again) = send(&l.w, &alice, Method::GET, &format!("/api/index/{kind}/changes?since={}", rev + 1), Value::Null).await;
        assert_eq!(status, StatusCode::GONE, "{kind}: {again}");
        assert_eq!((again["rev"].as_i64(), again["reset"].as_bool()), (Some(rev), Some(true)), "{kind}: {again}");
    }
}
