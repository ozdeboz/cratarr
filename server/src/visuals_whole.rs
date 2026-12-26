//! The visuals through the router `main` serves (decision 0046, amended): a player's visuals started and read back by the pages
//! showing its music, the snapshots kept, changed and deleted, the pairwise ratings kept, and what the governor learned read. No
//! outside service is asked. Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::whole_router::Whole;

/// `user`'s phone, connected as theirs (`players_whole`'s way): its command channel, kept open while the test runs.
fn phone(w: &Whole, user: &str) -> cratarr_playing::app::playon::Commands {
    let who = cratarr_domain::serve::who::Who { user: user.into(), admin: false, scope: cratarr_domain::serve::who::Scope::Control, home: true };
    w.app.play_on.connect_app(&format!("{user}s-phone"), None, &cratarr_domain::serve::who::Acting::of(&who)).unwrap()
}

/// A player's visuals started by the page showing its music, then read back by any page showing it: its settings and the
/// version the start made; started again, refused, the first start kept; another account's page never shown them.
#[tokio::test]
async fn a_players_visuals_are_started_and_read_back() {
    let w = Whole::open_with_users("vis-group").await;
    let _on = phone(&w, "alice");
    let alice = w.session("alice");
    let path = "/api/groups/alices-phone/visuals";
    let settings = json!({ "v": 3, "scene": "tide", "motion": 0.4 });
    let (status, saved) = w.json(&alice, Method::PUT, path, json!({ "base": 0, "settings": settings, "writer": "page-1" })).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let version = saved["version"].as_u64().expect("a version");
    let (status, again) = w.json(&alice, Method::PUT, path, json!({ "base": 0, "settings": { "v": 3 }, "writer": "page-2" })).await;
    assert_eq!(status, StatusCode::CONFLICT, "started already: {again}");
    let (status, read) = w.json(&alice, Method::GET, path, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!((&read["settings"], read["version"].as_u64()), (&settings, Some(version)), "{read}");
    let (status, _) = w.json(&w.session("bob"), Method::GET, path, Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "not bob's player");
}

/// A snapshot of the visuals kept with its small picture, then listed, the newest first.
#[tokio::test]
async fn a_visuals_snapshot_is_kept_and_listed() {
    let w = Whole::open_with_users("vis-snap").await;
    let alice = w.session("alice");
    let picture = "data:image/png;base64,iVBORw0KGgo=";
    let (status, kept) = w.json(&alice, Method::POST, "/api/visuals/snapshots", json!({ "name": " Low tide ", "settings": { "v": 3, "scene": "tide" }, "picture": picture })).await;
    assert_eq!(status, StatusCode::OK, "{kept}");
    assert_eq!((&kept["name"], &kept["picture"]), (&json!("Low tide"), &json!(picture)), "named trimmed: {kept}");
    let (_, later) = w.json(&alice, Method::POST, "/api/visuals/snapshots", json!({ "name": "High tide", "settings": { "v": 3 } })).await;
    let (status, listed) = w.json(&alice, Method::GET, "/api/visuals/snapshots", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    let ids: Vec<&Value> = listed.as_array().expect("a list").iter().map(|s| &s["id"]).collect();
    assert_eq!(ids, [&later["id"], &kept["id"]], "the newest first: {listed}");
}

/// A snapshot renamed and given a new picture; one that is not there answered 404.
#[tokio::test]
async fn a_visuals_snapshot_is_renamed_with_a_new_picture() {
    let w = Whole::open_with_users("vis-rename").await;
    let alice = w.session("alice");
    let (_, kept) = w.json(&alice, Method::POST, "/api/visuals/snapshots", json!({ "name": "Low tide", "settings": { "v": 3 } })).await;
    let path = format!("/api/visuals/snapshots/{}", kept["id"].as_str().unwrap());
    let picture = "data:image/jpeg;base64,/9j/4AAQ";
    let (status, changed) = w.json(&alice, Method::PATCH, &path, json!({ "name": "Ebb", "picture": picture })).await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    assert_eq!((&changed["id"], &changed["name"], &changed["picture"], &changed["settings"]), (&kept["id"], &json!("Ebb"), &json!(picture), &json!({ "v": 3 })), "{changed}");
    let (status, _) = w.json(&alice, Method::PATCH, "/api/visuals/snapshots/none-such", json!({ "name": "Ebb" })).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// A snapshot deleted: gone from the list; deleted again, 404.
#[tokio::test]
async fn a_visuals_snapshot_is_deleted() {
    let w = Whole::open_with_users("vis-delete").await;
    let alice = w.session("alice");
    let (_, kept) = w.json(&alice, Method::POST, "/api/visuals/snapshots", json!({ "name": "Low tide", "settings": { "v": 3 } })).await;
    let path = format!("/api/visuals/snapshots/{}", kept["id"].as_str().unwrap());
    let (status, _) = w.json(&alice, Method::DELETE, &path, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, listed) = w.json(&alice, Method::GET, "/api/visuals/snapshots", Value::Null).await;
    assert_eq!(listed, json!([]), "gone");
    let (status, _) = w.json(&alice, Method::DELETE, &path, Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "deleted already");
}

/// A pairwise rating of two behaviours kept and listed, the oldest first; a choice that is none of the four refused.
#[tokio::test]
async fn a_visuals_rating_is_kept_and_listed() {
    let w = Whole::open_with_users("vis-rating").await;
    let alice = w.session("alice");
    let rating = json!({ "a": { "motion": 0.4 }, "b": { "motion": 0.7 }, "choice": "b", "track": "cratarr:t1", "context": { "page": "rate" } });
    let (status, _) = w.json(&alice, Method::POST, "/api/visuals/ratings", rating.clone()).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = w.json(&alice, Method::POST, "/api/visuals/ratings", json!({ "a": {}, "b": {}, "choice": "both" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "not a choice");
    let (status, listed) = w.json(&alice, Method::GET, "/api/visuals/ratings", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    let one = &listed[0];
    assert_eq!((listed.as_array().map(Vec::len), &one["a"], &one["b"], &one["choice"], &one["track"], &one["context"]), (Some(1), &rating["a"], &rating["b"], &rating["choice"], &rating["track"], &rating["context"]), "{listed}");
}

/// What the governor learned, as an earlier version kept it (decision 0057 dropped the learning; what it kept is read, never
/// written now): 404 while nothing is, then read as kept.
#[tokio::test]
async fn what_the_visuals_learned_is_read() {
    let w = Whole::open_with_users("vis-limits").await;
    let alice = w.session("alice");
    let (status, _) = w.json(&alice, Method::GET, "/api/visuals/limits", Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "nothing learned yet");
    let limits = json!({ "motion": { "value": 0.57, "step": 0.1, "dir": -1 } });
    let version = 7;
    let kept = format!("INSERT INTO visual_limits (user, version, limits, at) VALUES ('alice', {version}, '{limits}', 3)");
    w.served.userdata.exec_for_tests(&kept);
    let (status, learned) = w.json(&alice, Method::GET, "/api/visuals/limits", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{learned}");
    assert_eq!((&learned["limits"], learned["version"].as_i64()), (&limits, Some(version)), "{learned}");
}
