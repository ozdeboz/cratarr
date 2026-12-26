//! Settings › Connections and Discovery through the router `main` serves: the switches, one way for each source, and the
//! server's keys, saved and never shown. Each test reaches routes no test had reached (0.20's gate: routes-untested.txt). A test
//! that switches takes the switches' one lock and puts back what it changed (Y12: the process shares them until G4).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::whole_router::Whole;

/// O5: "Pause background reading" switches the background reading off, and on again; Settings reads it as it stands.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
async fn background_reading_is_paused_and_let_go_on() {
    let _state = cratarr_store::app::switches::TEST_STATE.write().await;
    // The switches written to a user data of their own (K6), as `main` names the server's.
    let _ = cratarr_store::app::switches::user_data_for_tests();
    let w = Whole::open("background").await;
    let me = w.session("me");
    let was = w.read(&me, "/api/settings/background").await["enabled"].as_bool().expect("a switch");
    let (status, off) = w.json(&me, Method::PUT, "/api/settings/background", json!({ "enabled": false })).await;
    assert_eq!((status, &off["enabled"]), (StatusCode::OK, &json!(false)), "{off}");
    assert_eq!(w.read(&me, "/api/settings/background").await["enabled"], false, "paused");
    assert!(cratarr_store::app::switches::background_paused());
    assert_eq!(w.json(&me, Method::PUT, "/api/settings/background", json!({ "enabled": was })).await.1["enabled"], was, "put back");
}

/// EQ1, SRC-3: Discovery and metadata lists each source with its switch, and a source is switched by its name, the one way
/// whichever it is; a name with no switch is refused.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
async fn a_source_is_switched_by_its_name() {
    let _state = cratarr_store::app::switches::TEST_STATE.write().await;
    // The switches written to a user data of their own (K6), as `main` names the server's.
    let _ = cratarr_store::app::switches::user_data_for_tests();
    let w = Whole::open("sources").await;
    let me = w.session("me");
    let listed = w.read(&me, "/api/settings/sources").await;
    let on = |answer: &Value, name: &str| answer["sources"].as_array().unwrap().iter().find(|s| s["name"] == name).map(|s| s["on"].clone());
    let name = listed["sources"].as_array().unwrap().iter().find(|s| s["on"] == true).and_then(|s| s["name"].as_str()).expect("a source switched on").to_string();
    let (status, off) = w.json(&me, Method::PUT, &format!("/api/settings/sources/{name}"), json!({ "enabled": false })).await;
    assert_eq!(status, StatusCode::OK, "{off}");
    assert_eq!(on(&off, &name), Some(json!(false)), "{off}");
    assert_eq!(on(&w.read(&me, "/api/settings/sources").await, &name), Some(json!(false)));
    assert_eq!(on(&w.json(&me, Method::PUT, &format!("/api/settings/sources/{name}"), json!({ "enabled": true })).await.1, &name), Some(json!(true)), "put back");
    let (status, said) = w.json(&me, Method::PUT, "/api/settings/sources/no-such-source", json!({ "enabled": false })).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
}

/// The server's AcoustID key: saved, said to be set, never shown; letters and digits only; an empty one takes it away.
#[tokio::test]
async fn the_acoustid_key_is_saved_and_never_shown() {
    let w = Whole::open("acoustid").await;
    let me = w.session("me");
    assert_eq!(w.read(&me, "/api/settings/acoustid").await, json!({ "set": false }));
    assert_eq!(w.json(&me, Method::PUT, "/api/settings/acoustid", json!({ "key": "not a key!" })).await.0, StatusCode::CONFLICT);
    let (status, saved) = w.json(&me, Method::PUT, "/api/settings/acoustid", json!({ "key": "Ab12Cd34" })).await;
    assert_eq!((status, saved), (StatusCode::OK, json!({ "set": true })));
    assert_eq!(w.read(&me, "/api/settings/acoustid").await, json!({ "set": true }), "set, the key never sent");
    assert_eq!(w.json(&me, Method::PUT, "/api/settings/acoustid", json!({ "key": "" })).await.1, json!({ "set": false }), "taken away");
}

/// Decision 0069 amended: the server's own Last.fm key, 32 hexadecimal digits, saved and never shown; an empty one takes it away.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: its answer reads Last.fm's switch")]
async fn the_servers_lastfm_key_is_saved_and_never_shown() {
    let _state = cratarr_store::app::switches::TEST_STATE.read().await;
    let w = Whole::open("lastfm-key").await;
    let me = w.session("me");
    // Invented: 32 hexadecimal digits, as a Last.fm key is.
    let key = &"0123456789abcdef".repeat(2);
    assert_eq!(w.read(&me, "/api/settings/lastfm").await["saved"], false);
    assert_eq!(w.json(&me, Method::PUT, "/api/settings/lastfm", json!({ "key": "short" })).await.0, StatusCode::CONFLICT, "32 hexadecimal digits");
    let (status, saved) = w.json(&me, Method::PUT, "/api/settings/lastfm", json!({ "key": key })).await;
    assert_eq!((status, &saved["saved"]), (StatusCode::OK, &json!(true)), "{saved}");
    let shown = w.read(&me, "/api/settings/lastfm").await;
    assert_eq!(shown["saved"], true);
    assert!(!shown.to_string().contains(key), "never sent: {shown}");
    assert_eq!(w.json(&me, Method::PUT, "/api/settings/lastfm", json!({ "key": "" })).await.1["saved"], false, "taken away");
}

/// Settings › Connections, read as each stands on a new server: MusicBrainz, Bandcamp, Discogs and Soulseek with their switches,
/// no Discogs or Soulseek key saved, writing facts into the files, and every connection's state.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: these answers read them")]
async fn the_connections_read_as_they_stand() {
    let _state = cratarr_store::app::switches::TEST_STATE.read().await;
    let w = Whole::open("connections").await;
    let me = w.session("me");
    for path in ["/api/settings/musicbrainz", "/api/settings/bandcamp", "/api/settings/discogs", "/api/settings/slskd"] {
        assert!(w.read(&me, path).await["enabled"].is_boolean(), "{path}: its switch");
    }
    assert_eq!(w.read(&me, "/api/settings/discogs").await["set"], false, "no key saved");
    assert_eq!(w.read(&me, "/api/settings/slskd").await["set"], false, "no key saved");
    assert!(w.read(&me, "/api/settings/file-facts").await.is_object());
    let states = w.read(&me, "/api/settings/connections/state").await;
    assert!(states.is_object() || states.is_array(), "{states}");
}

/// The kind of word a catalogue row is, by its name, from the Catalogue sheet's answer.
fn kind_row<'a>(catalogue: &'a Value, kind: &str) -> &'a Value {
    catalogue["kinds"].as_array().unwrap().iter().find(|k| k["kind"] == kind).unwrap_or_else(|| panic!("{kind} in {catalogue}"))
}

/// The Catalogue sheet: every kind of word with whether it is written to the files; a kind's writing switched, the sheet reads
/// it so, and put back.
#[tokio::test]
async fn a_kind_of_word_is_written_to_the_files_or_not() {
    let w = Whole::open("words-write").await;
    let me = w.session("me");
    let was = kind_row(&w.read(&me, "/api/words/catalogue").await, "genre")["write"].as_bool().expect("its writing");
    let (status, row) = w.json(&me, Method::PUT, "/api/words/catalogue/genre", json!({ "write": !was })).await;
    assert_eq!((status, &row["write"]), (StatusCode::OK, &json!(!was)), "{row}");
    assert_eq!(kind_row(&w.read(&me, "/api/words/catalogue").await, "genre")["write"], !was, "the sheet reads it so");
    assert_eq!(w.json(&me, Method::PUT, "/api/words/catalogue/genre", json!({ "write": was })).await.1["write"], was, "put back");
    assert!(!w.json(&me, Method::PUT, "/api/words/catalogue/no-such-kind", json!({ "write": true })).await.0.is_success(), "no such kind");
}

/// A word's spellings in its kind's alias list (a style's, kept in the user data): set, listed with the word, one that folds to
/// the word itself left out; none, the word's entry goes.
#[tokio::test]
async fn a_words_spellings_are_kept_in_its_kinds_aliases() {
    let w = Whole::open("words-aliases").await;
    let me = w.session("me");
    let (status, list) = w.json(&me, Method::PUT, "/api/words/aliases/style", json!({ "word": "Drum and Bass", "aliases": ["Drum & Bass", "DnB"] })).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    let entry = list.as_array().unwrap().iter().find(|a| a["word"] == "Drum and Bass").unwrap_or_else(|| panic!("its entry: {list}"));
    assert_eq!(entry["aliases"], json!(["DnB"]), "a spelling that folds to the word itself is the word, no alias");
    let (_, list) = w.json(&me, Method::PUT, "/api/words/aliases/style", json!({ "word": "Drum and Bass", "aliases": [] })).await;
    assert!(list.as_array().unwrap().iter().all(|a| a["word"] != "Drum and Bass"), "none, its entry goes: {list}");
}

/// Decision 0044, the folder browser: the mounts listed; a folder Cratarr cannot see refused, never read; a chosen folder that
/// is gone still told about, as gone; the music folders found not chosen yet suggested.
#[tokio::test]
async fn the_folder_browser_shows_only_what_cratarr_can_see() {
    let w = Whole::open("folders").await;
    let me = w.session("me");
    assert!(w.read(&me, "/api/folders").await["folders"].is_array(), "the mounts");
    let (status, said) = w.json(&me, Method::GET, "/api/folders?path=%2Fno%2Fsuch%2Ffolder", Value::Null).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let gone = w.read(&me, "/api/folders/status?path=%2Fno%2Fsuch%2Ffolder").await;
    assert_eq!((&gone["exists"], &gone["writable"]), (&json!(false), &json!(false)), "{gone}");
    assert_eq!(w.json(&me, Method::GET, "/api/folders/status", Value::Null).await.0, StatusCode::BAD_REQUEST, "which folder?");
    assert!(w.read(&me, "/api/folders/suggested").await["folders"].is_array());
}

/// A source's settings checked as the page fills them in, the administrators': alice is refused; the administrator's draft of
/// Cratarr's own library, switched off, is answered as it would stand, and nothing is saved: the library still on.
#[tokio::test]
async fn a_sources_draft_is_checked_and_nothing_saved() {
    let w = Whole::open_own("preview").await;
    w.served.accounts.users.create("alice", "alice pw", false).unwrap();
    let own = w.app.library.live().iter().map(|a| a.cfg.clone()).find(|c| c.kind == "cratarr").expect("Cratarr's own library");
    assert!(own.enabled);
    let mut draft = serde_json::to_value(&own).unwrap();
    draft["enabled"] = json!(false);
    let (status, _) = w.json(&w.session("alice"), Method::POST, "/api/settings/preview", json!({ "source": draft })).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "the administrators' alone");
    let (status, view) = w.json(&w.session("me"), Method::POST, "/api/settings/preview", json!({ "source": draft })).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!((&view["id"], &view["kind"], &view["enabled"]), (&json!(own.id), &json!("cratarr"), &json!(false)), "{view}");
    assert!(w.app.library.live().iter().any(|a| a.cfg.id == own.id && a.cfg.enabled), "nothing saved: still on");
}

/// Home Assistant's connection switched off and on again, the administrators': alice is refused; the administrator's switch
/// answers with no content each time, and Settings reads it as it stands.
#[tokio::test]
async fn home_assistants_connection_is_switched_off_and_on() {
    let w = Whole::open_with_users("home-assistant").await;
    let path = "/api/connections/home-assistant";
    let (status, _) = w.json(&w.session("alice"), Method::PUT, path, json!({ "on": false })).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "the administrators' alone");
    let me = w.session("me");
    assert_eq!(w.read(&me, path).await["on"], true, "on to begin with");
    assert_eq!(w.json(&me, Method::PUT, path, json!({ "on": false })).await.0, StatusCode::NO_CONTENT);
    assert_eq!(w.read(&me, path).await["on"], false, "switched off");
    assert_eq!(w.json(&me, Method::PUT, path, json!({ "on": true })).await.0, StatusCode::NO_CONTENT);
    assert_eq!(w.read(&me, path).await["on"], true, "on again");
}
