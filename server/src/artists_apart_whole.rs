//! Artists kept apart by hand through the router `main` serves (class 1 of the 0.19.1 artist audit, the owner 2026-12-08: Keep
//! apart), on Cratarr's own library (SCENARIOS-DC1b LC11's world, `lists_dc1b`). An administrator's command on the one path, with
//! its Undo; nothing joined, nothing written into a file, nothing asked outside. Each test reaches a route no test had reached
//! (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::lists_dc1b::{send, world};
use cratarr_catalogue::catalogue_ext::CatalogueLines;
use cratarr_discography::discography_catalogue::CatalogueArtistJoins;

/// Glass Harbour and Kite Theory kept apart, the administrators': alice is refused; one artist alone, and an artist never known,
/// are refused; the administrator's two are kept apart, answered in order with an Undo, and the catalogue keeps the pair.
#[tokio::test]
async fn two_artists_are_kept_apart() {
    let l = world("artists-apart").await;
    let cat = l.w.app.library.catalogue();
    let two_song = cat.track_of_line(&l.two).expect("Two Rooms' song");
    let artist = |song: &String| l.w.served.library.songs_by_id(std::slice::from_ref(song)).unwrap().pop().expect("its song").artist_id;
    let (glass, kite) = (artist(&l.night_song), artist(&two_song));
    assert_ne!(glass, kite);
    let both = json!({ "artists": [glass, kite] });
    let (status, _) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/artists/apart", both.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "the administrators' alone");
    let me = l.w.session("me");
    let (status, _) = send(&l.w, &me, Method::POST, "/api/artists/apart", json!({ "artists": [glass] })).await;
    assert!(status.is_client_error(), "two or more: {status}");
    let (status, _) = send(&l.w, &me, Method::POST, "/api/artists/apart", json!({ "artists": [glass, "ar-999999"] })).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "an artist never known");
    assert!(cat.kept_apart().unwrap().is_empty(), "nothing kept apart yet");
    let (status, kept) = send(&l.w, &me, Method::POST, "/api/artists/apart", both).await;
    assert_eq!(status, StatusCode::OK, "{kept}");
    assert_eq!(kept["result"]["artists"], json!([glass, kite]), "{kept}");
    assert!(kept["undo"].as_str().is_some_and(|u| !u.is_empty()), "with its Undo: {kept}");
    assert_eq!(cat.kept_apart().unwrap().len(), 1, "the pair kept");
}
