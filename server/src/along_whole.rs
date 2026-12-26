//! Listening along through the router `main` serves (decision 0079): whom one may follow, a player following another's and
//! stopping, and a track asked of another's player, answered by its listener. Each test reaches routes no test had reached
//! (0.20's gate: routes-untested.txt). alice and bob each have a phone, connected as their own.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::whole_router::Whole;

/// A server with alice's and bob's phones connected as theirs; the phones' command channels, kept open while the test runs.
async fn with_phones(name: &str) -> (Whole, Vec<cratarr_playing::app::playon::Commands>) {
    let w = Whole::open_with_users(name).await;
    let phones = ["alice", "bob"]
        .map(|user| {
            let who = cratarr_domain::serve::who::Who { user: user.into(), admin: false, scope: cratarr_domain::serve::who::Scope::Control, home: true };
            w.app.play_on.connect_app(&format!("{user}s-phone"), None, &cratarr_domain::serve::who::Acting::of(&who)).unwrap()
        })
        .into();
    (w, phones)
}

/// `user` lets others follow them (or not), in their own settings.
async fn open_to_followers(w: &Whole, user: &str, open: bool) {
    let cookie = w.session(user);
    let base = w.json(&cookie, Method::GET, "/api/me/settings", Value::Null).await.1["version"].as_i64().unwrap();
    let (status, saved) = w.json(&cookie, Method::PUT, "/api/me/settings", json!({ "base": base, "settings": { "followable": open } })).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
}

/// Whom one may follow: those who let others follow them, with their players, never oneself; no one before anyone opens.
#[tokio::test]
async fn one_open_to_followers_is_listed_with_their_players() {
    let (w, _phones) = with_phones("along-leaders").await;
    let (alice, bob) = (w.session("alice"), w.session("bob"));
    assert_eq!(w.read(&bob, "/api/follow/leaders").await, json!([]), "no one open yet");
    open_to_followers(&w, "alice", true).await;
    let leaders = w.read(&bob, "/api/follow/leaders").await;
    assert_eq!((leaders[0]["user"].as_str(), leaders[0]["players"][0]["name"].as_str(), leaders.as_array().unwrap().len()), (Some("alice"), Some("alices-phone"), 1), "{leaders}");
    assert_eq!(w.read(&alice, "/api/follow/leaders").await, json!([]), "never oneself, bob not open");
    open_to_followers(&w, "alice", false).await;
    assert_eq!(w.read(&bob, "/api/follow/leaders").await, json!([]), "closed again");
}

/// bob's phone follows alice's and stops: alice sees him among her followers, by the player he follows, then no more; a player
/// not one's own follows no one.
#[tokio::test]
async fn a_player_follows_anothers_and_stops() {
    let (w, _phones) = with_phones("along-follow").await;
    let (alice, bob) = (w.session("alice"), w.session("bob"));
    open_to_followers(&w, "alice", true).await;
    let to = json!({ "user": "alice", "player": "alices-phone" });
    let (status, following) = w.json(&bob, Method::PUT, "/api/players/bobs-phone/follow", to.clone()).await;
    assert_eq!((status, &following["following"]), (StatusCode::OK, &to), "{following}");
    assert_eq!(w.read(&alice, "/api/follow/followers").await, json!([{ "user": "bob", "players": ["alices-phone"] }]));
    let (status, _) = w.json(&bob, Method::DELETE, "/api/players/bobs-phone/follow", Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(w.read(&alice, "/api/follow/followers").await, json!([]), "stopped");
    let (status, refused) = w.json(&bob, Method::PUT, "/api/players/alices-phone/follow", to).await;
    assert!(status.is_client_error(), "alice's phone is not bob's: {status} {refused}");
}

/// A track bob asks of alice's phone waits for her answer: she sees it waiting, he sees it his; accepted, declined, each said; an
/// unknown request not found.
#[tokio::test]
async fn a_queue_request_waits_for_the_leaders_answer() {
    let (w, _phones) = with_phones("along-requests").await;
    let (alice, bob) = (w.session("alice"), w.session("bob"));
    open_to_followers(&w, "alice", true).await;
    let ask = |id: &str, name: &str| json!({ "to": { "user": "alice", "player": "alices-phone" }, "track": { "source": "cratarr", "id": id, "name": name }, "how": "next" });
    let (status, first) = w.json(&bob, Method::POST, "/api/queue-requests", ask("tr-1", "Hunter")).await;
    assert_eq!((status, &first["state"]), (StatusCode::OK, &json!("pending")), "{first}");
    let waiting = w.read(&alice, "/api/queue-requests").await;
    assert_eq!((waiting[0]["id"].as_str(), &waiting[0]["from"], waiting[0]["how"].as_str(), waiting[0]["player"].as_str()), (first["id"].as_str(), &json!({ "user": "bob" }), Some("next"), Some("alices-phone")), "{waiting}");
    assert_eq!(w.read(&bob, "/api/queue-requests").await, json!([]), "none waits for bob's answer");
    let (status, accepted) = w.json(&alice, Method::POST, &format!("/api/queue-requests/{}/accept", first["id"].as_str().unwrap()), Value::Null).await;
    assert_eq!((status, &accepted["state"]), (StatusCode::OK, &json!("accepted")), "{accepted}");
    let second = w.json(&bob, Method::POST, "/api/queue-requests", ask("tr-2", "Jóga")).await.1;
    let (status, declined) = w.json(&alice, Method::POST, &format!("/api/queue-requests/{}/decline", second["id"].as_str().unwrap()), Value::Null).await;
    assert_eq!((status, &declined["state"]), (StatusCode::OK, &json!("declined")), "{declined}");
    let mine = w.read(&bob, "/api/queue-requests/mine").await;
    let mut states: Vec<(&str, &str)> = mine.as_array().unwrap().iter().map(|r| (r["track"]["name"].as_str().unwrap(), r["state"].as_str().unwrap())).collect();
    states.sort();
    assert_eq!(states, [("Hunter", "accepted"), ("Jóga", "declined")]);
    assert!(w.read(&alice, "/api/queue-requests").await.as_array().unwrap().is_empty(), "nothing waits now");
    assert_eq!(w.json(&alice, Method::POST, "/api/queue-requests/no-such/accept", Value::Null).await.0, StatusCode::NOT_FOUND);
}
