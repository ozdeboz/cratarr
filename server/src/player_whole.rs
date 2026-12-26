//! The player Cratarr follows, through the router `main` serves: the playing track hearted, a transport command, the local
//! player's queue handed over, and a sync measurement answered by the player's sample. The world is SCENARIOS-DC1b LC11's
//! (`lists_dc1b`); alice's player is online on Play On as Cratarr's own source reads it, playing Night Ferry's track 3 of its
//! queue (then Signal's), and what it is told is read back (`queue_whole`'s). No outside service is asked. Each test reaches
//! routes no test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::lists_dc1b::{send, world};
use crate::queue_whole::{playing, told};

/// The playing track hearted from the player's controls: Night Ferry's track 3, alice's favourite now.
#[tokio::test]
async fn the_playing_track_is_hearted() {
    let l = world("player-heart").await;
    let (mut rx, _one) = playing(&l, "player-heart").await;
    told(&mut rx).await;
    let (status, state) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/favorite?source=cratarr&on=true", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    let now = &state["now_playing"];
    assert_eq!((now["id"].as_str(), &now["favorite"], &now["player"]), (Some(l.night_song.as_str()), &json!(true), &json!("player-heart")), "{state}");
}

/// A transport command for the player that plays: told to go to the next track; a command no player has, refused.
#[tokio::test]
async fn the_player_is_told_a_transport_command() {
    let l = world("player-next").await;
    let (mut rx, _one) = playing(&l, "player-next").await;
    told(&mut rx).await;
    let alice = l.w.session("alice");
    let (status, answer) = send(&l.w, &alice, Method::POST, "/api/player/next?source=cratarr", Value::Null).await;
    assert_eq!((status, &answer["player"]), (StatusCode::OK, &json!("player-next")), "{answer}");
    let said = told(&mut rx).await;
    assert!(said.iter().any(|c| c["command"] == "next"), "told to go to the next: {said:?}");
    let (status, _) = send(&l.w, &alice, Method::POST, "/api/player/rewind?source=cratarr", Value::Null).await;
    assert!(status.is_client_error(), "no such command: {status}");
}

/// The local player's queue handed to the followed player from its second track: told to play Signal's, 12 seconds in.
#[tokio::test]
async fn the_local_queue_is_handed_over() {
    let l = world("player-handover").await;
    let (mut rx, _one) = playing(&l, "player-handover").await;
    told(&mut rx).await;
    let alice = l.w.session("alice");
    let body = json!({ "ids": [l.night_song, l.signal_song], "index": 1, "position_secs": 12.0 });
    let (status, answer) = send(&l.w, &alice, Method::POST, "/api/player/handover?source=cratarr", body).await;
    assert_eq!((status, &answer["player"]), (StatusCode::OK, &json!("player-handover")), "{answer}");
    let said = told(&mut rx).await;
    let play = said.iter().find(|c| c["command"] == "play").unwrap_or_else(|| panic!("told to play: {said:?}"));
    let at = play["index"].as_u64().and_then(|i| play["tracks"].get(i as usize)).unwrap_or_else(|| panic!("{play}"));
    assert_eq!((at["id"].as_str(), &play["position_ms"]), (Some(l.signal_song.as_str()), &json!(12_000)), "{play}");
}

/// alice's player `name` online on this world's own Play On, the one the sync routes hold (Cratarr's own source reads the
/// process's first, `playing`'s), playing Night Ferry's track 3: what it is told, as it is told it.
fn online_here(l: &crate::lists_dc1b::Late, name: &str) -> tokio::sync::mpsc::UnboundedReceiver<Value> {
    let tracks = json!([{ "source": "cratarr", "id": l.night_song, "name": "Night Ferry", "entry": "e1" }]);
    crate::lists_dc1b::online(&l.w.app.play_on, name, json!({ "version": 1, "tracks": tracks, "entry": "e1", "playing": true, "owner": "alice" }))
}

/// A sync measurement (step 1): the player is asked for a sample and answers it; the measure holds where it was, on Night
/// Ferry's track 3, two seconds in.
#[tokio::test]
async fn a_measurement_holds_the_players_sample() {
    let l = world("player-sample").await;
    // One player test at a time: where this world's Play On is the process's first, its player is the one others' routes follow.
    let _one = crate::artists_dc3a2::Instance::set(&l.w).await;
    let mut rx = online_here(&l, "player-sample");
    told(&mut rx).await;
    let alice = l.w.session("alice");
    let answered = async {
        let asked = async {
            loop {
                let c = rx.recv().await.expect("told");
                if c["command"] == "sample" {
                    break c["id"].as_u64().unwrap_or_else(|| panic!("{c}"));
                }
            }
        };
        let id = tokio::time::timeout(std::time::Duration::from_secs(5), asked).await.expect("asked for a sample");
        let sample = json!({ "id": id, "entry": "e1", "track": format!("cratarr/{}", l.night_song), "playing": true, "position_ms": 2_000.0, "at_ms": 0.0 });
        send(&l.w, &alice, Method::POST, "/api/players/player-sample/sample", sample).await.0
    };
    let ((status, measure), sampled) = tokio::join!(send(&l.w, &alice, Method::GET, "/api/sync/measure", Value::Null), answered);
    assert_eq!(sampled, StatusCode::NO_CONTENT);
    assert_eq!(status, StatusCode::OK, "{measure}");
    // Play On is the process's: other tests' players may be measured beside this one.
    let ours = measure["players"].as_array().into_iter().flatten().find(|p| p["name"] == "player-sample").unwrap_or_else(|| panic!("{measure}"));
    let track = format!("cratarr/{}", l.night_song);
    assert_eq!((ours["track"].as_str(), &ours["entry"], &ours["playing"], &ours["position_ms"]), (Some(track.as_str()), &json!("e1"), &json!(true), &json!(2_000.0)), "{measure}");
    assert!(!measure["silent"].to_string().contains("player-sample"), "{measure}");
}
