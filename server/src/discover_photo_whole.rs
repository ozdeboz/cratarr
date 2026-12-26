//! Discover's artist photo through the router `main` serves: what the artist store keeps for a name, served by that name. The
//! route asks no outside service, so none is stood in for: the photo is kept in the store as a read keeps one. Each test reaches
//! routes no test had reached (0.20's gate: routes-untested.txt).

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use tower::ServiceExt;

use crate::whole_router::Whole;

/// `path` asked by root, raw: its status, its Cache-Control, its bytes.
async fn fetched(w: &Whole, path: &str) -> (StatusCode, Option<String>, Vec<u8>) {
    let req = Request::builder().method(Method::GET).uri(path).header("cookie", w.session("me")).body(Body::empty()).unwrap();
    let r = w.router.clone().oneshot(req).await.unwrap();
    let status = r.status();
    let cache = r.headers().get(header::CACHE_CONTROL).and_then(|v| v.to_str().ok()).map(str::to_string);
    (status, cache, axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap().to_vec())
}

/// A Listed artist's photo, kept by its name (no artist here holds it), answered by that name: its bytes, asked again each time,
/// as an unversioned address is (PIC.5); a name with none kept, 404.
#[tokio::test]
async fn a_listed_artists_photo_is_answered_by_its_name() {
    let w = Whole::open_own_with_data("dc-photo").await;
    let store = w.app.artists.clone().expect("the artist store");
    let (key, here) = cratarr_records::app::artists::key_of_name(&w.served.catalogue, "Glass Harbour").unwrap();
    assert_eq!(here, None, "a Listed artist, none here");
    store.keep_photo_for_tests(&key, "theaudiodb", "glass-harbour.jpg", b"a photo of Glass Harbour", 1);
    let (status, cache, bytes) = fetched(&w, "/api/discover/artist/photo?name=Glass%20Harbour").await;
    assert_eq!((status, bytes.as_slice()), (StatusCode::OK, b"a photo of Glass Harbour".as_slice()));
    assert!(cache.as_deref().is_some_and(|c| c.contains("no-cache")), "asked again each time: {cache:?}");
    let (status, _, _) = fetched(&w, "/api/discover/artist/photo?name=Tide%20Tables").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "none kept");
}
