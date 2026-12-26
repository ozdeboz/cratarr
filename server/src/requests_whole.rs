//! A request's own routes through the router `main` serves: a request taken back by its asker, more of one's list, a Want asked of
//! Lidarr again, a short arrival accepted as delivered. The world is the whole router's (`Whole::open`, `open_own` where files
//! arrive, with its data folder where Lidarr is saved): Tide Tables (Deluxe) shown, not had. The stand-ins are held refusing: no
//! outside service is asked; Lidarr is a fake of the test's own (`knowing_nothing`). Each test reaches routes no test had reached
//! (0.20's gate: routes-untested.txt).

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::whole_router::Whole;
use cratarr_requests::app::requests_data::UserDataRequests;
use cratarr_discography::discography_catalogue::{CatalogueArtistLists, CatalogueArtists, CataloguePlacing, CatalogueReferences, CatalogueTracklists};

/// A request taken back by its asker (`POST /api/requests/{id}/cancel`): it is kept as cancelled, and taking it back again is
/// refused, as it is no more open.
#[tokio::test]
async fn a_request_is_taken_back_by_its_asker() {
    let w = Whole::open("req-cancel").await;
    let _quiet = quiet().await;
    let me = w.session("me");
    let shown = w.served.catalogue().record_for_tests("Tide Tables (Deluxe)", 0);
    let id = want(&w, &me, shown).await;
    let (status, answer) = w.json(&me, Method::POST, &format!("/api/requests/{id}/cancel"), Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    let kept = w.served.userdata.request(id).unwrap().expect("the request kept");
    assert_eq!(kept.status, cratarr_requests::app::requests::CANCELLED);
    let (status, again) = w.json(&me, Method::POST, &format!("/api/requests/{id}/cancel"), Value::Null).await;
    assert!(!status.is_success(), "taken back once: {status} {again}");
}

/// More of one's own Requests list (`GET /api/requests/more`, issue #2): the requests older than the last one shown, one's own
/// whatever their state. A request taken back and asked again is two: past the newer, the older is the more.
#[tokio::test]
async fn more_of_ones_requests_are_those_older_than_the_last_shown() {
    let w = Whole::open("req-more").await;
    let _quiet = quiet().await;
    let me = w.session("me");
    let shown = w.served.catalogue().record_for_tests("Tide Tables (Deluxe)", 0);
    let older = want(&w, &me, shown).await;
    let (status, answer) = w.json(&me, Method::POST, &format!("/api/requests/{older}/cancel"), Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    let newer = want(&w, &me, shown).await;
    assert_ne!(newer, older, "asked again: a request of its own");
    let (status, more) = w.json(&me, Method::GET, &format!("/api/requests/more?list=mine&before={newer}"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{more}");
    let ids: Vec<i64> = more.as_array().unwrap_or_else(|| panic!("a list: {more}")).iter().filter_map(|v| v["id"].as_i64()).collect();
    assert_eq!(ids, [older], "past the newer, the older alone: {more}");
}

/// "Ask Lidarr again" (`POST /api/requests/{id}/ask-lidarr`, DW13''): a Want Lidarr didn't take, Lidarr connected but answering
/// nothing (`knowing_nothing`), is handed to Lidarr alone again by its asker, and answers the request as it now reads.
#[tokio::test]
async fn a_want_lidarr_did_not_take_is_handed_to_it_again() {
    let w = Whole::open_own_with_data("req-ask-lidarr").await;
    let _quiet = quiet().await;
    let me = w.session("me");
    let lidarr = knowing_nothing().await;
    let (status, saved) = w.json(&me, Method::PUT, "/api/settings", json!({ "sources": [], "lidarr": { "url": lidarr, "api_key": "key", "enabled": true } })).await;
    assert!(status.is_success(), "Lidarr saved: {status} {saved}");
    let shown = w.served.catalogue().record_for_tests("Tide Tables (Deluxe)", 0);
    let id = want(&w, &me, shown).await;
    let before = w.served.userdata.request(id).unwrap().expect("the request kept");
    assert_eq!(before.status, cratarr_domain::app::requests::APPROVED, "an administrator's Want is approved: {before:?}");
    let (status, asked) = w.json(&me, Method::POST, &format!("/api/requests/{id}/ask-lidarr"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "asked again: {asked}");
    assert_eq!(asked["id"].as_i64(), Some(id), "the request as it now reads: {asked}");
}

/// A Lidarr that answers its version and knows nothing else: every other question an empty list. Its address.
async fn knowing_nothing() -> String {
    async fn any(uri: axum::http::Uri) -> axum::Json<Value> {
        axum::Json(if uri.path() == "/api/v1/system/status" { json!({ "version": "2.0.0" }) } else { json!([]) })
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, axum::Router::new().fallback(any)).await.unwrap() });
    url
}

/// "Accept as delivered" (`POST /api/requests/{id}/accept`, K7): an approved request whose copy Cratarr placed arrived short, 2 of
/// its record's list of 3, is accepted by its asker: delivered, its undo given back. Its files as an arrival's: placed for the
/// record (COU.18), written, walked and read.
#[tokio::test]
async fn a_request_whose_copy_arrived_short_is_accepted_as_delivered() {
    let w = Whole::open_own("req-accept-short").await;
    let _quiet = quiet().await;
    let me = w.session("me");
    let cat = w.app.library.catalogue();
    let record = cat.record_for_tests("Long Pier", 0);
    let id = want(&w, &me, record).await;
    let (_, refused) = w.json(&me, Method::POST, &format!("/api/requests/{id}/accept"), Value::Null).await;
    assert!(refused["error"].as_str().is_some_and(|e| e.contains("didn't arrive short")), "nothing arrived yet: {refused}");
    let dir = "Glass Harbour/Long Pier";
    cat.file().write_blocking(|cat_tx| cat.place_copy(cat_tx, cratarr_domain::ids::FolderKey::of_row(0), dir, record)).unwrap();
    let artist = [("albumartist", "Glass Harbour"), ("artist", "Glass Harbour")];
    crate::credits_dc3a::plant(&w, &crate::credits_dc3a::record_files(dir, "Long Pier", &artist, &[Vec::new(), Vec::new()]));
    assert_eq!(crate::credits_dc3a::album(&w, dir), cratarr_domain::ids::served::record(record), "the arrival is the asked record's");
    let group = "00000000-0000-4000-8000-0000000a0c01";
    let subject = cratarr_domain::ids::served::record(record);
    let list: Vec<cratarr_domain::facts::RefTrack> =
        (1..=3).map(|n| cratarr_domain::facts::RefTrack { side: None, disc: 1, position: n, title: format!("Track {n}"), length_ms: None, recording: None }).collect();
    cat.file()
        .write_blocking(|cat_tx| {
            cat.set_reference(cat_tx, &subject, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", group), "files")?;
            cat.set_reference_tracks(cat_tx, record, "musicbrainz", &list)
        })
        .unwrap();
    let before = w.served.userdata.request(id).unwrap().expect("the request kept");
    assert_eq!(before.status, cratarr_domain::app::requests::APPROVED, "{before:?}");
    let (status, accepted) = w.json(&me, Method::POST, &format!("/api/requests/{id}/accept"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "accepted: {accepted}");
    assert!(accepted["undo"].as_str().is_some_and(|u| u.ends_with(&format!("{id}:{}", before.decided_at.map(|at| at.to_string()).unwrap_or_default()))), "its undo: {accepted}");
    let after = w.served.userdata.request(id).unwrap().expect("the request kept");
    assert_eq!(after.status, cratarr_requests::app::requests::DELIVERED, "{after:?}");
}

/// An edition asked for stays on its artist's page (`GET /api/artists/missing`) while the request stands, though the house has the album
/// in another pressing: a request asks for that edition itself (R26, N8), so the page never says it is here. Before the Want and once it
/// is taken back, the page's own rule: another pressing of a had album is not missing.
#[tokio::test]
async fn an_edition_asked_for_stays_on_its_artists_page() {
    let w = Whole::open("req-edition").await;
    let _quiet = quiet().await;
    let me = w.session("me");
    let cat = w.served.catalogue();
    let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap();
    let (had, asked) = (cat.record_for_tests("Long Pier", 3), cat.record_for_tests("Long Pier", 0));
    for (record, release) in [(had, "11"), (asked, "21")] {
        let subject = cratarr_domain::ids::served::record(record);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &subject, &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", release), "link")).unwrap());
    }
    assert!(cat.file().write_blocking(|cat_tx| cat.credit_listed(cat_tx, asked, cratarr_domain::ids::ArtistId::from_raw(artist))).unwrap());
    let page = async || {
        let (status, v) = w.json(&me, Method::GET, &format!("/api/artists/missing?id=ar-{artist}"), Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{v}");
        v["albums"].as_array().into_iter().flatten().filter_map(|a| a["id"].as_str().map(str::to_string)).collect::<Vec<_>>()
    };
    assert_eq!(page().await, Vec::<String>::new(), "had in another pressing");
    let id = want(&w, &me, asked).await;
    assert_eq!(page().await, [cratarr_domain::ids::served::record(asked)], "asked for: listed while the request stands");
    let (status, answer) = w.json(&me, Method::POST, &format!("/api/requests/{id}/cancel"), Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    assert_eq!(page().await, Vec::<String>::new(), "taken back: the page's rule again");
}

/// The stand-ins held refusing, while kept: no outside service is asked.
async fn quiet() -> cratarr_core::app::reach::stand_ins::StandIns {
    cratarr_core::app::reach::stand_ins::StandIns::set(Arc::new(|_: &cratarr_core::app::reach::stand_ins::Asked| None)).await
}

/// `me`'s Want of `record` through the router (`POST /api/requests/want`), answered: its request's id.
async fn want(w: &Whole, me: &str, record: i64) -> i64 {
    let (status, wanted) = w.json(me, Method::POST, "/api/requests/want", json!({ "record": cratarr_domain::ids::served::record(record) })).await;
    assert_eq!(status, StatusCode::OK, "{wanted}");
    wanted["request"]["id"].as_i64().unwrap_or_else(|| panic!("the request's id: {wanted}"))
}
