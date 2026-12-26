//! An administrator's reads through the router `main` serves: the records waiting in an Incoming library, what Lidarr looks for
//! (none here), and what is logged by area, raised for a while. The world is SCENARIOS-DC1b LC11's (`lists_dc1b`): Signal in IN,
//! Night Ferry in MUSIC and IN. No outside service is asked. Each test reaches routes no test had reached (0.20's gate:
//! routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::lists_dc1b::{send, world};

/// Every record waiting in IN, for Health's "Records waiting for you": Night Ferry, a duplicate of MUSIC's copy, and Signal.
#[tokio::test]
async fn the_records_waiting_in_incoming_are_listed() {
    let l = world("intake-waiting").await;
    let record = |song: &str| l.w.served.library.songs_by_id(&[song.to_string()]).unwrap().pop().expect("the song").album_id;
    let incoming = l.in_key.rsplit('/').next().unwrap();
    let (status, waiting) = send(&l.w, &l.w.session("me"), Method::GET, "/api/intake/waiting", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{waiting}");
    let night = json!({ "source": "cratarr", "album": record(&l.night_song), "title": "Night Ferry", "artist": "Glass Harbour", "library": incoming, "verdict": "duplicate" });
    let signal = json!({ "source": "cratarr", "album": record(&l.signal_song), "title": "Signal", "artist": "Glass Harbour", "library": incoming });
    assert_eq!(waiting, json!([night, signal]));
}

/// What Lidarr looks for and fetches now: none without Lidarr, for the administrator and for alice alike.
#[tokio::test]
async fn without_lidarr_nothing_is_watched() {
    let l = world("requests-watching").await;
    for who in ["me", "alice"] {
        let (status, watching) = send(&l.w, &l.w.session(who), Method::GET, "/api/requests/watching", Value::Null).await;
        assert_eq!((status, watching), (StatusCode::OK, Value::Null), "{who}");
    }
}

/// What is logged by area (decision 0045), raised for a while and back to the base: playon at debug for an hour, then the base
/// again at once; an area no one has is refused. The way to change it is `main`'s; here one that changes nothing.
#[tokio::test]
async fn what_is_logged_is_raised_for_a_while_and_put_back() {
    let l = world("log-levels").await;
    cratarr_core::diagnostics::keep_levels(cratarr_core::diagnostics::base_directives(), |_| Ok(()));
    let me = l.w.session("me");
    let (status, base) = send(&l.w, &me, Method::GET, "/api/diagnostics/levels", Value::Null).await;
    assert_eq!((status, &base["until"]), (StatusCode::OK, &Value::Null), "{base}");
    assert!(base["areas"].as_array().is_some_and(|a| a.contains(&json!("playon"))), "{base}");
    let (status, raised) = send(&l.w, &me, Method::PUT, "/api/diagnostics/levels", json!({ "areas": { "playon": "debug" }, "hours": 1 })).await;
    assert_eq!((status, &raised["now"]["playon"]), (StatusCode::OK, &json!("debug")), "{raised}");
    assert!(raised["until"].as_i64().is_some(), "{raised}");
    let (status, read) = send(&l.w, &me, Method::GET, "/api/diagnostics/levels", Value::Null).await;
    assert_eq!((status, &read["now"]), (StatusCode::OK, &raised["now"]), "{read}");
    let (status, refused) = send(&l.w, &me, Method::PUT, "/api/diagnostics/levels", json!({ "areas": { "nowhere": "debug" } })).await;
    assert!(status.is_client_error(), "{status} {refused}");
    let (status, back) = send(&l.w, &me, Method::PUT, "/api/diagnostics/levels", json!({})).await;
    assert_eq!((status, &back["now"], &back["until"]), (StatusCode::OK, &base["now"], &Value::Null), "{back}");
}
