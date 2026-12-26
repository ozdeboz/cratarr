//! Export as files through the router `main` serves (decisions 0007 and 0058): a playlist's export made ready under a token and
//! downloaded by it, and the Export tab's download from its address, several files as one zip. The world is SCENARIOS-DC1b
//! LC11's (`lists_dc1b`): alice's "Late", Night Ferry's track 3 and Two Rooms' track 1. No outside service is asked. Each test
//! reaches routes no test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode, header};
use serde_json::json;

use crate::lists_dc1b::{Late, send, world};

/// alice's "Late", holding Night Ferry's track 3 and Two Rooms' track 1.
async fn late(l: &Late) {
    l.made(Some("alice"), "Late", &[l.night.clone(), l.two.clone()]).await;
}

/// GET `path` as alice: its status, headers and bytes.
async fn downloaded(l: &Late, path: &str) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let req = axum::http::Request::builder().uri(path).header("cookie", l.w.session("alice")).body(axum::body::Body::empty()).unwrap();
    let r = tower::ServiceExt::oneshot(l.w.router.clone(), req).await.unwrap();
    let (status, headers) = (r.status(), r.headers().clone());
    (status, headers, axum::body::to_bytes(r.into_body(), 1 << 26).await.unwrap().to_vec())
}

/// The names a zip holds, from its central directory: each entry's record (`PK\x01\x02`), its name's length at 28, the name at 46.
fn names_in(zip: &[u8]) -> Vec<String> {
    let mut names = Vec::new();
    let mut from = 0;
    while let Some(at) = zip[from..].windows(4).position(|w| w == b"PK\x01\x02") {
        let p = from + at;
        let n = u16::from_le_bytes([zip[p + 28], zip[p + 29]]) as usize;
        names.push(String::from_utf8_lossy(&zip[p + 46..p + 46 + n]).into_owned());
        from = p + 46 + n;
    }
    names
}

/// "Late" made ready, its playlist file alone: a token and the file's name; downloaded by the token, the file under that name
/// naming both tracks. A token not made (or expired) is a 404 that says to start again.
#[tokio::test]
async fn a_playlists_export_is_made_ready_and_downloaded_by_its_token() {
    let l = world("export-token").await;
    late(&l).await;
    let (status, ready) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/export", json!({ "what": { "kind": "playlists", "names": ["Late"] }, "tracks": false })).await;
    assert_eq!(status, StatusCode::OK, "{ready}");
    let (token, name) = (ready["token"].as_str().unwrap_or_else(|| panic!("{ready}")), ready["name"].as_str().unwrap_or_else(|| panic!("{ready}")));
    assert!(name.starts_with("Late."), "the playlist file's own name: {ready}");
    let (status, headers, file) = downloaded(&l, &format!("/api/export/{token}")).await;
    assert_eq!(status, StatusCode::OK);
    let named = headers.get(header::CONTENT_DISPOSITION).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    assert!(named.contains(name), "{named}");
    let text = String::from_utf8(file).unwrap();
    assert!(text.contains("Track 3") && text.contains("Track 1"), "both tracks: {text}");
    let (status, _, _) = downloaded(&l, "/api/export/not-a-token").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "no such export");
}

/// The Export tab's download, its playlist and options in the address: "Late" with its tracks, several files as one zip.
#[tokio::test]
async fn a_playlist_with_its_tracks_is_downloaded_as_a_zip() {
    let l = world("export-zip").await;
    late(&l).await;
    let (status, headers, zip) = downloaded(&l, "/api/export?playlist=Late&tracks=1").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()), Some("application/zip"));
    assert!(zip.starts_with(b"PK"), "a zip");
    let names = names_in(&zip);
    assert_eq!(names.iter().filter(|n| n.ends_with(".wav")).count(), 2, "both tracks' files: {names:?}");
    assert!(names.iter().any(|n| n.starts_with("Late.")), "the playlist's file: {names:?}");
}
