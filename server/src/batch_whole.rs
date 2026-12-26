//! Several playlists at once through the router `main` serves: hearted, read for their views, and deleted with one Undo; each
//! playlist as its own, one that cannot be read answered beside the rest. The world is SCENARIOS-DC1b LC11's (`lists_dc1b`):
//! alice's "Late" (Night Ferry's track 3 and Two Rooms' track 1) and "Early" (Two Rooms' track 1). No outside service is asked.
//! Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::lists_dc1b::{Late, send, world};

/// An id no playlist has.
const NONE: &str = "pl-none";

/// alice's "Late" and "Early": their ids.
async fn two(l: &Late) -> (String, String) {
    let late = l.made(Some("alice"), "Late", &[l.night.clone(), l.two.clone()]).await;
    (late, l.made(Some("alice"), "Early", std::slice::from_ref(&l.two)).await)
}

/// alice's batch `what` over `ids`, `on` where said: its answer.
async fn batch(l: &Late, what: &str, ids: &[&str], on: bool) -> Value {
    let (status, answer) = send(&l.w, &l.w.session("alice"), Method::POST, &format!("/api/batch/playlists/{what}"), json!({ "ids": ids, "on": on })).await;
    assert_eq!(status, StatusCode::OK, "{what}: {answer}");
    answer
}

/// Both hearted in one call, each as its own heart: both done, none refused, and her hearts hold them.
#[tokio::test]
async fn several_playlists_are_hearted_at_once() {
    let l = world("batch-heart").await;
    let (late, early) = two(&l).await;
    let hearted = batch(&l, "favorite", &[&late, &early], true).await;
    assert_eq!((&hearted["favorite"], &hearted["done"], &hearted["failed"]), (&json!(true), &json!([late, early]), &json!([])), "{hearted}");
    let (_, hearts) = send(&l.w, &l.w.session("alice"), Method::GET, "/api/playlists/favorites", Value::Null).await;
    assert_eq!((&hearts[&late], &hearts[&early]), (&json!(true), &json!(true)), "{hearts}");
}

/// Several playlists' rows for their views, in the order asked: each beside its id, the one no playlist has with why.
#[tokio::test]
async fn several_playlists_rows_are_read_in_order() {
    let l = world("batch-rows").await;
    let (late, early) = two(&l).await;
    let read = batch(&l, "rows", &[&early, NONE, &late], false).await;
    let lists = read["playlists"].as_array().unwrap_or_else(|| panic!("{read}"));
    let ids: Vec<_> = lists.iter().map(|p| p["id"].as_str()).collect();
    assert_eq!(ids, [Some(early.as_str()), Some(NONE), Some(late.as_str())], "{read}");
    let rows: Vec<_> = lists.iter().map(|p| p["rows"].as_array().map(Vec::len)).collect();
    assert_eq!(rows, [Some(1), None, Some(2)], "{read}");
    assert!(lists[1]["error"].as_str().is_some_and(|e| !e.is_empty()), "why: {read}");
}

/// Both deleted in one call, an Undo token each: undone at once, both are back.
#[tokio::test]
async fn several_playlists_are_deleted_and_undone_at_once() {
    let l = world("batch-delete").await;
    let (late, early) = two(&l).await;
    let gone = batch(&l, "delete", &[&late, &early], false).await;
    assert_eq!((&gone["deleted"], &gone["failed"]), (&json!([late, early]), &json!([])), "{gone}");
    let undo = gone["undo"].as_array().unwrap_or_else(|| panic!("{gone}")).clone();
    assert_eq!(undo.len(), 2, "{gone}");
    let read = batch(&l, "rows", &[&late, &early], false).await;
    assert!(read["playlists"].as_array().unwrap().iter().all(|p| p["error"].is_string()), "both gone: {read}");
    let (status, undone) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/undo", json!({ "tokens": undo })).await;
    assert_eq!(status, StatusCode::OK, "{undone}");
    let read = batch(&l, "rows", &[&late, &early], false).await;
    let rows: Vec<_> = read["playlists"].as_array().unwrap().iter().map(|p| p["rows"].as_array().map(Vec::len)).collect();
    assert_eq!(rows, [Some(2), Some(1)], "both back: {read}");
}
