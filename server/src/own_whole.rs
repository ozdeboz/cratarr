//! One's own through the router `main` serves (decision 0051): one's devices forgotten, by oneself or by an administrator, and
//! one's plays, told by a player and deleted. Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::whole_router::Whole;

/// A server with alice's and bob's phones known as theirs and offline now, as a device is between uses.
async fn with_offline_phones(name: &str) -> Whole {
    let w = Whole::open_with_users(name).await;
    for user in ["alice", "bob"] {
        let who = cratarr_domain::serve::who::Who { user: user.into(), admin: false, scope: cratarr_domain::serve::who::Scope::Control, home: true };
        drop(w.app.play_on.connect_app(&format!("{user}s-phone"), None, &cratarr_domain::serve::who::Acting::of(&who)).unwrap());
    }
    w
}

/// The players known now, by name.
fn players(w: &Whole) -> Vec<String> {
    let mut names: Vec<String> = w.app.play_on.list(&cratarr_domain::serve::who::Acting::Cratarr).into_iter().map(|p| p.name).collect();
    names.sort();
    names
}

/// One forgets one's own device, never another's (not found, as if none were there); a device still connected is not forgotten.
#[tokio::test]
async fn one_forgets_ones_own_device_never_anothers() {
    let w = with_offline_phones("own-device").await;
    let (alice, bob) = (w.session("alice"), w.session("bob"));
    assert_eq!(w.json(&bob, Method::DELETE, "/api/me/devices/alices-phone", Value::Null).await.0, StatusCode::NOT_FOUND, "alice's, not bob's");
    assert_eq!(w.json(&alice, Method::DELETE, "/api/me/devices/alices-phone", Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(players(&w), ["bobs-phone"], "alice's phone forgotten");
    let who = cratarr_domain::serve::who::Who { user: "bob".into(), admin: false, scope: cratarr_domain::serve::who::Scope::Control, home: true };
    let _on = w.app.play_on.connect_app("bobs-phone", None, &cratarr_domain::serve::who::Acting::of(&who)).unwrap();
    let (status, refused) = w.json(&bob, Method::DELETE, "/api/me/devices/bobs-phone", Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT, "connected: {refused}");
    assert_eq!(players(&w), ["bobs-phone"], "kept");
}

/// An administrator forgets anyone's device by its account's name; a user may not, and a device not of that account is not
/// found.
#[tokio::test]
async fn an_administrator_forgets_anyones_device() {
    let w = with_offline_phones("users-device").await;
    let (me, alice) = (w.session("me"), w.session("alice"));
    assert_eq!(w.json(&alice, Method::DELETE, "/api/users/bob/devices/bobs-phone", Value::Null).await.0, StatusCode::FORBIDDEN, "the administrators' fence");
    assert_eq!(w.json(&me, Method::DELETE, "/api/users/alice/devices/bobs-phone", Value::Null).await.0, StatusCode::NOT_FOUND, "not alice's");
    assert_eq!(w.json(&me, Method::DELETE, "/api/users/bob/devices/bobs-phone", Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(players(&w), ["alices-phone"]);
}

/// A server whose library holds two of Björk's tracks, `tr-1` and `tr-2`.
fn with_two_tracks(w: &Whole) {
    let row = |n: i64, title: &str| cratarr_catalogue::catalogue_ext::served::ServedRow {
        rel: format!("Björk/Homogenic (1997)/0{n} {title}.flac"),
        track: Some(n),
        duration_ms: Some(200_000),
        tags: [("title".into(), title.into()), ("artist".into(), "Björk".into()), ("album".into(), "Homogenic".into()), ("tracknumber".into(), n.to_string())].into_iter().collect(),
        ..Default::default()
    };
    let rows = vec![row(1, "Hunter"), row(2, "Jóga")];
    cratarr_discography::serve::served_library::refresh(&w.served.library, &[cratarr_discography::serve::served_library::FolderRows { folder: cratarr_domain::ids::FolderKey::of_row(0), root: w.dir().display().to_string(), rows }], &Default::default()).unwrap();
}

/// `user`'s plays of `track`, as their Subsonic app reads them.
async fn plays_of(w: &Whole, user: &str, track: &str) -> u64 {
    let path = format!("/rest/getSong.view?u={user}&p={user}%20pw&v=1.16.1&c=test&f=json&id={track}");
    let (_, answer) = w.send(("accept", "application/json"), Method::GET, &path, axum::body::Body::empty()).await;
    assert_eq!(answer["subsonic-response"]["status"], "ok", "{answer}");
    answer["subsonic-response"]["song"]["playCount"].as_u64().unwrap_or(0)
}

/// `user`'s player tells `events`: the ids the answer says are done.
async fn tell(w: &Whole, user: &str, events: Value) -> Vec<String> {
    let (status, answer) = w.json(&w.session(user), Method::POST, "/api/plays", json!({ "events": events })).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let mut done: Vec<String> = answer["done"].as_array().unwrap_or_else(|| panic!("{answer}")).iter().map(|d| d.as_str().unwrap().to_string()).collect();
    done.sort();
    done
}

/// A play told by a player is kept once, the same play told again done without a second; one that did not count is kept as
/// heard, not played.
#[tokio::test]
async fn a_players_plays_are_kept_once() {
    let w = Whole::open_with_users("plays-told").await;
    with_two_tracks(&w);
    let play = |id: &str, track: &str, counts: bool| json!({ "id": id, "source": "cratarr", "track": track, "at": 1_797_000_000_000_i64, "counts": counts });
    assert_eq!(tell(&w, "alice", json!([play("p1", "tr-1", true), play("p2", "tr-2", false)])).await, ["p1", "p2"]);
    assert_eq!(tell(&w, "alice", json!([play("p1", "tr-1", true)])).await, ["p1"], "told again: done, so the player forgets it");
    assert_eq!((plays_of(&w, "alice", "tr-1").await, plays_of(&w, "alice", "tr-2").await), (1, 0), "once; the one that did not count, none");
    assert_eq!(plays_of(&w, "bob", "tr-1").await, 0, "alice's, not bob's");
}

/// Deleting one's play history deletes one's own plays, said how many; another's stay.
#[tokio::test]
async fn ones_play_history_is_deleted_never_anothers() {
    let w = Whole::open_with_users("history-deleted").await;
    with_two_tracks(&w);
    let play = |id: &str, track: &str| json!({ "id": id, "source": "cratarr", "track": track, "at": 1_797_000_000_000_i64 });
    tell(&w, "alice", json!([play("a1", "tr-1"), play("a2", "tr-2")])).await;
    tell(&w, "bob", json!([play("b1", "tr-1")])).await;
    let (status, removed) = w.json(&w.session("alice"), Method::DELETE, "/api/me/history", Value::Null).await;
    assert_eq!((status, &removed), (StatusCode::OK, &json!({ "removed": 2 })));
    assert_eq!((plays_of(&w, "alice", "tr-1").await, plays_of(&w, "alice", "tr-2").await), (0, 0), "alice's gone");
    assert_eq!(plays_of(&w, "bob", "tr-1").await, 1, "bob's stay");
}
