//! Offline play through the router `main` serves, on Cratarr's own library (SCENARIOS-DC1b LC11's world, `lists_dc1b`): a
//! device asks for tracks to keep, and is told, track by track, where to fetch each and as what. No outside service is asked. Each
//! test reaches a route no test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::lists_dc1b::{send, world};

/// Tracks asked for offline as their files (`as: original`), by alice: Night Ferry's track 3 kept as its own file, ready, its type
/// and length told; a track not in the library is told so, in its place; a form not made is refused track by track.
#[tokio::test]
async fn a_devices_tracks_are_prepared_for_offline_play() {
    let l = world("offline-prepare").await;
    let alice = l.w.session("alice");
    let asked = json!({ "tracks": [{ "source": "cratarr", "id": l.night_song }, { "source": "cratarr", "id": "tr-999999" }], "as": "original" });
    let (status, prepared) = send(&l.w, &alice, Method::POST, "/api/offline/prepare", asked).await;
    assert_eq!(status, StatusCode::OK, "{prepared}");
    let length = std::fs::metadata(l.w.dir().join("Glass Harbour/Night Ferry/03 Track 3.wav")).unwrap().len();
    let file = json!({ "url": format!("/api/file/cratarr/{}", l.night_song), "type": "audio/wav", "as": "original", "ready": true, "bytes": length });
    assert_eq!(prepared["tracks"][0]["offline"], true, "{prepared}");
    assert_eq!(prepared["tracks"][0]["file"], file, "{prepared}");
    assert_eq!(
        (&prepared["tracks"][1]["id"], &prepared["tracks"][1]["offline"], &prepared["tracks"][1]["error"]),
        (&json!("tr-999999"), &json!(false), &json!("That track is not in the library.")),
        "{prepared}"
    );
    let aac = json!({ "tracks": [{ "source": "cratarr", "id": l.night_song }], "as": "stream", "form": "aac" });
    let (status, refused) = send(&l.w, &alice, Method::POST, "/api/offline/prepare", aac).await;
    assert_eq!((status, &refused["tracks"][0]["offline"]), (StatusCode::OK, &json!(false)), "{refused}");
    assert_eq!(refused["tracks"][0]["error"], "AAC is not made: ask for ALAC or MP3.", "{refused}");
}
