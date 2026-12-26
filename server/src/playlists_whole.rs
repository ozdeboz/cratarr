//! A playlist's own routes through the router `main` serves: its facts, its heart, its edits as operations, its spoken names and
//! the voice's lookup by them, its link taken off, and its play on the account's player and the playing track's toggle. Each test
//! reaches routes no test had reached (0.20's gate: routes-untested.txt). The world is SCENARIOS-DC1b LC11's (`lists_dc1b`).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::lists_dc1b::{Late, send, world};

/// alice's "Late", holding Night Ferry's track 3 and Two Rooms' track 1: its id.
async fn late(l: &Late) -> String {
    l.made(Some("alice"), "Late", &[l.night.clone(), l.two.clone()]).await
}

/// A playlist's facts, among the account's: its two tracks never played by her.
#[tokio::test]
async fn a_playlists_facts_are_told() {
    let l = world("pl-stats").await;
    let id = late(&l).await;
    let alice = l.w.session("alice");
    let (status, stats) = send(&l.w, &alice, Method::GET, "/api/playlists/stats", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{stats}");
    assert_eq!(stats[&id]["unplayed"], 2, "{stats}");
}

/// A playlist hearted: the answer says so, and her hearts hold it.
#[tokio::test]
async fn a_playlist_is_hearted() {
    let l = world("pl-heart").await;
    let id = late(&l).await;
    let alice = l.w.session("alice");
    let (status, hearted) = send(&l.w, &alice, Method::POST, &format!("/api/playlists/{id}/favorite?on=true"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{hearted}");
    assert_eq!((&hearted["playlist"], &hearted["favorite"]), (&json!(id), &json!(true)), "{hearted}");
    let (_, hearts) = send(&l.w, &alice, Method::GET, "/api/playlists/favorites", Value::Null).await;
    assert_eq!(hearts[&id], true, "{hearts}");
}

/// A page's edit as an operation: an entry removed, the playlist as it now is answered, nothing refused.
#[tokio::test]
async fn a_playlists_entry_is_removed_by_an_operation() {
    let l = world("pl-ops").await;
    let id = late(&l).await;
    let alice = l.w.session("alice");
    let path = format!("/api/playlists/{id}/ops?source=cratarr");
    let (status, now) = send(&l.w, &alice, Method::POST, &path, json!({ "ops": [] })).await;
    assert_eq!(status, StatusCode::OK, "{now}");
    let entries = now["entries"].as_array().unwrap().clone();
    assert_eq!(entries.len(), 2, "{now}");
    let remove = json!({ "ops": [{ "op": "remove", "op_id": "op-1", "at": 1, "entry": entries[0]["entry"] }] });
    let (status, after) = send(&l.w, &alice, Method::POST, &path, remove).await;
    assert_eq!(status, StatusCode::OK, "{after}");
    assert_eq!((after["entries"].as_array().unwrap().len(), &after["refused"]), (1, &json!([])), "{after}");
    assert_eq!(after["entries"][0], entries[1], "the other entry left");
}

/// The world, alice's "Late" given the spoken name "night drive" by her: the world, the playlist's id and the answer.
async fn named(name: &str) -> (Late, String, Value) {
    let l = world(name).await;
    let id = late(&l).await;
    let (status, set) = send(&l.w, &l.w.session("alice"), Method::PUT, &format!("/api/playlists/{id}/spoken"), json!({ "names": ["night drive"] })).await;
    assert_eq!(status, StatusCode::OK, "{set}");
    (l, id, set)
}

/// A playlist's spoken names set by its owner: an Undo answered for the change.
#[tokio::test]
async fn a_playlists_spoken_names_are_set() {
    let (_world, _, set) = named("pl-spoken").await;
    assert!(set["undo"].is_string(), "an Undo: {set}");
}

/// The voice's lookup by a spoken name: the playlist, its name, what a voice says for it and its tracks; a name nothing fits, none.
#[tokio::test]
async fn a_playlist_is_found_by_its_spoken_name() {
    let (l, id, _) = named("pl-by-name").await;
    let alice = l.w.session("alice");
    let (status, found) = send(&l.w, &alice, Method::GET, "/api/playlists/by-name?name=night%20drive&source=cratarr", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{found}");
    assert_eq!((&found["playlist"], &found["name"], &found["spoken"]), (&json!(id), &json!("Late"), &json!("night drive")), "{found}");
    assert_eq!(found["tracks"].as_array().map(Vec::len), Some(2), "{found}");
    let (status, none) = send(&l.w, &alice, Method::GET, "/api/playlists/by-name?name=tide%20tables&source=cratarr", Value::Null).await;
    assert_eq!((status, &none["playlist"]), (StatusCode::OK, &Value::Null), "{none}");
}

/// A playlist's link to the media servers' shared copy taken off: no link kept.
#[tokio::test]
async fn a_playlists_link_is_taken_off() {
    let l = world("pl-unlink").await;
    let id = l.made(None, "Evening", std::slice::from_ref(&l.night)).await;
    let root = l.w.session("me");
    let path = format!("/api/playlists/{id}/link?target=shared");
    let (status, linked) = send(&l.w, &root, Method::PUT, &path, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{linked}");
    let state = l.w.app.playlists.sync().state_for_tests();
    assert_eq!(state.target_keys_for_tests(), vec![id.clone()], "linked");
    let (status, off) = send(&l.w, &root, Method::DELETE, &path, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{off}");
    assert!(state.target_keys_for_tests().is_empty(), "no link kept");
}

/// alice's player, online on Play On as Cratarr's own source reads it (the process's first, `playon_base::players`), playing
/// `song`: the stand-ins' one-test lock, held while the test runs (`pool_s3e`'s way).
async fn playing(l: &Late, name: &str, song: &str) -> crate::artists_dc3a2::Instance {
    cratarr_store::app::switches::read_from(l.w.served.userdata.clone());
    let one = crate::artists_dc3a2::Instance::set(&l.w).await;
    let on = cratarr_playing::app::playon::PlayOn::instance().expect("Play On");
    let queue = json!({ "version": 1, "tracks": [{ "source": "cratarr", "id": song, "name": "Night Ferry", "entry": "e1" }], "entry": "e1", "playing": true, "owner": "alice" });
    crate::lists_dc1b::online(&on, name, queue);
    one
}

/// A playlist played on the account's player: both its tracks sent there.
#[tokio::test]
async fn a_playlist_is_played_on_the_accounts_player() {
    let l = world("pl-play").await;
    let id = late(&l).await;
    let _one = playing(&l, "pl-play", &l.night_song).await;
    let alice = l.w.session("alice");
    let ask = json!({ "what": { "kind": "playlist", "id": id }, "how": "play", "on": "server" });
    let (status, played) = send(&l.w, &alice, Method::POST, "/api/play?source=cratarr", ask).await;
    assert_eq!(status, StatusCode::OK, "{played}");
    assert_eq!((&played["player"], played["tracks"].as_array().map(Vec::len), &played["total"]), (&json!("pl-play"), Some(2), &json!(2)), "{played}");
}

/// The playing track put in a playlist by its toggle: an Undo answered, and the playlist holds its line.
#[tokio::test]
async fn the_playing_track_is_put_in_a_playlist() {
    let l = world("pl-toggle").await;
    let id = l.made(Some("alice"), "Late", std::slice::from_ref(&l.two)).await;
    let _one = playing(&l, "pl-toggle", &l.night_song).await;
    let alice = l.w.session("alice");
    let (status, state) = send(&l.w, &alice, Method::POST, &format!("/api/playlists/{id}/toggle?source=cratarr&member=true"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert!(state["undo"].is_string(), "an Undo: {state}");
    let lines = l.w.app.playlists.stores().store_for(Some("alice")).unwrap().entries("Late").await.unwrap();
    assert_eq!(lines, [l.two.clone(), l.night.clone()], "Night Ferry's line added");
}

/// What a playlist can be linked to (decision 0014), the administrators': sharing with everyone, the one target set by hand;
/// accounts follow by themselves.
#[tokio::test]
async fn a_playlist_can_be_linked_to_sharing_alone() {
    let l = world("pl-targets").await;
    let (status, _) = send(&l.w, &l.w.session("alice"), Method::GET, "/api/sync/targets", Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "an account's own: refused");
    let (status, targets) = send(&l.w, &l.w.session("me"), Method::GET, "/api/sync/targets", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{targets}");
    assert_eq!(targets, json!([{ "target": "shared", "label": "Shared with everyone" }]));
}
