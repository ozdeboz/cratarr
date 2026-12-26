//! A crate's own toggles and reads through the router `main` serves: its favourites and favourite albums toggles, an artist left
//! out and taken back, and its tempo spread. The world is SCENARIOS-DC1b LC11's (`lists_dc1b`): alice's crate over Glass Harbour
//! holds Night Ferry's track 3 (MUSIC and IN) and Signal's (IN only). No outside service is asked. Each test reaches routes no
//! test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::lists_dc1b::{Late, rows, send, world};

/// alice's crate "Harbour" over Glass Harbour's tracks: its id.
async fn harbour(l: &Late) -> String {
    let conditions = json!([{ "axis": "artist", "not": false, "value": { "kind": "any_of", "values": ["Glass Harbour"] } }]);
    let (status, made) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/crates", json!({ "name": "Harbour", "conditions": conditions })).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    made["id"].as_str().unwrap_or_else(|| panic!("{made}")).to_string()
}

/// The favourites toggle at "only": none of the crate's tracks until alice hearts Night Ferry's track 3 (the page's heart); an Undo
/// made.
#[tokio::test]
async fn a_crates_favourites_toggle_keeps_only_its_favourites() {
    let l = world("crate-favourites").await;
    let id = harbour(&l).await;
    assert_eq!(rows(&l, &id).await, 2, "all its tracks");
    let alice = l.w.session("alice");
    let (status, set) = send(&l.w, &alice, Method::PUT, &format!("/api/crates/{id}/favourites"), json!({ "favourites": "only" })).await;
    assert_eq!(status, StatusCode::OK, "{set}");
    assert_eq!((set["crate"].as_str(), set["favourites"].as_str()), (Some(id.as_str()), Some("only")), "{set}");
    assert!(set["undo"].is_string(), "its Undo: {set}");
    assert_eq!(rows(&l, &id).await, 0, "none a favourite yet");
    let heart = format!("/api/track/{}/{}/favorite?on=true", cratarr_core::source::CRATARR, l.night_song);
    let (status, _) = send(&l.w, &alice, Method::POST, &heart, Value::Null).await;
    assert!(status.is_success(), "{status}");
    assert_eq!(rows(&l, &id).await, 1, "her favourite, Night Ferry's track 3");
}

/// The favourite albums toggle at "only": none of the crate's tracks (no album a favourite); back at "all", all of them.
#[tokio::test]
async fn a_crates_favourite_albums_toggle_keeps_only_their_tracks() {
    let l = world("crate-fav-albums").await;
    let id = harbour(&l).await;
    let (alice, path) = (l.w.session("alice"), format!("/api/crates/{id}/favourite-albums"));
    let (status, set) = send(&l.w, &alice, Method::PUT, &path, json!({ "favourite_albums": "only" })).await;
    assert_eq!(status, StatusCode::OK, "{set}");
    assert_eq!((set["crate"].as_str(), set["favourite_albums"].as_str()), (Some(id.as_str()), Some("only")), "{set}");
    assert_eq!(rows(&l, &id).await, 0, "no album a favourite");
    let (status, set) = send(&l.w, &alice, Method::PUT, &path, json!({ "favourite_albums": "all" })).await;
    assert_eq!((status, set["favourite_albums"].as_str()), (StatusCode::OK, Some("all")), "{set}");
    assert_eq!(rows(&l, &id).await, 2, "all its tracks again");
}

/// An artist the crate leaves out: Glass Harbour, by name, leaves it no tracks; taken back by its key, its tracks are back.
#[tokio::test]
async fn an_artist_left_out_of_a_crate_is_taken_back() {
    let l = world("crate-not-artist").await;
    let id = harbour(&l).await;
    let alice = l.w.session("alice");
    let (status, out) = send(&l.w, &alice, Method::POST, &format!("/api/crates/{id}/not-artist"), json!({ "name": "Glass Harbour" })).await;
    assert_eq!(status, StatusCode::OK, "{out}");
    let left = out["not_artists"].as_array().unwrap_or_else(|| panic!("{out}"));
    assert_eq!((left.len(), left[0]["name"].as_str()), (1, Some("Glass Harbour")), "{out}");
    let key = left[0]["key"].as_str().unwrap_or_else(|| panic!("a key: {out}")).replace('%', "%25").replace(' ', "%20").replace('/', "%2F");
    assert_eq!(rows(&l, &id).await, 0, "its one artist left out");
    let (status, back) = send(&l.w, &alice, Method::DELETE, &format!("/api/crates/{id}/not-artist/{key}"), Value::Null).await;
    assert_eq!((status, &back["not_artists"]), (StatusCode::OK, &json!([])), "{back}");
    assert_eq!(rows(&l, &id).await, 2, "its tracks back");
}

/// The crate's tempo spread, counted on the server: its tracks, none measured yet; with IN off, Night Ferry's alone (MUSIC's).
#[tokio::test]
async fn a_crates_tempo_spread_counts_its_tracks() {
    let l = world("crate-tempo").await;
    let id = harbour(&l).await;
    let alice = l.w.session("alice");
    let (status, tempo) = send(&l.w, &alice, Method::GET, &format!("/api/crates/{id}/tempo"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{tempo}");
    assert_eq!(tempo, json!({ "bands": vec![0; cratarr_rules::crates::TEMPO_BANDS], "with_tempo": 0, "total": 2 }));
    let without = format!("/api/crates/{id}/tempo?without={}", l.in_key.replace('/', "%2F"));
    let (status, tempo) = send(&l.w, &alice, Method::GET, &without, Value::Null).await;
    assert_eq!((status, tempo["total"].as_u64()), (StatusCode::OK, Some(1)), "IN off: {tempo}");
}
