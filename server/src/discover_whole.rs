//! One's Discover through the router `main` serves: a suggestion said no to or hidden, an artist said no to, the exclusions listed
//! and taken back, a suggestion wanted, Discover looked up again. The suggestions are a look's, kept as a look keeps them. The
//! outside services are stand-ins: MusicBrainz answers as it did when asked for the releases of a release group it does not have
//! (`tests/fixtures/recorded`, releases-of-an-unknown-group: a 404 with its JSON body), the suggestion's group made up; any other ask
//! is refused. A want's MusicBrainz asks are counted, a look with no service connected asks none. Each test reaches routes no test
//! had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use cratarr_domain::ids::{AccountId, AlbumKey};
use serde_json::{Value, json};

use crate::whole_router::Whole;
use cratarr_discover::discover_data::DiscoverData;

/// A release group's id, the suggestion's.
const GROUP: &str = "00000000-0000-4000-8000-0000000000d1";

/// The one suggestion's key.
fn key() -> AlbumKey {
    AlbumKey::of(Some(GROUP), "Glass Harbour", "Harbour Lights")
}

/// A server with alice and bob on it, alice's last look having suggested one album, Glass Harbour's Harbour Lights.
async fn with_a_suggestion(name: &str) -> Whole {
    suggested(Whole::open(name).await)
}

/// `w` with alice and bob on it, alice's last look having suggested one album, Glass Harbour's Harbour Lights.
fn suggested(w: Whole) -> Whole {
    w.served.accounts.users.create("alice", "alice pw", false).unwrap();
    w.served.accounts.users.create("bob", "bob pw", false).unwrap();
    let suggestion = json!({
        "key": key().as_str(), "album": "Harbour Lights", "artist": "Glass Harbour", "artist_key": "glass harbour", "year": 2012,
        "release_group": GROUP, "cover": null, "links": [], "new_artist": true, "why": [], "sources": ["listenbrainz"], "bandcamp": null,
        "artist_mbid": null, "credited": [], "artist_photo": false,
    });
    serde_json::from_value::<cratarr_discover::app::discover::Suggestion>(suggestion.clone()).expect("a suggestion as a look keeps it");
    let found = json!({ "at": 1, "albums": [suggestion], "notes": [] });
    w.served.userdata.file().write_blocking(|ud_tx| w.served.userdata.set_discover_found(ud_tx, &AccountId::from_raw("alice"), 1, &found.to_string())).unwrap();
    w
}

/// `user`'s exclusions: (album key, how) and the artists' (name, key).
async fn excluded(w: &Whole, user: &str) -> (Vec<(String, String)>, Vec<(String, String)>) {
    let (status, answer) = w.json(&w.session(user), Method::GET, "/api/discover/excluded", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let pairs = |list: &str, a: &str, b: &str| answer[list].as_array().unwrap().iter().map(|e| (e[a].as_str().unwrap().to_string(), e[b].as_str().unwrap().to_string())).collect();
    (pairs("albums", "key", "how"), pairs("artists", "artist", "key"))
}

/// An exclusion taken back by `asked` (`key` an album's, `artist` an artist's key).
async fn take_back(w: &Whole, user: &str, asked: (&str, &str)) {
    let url = reqwest::Url::parse_with_params("http://cratarr/api/discover/excluded", [asked]).unwrap();
    let (status, answer) = w.json(&w.session(user), Method::DELETE, &format!("{}?{}", url.path(), url.query().unwrap()), Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
}

/// A suggestion said no to is excluded, alice's alone, with its undo; taken back, it is excluded no more. One she was never
/// suggested is refused.
#[tokio::test]
async fn a_suggestion_said_no_to_is_excluded_and_taken_back() {
    let w = with_a_suggestion("dc-no").await;
    let (status, no) = w.json(&w.session("alice"), Method::POST, "/api/discover/no", json!({ "key": key().as_str() })).await;
    assert_eq!((status, no["undo"].as_str()), (StatusCode::OK, Some(format!("du:no:{}", key().as_str()).as_str())), "{no}");
    assert_eq!(excluded(&w, "alice").await, (vec![(key().as_str().to_string(), "no".to_string())], vec![]));
    assert_eq!(excluded(&w, "bob").await, (vec![], vec![]), "alice's, not bob's");
    let (status, refused) = w.json(&w.session("bob"), Method::POST, "/api/discover/no", json!({ "key": key().as_str() })).await;
    assert!(status.is_client_error(), "never suggested to bob: {status} {refused}");
    take_back(&w, "alice", ("key", key().as_str())).await;
    assert_eq!(excluded(&w, "alice").await, (vec![], vec![]));
}

/// A suggestion hidden is excluded as hidden, its artist not held against it.
#[tokio::test]
async fn a_suggestion_hidden_is_excluded_its_artist_not() {
    let w = with_a_suggestion("dc-hide").await;
    let (status, hidden) = w.json(&w.session("alice"), Method::POST, "/api/discover/hide", json!({ "key": key().as_str() })).await;
    assert_eq!((status, hidden["undo"].as_str()), (StatusCode::OK, Some(format!("du:hidden:{}", key().as_str()).as_str())), "{hidden}");
    assert_eq!(excluded(&w, "alice").await, (vec![(key().as_str().to_string(), "hidden".to_string())], vec![]));
}

/// An artist said no to is left out by the name it was said to, alice's alone; taken back by their key, left out no more.
#[tokio::test]
async fn an_artist_said_no_to_is_left_out_and_taken_back() {
    let w = with_a_suggestion("dc-artist").await;
    let (status, no) = w.json(&w.session("alice"), Method::POST, "/api/discover/artist/Glass%20Harbour/not", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{no}");
    assert!(no["undo"].as_str().is_some_and(|u| u.starts_with("du:artist:")), "{no}");
    let (albums, artists) = excluded(&w, "alice").await;
    assert_eq!((albums.len(), artists.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>()), (0, vec!["Glass Harbour"]));
    assert_eq!(excluded(&w, "bob").await, (vec![], vec![]), "alice's, not bob's");
    take_back(&w, "alice", ("artist", &artists[0].1)).await;
    assert_eq!(excluded(&w, "alice").await, (vec![], vec![]));
}

/// The stand-ins' answer to an ask of `source` at `path`: MusicBrainz' 404 for the releases of a group it does not have, as
/// recorded; any other ask refused.
fn answer(source: &str, _path: &str) -> Option<(u16, String)> {
    (source == "musicbrainz").then(|| cratarr_core::app::recorded::answered("musicbrainz/releases-of-an-unknown-group"))
}

/// A server as `with_a_suggestion`'s with its data folder, as `main` has one, its outside services the stand-ins (`answer`): what a
/// request or a look asks of them is counted, never sent.
async fn with_a_suggestion_and_data(name: &str) -> (Whole, cratarr_core::app::reach::stand_ins::StandIns) {
    let stand_ins = cratarr_core::app::reach::stand_ins::StandIns::set(std::sync::Arc::new(|a: &cratarr_core::app::reach::stand_ins::Asked| answer(a.source, &a.path))).await;
    (suggested(Whole::open_own_with_data(name).await), stand_ins)
}

/// A suggestion wanted: alice's request for its album, approved at once with no one's yes, under her room (AL02), the record's
/// read begun beside it, asking MusicBrainz alone; wanted again, the same request.
#[tokio::test]
async fn a_suggestion_wanted_is_requested() {
    let (w, stand_ins) = with_a_suggestion_and_data("dc-want").await;
    let alice = w.session("alice");
    let want = || w.json(&alice, Method::POST, "/api/discover/want", json!({ "key": key().as_str() }));
    let (status, wanted) = want().await;
    assert_eq!(status, StatusCode::OK, "{wanted}");
    let r = &wanted["request"];
    assert_eq!((r["user"].as_str(), r["album"].as_str(), r["artist"].as_str(), r["release_group"].as_str()), (Some("alice"), Some("Harbour Lights"), Some("Glass Harbour"), Some(GROUP)), "{wanted}");
    assert_eq!(r["status"], "approved", "no approval per request: {wanted}");
    assert_ne!(r["fetched"].as_str(), Some(cratarr_requests::app::requests::WAITS_FOR_ROOM), "under her room, not waiting: {wanted}");
    assert_eq!(wanted["task"]["kind"], "record:read", "{wanted}");
    let (status, again) = want().await;
    assert_eq!((status, &again["request"]["id"]), (StatusCode::OK, &r["id"]), "the open request is the answer: {again}");
    assert!(stand_ins.asked().iter().all(|a| a.source == "musicbrainz"), "{:?}", stand_ins.asked());
}

/// Discover looked up again: answered at once with the look's task, which ends without a fault and keeps a new look in place of
/// the last; with no listening service connected and an empty library, nothing is asked of any.
#[tokio::test]
async fn discover_is_looked_up_again() {
    let (w, stand_ins) = with_a_suggestion_and_data("dc-refresh").await;
    let (status, started) = w.json(&w.session("alice"), Method::POST, "/api/discover/refresh", Value::Null).await;
    assert_eq!((status, started["task"]["kind"].as_str()), (StatusCode::ACCEPTED, Some("discover")), "{started}");
    let looked = || w.served.userdata.discover_found(&AccountId::from_raw("alice")).unwrap().is_some_and(|(at, _)| at != 1);
    for _ in 0..100 {
        if looked() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(looked(), "a new look kept");
    let (_, tasks) = w.json(&w.session("alice"), Method::GET, "/api/tasks", Value::Null).await;
    let task = tasks["tasks"].as_array().unwrap().iter().find(|t| t["id"] == started["task"]["id"]).cloned().unwrap_or_default();
    assert!(task["error"].is_null(), "{tasks}");
    assert_eq!(stand_ins.asked(), [], "nothing asked");
}

/// The stand-ins answer as MusicBrainz does: a want's read asks for the releases of the suggestion's release group, which MusicBrainz
/// does not have (its id made up), answered as the 404 recorded from the service (`recorded`).
#[test]
fn discovers_stand_in_answers_as_recorded() {
    let (status, body) = answer("musicbrainz", "/ws/2/release").expect("answered");
    let made: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    assert_eq!((status, cratarr_core::app::recorded::unlike(&made, &cratarr_core::app::recorded::recorded("musicbrainz/releases-of-an-unknown-group"))), (404, Vec::<String>::new()));
}
