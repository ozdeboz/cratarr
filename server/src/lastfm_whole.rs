//! One's Last.fm history import through the router `main` serves: whose scrobbles and the key kept for next time, never shown; an
//! import refused with no key, then begun; what it brought undone, the account's own. Last.fm's answers are not assumed here: its
//! published reference (last.fm/api: each method's XML sample, and the REST page's rules for turning XML into JSON) does not give
//! the JSON the import reads (an `@attr` member for a list's paging and for the track playing now), so the outside services are
//! stand-ins answering nothing (404), and what an import keeps is planted as an import keeps it. Each test reaches routes no test
//! had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use cratarr_domain::ids::AccountId;
use cratarr_core::app::reach::stand_ins::{Asked, StandIns};
use serde_json::{Value, json};

use crate::whole_router::Whole;
use cratarr_listening::app::listening_data::ListeningData;

/// A server with alice and bob on it, its outside services the stand-ins answering nothing (404).
async fn with_stand_ins(name: &str) -> (Whole, StandIns) {
    let stand_ins = StandIns::set(std::sync::Arc::new(|_: &Asked| Some((404, String::new())))).await;
    let w = Whole::open(name).await;
    w.served.accounts.users.create("alice", "alice pw", false).unwrap();
    w.served.accounts.users.create("bob", "bob pw", false).unwrap();
    (w, stand_ins)
}

/// What `user`'s Last.fm import keeps for next time, as the settings read it.
async fn kept(w: &Whole, user: &str) -> Value {
    let (status, answer) = w.json(&w.session(user), Method::GET, "/api/history/lastfm", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

/// Until every Last.fm import has ended, so none asks after the stand-ins go.
async fn imports_ended() {
    for _ in 0..100 {
        if crate::runner::runner().rows().iter().all(|r| r.kind != "import:lastfm") {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("a Last.fm import still runs");
}

/// A preview keeps whose scrobbles and the key for next time, the account's own: the settings read the user and that a key is
/// kept, never the key.
#[tokio::test]
async fn the_lastfm_user_and_key_are_kept_never_shown() {
    let (w, _stand_ins) = with_stand_ins("lf-kept").await;
    let (status, started) = w.json(&w.session("alice"), Method::POST, "/api/history/lastfm/preview", json!({ "user": " alice-fm ", "key": "k-alice-0001" })).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{started}");
    assert_eq!((started["task"]["kind"].as_str(), started["task"]["preview"].as_bool()), (Some("import:lastfm"), Some(true)), "{started}");
    let alices = kept(&w, "alice").await;
    assert_eq!(alices, json!({ "user": "alice-fm", "key": true }));
    assert!(!alices.to_string().contains("k-alice"), "the key never shown");
    assert_eq!(kept(&w, "bob").await, json!({ "user": null, "key": false }), "alice's, not bob's");
    imports_ended().await;
}

/// An import with no key, none kept and no Last.fm sign-in, is refused and keeps nothing; with one, it begins.
#[tokio::test]
async fn a_lastfm_import_needs_a_key_then_begins() {
    let (w, _stand_ins) = with_stand_ins("lf-import").await;
    let (status, refused) = w.json(&w.session("alice"), Method::POST, "/api/history/lastfm", json!({ "user": "alice-fm" })).await;
    assert!(status.is_client_error(), "{status} {refused}");
    assert_eq!(kept(&w, "alice").await, json!({ "user": null, "key": false }));
    let (status, started) = w.json(&w.session("alice"), Method::POST, "/api/history/lastfm", json!({ "user": "alice-fm", "key": "k-alice-0001" })).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{started}");
    assert_eq!((started["task"]["kind"].as_str(), started["task"]["preview"].as_bool()), (Some("import:lastfm"), Some(false)), "{started}");
    imports_ended().await;
}

/// `user`'s Last.fm import undone.
async fn undo(w: &Whole, user: &str) -> (StatusCode, Value) {
    w.json(&w.session(user), Method::DELETE, "/api/history/lastfm", json!({ "user": "alice-fm" })).await
}

/// What a Last.fm import brought undone: the account's imported scrobbles out of its history, its own plays and another account's
/// import kept.
#[tokio::test]
async fn a_lastfm_import_is_undone_the_accounts_own() {
    let (w, _stand_ins) = with_stand_ins("lf-undo").await;
    let heard = |user: &str, event: &str, context: Option<&str>| {
        let h = cratarr_store::userdata::Heard { counts: context.is_none(), context: context.map(str::to_string), event: Some(event.to_string()), ..cratarr_store::userdata::Heard::counted(100) };
        assert!(w.served.userdata.file().write_blocking(|ud_tx| w.served.userdata.record(ud_tx, &AccountId::from_raw(user), ("cratarr", event), "al-1", &["ar-1".to_string()], &h)).unwrap());
    };
    heard("alice", "a1", Some("lastfm"));
    heard("alice", "a2", Some("lastfm"));
    heard("alice", "a3", None);
    heard("bob", "b1", Some("lastfm"));
    let (status, undone) = undo(&w, "alice").await;
    assert_eq!((status, undone), (StatusCode::OK, json!({ "scrobbles": 2, "unstarred": 0 })));
    assert_eq!(undo(&w, "alice").await.1["scrobbles"], 0, "undone once");
    assert_eq!(w.served.userdata.heard_since(&AccountId::from_raw("alice"), 0).unwrap().len(), 1, "her own play kept");
    assert_eq!(undo(&w, "bob").await.1["scrobbles"], 1, "bob's import was his own");
}
