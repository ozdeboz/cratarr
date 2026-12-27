//! A track asked while its file is on the move (CPY-8), through the router `main` serves: between a file's rename and its row's, the
//! row names a place with no file, and both ways a player asks for it (`/api/file`, `/api/stream`) say try again, never gone. A file
//! that is missing while nothing moves is gone. The world is SCENARIOS-DC1b LC11's (`lists_dc1b`).

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use cratarr_catalogue::catalogue_ext::{CatalogueFiles, CatalogueFolders};
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use cratarr_domain::ids::{FolderKey, TrackId};
use cratarr_incoming::app::incoming_catalogue::IncomingCatalogue;
use tower::ServiceExt;

use crate::lists_dc1b::{Late, world};

/// The answer to `path`: its status, and how soon it says to ask again.
async fn asked(l: &Late, path: &str) -> (StatusCode, Option<String>) {
    let ask = Request::builder().uri(path).header("cookie", l.w.session("me")).body(Body::empty()).unwrap();
    let r = l.w.router.clone().oneshot(ask).await.unwrap();
    (r.status(), r.headers().get(header::RETRY_AFTER).and_then(|v| v.to_str().ok()).map(str::to_string))
}

#[tokio::test]
async fn a_track_whose_file_is_being_moved_is_asked_again() {
    let l = world("cpy8-moving").await;
    let cat = &l.w.served.catalogue;
    let track = cratarr_rules::ids::track_of(&l.night_song).expect("a song of Cratarr's own");
    let (file, stream) = (format!("/api/file/cratarr/{}", l.night_song), format!("/api/stream/cratarr/{}", l.night_song));
    let folders = cat.folders();
    let files: Vec<std::path::PathBuf> =
        cat.files_of(TrackId::from_raw(track)).into_iter().map(|(folder, rel)| folders.get(FolderKey::of_row(folder)).unwrap().join(rel)).collect();
    assert!(!files.is_empty());
    assert_eq!(asked(&l, &file).await.0, StatusCode::OK);
    let moving = cat.copies_moving();
    assert_eq!(asked(&l, &file).await.0, StatusCode::OK, "others' files move, this one is there");
    for f in &files {
        std::fs::remove_file(f).unwrap();
    }
    for path in [&file, &stream] {
        assert_eq!(asked(&l, path).await, (StatusCode::SERVICE_UNAVAILABLE, Some("1".into())), "{path}: on its way");
    }
    drop(moving);
    assert_eq!(asked(&l, &file).await, (StatusCode::NOT_FOUND, None), "nothing moves: gone");
    assert_ne!(asked(&l, &stream).await.0, StatusCode::SERVICE_UNAVAILABLE);
}
