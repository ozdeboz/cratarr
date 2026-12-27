//! A Discogs link pasted in search opens its record (the owner, 2026-12-26: "pasting discogs url should open like bandcamp"),
//! through the whole router: the page sends the number the link names, no title (`cratarr_records::app::open_link`).

use std::sync::Arc;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::artists_dc3a2::ask;
use crate::artists_lookups::{asks_of, scoped};
use crate::whole_router::Whole;
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_core::app::reach::stand_ins::{Asked, StandIns};
use cratarr_discography::discography_catalogue::CatalogueReferences;

/// Discogs as it answers here: an unofficial release with no master, a release of master 900, master 901 by two artists; no other.
fn discogs(q: &Asked) -> Option<(u16, String)> {
    let answer = match (q.source, q.path.as_str()) {
        ("discogs", "/releases/4711") => json!({
            "id": 4711, "title": "Night Ferry", "year": 1999, "artists": [{ "id": 31, "name": "Kite Theory (2)", "join": "" }],
            "formats": [{ "name": "Vinyl", "qty": "1", "descriptions": ["LP", "Unofficial Release"] }], "tracklist": []
        }),
        ("discogs", "/releases/4712") => json!({ "id": 4712, "title": "Tide Tables", "master_id": 900, "artists": [{ "id": 32, "name": "Low Harbour", "join": "" }], "tracklist": [] }),
        ("discogs", "/masters/901") => json!({
            "id": 901, "title": "Undertow", "year": 2004, "artists": [{ "id": 33, "name": "Pale Harbour (3)", "join": "&" }, { "id": 34, "name": "Glass Pier", "join": "" }]
        }),
        _ => return Some((404, json!({ "message": "Release not found." }).to_string())),
    };
    Some((200, answer.to_string()))
}

/// The task an open answered, once it has ended, as the asker's pages read it.
async fn ended(w: &Whole, by: (&str, &str), opened: &Value) -> Value {
    let id = opened["task"]["id"].as_u64().unwrap_or_else(|| panic!("a task: {opened}"));
    for _ in 0..1500 {
        let (_, listed) = ask(w, by, Method::GET, "/api/tasks", Value::Null).await;
        if let Some(t) = listed["tasks"].as_array().into_iter().flatten().find(|t| t["id"].as_u64() == Some(id) && !t["finished"].is_null()) {
            return t.clone();
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the open never ended: {opened}");
}

/// Discogs held: a release nothing here holds answers at once, no record yet and a task, which a second open joins; nothing is asked
/// in the handler. Once Discogs answers, its record is made with Discogs' names, unofficial and with no master, and the next open
/// answers it at once. A master's record by two artists is named as Discogs joins them. A release whose master's record is here opens
/// that record, as it is. One Discogs doesn't have says so and makes nothing; Discogs switched off says so at once. Names alone open
/// nothing, as before.
#[tokio::test]
async fn a_discogs_link_opens_its_record_by_its_number_alone() {
    let state = cratarr_records::app::references::TestState::set().await;
    let w = Whole::open_own_with_data("discogs-link").await;
    let asks = StandIns::set(Arc::new(discogs)).await;
    let (alice, bob) = (w.user("alice"), w.user("bob"));
    let (alice, bob) = (("cookie", alice.as_str()), ("cookie", bob.as_str()));
    let cat = w.app.library.catalogue();
    let records = || cat.count_for_tests("SELECT count(*) FROM records");
    let named = |id: &Value| -> (String, String) {
        let n = id.as_str().and_then(cratarr_domain::ids::served::record_number).unwrap_or_else(|| panic!("a record: {id}"));
        cat.db_for_tests().query_row("SELECT title, artist FROM records WHERE id = ?1", [n], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
    };
    let open = |body: Value, by, n| scoped(&w, by, Method::POST, "/api/records/open", body, n);
    let before = records();

    asks.hold("discogs");
    let (status, first) = tokio::time::timeout(Duration::from_secs(5), open(json!({ "discogs_release": 4711 }), alice, 1)).await.expect("answered before Discogs does");
    assert_eq!((status, first["record"].clone()), (StatusCode::OK, Value::Null), "no record yet: {first}");
    let (_, second) = tokio::time::timeout(Duration::from_secs(5), open(json!({ "discogs_release": 4711 }), bob, 2)).await.expect("answered before Discogs does");
    assert_eq!(second["task"]["id"], first["task"]["id"], "one question, whoever pastes it");
    assert_eq!(records(), before, "nothing made before Discogs gives its names");
    asks.let_go();
    let task = ended(&w, alice, &first).await;
    let made = task["result"]["record"].clone();
    assert_eq!(named(&made), ("Night Ferry".to_string(), "Kite Theory".to_string()), "Discogs' names, its namesake mark aside: {task}");
    assert!((1..=2).all(|n| asks_of(&asks.asked(), n).0.is_empty()), "nothing asked in a handler");
    let (_, again) = open(json!({ "discogs_release": 4711 }), bob, 3).await;
    assert_eq!((again["record"].clone(), records()), (made, before + 1), "here now: opened at once, none made twice");

    let (_, master) = open(json!({ "discogs_master": 901 }), alice, 4).await;
    let task = ended(&w, alice, &master).await;
    assert_eq!(named(&task["result"]["record"]), ("Undertow".to_string(), "Pale Harbour & Glass Pier".to_string()), "{task}");

    let tide = cat.record_for_tests("Tide Tables", 0);
    let its = format!("al-{tide}");
    cat.file().write_blocking(|tx| cat.set_reference(tx, &its, &Ref::new("discogs", "master", "900"), "link")).unwrap();
    let held = records();
    let (_, release) = open(json!({ "discogs_release": 4712 }), alice, 5).await;
    let task = ended(&w, alice, &release).await;
    assert_eq!((task["result"]["record"].clone(), records()), (json!(its), held), "the record of its master, none made: {task}");
    let refs: Vec<String> = cat.references_of(&its).unwrap().into_iter().map(|(r, _)| format!("{} {}", r.kind, r.value)).collect();
    assert_eq!(refs, ["master 900"], "as it is: the release pasted is not put on it");

    let (_, none) = open(json!({ "discogs_release": 4999 }), alice, 6).await;
    let task = ended(&w, alice, &none).await;
    assert_eq!((task["error"].clone(), records()), (json!("Discogs has no such release"), held), "{task}");

    cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, false);
    let (status, off) = open(json!({ "discogs_release": 4713 }), alice, 7).await;
    assert_eq!((status, off["error"].clone()), (StatusCode::CONFLICT, json!("Discogs is switched off")), "{off}");
    let (status, _) = open(json!({ "title": "Night Ferry", "artist": "Kite Theory" }), alice, 8).await;
    assert_eq!((status, records()), (StatusCode::CONFLICT, held), "never by its names alone");
}
