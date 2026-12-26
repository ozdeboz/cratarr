//! An account's own through the router `main` serves: its running task stopped, and the records Home leaves out of New for you
//! because it heard them. The world is SCENARIOS-DC1b LC11's (`lists_dc1b`): Night Ferry's track 3 (its record's one track) in
//! MUSIC, Signal's in IN. No outside service is asked. Each test reaches routes no test had reached (0.20's gate:
//! routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::Value;

use crate::lists_dc1b::{send, world};
use cratarr_listening::app::listening_data::ListeningData;

/// A song's record id (`al-<n>`).
fn record_of(l: &crate::lists_dc1b::Late, song: &str) -> String {
    l.w.served.library.songs_by_id(&[song.to_string()]).unwrap().pop().expect("the song").album_id
}

/// alice's running task asked to stop by its id (0.9.6): another account's ask is refused and leaves it running; hers stops it.
#[tokio::test]
async fn an_accounts_running_task_is_stopped_by_its_id() {
    let l = world("task-stop").await;
    let task = cratarr_runner::runner().begin("covers:test", "alice", false).unwrap();
    let path = format!("/api/tasks/{}", task.id());
    let (status, _) = send(&l.w, &l.w.session("me"), Method::DELETE, &path, Value::Null).await;
    assert!(status.is_client_error() && !task.stopped(), "not his task: {status}");
    let (status, answer) = send(&l.w, &l.w.session("alice"), Method::DELETE, &path, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    assert!(task.stopped(), "asked to stop");
}

/// Of the records Home asks about, those alice heard (5% or more): Night Ferry, its one track played; Signal, never.
#[tokio::test]
async fn the_records_an_account_heard_are_told_to_home() {
    let l = world("home-heard").await;
    let (night, signal) = (record_of(&l, &l.night_song), record_of(&l, &l.signal_song));
    l.w.served.userdata.file().write_blocking(|ud_tx| l.w.served.userdata.count_play(ud_tx, &cratarr_domain::ids::AccountId::from_raw("alice"), (&l.night_song, "0"), &night, &[], 1_000)).unwrap();
    let (status, heard) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/home/heard", serde_json::json!({ "ids": [night, signal] })).await;
    assert_eq!(status, StatusCode::OK, "{heard}");
    assert_eq!(heard, serde_json::json!({ "heard": [night] }));
}
