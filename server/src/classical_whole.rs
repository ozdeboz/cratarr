//! Classical's composers through the router `main` serves (0.10, 0.12): the composers of the library's classical records, one
//! composer's records by their key, and their works. The world is SCENARIOS-DC1b LC11's (`lists_dc1b`): Night Ferry marked
//! classical by hand; with no MusicBrainz works, its album artist, Glass Harbour, is its composer (keyed by name). No outside
//! service is asked. Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::lists_dc1b::{Late, send, world};

/// Night Ferry marked classical by the administrator: its record's id (`al-<n>`).
async fn night_ferry_classical(l: &Late) -> String {
    let record = l.w.served.library.songs_by_id(std::slice::from_ref(&l.night_song)).unwrap().pop().expect("Night Ferry's song").album_id;
    let path = format!("/api/albums/cratarr/{record}/classical");
    let (status, marked) = send(&l.w, &l.w.session("me"), Method::PUT, &path, json!({ "mark": "classical" })).await;
    assert_eq!(status, StatusCode::OK, "{marked}");
    record
}

/// The composers alice reads: Glass Harbour, Night Ferry's album artist, its composer.
async fn glass_harbour(l: &Late) -> Value {
    let (status, composers) = send(&l.w, &l.w.session("alice"), Method::GET, "/api/classical/composers", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{composers}");
    let list = composers.as_array().unwrap_or_else(|| panic!("{composers}"));
    list.iter().find(|c| c["name"] == "Glass Harbour").unwrap_or_else(|| panic!("Glass Harbour among {composers}")).clone()
}

/// The composer's key in an address: a `name:` key's space escaped.
fn addressed(key: &Value) -> String {
    key.as_str().unwrap_or_else(|| panic!("a key: {key}")).replace('%', "%25").replace(' ', "%20")
}

/// The composers of the library's classical records: Glass Harbour, by name (no MusicBrainz sort name), one record.
#[tokio::test]
async fn the_classical_records_composers_are_listed() {
    let l = world("classical-composers").await;
    night_ferry_classical(&l).await;
    let composer = glass_harbour(&l).await;
    assert_eq!((&composer["records"], &composer["sort_name"]), (&json!(1), &Value::Null), "{composer}");
    assert!(composer["key"].as_str().is_some_and(|k| k.starts_with("name:")), "keyed by name: {composer}");
}

/// A composer's classical records by their key: Glass Harbour's one, Night Ferry; a key no composer has, none.
#[tokio::test]
async fn a_composers_records_are_read_by_their_key() {
    let l = world("classical-composer").await;
    let record = night_ferry_classical(&l).await;
    let composer = glass_harbour(&l).await;
    let alice = l.w.session("alice");
    let (status, theirs) = send(&l.w, &alice, Method::GET, &format!("/api/classical/composers/{}", addressed(&composer["key"])), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{theirs}");
    assert_eq!(theirs, json!({ "key": composer["key"], "name": "Glass Harbour", "records": [record] }));
    let (status, _) = send(&l.w, &alice, Method::GET, "/api/classical/composers/name:nobody", Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "no such composer");
}

/// A composer's works: none for one known by name alone (no MusicBrainz works); a key no composer has, none.
#[tokio::test]
async fn a_composers_works_are_listed() {
    let l = world("classical-works").await;
    night_ferry_classical(&l).await;
    let composer = glass_harbour(&l).await;
    let alice = l.w.session("alice");
    let (status, works) = send(&l.w, &alice, Method::GET, &format!("/api/classical/composers/{}/works", addressed(&composer["key"])), Value::Null).await;
    assert_eq!((status, works), (StatusCode::OK, json!([])));
    let (status, _) = send(&l.w, &alice, Method::GET, "/api/classical/composers/name:nobody/works", Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "no such composer");
}
