//! Players through the router `main` serves (Play On): their settings, a player's speaker delay and its sharing, and the clock
//! players sync to. Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::whole_router::Whole;

/// `user`'s phone, connected as theirs: its command channel, kept open while the test runs.
fn phone(w: &Whole, user: &str) -> cratarr_playing::app::playon::Commands {
    let who = cratarr_domain::serve::who::Who { user: user.into(), admin: user == "me", scope: cratarr_domain::serve::who::Scope::Control, home: true };
    w.app.play_on.connect_app(&format!("{user}s-phone"), None, &cratarr_domain::serve::who::Acting::of(&who)).unwrap()
}

/// Play On's settings: the webhooks and Kodis saved and read back, a Kodi's password never shown, a blank one keeping the saved
/// one; an address that is not one refused, nothing saved.
#[tokio::test]
async fn player_settings_are_saved_and_a_kodis_password_never_shown() {
    let w = Whole::open_own_with_data("players-settings").await;
    let me = w.session("me");
    let (status, none) = w.json(&me, Method::GET, "/api/players/settings", Value::Null).await;
    assert_eq!((status, &none["webhooks"], &none["kodi"]), (StatusCode::OK, &json!([]), &json!([])), "{none}");
    // Nothing listens there: what the hook and the Kodi are told goes nowhere.
    let kodi = |password: &str| json!({ "webhooks": ["http://127.0.0.1:9/players"], "kodi": [{ "name": "Den", "url": "http://127.0.0.1:9", "user": "kodi", "password": password }] });
    let (status, saved) = w.json(&me, Method::PUT, "/api/players/settings", kodi("secret")).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert!(!saved.to_string().contains("secret"), "never shown: {saved}");
    assert_eq!((&saved["webhooks"], &saved["kodi"][0]["name"], &saved["kodi"][0]["password_set"]), (&json!(["http://127.0.0.1:9/players"]), &json!("Den"), &json!(true)));
    let (_, again) = w.json(&me, Method::PUT, "/api/players/settings", kodi("")).await;
    assert_eq!(again["kodi"][0]["password_set"], true, "a blank one keeps the saved: {again}");
    let (status, refused) = w.json(&me, Method::PUT, "/api/players/settings", json!({ "webhooks": ["ftp://somewhere"] })).await;
    assert!(status.is_client_error(), "{status} {refused}");
    let (_, read) = w.json(&me, Method::GET, "/api/players/settings", Value::Null).await;
    assert_eq!((&read["webhooks"], read["kodi"].as_array().map(Vec::len)), (&json!(["http://127.0.0.1:9/players"]), Some(1)), "nothing saved by the refused: {read}");
}

/// A player's speaker delay is set by its own account and answered as set; another's player is not theirs to set.
#[tokio::test]
async fn a_players_speaker_delay_is_set_by_its_account() {
    let w = Whole::open_with_users("players-delay").await;
    let _phones = (phone(&w, "alice"), phone(&w, "bob"));
    let (alice, bob) = (w.session("alice"), w.session("bob"));
    let (status, set) = w.json(&alice, Method::PUT, "/api/players/alices-phone/delay", json!({ "ms": 120 })).await;
    assert_eq!((status, &set), (StatusCode::OK, &json!({ "ms": 120 })));
    let (status, refused) = w.json(&bob, Method::PUT, "/api/players/alices-phone/delay", json!({ "ms": 300 })).await;
    assert!(status.is_client_error(), "alice's phone is not bob's: {status} {refused}");
}

/// A player shared with the house by its account, and unshared; another's player is not theirs to share.
#[tokio::test]
async fn a_player_is_shared_by_its_account() {
    let w = Whole::open_with_users("players-shared").await;
    let _phones = (phone(&w, "alice"), phone(&w, "bob"));
    let (alice, bob) = (w.session("alice"), w.session("bob"));
    for shared in [true, false] {
        let (status, answer) = w.json(&alice, Method::PUT, "/api/players/alices-phone/shared", json!({ "shared": shared })).await;
        assert_eq!((status, &answer), (StatusCode::OK, &json!({ "shared": shared })));
    }
    let (status, refused) = w.json(&bob, Method::PUT, "/api/players/alices-phone/shared", json!({ "shared": true })).await;
    assert!(status.is_client_error(), "alice's phone is not bob's: {status} {refused}");
}

/// The server's clock, as players measure their own against it to play together: now, in ms, finer than a ms.
#[tokio::test]
async fn the_servers_clock_is_told() {
    let w = Whole::open("players-time").await;
    let before = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as f64;
    let (status, now) = w.json(&w.session("me"), Method::GET, "/api/time", Value::Null).await;
    let after = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as f64 + 1.0;
    let told = now["now_ms"].as_f64().unwrap_or_else(|| panic!("now_ms: {now}"));
    assert_eq!(status, StatusCode::OK);
    assert!((before..=after).contains(&told), "{before} ≤ {told} ≤ {after}");
}
