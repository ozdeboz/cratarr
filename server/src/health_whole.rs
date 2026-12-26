//! Health's reads through the router `main` serves: a file found wrong among the catalogue's problems, and a finding read on its
//! own by its key. The world is SCENARIOS-DC1b LC11's (`lists_dc1b`): four records, none with a cover; Night Ferry's track 3 in
//! MUSIC found broken as a read would leave it ("It stops early"). Each test reaches routes no test had reached (0.20's gate:
//! routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::Value;

use crate::lists_dc1b::{Late, send, world};
use cratarr_catalogue::catalogue_ext::CatalogueFolders;
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;

/// What a read says of Night Ferry's file in MUSIC.
const STOPS: &str = "It stops early";

/// Night Ferry's file in MUSIC found broken, as a read would leave it.
fn broken(l: &Late) {
    let cat = l.w.app.library.catalogue();
    let music = cat.folders().first().expect("MUSIC").0;
    cat.issue_for_tests(music, &l.night, "broken", STOPS);
}

/// The catalogue's files with a problem, for Health's panels: Night Ferry's, broken, with what the read said.
#[tokio::test]
async fn a_broken_file_is_among_the_catalogues_problems() {
    let l = world("health-problems").await;
    broken(&l);
    let (status, problems) = send(&l.w, &l.w.session("me"), Method::GET, "/api/catalogue/problems", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{problems}");
    let list = problems.as_array().unwrap_or_else(|| panic!("{problems}"));
    let read: Vec<_> = list.iter().map(|p| (p["rel"].as_str(), p["kind"].as_str(), p["detail"].as_str())).collect();
    assert_eq!(read, [(Some(l.night.as_str()), Some("broken"), Some(STOPS))], "{problems}");
}

/// A Health finding read on its own by its key (RI.3): the report's "Missing covers" (`library:cover`), the world's four records,
/// paged and searched on its own page; a key no finding has, none.
#[tokio::test]
async fn a_healths_finding_is_read_by_its_key() {
    let l = world("health-issue").await;
    let me = l.w.session("me");
    let (status, report) = send(&l.w, &me, Method::GET, "/api/health/report", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{report}");
    let key = "library:cover";
    let finding = report["findings"].as_array().into_iter().flatten().find(|f| f["key"] == key).unwrap_or_else(|| panic!("{key}: {report}"));
    assert_eq!(finding["count"], 4, "{finding}");
    let (status, page) = send(&l.w, &me, Method::GET, &format!("/api/health/issues/{key}?offset=1&limit=2"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!((page["count"].as_u64(), page["matched"].as_u64(), page["offset"].as_u64()), (Some(4), Some(4), Some(1)), "{page}");
    assert_eq!(page["items"].as_array().map(Vec::len), Some(2), "a page of two: {page}");
    let (status, found) = send(&l.w, &me, Method::GET, &format!("/api/health/issues/{key}?q=night%20ferry"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{found}");
    let titles: Vec<_> = found["items"].as_array().into_iter().flatten().map(|i| i["title"].as_str()).collect();
    assert_eq!((found["matched"].as_u64(), titles), (Some(1), vec![Some("Night Ferry")]), "{found}");
    let (status, _) = send(&l.w, &me, Method::GET, "/api/health/issues/no-such-finding", Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "no such finding");
}
