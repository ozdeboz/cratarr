//! The queue's own routes through the router `main` serves: tracks added to the account's player's queue, a jump to a track
//! of it, and a playlist made of tracks the queue holds. The world is SCENARIOS-DC1b LC11's (`lists_dc1b`); alice's player is
//! online on Play On as Cratarr's own source reads it, its queue Night Ferry's track 3 then Signal's, playing the first, and
//! what it is told is read back. No outside service is asked. Each test reaches routes no test had reached (0.20's gate:
//! routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::lists_dc1b::{Late, send, world};

/// alice's player `name`, online and playing Night Ferry's track 3 of its queue (then Signal's): what it is told, as it is
/// told it, and the stand-ins' one-test lock, held while the test runs (`playlists_whole`'s way).
pub(crate) async fn playing(l: &Late, name: &str) -> (tokio::sync::mpsc::UnboundedReceiver<Value>, crate::artists_dc3a2::Instance) {
    cratarr_store::app::switches::read_from(l.w.served.userdata.clone());
    let one = crate::artists_dc3a2::Instance::set(&l.w).await;
    let on = cratarr_playing::app::playon::PlayOn::instance().expect("Play On");
    let tracks = json!([
        { "source": "cratarr", "id": l.night_song, "name": "Night Ferry", "entry": "e1" },
        { "source": "cratarr", "id": l.signal_song, "name": "Signal", "entry": "e2" },
    ]);
    let rx = crate::lists_dc1b::online(&on, name, json!({ "version": 1, "tracks": tracks, "entry": "e1", "playing": true, "owner": "alice" }));
    (rx, one)
}

/// What the player was told, each command's own form: until it is told nothing more for a moment.
pub(crate) async fn told(rx: &mut tokio::sync::mpsc::UnboundedReceiver<Value>) -> Vec<Value> {
    let mut said = Vec::new();
    while let Ok(Some(c)) = tokio::time::timeout(std::time::Duration::from_millis(300), rx.recv()).await {
        said.push(c);
    }
    said
}

/// A jump to Signal's track, the second of the queue: the player is told to play from there.
#[tokio::test]
async fn the_player_jumps_to_a_track_of_its_queue() {
    let l = world("queue-jump").await;
    let (mut rx, _one) = playing(&l, "queue-jump").await;
    told(&mut rx).await;
    let (status, jumped) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/queue/jump?source=cratarr", json!({ "id": l.signal_song })).await;
    assert_eq!((status, &jumped["player"]), (StatusCode::OK, &json!("queue-jump")), "{jumped}");
    let said = told(&mut rx).await;
    assert!(said.iter().any(|c| c["command"] == "jump" && c["index"] == 1), "told to play from the second: {said:?}");
    let (status, _) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/queue/jump?source=cratarr", json!({ "id": "tr-none" })).await;
    assert!(status.is_client_error(), "a track not in the queue: {status}");
}

/// Night Ferry's track 3 added last to the queue: the player is told to add it; none given, refused.
#[tokio::test]
async fn a_track_is_added_to_the_players_queue() {
    let l = world("queue-add").await;
    let (mut rx, _one) = playing(&l, "queue-add").await;
    told(&mut rx).await;
    let (status, added) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/queue/add?source=cratarr", json!({ "ids": [l.night_song], "mode": "last" })).await;
    assert_eq!((status, &added["player"]), (StatusCode::OK, &json!("queue-add")), "{added}");
    let said = told(&mut rx).await;
    let it = |c: &Value| c["tracks"].as_array().is_some_and(|t| t.iter().any(|t| t["id"] == l.night_song.as_str()));
    assert!(said.iter().any(|c| c["command"] == "add" && it(c)), "told to add it: {said:?}");
    let (status, _) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/queue/add?source=cratarr", json!({ "ids": [], "mode": "last" })).await;
    assert!(status.is_client_error(), "no track to add: {status}");
}

/// A playlist made of tracks the queue holds, by their ids: both in it, none left out; an Undo made.
#[tokio::test]
async fn a_playlist_is_made_of_the_queues_tracks() {
    let l = world("queue-playlist").await;
    let body = json!({ "name": "From the queue", "ids": [l.night_song, l.signal_song] });
    let (status, made) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/queue/playlist?source=cratarr", body).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert_eq!((&made["added"], &made["left_out"]), (&json!(2), &json!(0)), "{made}");
    assert!(made["playlist"].as_str().is_some_and(|p| !p.is_empty()) && made["undo"].is_string(), "{made}");
}
