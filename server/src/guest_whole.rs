//! The guest page through the router `main` serves (decision 0079): switched on in Settings by the administrator with alice its
//! host, a guest at home gives a name, sees what alice plays, searches the library, opens a record and asks for a track, the
//! request waiting for alice's answer. The world is SCENARIOS-DC1b LC11's (`lists_dc1b`): Night Ferry's track 3 by Glass
//! Harbour. No outside service is asked. Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::lists_dc1b::{Late, send, world};
use crate::whole_router::Whole;

/// The guest page is one setting for the whole process (`runtime`'s): one test at a time has it on.
static PORTAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The guest page switched on in Settings by the administrator, alice its host (the player she listens on); held until `off`.
#[allow(clippy::await_holding_invalid_type, reason = "the guest page is the process's one setting: one test at a time has it on (PORTAL)")]
async fn on(w: &Whole) -> tokio::sync::MutexGuard<'static, ()> {
    let one = PORTAL.lock().await;
    let (status, saved) = send(w, &w.session("me"), Method::PUT, "/api/settings/server-runtime", json!({ "guest": { "on": true, "host": { "user": "alice" } } })).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["guest"], json!({ "on": true, "host": { "user": "alice" } }), "{saved}");
    one
}

/// The guest page switched off again, as it was.
#[allow(clippy::await_holding_invalid_type, reason = "the guest page is the process's one setting: one test at a time has it on (PORTAL)")]
async fn off(w: &Whole, _one: tokio::sync::MutexGuard<'static, ()>) {
    let (status, saved) = send(w, &w.session("me"), Method::PUT, "/api/settings/server-runtime", json!({ "guest": { "on": false } })).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
}

/// A guest's request from a phone on the home network, with their cookie once they have one: the answer's status, the cookie it
/// gives, and its body as JSON (the guest page's own tests' way, `guest::testing`).
async fn guest(w: &Whole, method: Method, path: &str, cookie: Option<&str>, body: Value) -> (StatusCode, Option<String>, Value) {
    let (home, body) = (std::net::Ipv4Addr::new(192, 168, 1, 20).to_string(), (!body.is_null()).then_some(body));
    cratarr_api::serve::guest::testing::send(&w.router, method.as_str(), path, &home, cookie, body).await
}

/// A guest named Sam: their cookie.
async fn sam(w: &Whole) -> String {
    let (status, cookie, hello) = guest(w, Method::POST, "/api/guest/hello", None, json!({ "name": " Sam " })).await;
    assert_eq!((status, hello["name"].as_str()), (StatusCode::OK, Some("Sam")), "named trimmed: {hello}");
    let cookie = cookie.expect("the guest's cookie");
    assert!(cookie.starts_with("cratarr-guest="), "{cookie}");
    cookie
}

/// alice's phone, connected as hers, playing Night Ferry's track 3: its command channel, kept open while the test runs.
async fn alice_plays(l: &Late) -> cratarr_playing::app::playon::Commands {
    let who = cratarr_domain::serve::who::Who { user: "alice".into(), admin: false, scope: cratarr_domain::serve::who::Scope::Control, home: true };
    let on = &l.w.app.play_on;
    let phone = on.connect_app("alices-phone", None, &cratarr_domain::serve::who::Acting::of(&who)).unwrap();
    let track = cratarr_base::app::playon_base::QueueTrack { source: "cratarr".into(), id: l.night_song.clone(), name: "Track 3".into(), ..Default::default() };
    let cratarr = cratarr_domain::serve::who::Acting::Cratarr;
    on.command("alices-phone", cratarr_base::app::playon_base::Command::play(vec![track], 0, 0), &cratarr).await.unwrap();
    let version = on.get("alices-phone", &cratarr).unwrap().queue_version;
    let report = cratarr_playing::app::playon::Report { index: 0, version: Some(version), position_ms: 60_000, playing: true, ..Default::default() };
    on.report("alices-phone", report, &cratarr).unwrap();
    phone
}

/// The guest page switched on in Settings: a guest at home gives a name and sees what alice, the host, plays (never the copy's
/// place on the disk); switched off, nothing is there.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the guest page is the process's one setting: one test at a time has it on (PORTAL)")]
async fn a_guest_at_home_gives_a_name_and_sees_what_the_host_plays() {
    let l = world("guest-now").await;
    let _phone = alice_plays(&l).await;
    let one = on(&l.w).await;
    let me = sam(&l.w).await;
    let (status, _, now) = guest(&l.w, Method::GET, "/api/guest/now", Some(&me), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{now}");
    assert_eq!((now["track"]["id"].as_str(), now["track"]["name"].as_str(), now["playing"].as_bool()), (Some(l.night_song.as_str()), Some("Track 3"), Some(true)), "{now}");
    assert_eq!(now["track"].get("from"), None, "a library's id is a place on the disk: {now}");
    off(&l.w, one).await;
    assert_eq!(guest(&l.w, Method::GET, "/api/guest/now", Some(&me), Value::Null).await.0, StatusCode::NOT_FOUND, "off: nothing is here");
}

/// A guest searches the library and opens a record found: Night Ferry, its track 3, each with its cover.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the guest page is the process's one setting: one test at a time has it on (PORTAL)")]
async fn a_guest_searches_the_library_and_opens_a_record() {
    let l = world("guest-search").await;
    let one = on(&l.w).await;
    let me = sam(&l.w).await;
    let (status, _, found) = guest(&l.w, Method::GET, "/api/guest/search?q=night", Some(&me), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{found}");
    let record = found["albums"].as_array().expect("albums").iter().find(|a| a["name"] == "Night Ferry").expect("Night Ferry found").clone();
    assert!(found["tracks"].as_array().expect("tracks").iter().any(|t| t["id"] == l.night_song.as_str()), "its track 3: {found}");
    let path = format!("/api/guest/albums/{}", record["id"].as_str().unwrap());
    let (status, _, opened) = guest(&l.w, Method::GET, &path, Some(&me), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{opened}");
    assert_eq!((opened["name"].as_str(), opened["artist"].as_str()), (Some("Night Ferry"), Some("Glass Harbour")), "{opened}");
    assert_eq!(opened["tracks"].as_array().map(|t| t.iter().map(|t| t["name"].as_str().unwrap_or_default()).collect::<Vec<_>>()), Some(vec!["Track 3"]), "{opened}");
    assert!(opened["cover"].is_string(), "{opened}");
    off(&l.w, one).await;
}

/// A guest asks for a library track: it waits for alice's answer, never straight in her queue, and the guest's own list shows it
/// waiting.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the guest page is the process's one setting: one test at a time has it on (PORTAL)")]
async fn a_guests_request_waits_for_the_hosts_answer() {
    let l = world("guest-ask").await;
    let _phone = alice_plays(&l).await;
    let one = on(&l.w).await;
    let me = sam(&l.w).await;
    let ask = json!({ "track": { "source": "cratarr", "id": l.night_song }, "how": "next" });
    let (status, _, asked) = guest(&l.w, Method::POST, "/api/guest/queue-requests", Some(&me), ask).await;
    assert_eq!((status, asked["state"].as_str()), (StatusCode::OK, Some("pending")), "{asked}");
    let waiting = l.w.app.play_on.requests.waiting_for("alice", None);
    assert_eq!(waiting.iter().map(|r| (r.player.as_str(), r.track.name.as_str())).collect::<Vec<_>>(), [("alices-phone", "Track 3")], "alice answers it");
    let (status, _, mine) = guest(&l.w, Method::GET, "/api/guest/queue-requests", Some(&me), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{mine}");
    assert_eq!(mine.as_array().map(|m| m.iter().map(|r| (r["track"]["name"].as_str(), r["state"].as_str())).collect::<Vec<_>>()), Some(vec![(Some("Track 3"), Some("pending"))]), "{mine}");
    off(&l.w, one).await;
}
