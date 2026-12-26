//! One's listening services through the router `main` serves (decisions 0068 and 0091): ListenBrainz connected by its token,
//! switched off and on, disconnected; a device's plays of other servers' tracks handed over; what plays now told. ListenBrainz is
//! the App's fake (G4): it knows one token, alice's. Its answer to a token it does not know is checked against ListenBrainz's,
//! recorded (`tests/fixtures/recorded`, validate-token-unknown); its answers to a known token and to listens wait for a recording
//! made with a token (the owner's). Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::whole_router::Whole;
use cratarr_listening::app::listening_data::UserDataScrobbles;

/// ListenBrainz' answer to an ask at `path` with `authorization`: a token checked (alice's known), else as sent.
fn answer(path: &str, authorization: Option<&str>) -> (u16, String) {
    if path.ends_with("/validate-token") {
        let known = authorization == Some("Token alice-token");
        (200, if known { json!({ "valid": true, "user_name": "alice-lb" }) } else { json!({ "valid": false }) }.to_string())
    } else {
        (200, json!({ "status": "ok" }).to_string())
    }
}

/// A server whose ListenBrainz knows one token, "alice-token", as the user "alice-lb"; every other ask answered as sent.
async fn with_listenbrainz(name: &str) -> (Whole, Arc<cratarr_outside::app::fake::Fake>) {
    let fake = cratarr_outside::app::fake::Fake::new(Arc::new(|a: &cratarr_core::app::reach::stand_ins::Asked| Some(answer(&a.path, a.authorization.as_deref()))));
    let w = Whole::open_faked(name, &fake).await;
    w.served.accounts.users.create("alice", "alice pw", false).unwrap();
    w.served.accounts.users.create("bob", "bob pw", false).unwrap();
    (w, fake)
}

/// `user`'s services as Settings lists them: (service, name, on).
async fn services(w: &Whole, user: &str) -> Vec<(String, String, bool)> {
    let (status, answer) = w.json(&w.session(user), Method::GET, "/api/scrobble", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer["targets"].as_array().unwrap().iter().map(|t| (t["target"].as_str().unwrap().to_string(), t["name"].as_str().unwrap().to_string(), t["on"].as_bool().unwrap())).collect()
}

/// alice connects ListenBrainz by her token: named as ListenBrainz knows her, hers alone, on.
async fn connect(w: &Whole) {
    let (status, answer) = w.json(&w.session("alice"), Method::POST, "/api/scrobble/listenbrainz", json!({ "token": " alice-token " })).await;
    assert_eq!((status, &answer), (StatusCode::OK, &json!({ "name": "alice-lb" })));
}

/// ListenBrainz connected by a token it knows, as its user, the account's own; a token it does not know refused, nothing kept.
#[tokio::test]
async fn listenbrainz_is_connected_by_its_token() {
    let (w, fake) = with_listenbrainz("lb-connect").await;
    let (status, refused) = w.json(&w.session("bob"), Method::POST, "/api/scrobble/listenbrainz", json!({ "token": "not-a-token" })).await;
    assert!(status.is_client_error(), "{status} {refused}");
    assert!(services(&w, "bob").await.is_empty(), "nothing kept for bob");
    connect(&w).await;
    assert_eq!(services(&w, "alice").await, [("listenbrainz".to_string(), "alice-lb".to_string(), true)]);
    assert!(services(&w, "bob").await.is_empty(), "alice's, not bob's");
    assert_eq!(fake.asked().iter().filter(|a| a.path.ends_with("/validate-token")).count(), 2, "each token asked of ListenBrainz once");
}

/// alice's Last.fm connected as its sign-in's way back keeps it (that way is Last.fm's own sign-in page): as "alice-fm".
fn with_lastfm(w: &Whole) {
    w.served.userdata.file().write_blocking(|ud_tx| w.served.userdata.set_scrobble_target(ud_tx, &cratarr_domain::ids::AccountId::from_raw("alice"), "lastfm", "alice-fm", "{}")).unwrap();
}

/// Each connected service switched off and on again from Settings, by its own path, kept the while; a service the account has
/// not connected not found. Red first: each service's connect route took its path, so the switch answered 405.
#[tokio::test]
async fn a_service_is_switched_off_and_on() {
    let (w, _fake) = with_listenbrainz("lb-switch").await;
    connect(&w).await;
    with_lastfm(&w);
    let alice = w.session("alice");
    for on in [false, true] {
        for service in ["listenbrainz", "lastfm"] {
            let (status, answer) = w.json(&alice, Method::PUT, &format!("/api/scrobble/{service}"), json!({ "on": on })).await;
            assert_eq!(status, StatusCode::NO_CONTENT, "{service} on {on}: {answer}");
        }
        let both = [("lastfm".to_string(), "alice-fm".to_string(), on), ("listenbrainz".to_string(), "alice-lb".to_string(), on)];
        let mut now = services(&w, "alice").await;
        now.sort();
        assert_eq!(now, both);
    }
    assert_eq!(w.json(&w.session("bob"), Method::PUT, "/api/scrobble/listenbrainz", json!({ "on": false })).await.0, StatusCode::NOT_FOUND, "bob has none");
}

/// Each service disconnected from Settings, by its own path, is gone, for its account alone. Red first: each service's connect
/// route took its path, so the disconnect answered 405.
#[tokio::test]
async fn a_service_disconnected_is_gone() {
    let (w, _fake) = with_listenbrainz("lb-forget").await;
    connect(&w).await;
    with_lastfm(&w);
    let (alice, bob) = (w.session("alice"), w.session("bob"));
    assert_eq!(w.json(&bob, Method::DELETE, "/api/scrobble/listenbrainz", Value::Null).await.0, StatusCode::NO_CONTENT, "bob's none: nothing to do");
    assert_eq!(services(&w, "alice").await.len(), 2, "alice's kept");
    for (service, left) in [("listenbrainz", 1), ("lastfm", 0)] {
        assert_eq!(w.json(&alice, Method::DELETE, &format!("/api/scrobble/{service}"), Value::Null).await.0, StatusCode::NO_CONTENT, "{service}");
        assert_eq!(services(&w, "alice").await.len(), left, "{service} gone");
    }
}

/// A device's plays of other servers' tracks, handed over: queued for each service connected, each once by its id, one with no
/// title refused; an account that scrobbles from each device hands nothing over.
#[tokio::test]
async fn a_devices_plays_are_handed_over_once() {
    let (w, _fake) = with_listenbrainz("lb-handed").await;
    connect(&w).await;
    let alice = w.session("alice");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let play = |id: &str, title: &str| json!({ "id": id, "at": now - 600, "artist": "Björk", "title": title, "album": "Homogenic" });
    let hand = |plays: Value| {
        let alice = alice.clone();
        let w = &w;
        async move { w.json(&alice, Method::POST, "/api/scrobbles", json!({ "plays": plays })).await }
    };
    let (status, handed) = hand(json!([play("d1", "Hunter"), play("d2", "")])).await;
    assert_eq!((status, &handed), (StatusCode::OK, &json!({ "queued": 1, "again": 0, "refused": 1 })));
    assert_eq!(hand(json!([play("d1", "Hunter")])).await.1, json!({ "queued": 0, "again": 1, "refused": 0 }), "once by its id");
    let (status, _) = w.json(&alice, Method::PUT, "/api/me/settings", json!({ "base": 0, "settings": { "scrobble": "device" } })).await;
    assert_eq!(status, StatusCode::OK);
    let (status, refused) = hand(json!([play("d3", "Jóga")])).await;
    assert!(status.is_client_error(), "each device scrobbles itself: {status} {refused}");
}

/// What plays now, told by a device: taken (202), an artist and a title needed.
#[tokio::test]
async fn what_plays_now_is_told_with_its_artist_and_title() {
    let (w, _fake) = with_listenbrainz("lb-now").await;
    connect(&w).await;
    let alice = w.session("alice");
    let (status, _) = w.json(&alice, Method::POST, "/api/scrobbles/now", json!({ "artist": "Björk", "title": "Jóga" })).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let (status, refused) = w.json(&alice, Method::POST, "/api/scrobbles/now", json!({ "artist": "Björk", "title": " " })).await;
    assert!(status.is_client_error(), "{status} {refused}");
}

/// ListenBrainz' stand-in answers a token it does not know as ListenBrainz does (`recorded`).
#[test]
fn listenbrainzs_stand_in_answers_an_unknown_token_as_recorded() {
    let (status, body) = answer("/1/validate-token", Some("Token not-a-token"));
    let made: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let (real_status, real) = cratarr_core::app::recorded::answered("listenbrainz/validate-token-unknown");
    let real: Value = serde_json::from_str(&real).unwrap();
    assert_eq!((status, cratarr_core::app::recorded::unlike(&made, &real)), (real_status, Vec::<String>::new()));
}
