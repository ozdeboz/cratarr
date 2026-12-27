//! A typed search for an album outside the library (Beyond), through the whole router: what Discogs and MusicBrainz have of it is
//! found by its artist and title (the owner, 2026-12-26: "Discogs is my prime focus").

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::artists_dc3a2::ask;
use crate::artists_lookups::ended_for;
use crate::whole_router::Whole;
use cratarr_core::app::reach::stand_ins::{Asked, StandIns};
use cratarr_records::app::discogs::{KEY, SECRET};

/// A question's value for `name`.
fn asked_for(q: &Asked, name: &str) -> Option<String> {
    reqwest::Url::parse(&format!("http://fake/?{}", q.query)).unwrap().query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned())
}

/// MusicBrainz having none of the words.
fn nothing(q: &Asked) -> (u16, String) {
    let list = if q.path == "/ws/2/artist" { "artists" } else { "release-groups" };
    (200, json!({ list: [] }).to_string())
}

/// Alice's search for `q` from `offset`, followed to its end: its answer.
async fn searched(w: &Whole, alice: &str, q: &str, offset: usize) -> Value {
    let (status, sent) = ask(w, ("cookie", alice), Method::POST, "/api/search/beyond", json!({ "q": q, "limit": 20, "offset": offset })).await;
    if status == StatusCode::OK {
        return sent;
    }
    ended_for("alice", sent["task"]["id"].as_u64().unwrap_or_else(|| panic!("its task: {sent}"))).await.result.unwrap_or_default()
}

/// The answer's rows, each its artist and title.
fn rows(answer: &Value) -> Vec<String> {
    answer["albums"].as_array().into_iter().flatten().map(|a| format!("{} - {}", a["artist"].as_str().unwrap(), a["title"].as_str().unwrap())).collect()
}

/// A server with Discogs' key, and Alice signed in.
pub(crate) async fn world(name: &str) -> (Whole, String) {
    let w = Whole::open_own_with_data(name).await;
    let ud = &w.served.userdata;
    ud.file().write_blocking(|tx| ud.set_import_choice(tx, KEY, "a-key")).unwrap();
    ud.file().write_blocking(|tx| ud.set_import_choice(tx, SECRET, "a-secret")).unwrap();
    let alice = w.user("alice");
    (w, alice)
}

/// Two spellings of the same letters are two questions to Discogs, which reads them differently: the first finds nothing, and that
/// nothing is never the other's answer (production, 2026-12-26: an album was missed for as long as the answer to another spelling
/// was kept). The same words asked again, however spaced or in capitals, are one.
#[tokio::test]
async fn one_spellings_answer_is_never_anothers() {
    let asks = StandIns::set(Arc::new(|q: &Asked| {
        Some(match (q.source, q.path.as_str()) {
            ("discogs", "/database/search") if asked_for(q, "q").as_deref() == Some("tarn vex") => (200, json!({ "results": [{ "id": 9, "title": "Tarn - VEX" }] }).to_string()),
            ("discogs", "/database/search") => (200, json!({ "results": [] }).to_string()),
            ("musicbrainz", _) => nothing(q),
            _ => (404, String::new()),
        })
    }))
    .await
    .with_musicbrainz_ws();
    let (w, alice) = world("search-spelled").await;
    let found = |v: &Value| rows(v).contains(&"Tarn - VEX".to_string());
    searched(&w, &alice, "tarn v.e.x.", 0).await;
    let plain = searched(&w, &alice, "tarn vex", 0).await;
    assert!(found(&plain), "asked for itself: {plain}, asked: {:?}", asks.asked().iter().filter_map(|a| asked_for(a, "q")).collect::<Vec<_>>());
    let asked = || asks.asked().iter().filter(|a| asked_for(a, "q").is_some()).count();
    let before = asked();
    assert!(found(&searched(&w, &alice, " Tarn  VEX ", 0).await), "the same words");
    assert_eq!(asked(), before, "one answer: not asked again");
}

/// A page of Discogs' search in its own poor order: rows that hold none of the words (it matched inside their catalogue numbers), one
/// of the artist's other albums at place 10, and the album itself at place 73. Its second page: one row more.
fn discogs(q: &Asked) -> (u16, String) {
    if let Some(track) = asked_for(q, "track") {
        return with_a_track(&track);
    }
    let row = |id: usize, title: String| json!({ "id": id, "title": title, "year": "2001" });
    let page: usize = asked_for(q, "page").and_then(|p| p.parse().ok()).unwrap_or(1);
    let rows: Vec<Value> = match page {
        1 => (1..=100)
            .map(|n| match n {
                10 => row(n, "Tarn - Cairns".into()),
                73 => row(n, "Tarn (4) - NLX".into()),
                _ => row(n, format!("Quiet Pine - Volume {n}")),
            })
            .collect(),
        _ => vec![row(101, "Low Harbour - Volume 101".into())],
    };
    // As Discogs does: a shorter page asked is a shorter page given.
    let most = asked_for(q, "per_page").and_then(|p| p.parse().ok()).unwrap_or(50);
    (200, json!({ "results": rows.into_iter().take(most).collect::<Vec<_>>(), "pagination": { "pages": 2 } }).to_string())
}

/// Discogs' masters with such a track, seven of them; for one name a count of all its masters, as where the field is unknown to it, and
/// for another a refusal.
fn with_a_track(track: &str) -> (u16, String) {
    let names = ["Sable Coast - Harbour Songs", "Quiet Fen - Tidewater", "Low Marsh - Reeds", "Tall Grass - Meadow", "Amber Row - Second Field", "Grey Stone - Quarry", "Blue Hollow - Vale"];
    let results: Vec<Value> = (901..).zip(names).map(|(id, title)| json!({ "id": id, "title": title, "year": "2004" })).collect();
    match track {
        "broken lantern" => (500, "broken".to_string()),
        "dim lantern" => (200, json!({ "results": results, "pagination": { "items": 2_400_000 } }).to_string()),
        _ => (200, json!({ "results": results, "pagination": { "items": 7 } }).to_string()),
    }
}

/// A master's answer: its tracklist, two of them with a track of the name.
fn master(path: &str) -> (u16, String) {
    let second = match path.trim_start_matches("/masters/") {
        "902" => "Slow Lantern",
        "905" => "Slow Lantern (Reprise)",
        _ => "Gravel",
    };
    let track = |position: &str, title: &str| json!({ "position": position, "type_": "track", "title": title, "duration": "3:20" });
    (200, json!({ "main_release": 1, "tracklist": [track("1", "First Light"), track("2", second)] }).to_string())
}

/// MusicBrainz' release groups by its own scores, the album second; its artists none.
fn musicbrainz(q: &Asked) -> (u16, String) {
    let group = |n: u32, title: &str, artist: &str, score: u32| json!({ "id": format!("1cc00000-0000-4000-8000-0000000004{n:02}"), "title": title, "score": score, "artist-credit": [{ "name": artist }] });
    match q.path.as_str() {
        "/ws/2/release-group" => (200, json!({ "release-groups": [group(1, "NLX Sessions", "Glass Pier", 100), group(2, "NLX", "Tarn", 90)] }).to_string()),
        _ => (200, json!({ "artists": [] }).to_string()),
    }
}

/// Both sources answering so, and what breaks MusicBrainz while it is set.
async fn both() -> (StandIns, Arc<AtomicBool>) {
    let down = Arc::new(AtomicBool::new(false));
    let broken = down.clone();
    let asks = StandIns::set(Arc::new(move |q: &Asked| {
        Some(match (q.source, q.path.as_str()) {
            ("discogs", "/database/search") => discogs(q),
            ("discogs", path) if path.starts_with("/masters/") => master(path),
            ("musicbrainz", _) if broken.load(SeqCst) => (500, "broken".to_string()),
            ("musicbrainz", _) => musicbrainz(q),
            _ => (404, String::new()),
        })
    }));
    (asks.await.with_musicbrainz_ws(), down)
}

/// Discogs is asked for its longest page at once and its rows are ranked by the words, so an album far down its list comes first:
/// both sources' rows that hold every word, then those that hold some, then those that hold none. The next page of the same search
/// asks Discogs nothing; one past its longest page asks its second. Initials typed with points are asked of MusicBrainz as the word
/// they are, and find the same album.
#[tokio::test]
async fn an_album_is_found_by_its_artist_and_title_wherever_its_source_lists_it() {
    let (asks, _) = both().await;
    let (w, alice) = world("search-ranked").await;
    let of_discogs = || asks.asked().iter().filter(|a| a.source == "discogs").map(|a| (asked_for(a, "per_page").unwrap(), asked_for(a, "page").unwrap())).collect::<Vec<_>>();

    let first = rows(&searched(&w, &alice, "tarn nlx", 0).await);
    assert_eq!(first[..4], ["Tarn - NLX", "Tarn - NLX", "Glass Pier - NLX Sessions", "Tarn - Cairns"], "MusicBrainz' and Discogs' own, then those with one of the words: {first:?}");
    assert!(first[4..].iter().all(|r| r.starts_with("Quiet Pine")), "none of the words, last: {first:?}");
    assert_eq!(of_discogs(), [("100".to_string(), "1".to_string())], "its longest page, once");
    let next = rows(&searched(&w, &alice, "tarn nlx", 20).await);
    assert!(next.len() == 20 && next.iter().all(|r| r.starts_with("Quiet Pine") && !first.contains(r)), "the next twenty, none twice: {next:?}");
    assert_eq!(of_discogs().len(), 1, "from the page it gave already");
    let past = rows(&searched(&w, &alice, "tarn nlx", 100).await);
    assert_eq!((past, of_discogs().len()), (vec!["Low Harbour - Volume 101".to_string()], 2), "past it, its second page");

    let dotted = rows(&searched(&w, &alice, "T.A.R.N. nlx", 0).await);
    assert_eq!(dotted[..2], ["Tarn - NLX", "Tarn - NLX"], "{dotted:?}");
    let words: Vec<String> = asks.asked().iter().filter(|a| a.path == "/ws/2/release-group").filter_map(|a| asked_for(a, "query")).collect();
    assert_eq!(words.last().map(String::as_str), Some("tarn nlx"), "one word, as MusicBrainz keeps such a name: {words:?}");
}

/// One source answers before the other: the search's job tells its rows at once, saying whom it still asks, and ends with both, which
/// is kept. MusicBrainz failing: the answer names it and is not kept, so the same words ask it again, Discogs' part from what it gave.
#[tokio::test]
async fn one_sources_rows_show_while_the_other_is_asked_and_half_an_answer_is_never_kept() {
    let (asks, down) = both().await;
    let (w, alice) = world("search-halves").await;
    let by = ("cookie", alice.as_str());
    let body = json!({ "q": "tar nlx", "limit": 20, "offset": 0 });

    asks.hold("musicbrainz");
    let (_, sent) = ask(&w, by, Method::POST, "/api/search/beyond", body.clone()).await;
    let id = sent["task"]["id"].as_u64().unwrap_or_else(|| panic!("its task: {sent}"));
    let mut meanwhile = Value::Null;
    for _ in 0..400 {
        let (_, listed) = ask(&w, by, Method::GET, "/api/tasks", Value::Null).await;
        meanwhile = listed["tasks"].as_array().into_iter().flatten().find(|t| t["id"].as_u64() == Some(id)).cloned().unwrap_or_default();
        if !meanwhile["result"].is_null() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(meanwhile["finished"].is_null() && !meanwhile["result"].is_null(), "Discogs' rows while MusicBrainz is asked: {meanwhile}");
    assert_eq!((rows(&meanwhile["result"])[0].as_str(), meanwhile["result"]["asking"].clone()), ("Tarn - NLX", json!(["musicbrainz"])), "and whom it still asks");
    asks.let_go();
    let whole = ended_for("alice", id).await.result.unwrap_or_default();
    assert_eq!(rows(&whole)[..2], ["Tarn - NLX", "Tarn - NLX"], "MusicBrainz' too: {whole}");
    assert!(whole.get("asking").is_none() && whole.get("no_list").is_none(), "none left to ask, none failed: {whole}");
    assert_eq!(ask(&w, by, Method::POST, "/api/search/beyond", body).await.0, StatusCode::OK, "whole, so kept");

    down.store(true, SeqCst);
    let half = searched(&w, &alice, "tarn cairns", 0).await;
    assert_eq!((rows(&half)[0].as_str(), half["no_list"].clone()), ("Tarn - Cairns", json!([{ "source": "musicbrainz", "said": "unanswered" }])), "{half}");
    down.store(false, SeqCst);
    let of_discogs = asks.count("discogs");
    let again = searched(&w, &alice, "tarn cairns", 0).await;
    assert!(again.get("no_list").is_none() && rows(&again).iter().filter(|r| *r == "Tarn - NLX").count() == 2, "MusicBrainz asked again, as the half answer was not kept: {again}");
    assert_eq!(asks.count("discogs"), of_discogs, "Discogs' part from what it gave");
}

/// The dark number (the owner, 2026-12-26): what each source gave for a search stands in the log, how many rows, how many hold all the
/// words and the place of the first in the source's own order, never the words. A search that finds nothing whole says so too.
#[tokio::test]
async fn a_search_says_in_the_log_what_each_source_gave_never_its_words() {
    let (asks, _) = both().await;
    let (w, alice) = world("search-logged").await;
    let log = cratarr_core::diagnostics::printed();
    searched(&w, &alice, "nlx tarn", 0).await;
    searched(&w, &alice, "glass tarn", 0).await;
    drop(asks);
    let said: Vec<String> = log.lines().into_iter().filter_map(|l| l.split_once(" beyond: ").map(|(_, said)| said.to_string())).filter(|l| l.contains("rows=")).collect();
    let of = |source: &str| said.iter().filter(|l| l.contains(&format!("source=\"{source}\""))).cloned().collect::<Vec<_>>();
    let (discogs, musicbrainz) = (of("Discogs"), of("MusicBrainz"));
    assert!(discogs[0].contains("rows=100 whole=1 first=73"), "at its place in Discogs' own order: {said:?}");
    assert!(musicbrainz[0].contains("rows=2 whole=1 first=2"), "{said:?}");
    assert!(musicbrainz[1].contains("rows=2 whole=0") && discogs.iter().any(|l| l.contains("rows=100 whole=0")), "nothing whole: said, not left out: {said:?}");
    let lines = log.lines();
    assert!(lines.iter().filter(|l| l.contains(" beyond: ")).all(|l| !l.to_lowercase().contains("tarn") && !l.to_lowercase().contains("nlx")), "never the words: {lines:?}");
}

/// Words no row's artist and title hold may be a track's (the owner, 2026-12-26: a record is found by a track on it): Discogs is asked
/// last for its masters with such a track, and the tracklists of its first five are read. Those that have it stand first, each naming
/// the track; one whose tracks don't hold the words is no row. A search a row holds asks nothing of it.
#[tokio::test]
async fn a_record_is_found_by_a_track_on_it() {
    let (asks, _) = both().await;
    let (w, alice) = world("search-track").await;
    searched(&w, &alice, "cairns tarn", 0).await;
    assert_eq!(asks.asked().iter().filter(|a| asked_for(a, "track").is_some()).count(), 0, "a row holds the words");
    let found = searched(&w, &alice, "slow lantern", 0).await;
    let named: Vec<(String, Value)> = rows(&found).into_iter().zip(found["albums"].as_array().unwrap().iter().map(|a| a["track"].clone())).take(3).collect();
    let row = |name: &str, track: Value| (name.to_string(), track);
    assert_eq!(named[..2], [row("Quiet Fen - Tidewater", json!("Slow Lantern")), row("Amber Row - Second Field", json!("Slow Lantern (Reprise)"))], "{found}");
    assert_eq!((named[2].1.clone(), rows(&found).len()), (Value::Null, 24), "the others after them, as before: {found}");
    assert!(found.get("asking").is_none(), "all asked: {found}");
    let of_discogs: Vec<String> = asks.asked().iter().filter(|a| a.source == "discogs").map(|a| asked_for(a, "track").unwrap_or_else(|| a.path.clone())).collect();
    assert_eq!(of_discogs[of_discogs.len() - 6..], ["slow lantern", "/masters/901", "/masters/902", "/masters/903", "/masters/904", "/masters/905"], "six questions more, last");
}

/// Discogs' own count for the track as large as all its masters: its search didn't hear the field, so no tracklist is read and
/// nothing is shown of it, and the log says so, never the words. The question refused: the search answers without it, and that answer
/// is not kept, so the same words ask again.
#[tokio::test]
async fn a_track_field_unheard_or_refused_changes_no_answer() {
    let (asks, _) = both().await;
    let (w, alice) = world("search-track-unheard").await;
    let log = cratarr_core::diagnostics::printed();
    let unheard = searched(&w, &alice, "dim lantern", 0).await;
    assert_eq!((rows(&unheard).len(), asks.asked().iter().filter(|a| a.path.starts_with("/masters/")).count()), (22, 0), "{unheard}");
    let said: Vec<String> = log.lines().into_iter().filter(|l| l.contains(" beyond: ") && l.contains("by=\"track\"")).collect();
    assert!(said.len() == 1 && said[0].contains("of=2400000 heard=false") && !said[0].contains("lantern"), "{said:?}");
    let kept = |q: &str| json!({ "q": q, "limit": 20, "offset": 0 });
    let again = |q: &'static str| ask(&w, ("cookie", alice.as_str()), Method::POST, "/api/search/beyond", kept(q));
    assert_eq!(again("dim lantern").await.0, StatusCode::OK, "whole, so kept");
    let refused = searched(&w, &alice, "broken lantern", 0).await;
    assert_eq!((rows(&refused).len(), refused.get("no_list")), (22, None), "answered without it: {refused}");
    assert_eq!(again("broken lantern").await.0, StatusCode::ACCEPTED, "asked again");
}

/// Discogs' search for the words gives a hundred rows and none holds them all: it is asked again by its own fields, the words split
/// between the artist and the title, until a row does, which stands first. Four questions more at most, and none once the first answer
/// holds the album. A word with points inside is asked run together first.
#[tokio::test]
async fn an_album_discogs_words_miss_is_asked_for_by_artist_and_title() {
    let asks = StandIns::set(Arc::new(|q: &Asked| {
        Some(match (q.source, q.path.as_str(), asked_for(q, "artist"), asked_for(q, "release_title")) {
            ("discogs", "/database/search", None, _) if asked_for(q, "q").as_deref() == Some("Tarn quo") => (200, json!({ "results": [{ "id": 778, "title": "Tarn - Quo" }] }).to_string()),
            ("discogs", "/database/search", None, _) => discogs(q),
            ("discogs", "/database/search", Some(a), Some(t)) if a == "low harbour" && t == "vex" => (200, json!({ "results": [{ "id": 777, "title": "Low Harbour - Vex" }] }).to_string()),
            ("discogs", "/database/search", ..) => (200, json!({ "results": [] }).to_string()),
            ("musicbrainz", ..) => nothing(q),
            _ => (404, String::new()),
        })
    }))
    .await
    .with_musicbrainz_ws();
    let (w, alice) = world("search-fields").await;
    let pointed = rows(&searched(&w, &alice, "Tarn q.u.o.", 0).await);
    let of_words: Vec<String> = asks.asked().iter().filter_map(|a| asked_for(a, "q")).collect();
    assert_eq!((pointed[0].as_str(), of_words), ("Tarn - Quo", vec!["Tarn q.u.o.".to_string(), "Tarn quo".to_string()]), "and nothing more asked once it is found");
    let fields = || asks.asked().iter().filter_map(|a| Some((asked_for(a, "artist")?, asked_for(a, "release_title")?))).collect::<Vec<_>>();
    let pair = |a: &str, t: &str| (a.to_string(), t.to_string());

    let found = rows(&searched(&w, &alice, "vex low harbour", 0).await);
    assert_eq!(found[0], "Low Harbour - Vex", "{found:?}");
    assert_eq!(fields(), [pair("vex", "low harbour"), pair("harbour", "vex low"), pair("vex low", "harbour"), pair("low harbour", "vex")], "each once, until one has it");
    searched(&w, &alice, "quiet pine volume 7", 0).await;
    assert_eq!(fields().len(), 4, "the first answer holds it: nothing more asked");
    let none = searched(&w, &alice, "one two three four five", 0).await;
    assert_eq!((fields().len(), rows(&none).len()), (8, 20), "four more at most, and what the words gave stays");
}

/// The MCP server's `search` reads Beyond too (the owner, 2026-12-26: "Yes"), with a reading key: the rows in the order the page shows
/// them, each with its sources and how many of the words it holds, and the source that failed. The page's own search job, so what one
/// asked the other reads. Not asked for, nothing is asked of a source.
#[tokio::test]
async fn the_mcp_search_shows_what_the_page_shows_beyond_the_library() {
    let (asks, down) = both().await;
    let (w, alice) = world("search-mcp").await;
    let key = w.key("alice", "read");

    let plain = w.mcp(&key, "search", json!({ "query": "tarn nl" })).await;
    assert!(plain.get("groups").is_some() && plain.get("beyond").is_none(), "the library alone: {plain}");
    assert_eq!(asks.asked().len(), 0, "and no source asked");

    let whole = w.mcp(&key, "search", json!({ "query": "tarn nl", "beyond": true })).await;
    let said = |v: &Value| v["beyond"]["rows"].as_array().into_iter().flatten().map(|r| (r["place"].as_u64().unwrap(), format!("{} - {}", r["artist"].as_str().unwrap(), r["title"].as_str().unwrap()), r["words_held"].as_u64().unwrap(), r["sources"][0].as_str().unwrap().to_string())).collect::<Vec<_>>();
    let row = |place: u64, name: &str, held: u64, source: &str| (place, name.to_string(), held, source.to_string());
    assert_eq!(
        said(&whole).into_iter().take(4).collect::<Vec<_>>(),
        [row(1, "Tarn - NLX", 2, "musicbrainz"), row(2, "Tarn - NLX", 2, "discogs"), row(3, "Glass Pier - NLX Sessions", 1, "musicbrainz"), row(4, "Tarn - Cairns", 1, "discogs")],
        "{whole}"
    );
    assert_eq!((whole["beyond"]["words"].clone(), whole["beyond"]["failed"].clone()), (json!(2), json!([])), "{whole}");
    let asked = asks.asked().len();
    assert_eq!(rows(&searched(&w, &alice, "tarn nl", 0).await).len(), said(&whole).len(), "the page's answer is the same one");
    assert_eq!(asks.asked().len(), asked, "read, not asked again");

    down.store(true, SeqCst);
    let half = w.mcp(&key, "search", json!({ "query": "tarn cairn", "beyond": true })).await;
    assert_eq!((said(&half)[0].clone(), half["beyond"]["failed"].clone()), (row(1, "Tarn - Cairns", 2, "discogs"), json!([{ "source": "musicbrainz", "said": "unanswered" }])), "{half}");
}
