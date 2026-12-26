//! SCENARIOS-DC1b CU20 (a crate's own library rows: every reader takes its rows, then the switch), CT2 (Download… and Sync take the
//! same tracks of a crate) and UG4 (0.17's shared crate pictures move to their accounts at the step), through the router `main` serves.
//! LC11's world (`lists_dc1b::world`): MUSIC (main) and IN (Incoming); Night Ferry's track 3 in both, Signal's only in IN, Two Rooms'
//! only in MUSIC. alice's crates draw on Glass Harbour: "Dub" from every library, "Night" with IN off in its own rows.

use cratarr_domain::ids::AccountId;
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::lists_dc1b::{Late, send, world};
use cratarr_index::index_data::IndexData;

/// Glass Harbour's tracks: Night Ferry's track 3 (MUSIC and IN) and Signal's (IN only).
fn glass_harbour() -> Value {
    json!([{ "axis": "artist", "not": false, "value": { "kind": "any_of", "values": ["Glass Harbour"] } }])
}

/// The switch as a query: `without` once per library off.
fn without(keys: &[&str]) -> String {
    keys.iter().map(|k| format!("without={}", k.replace('/', "%2F"))).collect::<Vec<_>>().join("&")
}

/// alice's crate `name` over Glass Harbour, leaving out `off` in its own rows: its id.
async fn crate_of(l: &Late, name: &str, off: &[&str]) -> String {
    let (status, made) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/crates", json!({ "name": name, "conditions": glass_harbour(), "off": off })).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    made["id"].as_str().unwrap().to_string()
}

/// What each reader of a crate says it holds for alice with `off` switched off: the card's count, the rows page's total and its rows,
/// the kept list's tracks (Sync), Save as playlist's count, the Filter sheet's total (its axes and profile).
async fn readers(l: &Late, id: &str, off: &[&str], copy: &str) -> Vec<(&'static str, u64)> {
    let alice = l.w.session("alice");
    let q = without(off);
    let mut said = Vec::new();
    let (status, cards) = send(&l.w, &alice, Method::GET, &format!("/api/crates?{q}"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{cards}");
    let card = cards.as_array().unwrap().iter().find(|c| c["id"] == id).unwrap_or_else(|| panic!("{id} among {cards}"));
    said.push(("card", card["counts"]["all"].as_u64().unwrap_or_else(|| panic!("a count: {card}"))));
    let (status, rows) = send(&l.w, &alice, Method::GET, &format!("/api/crates/{id}/rows?limit=500&{q}"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{rows}");
    said.push(("rows' total", rows["total"].as_u64().unwrap()));
    said.push(("rows", rows["rows"].as_array().unwrap().len() as u64));
    let ask = json!({ "items": [{ "kind": "crate", "source": "cratarr", "id": id }], "without": off });
    let (status, kept) = send(&l.w, &alice, Method::POST, "/api/kept", ask).await;
    assert_eq!(status, StatusCode::OK, "{kept}");
    said.push(("Sync (/api/kept)", kept["items"][0]["tracks"].as_array().map_or(0, |t| t.len() as u64)));
    let filter = json!({ "list": { "kind": "crate", "id": id }, "without": off });
    let (status, filtered) = send(&l.w, &alice, Method::POST, "/api/filter", filter).await;
    assert_eq!(status, StatusCode::OK, "{filtered}");
    said.push(("the Filter sheet", filtered["total"].as_u64().unwrap()));
    let (status, saved) = send(&l.w, &alice, Method::POST, &format!("/api/crates/{id}/playlist"), json!({ "name": copy, "without": off })).await;
    assert_eq!(status, StatusCode::CREATED, "{saved}");
    said.push(("Save as playlist", saved["added"].as_u64().unwrap()));
    said
}

fn agree(said: &[(&str, u64)], n: u64, what: &str) {
    for (reader, count) in said {
        assert_eq!(*count, n, "{what}: {reader} says {count}, every reader {n}: {said:?}");
    }
}

/// CU20.2 (and its 14:44 addition). Given alice's Dub (every library) and Night (its rows leave IN out); When each reader asks with IN
/// off, then with IN on; Then IN off: Dub 1, Night 1; IN on: Dub 2, Night 1 (its own rows leave IN out), from every reader; Save as
/// playlist's copy holds what the crate showed. Never two readers disagreeing; Night's count rising when the switch turns IN on; a
/// count with no row for an Incoming-only line. Red first: Save as playlist and the Filter sheet read the switch alone.
#[tokio::test]
async fn a_crate_draws_from_its_rows_then_the_switch() {
    let l = world("cu20-2").await;
    let in_key = l.in_key.clone();
    let dub = crate_of(&l, "Dub", &[]).await;
    let night = crate_of(&l, "Night", &[&in_key]).await;
    agree(&readers(&l, &dub, &[&in_key], "Dub then").await, 1, "Dub, IN off");
    agree(&readers(&l, &night, &[&in_key], "Night then").await, 1, "Night, IN off");
    agree(&readers(&l, &dub, &[], "Dub now").await, 2, "Dub, IN on: its count and its rows agree, Signal's Incoming line drawn");
    agree(&readers(&l, &night, &[], "Night now").await, 1, "Night, IN on: its own rows leave IN out");
    // The snapshot holds what the crate showed.
    let lines = l.w.app.playlists.stores().store_for(Some("alice")).unwrap().entries("Night now").await.unwrap();
    assert_eq!(lines, [l.night.clone()], "Night's copy: Night Ferry's track alone");
}

/// CU20.2's Insights' Listed (the account's own crates' tracks). Given Night alone (its rows leave IN out), IN on; Then Listed counts
/// Night Ferry's track alone. Never Signal counted in Night. Red first: Listed reads the switch alone.
#[tokio::test]
async fn insights_listed_draws_from_a_crates_rows() {
    let l = world("cu20-2-listed").await;
    let in_key = l.in_key.clone();
    crate_of(&l, "Night", &[&in_key]).await;
    let (status, i) = send(&l.w, &l.w.session("alice"), Method::GET, "/api/insights", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{i}");
    assert_eq!(i["playlists"]["library_tracks_in_crates"], 1, "Listed in crates: Night's own rows, then the switch: {}", i["playlists"]);
}

/// CU20.1. Given alice's crate being made over Glass Harbour; When the editor previews with IN off in its rows (the switch on), and asks
/// the axes so; Then the preview counts the rows, then the switch (1, as with the switch off: 1); the axes count as the switch off does.
/// Never the rows written into the account's switch; a crate saved without its rows. Red first: the preview and the axes take no rows.
#[tokio::test]
async fn the_editor_counts_its_rows_then_the_switch() {
    let l = world("cu20-1").await;
    let alice = l.w.session("alice");
    let in_key = l.in_key.clone();
    let preview = |off: Vec<&str>, without: Vec<&str>| json!({ "conditions": glass_harbour(), "off": off, "without": without });
    let (status, rows) = send(&l.w, &alice, Method::POST, "/api/crates/preview", preview(vec![&in_key], vec![])).await;
    assert_eq!(status, StatusCode::OK, "{rows}");
    let (_, switch) = send(&l.w, &alice, Method::POST, "/api/crates/preview", preview(vec![], vec![&in_key])).await;
    let (_, every) = send(&l.w, &alice, Method::POST, "/api/crates/preview", preview(vec![], vec![])).await;
    assert_eq!((every["total"].as_u64(), switch["total"].as_u64()), (Some(2), Some(1)), "every library 2, the switch off 1");
    assert_eq!(rows["total"], 1, "the preview counts the crate's rows: {rows}");
    let known = |axes: &Value| axes.as_array().unwrap().iter().find(|a| a["key"] == "artist").map(|a| a["known"].clone()).unwrap();
    let axes = |q: String| {
        let (w, alice) = (&l.w, alice.clone());
        async move {
            let (status, a) = send(w, &alice, Method::GET, &format!("/api/crates/axes?{q}"), Value::Null).await;
            assert_eq!(status, StatusCode::OK, "{a}");
            a
        }
    };
    let (by_rows, by_switch, all) = (axes(format!("off={}", in_key.replace('/', "%2F"))).await, axes(without(&[&in_key])).await, axes(String::new()).await);
    assert_ne!(known(&all), known(&by_switch), "the switch narrows the axes");
    assert_eq!(known(&by_rows), known(&by_switch), "the axes count the crate's rows");
    // Saved, its rows are the crate's and never the account's switch.
    let id = crate_of(&l, "Late dub", &[&in_key]).await;
    let (status, saved) = send(&l.w, &alice, Method::GET, &format!("/api/crates/{id}"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["off"], json!([in_key.clone()]), "saved with its rows: {saved}");
    assert!(l.w.served.userdata.hidden_libraries_kept(&AccountId::from_raw("alice")).is_empty(), "the account's switch untouched");
}

/// CU20.5. Given Night's rows naming IN and a library gone (`cratarr/999`), and alice's switch naming the gone one; Then Night answers
/// from every reader, the gone key ignored without an error; a library its rows don't name counts (MUSIC, on). A guard: green today
/// (`folders_off` ignores a key it doesn't know, CR5), red on a build that fails a crate whose rows name a library gone.
#[tokio::test]
async fn a_crates_rows_meet_a_library_added_moved_or_gone() {
    let l = world("cu20-5").await;
    let in_key = l.in_key.clone();
    let night = crate_of(&l, "Night", &[&in_key, "cratarr/999"]).await;
    agree(&readers(&l, &night, &["cratarr/999"], "Night with a gone one").await, 1, "Night, a library gone");
}

/// CT2 (T-DC1b-24). Given alice's Dub; When she opens Download… (offline listening and Export as files) and turns on Sync, with IN off
/// and on; Then each takes the same tracks, the crate as it shows, from the server's one list. Never Download stopping where Sync goes
/// on; a cap that cuts silently. Red first: Download read the crate's rows a page at a time, to 10,000, on the page; the server has no
/// crate kind on offline or export.
#[tokio::test]
async fn a_crates_download_and_sync_agree() {
    let l = world("ct2").await;
    let alice = l.w.session("alice");
    let in_key = l.in_key.clone();
    let dub = crate_of(&l, "Dub", &[]).await;
    for off in [vec![in_key.as_str()], vec![]] {
        let ask = json!({ "items": [{ "kind": "crate", "source": "cratarr", "id": dub }], "without": off });
        let (_, kept) = send(&l.w, &alice, Method::POST, "/api/kept", ask).await;
        let ids = |tracks: &Value| -> Vec<String> { tracks.as_array().unwrap_or_else(|| panic!("tracks: {tracks}")).iter().map(|t| t["id"].as_str().unwrap().to_string()).collect() };
        let synced = ids(&kept["items"][0]["tracks"]);
        let (status, offline) = send(&l.w, &alice, Method::GET, &format!("/api/offline/crates/{dub}?source=cratarr&{}", without(&off)), Value::Null).await;
        assert_eq!(status, StatusCode::OK, "Download…'s list: {offline}");
        assert_eq!(ids(&offline["tracks"]), synced, "offline listening takes what Sync takes, {off:?}");
        let export = json!({ "what": { "kind": "crate", "id": dub, "without": off } });
        let (status, preview) = send(&l.w, &alice, Method::POST, "/api/export/preview", export).await;
        assert_eq!(status, StatusCode::OK, "Export as files: {preview}");
        assert_eq!(preview["tracks"].as_u64(), Some(synced.len() as u64), "Export as files takes what Sync takes, {off:?}");
    }
}

/// The crate editor's axes as disjunctive facets (the owner, 2026-12-08, from 0.19.0's staging hour). Given Night Ferry's genre tag
/// Dub (a style in its facts); When the editor asks its axes with its conditions (`filter`, Style Dub); Then Artist counts only the
/// Dub track (Kite Theory at 0, after Glass Harbour, still there), and Style, its own condition left out, counts as with none. Red
/// first: the axes take no conditions.
#[tokio::test]
async fn the_editors_axes_count_over_what_its_other_conditions_hold() {
    let x = crate::entities_dc1b::world("cu-facets", &[("genre", "Dub")]).await;
    let alice = x.w.session("alice");
    let axes = |q: String| {
        let (w, alice) = (&x.w, alice.clone());
        async move {
            let (status, a) = send(w, &alice, Method::GET, &format!("/api/crates/axes{q}"), Value::Null).await;
            assert_eq!(status, StatusCode::OK, "{a}");
            a
        }
    };
    let counts = |axes: &Value, key: &str| -> Vec<(String, u64)> {
        let a = axes.as_array().unwrap().iter().find(|a| a["key"] == key).unwrap();
        let values = a["values"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string());
        values.zip(a["counts"].as_array().unwrap().iter().map(|n| n.as_u64().unwrap())).collect()
    };
    let dub = json!([{ "axis": "style", "not": false, "value": { "kind": "any_of", "values": ["Dub"] } }]);
    let filter: String = dub.to_string().bytes().map(|b| if b.is_ascii_alphanumeric() { char::from(b).to_string() } else { format!("%{b:02X}") }).collect();
    let (all, dubbed) = (axes(String::new()).await, axes(format!("?filter={filter}")).await);
    let kite = |axes: &Value| counts(axes, "artist").into_iter().find(|(v, _)| v == "Kite Theory").map(|(_, n)| n);
    assert!(kite(&all).is_some_and(|n| n > 0), "Kite Theory counted with no conditions: {:?}", counts(&all, "artist"));
    assert_eq!(kite(&dubbed), Some(0), "Style Dub on: Kite Theory has no Dub track, still there: {:?}", counts(&dubbed, "artist"));
    assert!(counts(&dubbed, "artist").first().is_some_and(|(v, n)| v == "Glass Harbour" && *n > 0), "Glass Harbour's Dub track counted: {:?}", counts(&dubbed, "artist"));
    assert_eq!(counts(&dubbed, "artist").last().map(|(v, _)| v.as_str()), Some("Kite Theory"), "a value at 0 last");
    assert_eq!(counts(&dubbed, "style"), counts(&all, "style"), "Style's own condition left out of Style's counts");
}
