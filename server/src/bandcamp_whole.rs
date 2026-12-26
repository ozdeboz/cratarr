//! A Bandcamp album's credit through the router `main` serves (BCA, 0.19.4): its view's open, beginning no lookup where the card
//! that opened it named its artist; one of the artists a shared name may be, picked; that artist's albums found by the pick.
//! Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use cratarr_records::app::bandcamp_credit::{Candidate, Lookup};

use crate::whole_router::Whole;

const PAGE: &str = "https://artist.bandcamp.com/album/a-record";
const ANN: &str = "11111111-1111-4111-8111-111111111111";
const ANOTHER_ANN: &str = "22222222-2222-4222-8222-222222222222";
const NEVER_OFFERED: &str = "33333333-3333-4333-8333-333333333333";

/// The album's view, as its page's id names it (its track 0: the album itself).
fn album() -> String {
    cratarr_outside::bandcamp::track_id(PAGE, 0)
}

/// One of the artists a shared name may be.
fn candidate(mbid: &str) -> Candidate {
    Candidate { mbid: mbid.into(), name: "Ann".into(), disambiguation: None, kind: None, country: None, years: None }
}

/// BCA.9: an album view's open begins no lookup where the card that opened it named its artist by a MusicBrainz id; another
/// source's view has nothing to begin. No task, either way.
#[tokio::test]
async fn an_open_given_its_artist_begins_no_lookup() {
    let w = Whole::open("bandcamp-open").await;
    let me = w.session("me");
    let given = json!({ "artists": [{ "mbid": ANN }] });
    let (status, answer) = w.json(&me, Method::POST, &format!("/api/albums/bandcamp/{}/open", album()), given).await;
    assert_eq!((status, answer), (StatusCode::OK, json!({ "task": null })), "its artist named by id");
    let (status, answer) = w.json(&me, Method::POST, "/api/albums/cratarr/1/open", json!({})).await;
    assert_eq!((status, answer), (StatusCode::OK, json!({ "task": null })), "another source's view");
}

/// BCA.8, and the artist's side of it: of the two artists a shared name may be, the one picked through the route is kept, and
/// that artist's page finds the album by the pick, the other's none; an artist never offered is refused.
#[tokio::test]
async fn a_credit_picked_finds_its_album_for_that_artist() {
    let w = Whole::open("bandcamp-credit").await;
    let me = w.session("me");
    let page = cratarr_outside::bandcamp_ids::album_page(PAGE).unwrap();
    let offered = Lookup::Candidates { candidates: vec![candidate(ANN), candidate(ANOTHER_ANN)] };
    cratarr_records::app::bandcamp_credit::keep(w.served.catalogue(), &page, "Ann", &offered, 1).unwrap();
    let credit = format!("/api/albums/bandcamp/{}/credit", album());
    let (status, _) = w.json(&me, Method::POST, &credit, json!({ "mbid": NEVER_OFFERED })).await;
    assert!(status.is_client_error(), "never offered: {status}");
    let (status, answer) = w.json(&me, Method::POST, &credit, json!({ "mbid": ANOTHER_ANN })).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    let found = |mbid: &str| format!("/api/artists/bandcamp-found?mbid={mbid}");
    let (status, by) = w.json(&me, Method::GET, &found(ANOTHER_ANN), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!((by[0]["page"].as_str(), by[0]["credit"].as_str(), by[0]["how"].as_str()), (Some(page.as_str()), Some("Ann"), Some("picked")), "{by}");
    assert_eq!(by[0]["candidates"].as_array().map(Vec::len), Some(2), "both still offered");
    assert_eq!(w.json(&me, Method::GET, &found(ANN), Value::Null).await, (StatusCode::OK, json!([])), "the other Ann's: none");
}
