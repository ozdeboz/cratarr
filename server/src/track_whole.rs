//! A track's own routes through the router `main` serves, on Cratarr's own library: what it is, and what the full-screen player
//! and the visuals draw from its sound (its band wave, its spectrum, its beats and its signals), each worked out from its file
//! the first time it is asked for and kept. The world is SCENARIOS-DC1b LC11's (`lists_dc1b`): Night Ferry's track 3, a second
//! of silence in MUSIC. No outside service is asked. Each test reaches routes no test had reached (0.20's gate:
//! routes-untested.txt).

use axum::http::{HeaderMap, StatusCode, header};

use crate::lists_dc1b::{Late, world};

/// GET `path` as alice, `If-None-Match: etag` when given: its status, headers and bytes.
async fn fetched(l: &Late, path: &str, etag: Option<&str>) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut req = axum::http::Request::builder().uri(path).header("cookie", l.w.session("alice"));
    if let Some(e) = etag {
        req = req.header(header::IF_NONE_MATCH, e);
    }
    let r = tower::ServiceExt::oneshot(l.w.router.clone(), req.body(axum::body::Body::empty()).unwrap()).await.unwrap();
    let (status, headers) = (r.status(), r.headers().clone());
    (status, headers, axum::body::to_bytes(r.into_body(), 1 << 24).await.unwrap().to_vec())
}

/// Night Ferry's track 3's address under Cratarr's own source, `what` after it.
fn night(l: &Late, what: &str) -> String {
    format!("/api/track/{}/{}{what}", cratarr_core::source::CRATARR, l.night_song)
}

/// Bytes worked out from the file the first time asked: sent as bytes, with an ETag that a second asking answers with 304.
async fn kept_as_asked(l: &Late, path: &str) -> Vec<u8> {
    let (status, headers, bytes) = fetched(l, path, None).await;
    assert_eq!(status, StatusCode::OK, "{path}");
    assert_eq!(headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()), Some("application/octet-stream"), "{path}");
    let etag = headers.get(header::ETAG).and_then(|v| v.to_str().ok()).unwrap_or_else(|| panic!("{path}: an ETag")).to_string();
    let (status, _, _) = fetched(l, path, Some(&etag)).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED, "{path}: kept, the same bytes");
    bytes
}

/// Its band wave, as the full-screen player draws it: a format byte, then 512 bins of each of its three bands, all naught for
/// silence; kept once worked out.
#[tokio::test]
async fn a_tracks_band_wave_is_worked_out_and_kept() {
    let l = world("track-band-wave").await;
    let wave = kept_as_asked(&l, &night(&l, "/band-wave")).await;
    assert_eq!((wave.len(), wave.first()), (1 + 3 * 512, Some(&1)), "its form and bins");
    assert!(wave[1..].iter().all(|b| *b == 0), "silence: every bin naught");
}

/// Its spectrum, the full-screen player's bands: worked out once, kept.
#[tokio::test]
async fn a_tracks_spectrum_is_worked_out_and_kept() {
    let l = world("track-spectrum").await;
    let spectrum = kept_as_asked(&l, &night(&l, "/spectrum")).await;
    assert!(!spectrum.is_empty(), "a second of it");
}

/// Its beats and its signals for the visuals: none kept before they are asked for (`?stored=1`: a 404, no decode); worked out
/// when asked, then kept: no beats for silence (no tempo), and its signals in their form.
#[tokio::test]
async fn a_tracks_beats_and_signals_are_worked_out_and_kept() {
    let l = world("track-beats").await;
    let (status, _, _) = fetched(&l, &night(&l, "/beats?stored=1"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "none kept yet");
    let (status, _, beats) = fetched(&l, &night(&l, "/beats"), None).await;
    assert_eq!((status, beats.len()), (StatusCode::OK, 0), "no tempo, no beats");
    let (status, _, signals) = fetched(&l, &night(&l, "/bands"), None).await;
    assert_eq!((status, signals.first()), (StatusCode::OK, Some(&cratarr_analyses::analysis::signals::FORMAT)), "its signals' form");
    let (status, _, kept) = fetched(&l, &night(&l, "/bands?stored=1"), None).await;
    assert_eq!((status, kept), (StatusCode::OK, signals), "kept as worked out");
}

/// What a track is, for a player's queue: its title, artist and record, by its source; a source not connected has none.
#[tokio::test]
async fn a_tracks_title_artist_and_record_are_read() {
    let l = world("track-info").await;
    let alice = l.w.session("alice");
    let (status, info) = crate::lists_dc1b::send(&l.w, &alice, axum::http::Method::GET, &night(&l, ""), serde_json::Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{info}");
    let read = (info["id"].as_str(), info["name"].as_str(), info["artist"].as_str(), info["album"].as_str());
    assert_eq!(read, (Some(l.night_song.as_str()), Some("Track 3"), Some("Glass Harbour"), Some("Night Ferry")), "{info}");
    let (status, _) = crate::lists_dc1b::send(&l.w, &alice, axum::http::Method::GET, "/api/track/nowhere/1", serde_json::Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "a source not connected");
}
