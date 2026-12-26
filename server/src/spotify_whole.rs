//! One's Spotify through the router `main` serves: the sign-in begun at the account's own Spotify app, the lists its export brought
//! listed and their pictures relayed, the export forgotten, Spotify disconnected. The lists are an export's, taken as an upload takes
//! it: Spotify's Web API itself is not asked here. Spotify's picture hosts are the stand-ins.
//! Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use cratarr_requests::app::spotify::{Album, Artist, Lists, Playlist, Spotify, Track};
use serde_json::Value;

use crate::whole_router::Whole;

/// The account's own Spotify app's Client ID.
const CLIENT: &str = "0123456789abcdef0123456789abcdef";

/// A server with its data folder, so its own Spotify, alice and bob on it, alice's own Spotify app set.
async fn with_spotify(name: &str) -> (Whole, Arc<Spotify>) {
    let w = Whole::open_own_with_data(name).await;
    let sp = w.app.spotify.get().cloned().expect("a data folder opens its Spotify");
    w.served.accounts.users.create("alice", "alice pw", false).unwrap();
    w.served.accounts.users.create("bob", "bob pw", false).unwrap();
    cratarr_requests::app::spotify::set_client(&sp, "alice", CLIENT).unwrap();
    (w, sp)
}

/// Spotify's picture hosts answering a picture of `/image/<id>` by its id, and nothing else.
fn pictures(a: &cratarr_core::app::reach::stand_ins::Asked) -> Option<(u16, String)> {
    Some(match a.path.strip_prefix("/image/") {
        Some(id) if a.source == "spotify" => (200, format!("image/jpeg\npicture of {id}")),
        _ => (404, String::new()),
    })
}

/// alice's export taken: one saved album (its cover on Spotify's picture host), one saved track, one playlist of that track, one
/// followed artist.
fn with_alices_export(sp: &Spotify) {
    let track = Track { id: "t1".into(), title: "Low Tide".into(), artist: "Glass Harbour".into(), album: "Harbour Lights".into(), album_id: Some("a1".into()), ..Default::default() };
    let lists = Lists {
        albums: vec![Album { id: "a1".into(), title: "Harbour Lights".into(), artist: "Glass Harbour".into(), year: Some(2012), cover: Some("https://i.scdn.co/image/a1".into()), ..Default::default() }],
        tracks: vec![track.clone()],
        playlists: vec![Playlist { id: "p1".into(), name: "Evenings".into(), owner: Some("alice-on-spotify".into()), tracks: vec![track], ..Default::default() }],
        artists: vec![Artist { id: "r1".into(), name: "Glass Harbour".into(), photo: Some("https://example.org/r1.jpg".into()) }],
    };
    cratarr_requests::app::spotify::take_export(sp, "alice", "YourLibrary.json", lists, false).unwrap();
}

/// `path`'s answer to `user`, which must be a success.
async fn read(w: &Whole, user: &str, path: &str) -> Value {
    let (status, answer) = w.json(&w.session(user), Method::GET, path, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{path}: {answer}");
    answer
}

/// `key`'s ids in `answer`.
fn ids(answer: &Value, key: &str) -> Vec<String> {
    answer[key].as_array().unwrap_or_else(|| panic!("{key}: {answer}")).iter().map(|i| i["id"].as_str().unwrap().to_string()).collect()
}

/// The sign-in begins at Spotify with the account's own app, coming back to the page's own address; refused for an account with no
/// app of its own, and for a way back Spotify will not take.
#[tokio::test]
async fn spotifys_sign_in_begins_at_the_accounts_own_app() {
    let (w, _) = with_spotify("sp-connect").await;
    let back = "https://cratarr.example.org/api/spotify/callback";
    let (status, answer) = w.json(&w.session("alice"), Method::POST, "/api/spotify/connect", serde_json::json!({ "callback": back })).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let url = reqwest::Url::parse(answer["url"].as_str().unwrap()).unwrap();
    assert_eq!(url.host_str(), Some("accounts.spotify.com"), "{url}");
    let asked: std::collections::HashMap<String, String> = url.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
    assert_eq!((asked.get("client_id").map(String::as_str), asked.get("redirect_uri").map(String::as_str)), (Some(CLIENT), Some(back)), "{url}");
    let (status, refused) = w.json(&w.session("bob"), Method::POST, "/api/spotify/connect", serde_json::json!({ "callback": back })).await;
    assert!(status.is_client_error(), "bob has no app of his own: {status} {refused}");
    let (status, refused) = w.json(&w.session("alice"), Method::POST, "/api/spotify/connect", serde_json::json!({ "callback": "http://cratarr.example.org/api/spotify/callback" })).await;
    assert!(status.is_client_error(), "no https way back: {status} {refused}");
}

/// The export's albums, tracks and artists are listed, the account's own: bob, with none, lists none.
#[tokio::test]
async fn the_exports_albums_tracks_and_artists_are_listed() {
    let (w, sp) = with_spotify("sp-lists").await;
    with_alices_export(&sp);
    let albums = read(&w, "alice", "/api/spotify/albums").await;
    assert_eq!(ids(&albums, "albums"), ["a1"]);
    assert_eq!((albums["albums"][0]["title"].as_str(), albums["albums"][0]["year"].as_i64()), (Some("Harbour Lights"), Some(2012)), "{albums}");
    let tracks = read(&w, "alice", "/api/spotify/tracks").await;
    assert_eq!(ids(&tracks, "tracks"), ["t1"]);
    assert_eq!(tracks["tracks"][0]["album"], "Harbour Lights", "{tracks}");
    let artists = read(&w, "alice", "/api/spotify/artists").await;
    assert_eq!(ids(&artists, "artists"), ["r1"]);
    for (path, key) in [("/api/spotify/albums", "albums"), ("/api/spotify/tracks", "tracks"), ("/api/spotify/artists", "artists")] {
        assert!(ids(&read(&w, "bob", path).await, key).is_empty(), "{path}: alice's, not bob's");
    }
}

/// The export's playlists are listed, and one opened with its tracks; one not among them is not found.
#[tokio::test]
async fn the_exports_playlists_are_listed_and_opened() {
    let (w, sp) = with_spotify("sp-playlists").await;
    with_alices_export(&sp);
    let lists = read(&w, "alice", "/api/spotify/playlists").await;
    assert_eq!(ids(&lists, "playlists"), ["p1"]);
    assert_eq!((lists["playlists"][0]["name"].as_str(), lists["playlists"][0]["of"].as_u64()), (Some("Evenings"), Some(1)), "{lists}");
    let one = read(&w, "alice", "/api/spotify/playlists/p1").await;
    assert_eq!(one["name"], "Evenings", "{one}");
    let (status, none) = w.json(&w.session("bob"), Method::GET, "/api/spotify/playlists/p1", Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "alice's playlist is not bob's: {none}");
}

/// An album's picture relayed from Spotify's picture host as it answers; a picture on another host is never asked, nor one of an
/// album not in the lists.
#[tokio::test]
async fn an_albums_picture_is_relayed_from_spotify() {
    let (w, sp) = with_spotify("sp-cover").await;
    with_alices_export(&sp);
    let stand_ins = cratarr_core::app::reach::stand_ins::StandIns::set(Arc::new(pictures)).await;
    let picture = |path: &str| {
        let req = axum::http::Request::builder().uri(path).header("cookie", w.session("alice")).body(axum::body::Body::empty()).unwrap();
        let router = w.router.clone();
        async move {
            let r = tower::ServiceExt::oneshot(router, req).await.unwrap();
            let (status, kind) = (r.status(), r.headers().get("content-type").map(|v| v.to_str().unwrap().to_string()));
            (status, kind, axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap())
        }
    };
    let (status, kind, bytes) = picture("/api/spotify/cover/album/a1").await;
    assert_eq!((status, kind.as_deref(), &bytes[..]), (StatusCode::OK, Some("image/jpeg"), &b"picture of a1"[..]));
    assert_eq!(picture("/api/spotify/cover/artist/r1").await.0, StatusCode::NOT_FOUND, "another host's picture is not relayed");
    assert_eq!(picture("/api/spotify/cover/album/a9").await.0, StatusCode::NOT_FOUND);
    assert_eq!(stand_ins.asked().iter().map(|a| a.path.as_str()).collect::<Vec<_>>(), ["/image/a1"], "only Spotify's host asked");
}

/// The export's lists forgotten: the albums gone, the account's app kept.
#[tokio::test]
async fn the_exports_lists_are_forgotten() {
    let (w, sp) = with_spotify("sp-forget").await;
    with_alices_export(&sp);
    assert_eq!(read(&w, "alice", "/api/spotify").await["counts"]["albums"], 1);
    let (status, state) = w.json(&w.session("alice"), Method::DELETE, "/api/spotify/import", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!((state["imported"].is_null(), state["counts"]["albums"].as_u64(), state["client_id"].as_str()), (true, Some(0), Some(CLIENT)), "{state}");
    assert!(ids(&read(&w, "alice", "/api/spotify/albums").await, "albums").is_empty());
}

/// Spotify disconnected: the sign-in gone, the export's lists and the app kept.
#[tokio::test]
async fn spotify_is_disconnected_its_lists_kept() {
    let (w, sp) = with_spotify("sp-disconnect").await;
    with_alices_export(&sp);
    sp.store().signed_in("alice", "refresh", "alice-on-spotify", "Alice", 1).unwrap();
    assert_eq!(read(&w, "alice", "/api/spotify").await["live"]["user"], "alice-on-spotify");
    let (status, state) = w.json(&w.session("alice"), Method::DELETE, "/api/spotify", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!((state["live"].is_null(), state["counts"]["albums"].as_u64(), state["client_id"].as_str()), (true, Some(1), Some(CLIENT)), "{state}");
}
