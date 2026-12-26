//! Subsonic's accounts and import through the router `main` serves: the first account made, an account's own password changed, a
//! Subsonic server's plays imported into an account and that import undone. Each test reaches routes no test had reached (0.20's
//! gate: routes-untested.txt).
//!
//! The other Subsonic server is a stand-in on this machine answering as OpenSubsonic's reference has it, the values made up:
//! /rest/search3 (opensubsonic.netlify.app/docs/endpoints/search3: an empty query lists every song, paged by `songCount` and
//! `songOffset`), its songs as the reference's Child (docs/responses/child: `playCount`, `played`, `path`, …), in the envelope its
//! example gives (`subsonic-response` with `status` "ok").

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::whole_router::Whole;
use cratarr_listening::app::listening_data::ListeningData;

/// A server with no account yet, as before its first: its accounts forgotten.
async fn with_no_account(name: &str) -> Whole {
    let w = Whole::open(name).await;
    w.served.accounts.users.forget_all_for_tests();
    w
}

/// The first account made, an administrator; then no other that way.
#[tokio::test]
async fn the_first_account_is_made_once() {
    let w = with_no_account("ss-first").await;
    let (status, made) = w.send(("accept", "application/json"), Method::POST, "/api/subsonic/accounts", json!({ "username": "owner", "password": "owner pw" }).to_string().into()).await;
    assert_eq!((status, made), (StatusCode::OK, json!({ "accounts": ["owner"] })));
    assert!(w.served.accounts.users.get("owner").is_some_and(|u| u.admin), "an administrator");
    let (status, _) = w.json(&w.session("owner"), Method::POST, "/api/subsonic/accounts", json!({ "username": "another", "password": "pw" })).await;
    assert_eq!(status, StatusCode::CONFLICT, "only the first");
}

/// An account's own password changed, knowing the one it has: it signs in with the new one, never the old; another's is not
/// a user's to change.
#[tokio::test]
async fn an_accounts_own_password_is_changed() {
    let w = Whole::open_with_users("ss-password").await;
    let alice = w.session("alice");
    let (status, refused) = w.json(&alice, Method::POST, "/api/subsonic/password", json!({ "username": "bob", "current": "bob pw", "password": "x" })).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{refused}");
    let (status, changed) = w.json(&alice, Method::POST, "/api/subsonic/password", json!({ "username": "alice", "current": "alice pw", "password": "alice new pw" })).await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    assert!(w.served.accounts.users.sign_in("alice", "alice new pw").is_some(), "the new password signs in");
    assert!(w.served.accounts.users.sign_in("alice", "alice pw").is_none(), "the old one no more");
}

/// The other server's one song, as its search3 lists it: Hunter, played three times.
fn hunter() -> serde_json::Value {
    json!({ "id": "5e1c0a7f00000000000000000000a001", "parent": "5e1c0a7f00000000000000000000a002", "isDir": false, "title": "Hunter", "album": "Homogenic",
        "artist": "Björk", "track": 1, "year": 1997, "size": 1000, "contentType": "audio/flac", "suffix": "flac", "duration": 200, "bitRate": 900,
        "path": "Björk/Homogenic (1997)/01 Hunter.flac", "playCount": 3, "played": "2026-12-12T20:00:00Z", "discNumber": 1,
        "created": "2026-11-01T10:00:00Z", "albumId": "5e1c0a7f00000000000000000000a002", "artistId": "5e1c0a7f00000000000000000000a003",
        "type": "music", "isVideo": false })
}

/// Another Subsonic server on this machine: search3's first page its one song, every later page empty; any other method refused
/// in the reference's error shape. Its address.
async fn another_server() -> String {
    async fn rest(axum::extract::Path(method): axum::extract::Path<String>, axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>) -> axum::Json<serde_json::Value> {
        let envelope = |more: serde_json::Value| {
            let mut r = json!({ "status": "ok", "version": "1.16.1", "type": "AnotherServer", "serverVersion": "0.1", "openSubsonic": true });
            r.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            axum::Json(json!({ "subsonic-response": r }))
        };
        match method.trim_end_matches(".view") {
            "search3" if q.get("songOffset").is_none_or(|o| o == "0") => envelope(json!({ "searchResult3": { "song": [hunter()] } })),
            "search3" => envelope(json!({ "searchResult3": {} })),
            "ping" => envelope(json!({})),
            _ => axum::Json(json!({ "subsonic-response": { "status": "failed", "version": "1.16.1", "error": { "code": 0, "message": "not here" } } })),
        }
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, axum::Router::new().route("/rest/{method}", axum::routing::get(rest))).await.unwrap() });
    url
}

/// Alice and Hunter in the server's Music (Björk's Homogenic, as the other server's path names it); the server has its data
/// folder, where the import reads the library to match a song by its names.
fn with_hunter(w: &Whole) {
    let rel = "Björk/Homogenic (1997)/01 Hunter.flac".to_string();
    std::fs::create_dir_all(w.dir().join(&rel).parent().unwrap()).unwrap();
    std::fs::write(w.dir().join(&rel), "Hunter").unwrap();
    let row = cratarr_catalogue::catalogue_ext::served::ServedRow {
        rel,
        track: Some(1),
        born: Some(1_700_000_001),
        format: Some("FLAC".into()),
        kbps: Some(900),
        duration_ms: Some(200_000),
        size: 1000,
        mtime: 1,
        tags: [("title", "Hunter"), ("artist", "Björk"), ("album", "Homogenic"), ("tracknumber", "1"), ("date", "1997")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        ..Default::default()
    };
    cratarr_discography::serve::served_library::refresh(&w.served.library, &[cratarr_discography::serve::served_library::FolderRows { folder: cratarr_domain::ids::FolderKey::of_row(0), root: w.dir().display().to_string(), rows: vec![row] }], &Default::default()).unwrap();
    w.served.accounts.users.create("alice", "alice pw", false).unwrap();
}

/// The other server's plays imported into alice's history by an administrator: begun at once, then read until it ends.
async fn imported(w: &Whole, source: &str) -> serde_json::Value {
    let me = w.session("me");
    let asked = json!({ "source": source, "user": "remote", "password": "remote pw", "account": "alice", "what": { "plays": true } });
    let (status, begun) = w.json(&me, Method::POST, "/api/subsonic/import", asked).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{begun}");
    let started = std::time::Instant::now();
    loop {
        let (status, now) = w.json(&me, Method::GET, "/api/subsonic/import", serde_json::Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{now}");
        if now["job"]["finished"].is_i64() || started.elapsed() > std::time::Duration::from_secs(20) {
            return now["job"].clone();
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

/// Alice's plays of her songs, as her Music counts them.
fn alices_plays(w: &Whole) -> u32 {
    w.served.userdata.song_plays(&cratarr_domain::ids::AccountId::from_raw("alice")).unwrap().values().map(|(n, _)| n).sum()
}

/// Another Subsonic server's plays imported into an account: its song found in Music, its three plays the account's.
#[tokio::test]
async fn a_subsonic_servers_plays_are_imported() {
    let w = Whole::open_own_with_data("ss-import").await;
    with_hunter(&w);
    let source = format!("subsonic:{}", another_server().await);
    let job = imported(&w, &source).await;
    assert_eq!((job["error"].as_str(), job["counts"]["songs"].as_u64(), job["counts"]["plays"].as_u64()), (None, Some(1), Some(3)), "{job}");
    assert_eq!(alices_plays(&w), 3, "her plays of Hunter");
}

/// An import undone as a whole: the plays it added taken back; undone again, nothing.
#[tokio::test]
async fn a_subsonic_import_is_undone() {
    let w = Whole::open_own_with_data("ss-undo").await;
    with_hunter(&w);
    let source = format!("subsonic:{}", another_server().await);
    imported(&w, &source).await;
    assert_eq!(alices_plays(&w), 3, "imported");
    let me = w.session("me");
    let whose = json!({ "source": source, "user": "remote", "account": "alice" });
    let (status, undone) = w.json(&me, Method::DELETE, "/api/subsonic/import", whose.clone()).await;
    assert_eq!(status, StatusCode::OK, "{undone}");
    assert_eq!(undone["undone"]["plays"].as_u64(), Some(3), "{undone}");
    assert_eq!(alices_plays(&w), 0, "her plays as before");
    assert_eq!(w.json(&me, Method::DELETE, "/api/subsonic/import", whose).await.1["undone"]["plays"].as_u64(), Some(0), "undone once");
}
