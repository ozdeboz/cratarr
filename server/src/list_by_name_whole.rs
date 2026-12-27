//! A record not here that no reference gives a tracklist for (the owner, 2026-12-26): Discogs' master of its very names and year is
//! shown, said to be found by name, and counts nowhere. Through the whole router.

use std::sync::Arc;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::artists_dc3a2::ask;
use crate::search_beyond_whole::world;
use crate::whole_router::Whole;
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_core::app::reach::stand_ins::{Asked, StandIns};
use cratarr_discography::discography_catalogue::{CatalogueRecordRows, CatalogueReferences, CatalogueTracklists};

/// Discogs by names: "Night Ferry" once of that year (and once of another), "Undertow" twice alike, "Tide Tables" of another year.
/// MusicBrainz answers nothing.
fn sources(q: &Asked) -> Option<(u16, String)> {
    let asked = |name: &str| reqwest::Url::parse(&format!("http://fake/?{}", q.query)).unwrap().query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned());
    let master = |id: u32, title: &str, year: &str| json!({ "id": id, "title": format!("Kite Theory - {title}"), "year": year });
    let track = |position: &str, title: &str| json!({ "position": position, "type_": "track", "title": title, "duration": "3:20" });
    let answer = match (q.source, q.path.as_str()) {
        ("discogs", "/database/search") => json!({ "results": match asked("release_title").as_deref() {
            Some("Night Ferry") => vec![master(76, "Night Ferry", "1987"), master(77, "Night Ferry", "2004")],
            Some("Undertow") => vec![master(81, "Undertow", "2004"), master(82, "Undertow", "2004")],
            Some("Tide Tables") => vec![master(91, "Tide Tables", "1999")],
            _ => Vec::new(),
        } }),
        ("discogs", "/masters/77" | "/masters/81" | "/masters/82" | "/masters/91") => json!({ "id": 77, "main_release": 4711 }),
        ("discogs", "/releases/4711") => json!({ "id": 4711, "title": "Night Ferry", "year": 2004, "tracklist": [track("A1", "Pier"), track("A2", "Lantern")] }),
        ("musicbrainz", _) => return Some((500, "broken".to_string())),
        _ => return Some((404, json!({ "message": "Not found." }).to_string())),
    };
    Some((200, answer.to_string()))
}

/// Opened by its release group and names, of 2004: its record, and its page once its read has ended.
async fn opened(w: &Whole, alice: &str, group: u32, title: &str) -> (String, Value) {
    let by = ("cookie", alice);
    let body = json!({ "release_group": format!("1cc00000-0000-4000-8000-0000000007{group:02}"), "title": title, "artist": "Kite Theory", "year": 2004 });
    let (status, opened) = ask(w, by, Method::POST, "/api/records/open", body).await;
    assert_eq!(status, StatusCode::OK, "{opened}");
    let record = opened["record"].as_str().unwrap_or_else(|| panic!("its record: {opened}")).to_string();
    let mut page = Value::Null;
    for _ in 0..300 {
        page = ask(w, by, Method::GET, &format!("/api/albums/cratarr/{record}"), Value::Null).await.1;
        if page["looking"] != json!(true) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    (record, page)
}

fn tracks(page: &Value) -> Vec<&str> {
    page["rows"].as_array().into_iter().flatten().filter_map(|r| r["name"].as_str()).collect()
}

/// MusicBrainz doesn't answer and the record has no link to Discogs: Discogs' master of its artist, title and year gives its tracks,
/// and the page says they were found by name. It is no reference of the record, and gives way once a reference gives a list. Two
/// masters that match, or one of another year, show none, and the page says why as before.
#[tokio::test]
async fn a_record_no_reference_lists_shows_discogs_tracks_by_its_names() {
    let asks = StandIns::set(Arc::new(sources)).await.with_musicbrainz_ws();
    let (w, alice) = world("list-by-name").await;
    let (record, page) = opened(&w, &alice, 1, "Night Ferry").await;
    assert_eq!((tracks(&page), page["list_by_name"].clone()), (vec!["Pier", "Lantern"], json!(true)), "{page}, asked: {:?}", asks.asked().iter().map(|a| (a.source, a.path.clone())).collect::<Vec<_>>());
    let cat = w.app.library.catalogue();
    let of_discogs: Vec<Ref> = cat.references_of(&record).unwrap().into_iter().map(|(r, _)| r).filter(|r| r.source == "discogs").collect();
    assert_eq!(of_discogs, Vec::new(), "no reference of the record");
    let n = cratarr_domain::ids::served::record_number(&record).unwrap();
    assert_eq!(cat.requested(&[n]).unwrap()[&n].list, None, "its tracks are not known by it");

    for (group, title) in [(2, "Undertow"), (3, "Tide Tables")] {
        let (_, page) = opened(&w, &alice, group, title).await;
        assert_eq!((tracks(&page), page["no_list"][0]["source"].clone()), (Vec::new(), json!("musicbrainz")), "{title}: {page}");
    }

    let own = vec![cratarr_domain::facts::RefTrack { disc: 1, position: 1, title: "Harbour".into(), length_ms: Some(200_000), recording: None, side: None }];
    cat.file().write_blocking(|tx| cat.set_reference_tracks(tx, n, "musicbrainz", &own)).unwrap();
    let page = ask(&w, ("cookie", alice.as_str()), Method::GET, &format!("/api/albums/cratarr/{record}"), Value::Null).await.1;
    assert_eq!((tracks(&page), page.get("list_by_name")), (vec!["Harbour"], None), "a reference's list takes its place: {page}");
}
