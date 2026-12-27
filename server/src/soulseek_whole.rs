//! Soulseek's list through the router `main` serves: a record searched now, an administrator's word on a refused track, the placed
//! records cleared. slskd is not set up here, so nothing is asked of it and no answer of its is assumed; the list's records are
//! planted as the list keeps them. Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use cratarr_requests::app::soulseek::{self, Refused, State};
use serde_json::{Value, json};

use crate::whole_router::Whole;

/// A server with its data folder, as `main` has one (Soulseek's list is kept there), bob on it, not an administrator.
async fn with_a_list(name: &str) -> Whole {
    let w = Whole::open_own_with_data(name).await;
    w.served.accounts.users.create("bob", "bob pw", false).unwrap();
    w
}

/// The list's items as the page reads them: (id, state).
fn items(view: &Value) -> Vec<(String, String)> {
    view["items"].as_array().unwrap_or_else(|| panic!("{view}")).iter().map(|i| (i["id"].as_str().unwrap().to_string(), i["state"].as_str().unwrap().to_string())).collect()
}

/// A record stuck with its word searched now: waiting again, due at once, its word gone.
#[tokio::test]
async fn a_record_is_searched_now() {
    let w = with_a_list("sk-now").await;
    soulseek::list_for_tests(&w.app.soulseek, "ss-1", 1);
    soulseek::change_for_tests(&w.app.soulseek, "ss-1", |i| (i.state, i.due, i.why) = (State::Stuck, i64::MAX, Some("No list to judge it by".into())));
    let (status, view) = w.json(&w.session("me"), Method::POST, "/api/soulseek/ss-1/now", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    let item = &view["items"][0];
    assert_eq!((item["id"].as_str(), item["state"].as_str(), item["why"].as_str()), (Some("ss-1"), Some("waiting"), None), "{view}");
}

/// A refused track's kept copy let go by an administrator: the copy given up, its track looked for again; said twice, refused, as
/// there is no copy waiting. Not a user's word to give.
#[tokio::test]
async fn a_refused_tracks_copy_is_let_go() {
    let w = with_a_list("sk-word").await;
    soulseek::list_for_tests(&w.app.soulseek, "ss-1", 1);
    let refused = Refused { disc: 1, position: 1, user: "ann".into(), dir: "d".into(), file: "01 Slack Water.flac".into(), why: "Too short".into(), by_sound: true, kept: Some("held/ss-1/01 Slack Water.flac".into()) };
    soulseek::change_for_tests(&w.app.soulseek, "ss-1", |i| (i.state, i.refused) = (State::Waiting, vec![refused]));
    let word = json!({ "disc": 1, "position": 1, "word": "letgo" });
    let (status, refused) = w.json(&w.session("bob"), Method::POST, "/api/soulseek/ss-1/track", word.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{refused}");
    let (status, view) = w.json(&w.session("me"), Method::POST, "/api/soulseek/ss-1/track", word.clone()).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    let copies: Vec<Value> = view["items"][0]["refused"].as_array().cloned().unwrap_or_default();
    assert!(copies.iter().all(|r| r["kept"].is_null()), "the copy given up: {view}");
    let (status, again) = w.json(&w.session("me"), Method::POST, "/api/soulseek/ss-1/track", word).await;
    assert!(status.is_client_error(), "no copy waiting: {status} {again}");
}

/// The placed records cleared from the list; one still found stays.
#[tokio::test]
async fn the_placed_records_are_cleared() {
    let w = with_a_list("sk-clear").await;
    soulseek::placed_for_tests(&w.app.soulseek, "ss-1", 1);
    soulseek::list_for_tests(&w.app.soulseek, "ss-2", 2);
    let (status, view) = w.json(&w.session("me"), Method::DELETE, "/api/soulseek", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(items(&view), [("ss-2".to_string(), "found".to_string())]);
}
