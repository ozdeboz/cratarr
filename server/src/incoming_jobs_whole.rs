//! The conversion queue through the router `main` serves, on Cratarr's own library with Incoming beside it (SCENARIOS-DC1b LC11's
//! world, `lists_dc1b`): a Keep into Music while Music's layout is still being learnt waits in the queue (PL1), and is cancelled
//! there. No outside service is asked. Each test reaches a route no test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::lists_dc1b::{send, world};

/// An Incoming record's id as Incoming lists it (its list is read in the background: asked until it holds the record, a few seconds
/// at most).
pub(crate) async fn incoming_record(w: &crate::whole_router::Whole, cookie: &str, title: &str) -> String {
    for _ in 0..50 {
        let (status, view) = send(w, cookie, Method::GET, "/api/incoming", Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{view}");
        let albums = view["sources"].as_array().into_iter().flatten().flat_map(|s| s["albums"].as_array().cloned().unwrap_or_default());
        if let Some(id) = albums.into_iter().find(|a| a["title"] == title).and_then(|a| a["id"].as_str().map(str::to_string)) {
            return id;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("{title} never listed in Incoming");
}

/// A Keep waiting in the conversion queue cancelled, the administrators': Music's layout still being learnt, IN's Signal kept into
/// Music waits there; alice is refused; the administrator's cancel takes it off the queue with nothing placed, and a second cancel
/// is refused, that conversion over.
#[tokio::test]
async fn a_waiting_keep_is_cancelled() {
    let l = world("jobs-cancel").await;
    l.w.app.library.set_saved_template(None);
    let me = l.w.session("me");
    let signal = incoming_record(&l.w, &me, "Signal").await;
    let (status, kept) = send(&l.w, &me, Method::POST, &format!("/api/incoming/keep/cratarr/{signal}"), json!({})).await;
    assert!(status.is_success(), "{status} {kept}");
    let job = l.w.app.incoming.jobs().into_iter().find(|j| j.title == "Signal").unwrap_or_else(|| panic!("its job: {kept}"));
    assert_eq!(serde_json::to_value(&job).unwrap()["state"], "waiting", "it waits for Music's layout: {kept}");
    let path = format!("/api/incoming/jobs/{}/cancel", job.id);
    let (status, _) = send(&l.w, &l.w.session("alice"), Method::POST, &path, Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "the administrators' alone");
    assert!(l.w.app.incoming.jobs().iter().any(|j| j.id == job.id), "refused: still queued");
    let (status, cancelled) = send(&l.w, &me, Method::POST, &path, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{cancelled}");
    assert!(l.w.app.incoming.jobs().iter().all(|j| j.id != job.id), "off the queue");
    assert!(!l.w.dir().join("Glass Harbour/Signal").exists(), "nothing placed in Music");
    let (status, again) = send(&l.w, &me, Method::POST, &path, Value::Null).await;
    assert!(status.is_client_error(), "that conversion over: {status} {again}");
}
