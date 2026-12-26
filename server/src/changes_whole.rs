//! A stuck change tried again and dropped through the router `main` serves (SE1b, Health's stuck changes; the owner 12-02): a
//! change whose step failed five times, each at its wait, is stuck, and an administrator tries it again or drops it. Each test
//! reaches a route no test had reached (0.20's gate: routes-untested.txt).
//!
//! The change is the path's own tests' (base's `commands::testing`, test-utils): SE1b's `Stepping` kind, one step telling an
//! outside service, which fails while the test lists the change as failing. No outside service is asked; the path's clock is the
//! test's, moved across the five waits (`Commands::set_clock`).

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use axum::http::{Method, StatusCode};
use cratarr_base::app::commands::testing::{Stepping, T0, stepped};
use cratarr_domain::change::{ChangeId, UndoState};
use cratarr_domain::steps::State;
use serde_json::{Value, json};

use crate::whole_router::Whole;
use cratarr_base::app::base_journal::BaseJournal;

/// What the step's service says while it is away (the kind's own words).
const AWAY: &str = "Lidarr is away.";

/// A server with alice beside its administrator, the test kind registered on its path and the path's clock the test's, and one
/// change of that kind stuck: its step failed five times, each at its wait, the service away. The kind and the change.
async fn stuck(w: &Whole) -> (Arc<Stepping>, ChangeId) {
    let path = &w.app.commands;
    let kind = Arc::new(Stepping::default());
    path.register(kind.clone());
    let clock = Arc::new(AtomicI64::new(T0));
    let c = clock.clone();
    path.set_clock(move || c.load(Ordering::SeqCst));
    let (change, told) = stepped("picture:1");
    let (id, _) = path.journal().write_blocking(|tx| path.journal().intend_with_steps(tx, &change, &told)).unwrap();
    kind.failing.lock().unwrap().push((id.0, 0));
    for tries in 1..=5u32 {
        if tries > 1 {
            clock.store(cratarr_domain::steps::again_at(tries - 1, clock.load(Ordering::SeqCst)), Ordering::SeqCst);
        }
        path.resume().await.unwrap();
    }
    let stuck: Vec<ChangeId> = path.journal().stuck_steps().unwrap().iter().map(|s| s.change).collect();
    assert_eq!(stuck, [id], "stuck from its fifth failure");
    (kind, id)
}

/// The change's state on the path.
fn state(w: &Whole, id: ChangeId) -> UndoState {
    w.app.commands.journal().change_entry(id).unwrap().expect("the change").change.state
}

/// A stuck change tried again: failing again, its cause; the service back, its step run at once and the change applied, stuck no
/// more; tried again once settled, refused, saying so.
#[tokio::test]
async fn a_stuck_change_is_tried_again() {
    let w = Whole::open_with_users("changes-retry").await;
    let (kind, id) = stuck(&w).await;
    let (me, path) = (w.session("me"), format!("/api/changes/{}/retry", id.token()));
    let (status, again) = w.json(&me, Method::POST, &path, Value::Null).await;
    assert_eq!((status, &again["error"]), (StatusCode::CONFLICT, &json!(AWAY)), "failing again: {again}");
    kind.failing.lock().unwrap().clear();
    let (status, tried) = w.json(&me, Method::POST, &path, Value::Null).await;
    assert_eq!((status, tried), (StatusCode::OK, json!({})));
    assert_eq!((kind.ran.lock().unwrap().len(), state(&w, id)), (1, UndoState::Open), "its step run, the change applied");
    assert!(w.app.commands.journal().stuck_steps().unwrap().is_empty(), "stuck no more");
    let (status, settled) = w.json(&me, Method::POST, &path, Value::Null).await;
    assert_eq!((status, &settled["error"]), (StatusCode::CONFLICT, &json!("That change is settled.")), "{settled}");
}

/// A stuck change dropped: by alice, a user, refused (Health's hands are administrators'); by the administrator, its step never
/// run, the change undone and stuck no more; dropped again, refused, saying so.
#[tokio::test]
async fn a_stuck_change_is_dropped() {
    let w = Whole::open_with_users("changes-drop").await;
    let (kind, id) = stuck(&w).await;
    let path = format!("/api/changes/{}/drop", id.token());
    let (status, refused) = w.json(&w.session("alice"), Method::POST, &path, Value::Null).await;
    assert_eq!((status, &refused["error"]), (StatusCode::FORBIDDEN, &json!("This is for administrators.")), "{refused}");
    let me = w.session("me");
    let (status, dropped) = w.json(&me, Method::POST, &path, Value::Null).await;
    assert_eq!((status, dropped), (StatusCode::OK, json!({})));
    assert!(matches!(state(&w, id), UndoState::Undone { .. }), "undone: {:?}", state(&w, id));
    let steps: Vec<State> = w.app.commands.journal().steps_of(id).unwrap().into_iter().map(|s| s.row.state).collect();
    assert_eq!((steps, kind.ran.lock().unwrap().len()), (vec![State::Dropped], 0), "its step never run");
    assert!(w.app.commands.journal().stuck_steps().unwrap().is_empty(), "stuck no more");
    let (status, again) = w.json(&me, Method::POST, &path, Value::Null).await;
    assert_eq!((status, &again["error"]), (StatusCode::CONFLICT, &json!("That change is settled.")), "{again}");
}
