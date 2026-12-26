//! A record's covers through the router `main` serves: the covers to choose from, looked for as a task, and one of them chosen.
//! Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).
//!
//! The outside sources are stand-ins grounded in their published references, the records and pictures made up:
//! - MusicBrainz' web service (musicbrainz.org/doc/MusicBrainz_API): a release looked up with `inc=release-groups` names its release
//!   group; a release group with `inc=url-rels` lists its links (none here, so Discogs' master is never asked).
//! - The Cover Art Archive (musicbrainz.org/doc/Cover_Art_Archive/API): `/release/{mbid}` lists its images as its examples do
//!   (`types`, `front`, `back`, `image`, `thumbnails` with "250", "500", "1200", "small", "large", `approved`, `edit`, `id`;
//!   `release`), their addresses `http://`.
//! - Where the Archive's recorded answers (`tests/fixtures/recorded`, checked by `the_covers_stand_ins_answer_as_recorded`) differ
//!   from its reference, the stand-in answers as recorded: an image's `id` is a number, not the examples' string; and
//!   `/release-group/{mbid}` is no listing of its own, but a redirect to the listing of the release chosen for the group, byte for
//!   byte that release's. A listing and a thumbnail each come by two redirects (the Archive's 307, then archive.org's 302); the
//!   client follows them, so the stand-in answers the file at once.
//! - A thumbnail's picture is the smallest GIF, every byte of it text (the stand-ins answer text); the Archive's thumbnails are
//!   JPEGs. Only the bytes kept are compared, never their kind.
//!
//! Discogs is never asked: no key is saved, so its search is not made.

use crate::whole_router::with_stand_ins::*;
use cratarr_discography::discography_catalogue::DiscographyCatalogue;

/// Night Ferry's release, as its files name it, and its release group.
const RELEASE: &str = "c1d2e3f4-0000-4000-8000-000000000051";
const GROUP: &str = "c1d2e3f4-0000-4000-8000-000000000052";

/// A 1×1 GIF with no colour table: its bytes all below 0x80.
const GIF: &str = "GIF89a\x01\x00\x01\x00\x00\x00\x00,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00;";

/// Night Ferry, two tracks, each file naming its MusicBrainz release, in the server's Music: its record's id.
fn plant(w: &Whole) -> String {
    let common = [("albumartist", "Glass Harbour"), ("artist", "Glass Harbour"), ("musicbrainz_albumid", RELEASE)];
    crate::credits_dc3a::plant(w, &crate::credits_dc3a::record_files("Glass Harbour/Night Ferry", "Night Ferry", &common, &[vec![], vec![]]));
    crate::credits_dc3a::album(w, "Glass Harbour/Night Ferry")
}

/// One image as the Archive lists it: its file `id` under `release`, of `types`.
fn image(release: &str, id: u64, file: &str, types: &[&str]) -> Value {
    let at = |size: &str| format!("http://coverartarchive.org/release/{release}/{id}-{size}.jpg");
    json!({
        "types": types, "front": types.contains(&"Front"), "back": types.contains(&"Back"), "edit": 101, "comment": "", "approved": true, "id": id,
        "image": format!("http://coverartarchive.org/release/{release}/{id}.{file}"),
        "thumbnails": { "250": at("250"), "500": at("500"), "1200": at("1200"), "small": at("250"), "large": at("500") }
    })
}

/// The stand-ins' answers: MusicBrainz' release and release group, the Archive's listing of the release (its group's the same, as
/// recorded) and its front's thumbnail.
fn answers(a: &Asked) -> Option<(u16, String)> {
    answer(a.source, &a.path)
}

/// The stand-ins' answer to an ask of `source` at `path`.
fn answer(source: &str, path: &str) -> Option<(u16, String)> {
    let release = format!("/release/{RELEASE}");
    let group = format!("/release-group/{GROUP}");
    let front = format!("/release/{RELEASE}/1301-1200.jpg");
    Some(match (source, path) {
        ("musicbrainz", p) if p == format!("/ws/2{release}") => (200, json!({ "id": RELEASE, "title": "Night Ferry", "release-group": { "id": GROUP, "title": "Night Ferry", "primary-type": "Album" } }).to_string()),
        ("musicbrainz", p) if p == format!("/ws/2{group}") => (200, json!({ "id": GROUP, "title": "Night Ferry", "relations": [] }).to_string()),
        ("coverartarchive", p) if p == release || p == group => {
            let images = [image(RELEASE, 1301, "jpg", &["Front"]), image(RELEASE, 1302, "png", &["Back"])];
            (200, json!({ "images": images, "release": format!("https://musicbrainz.org/release/{RELEASE}") }).to_string())
        }
        ("coverartarchive", p) if p == front => (200, format!("image/gif\n{GIF}")),
        _ => return None,
    })
}

/// The covers to choose from as the look finds them: the release's front, then its back, each its 1200 px thumbnail, once though its
/// group lists them again.
fn candidates() -> Value {
    json!([
        { "url": format!("https://coverartarchive.org/release/{RELEASE}/1301-1200.jpg"), "width": null, "height": null, "from": "coverartarchive", "what": "Front" },
        { "url": format!("https://coverartarchive.org/release/{RELEASE}/1302-1200.jpg"), "width": null, "height": null, "from": "coverartarchive", "what": "Back" },
    ])
}

/// A record's covers to choose from, looked for as the page asks: the Archive's for its release and its release group, each once,
/// Discogs not asked; no cover of its own.
#[tokio::test]
async fn a_records_covers_to_choose_from_are_listed() {
    let stand_ins = StandIns::set(Arc::new(answers)).await.with_musicbrainz_ws();
    let w = Whole::open("covers-list").await;
    let record = plant(&w);
    let (status, covers) = w.json(&w.session("me"), Method::GET, &format!("/api/albums/cratarr/{record}/covers"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{covers}");
    assert_eq!((&covers["current"], &covers["candidates"]), (&Value::Null, &candidates()), "{covers}");
    assert_eq!(stand_ins.count("discogs"), 0, "Discogs never asked");
}

/// A record's covers looked for as a task: begun at once, its result the covers to choose from.
#[tokio::test]
async fn a_records_covers_are_looked_for_as_a_task() {
    let _stand_ins = StandIns::set(Arc::new(answers)).await.with_musicbrainz_ws();
    let w = Whole::open("covers-look").await;
    let record = plant(&w);
    let me = w.session("me");
    let (status, started) = w.json(&me, Method::POST, &format!("/api/albums/cratarr/{record}/covers/look"), Value::Null).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{started}");
    let task = w.finished(&me, &started["task"]["id"]).await;
    assert!(task["error"].is_null(), "{task}");
    assert_eq!(task["result"]["candidates"], candidates(), "{task}");
}

/// One of a record's covers to choose from chosen: begun as a task, the Archive's picture fetched inside it and kept in Cratarr's
/// store as the record's chosen cover, from the Archive.
#[tokio::test]
async fn a_records_cover_is_chosen_from_its_candidates() {
    let _stand_ins = StandIns::set(Arc::new(answers)).await.with_musicbrainz_ws();
    let w = Whole::open("covers-choose").await;
    let record = plant(&w);
    let me = w.session("me");
    let front = format!("https://coverartarchive.org/release/{RELEASE}/1301-1200.jpg");
    let (status, started) = w.json(&me, Method::POST, &format!("/api/albums/cratarr/{record}/covers"), json!({ "url": front })).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{started}");
    let task = w.finished(&me, &started["task"]["id"]).await;
    assert!(task["error"].is_null(), "{task}");
    let number = cratarr_domain::ids::served::record_number(&record).unwrap();
    let kept = w.served.catalogue().kept_cover(number).unwrap().filter(|c| c.chosen()).map(|c| (c.bytes, c.source));
    assert_eq!(kept, Some((GIF.as_bytes().to_vec(), "coverartarchive".to_string())), "the Archive's picture kept as chosen");
}

/// The stand-ins answer as MusicBrainz and the Archive do: each of their listings shaped as the answer recorded from the service
/// (`recorded`).
#[test]
fn the_covers_stand_ins_answer_as_recorded() {
    let asked = [
        ("musicbrainz", format!("/ws/2/release/{RELEASE}"), "musicbrainz/release-inc-release-groups"),
        ("musicbrainz", format!("/ws/2/release-group/{GROUP}"), "musicbrainz/release-group-inc-url-rels"),
        ("coverartarchive", format!("/release/{RELEASE}"), "coverartarchive/release"),
        ("coverartarchive", format!("/release-group/{GROUP}"), "coverartarchive/release-group"),
    ];
    for (source, path, file) in asked {
        let (status, body) = answer(source, &path).unwrap_or_else(|| panic!("{source} {path}: answered"));
        let made: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        assert_eq!((status, cratarr_core::app::recorded::unlike(&made, &cratarr_core::app::recorded::recorded(file))), (200, Vec::<String>::new()), "{file}");
    }
}

/// As `answers`, and the front of the release chosen for the group as a page's record asks it (`front-250`): a redirect to the
/// release's own, as the Archive answers `/release-group/{mbid}`; the client follows it, so the stand-in answers the picture at once.
fn with_group_front(a: &Asked) -> Option<(u16, String)> {
    if a.source == "coverartarchive" && a.path == format!("/release-group/{GROUP}/front-250") {
        return Some((200, format!("image/gif\n{GIF}")));
    }
    answers(a)
}

/// `path` asked by root, raw: its status, its type and Cache-Control, its bytes.
async fn fetched(w: &Whole, path: &str) -> (StatusCode, Option<String>, Option<String>, Vec<u8>) {
    let req = axum::http::Request::builder().uri(path).header("cookie", w.session("me")).body(axum::body::Body::empty()).unwrap();
    let r = tower::ServiceExt::oneshot(w.router.clone(), req).await.unwrap();
    let header = |name: axum::http::HeaderName| r.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
    let (kind, cache) = (header(axum::http::header::CONTENT_TYPE), header(axum::http::header::CACHE_CONTROL));
    (r.status(), kind, cache, axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap().to_vec())
}

/// A release group's cover as a page shows it (`/api/covers/release-group/{rg}`): the Archive's front of the group fetched once and
/// kept in the data folder, answered as the picture with a week's caching, Discogs not asked; asked again, the kept one answered,
/// the Archive not asked again; a name that is no MusicBrainz id is not found, nothing asked.
#[tokio::test]
async fn a_release_groups_cover_is_fetched_once_and_kept() {
    let stand_ins = StandIns::set(Arc::new(with_group_front)).await;
    let w = Whole::open_own_with_data("covers-group").await;
    let path = format!("/api/covers/release-group/{GROUP}");
    let week = Some("public, max-age=604800".to_string());
    assert_eq!(fetched(&w, &path).await, (StatusCode::OK, Some("image/gif".to_string()), week.clone(), GIF.as_bytes().to_vec()), "the Archive's front: {:?}", stand_ins.asked());
    assert_eq!((stand_ins.count("coverartarchive"), stand_ins.count("discogs")), (1, 0), "{:?}", stand_ins.asked());
    assert_eq!(fetched(&w, &path).await, (StatusCode::OK, Some("image/gif".to_string()), week, GIF.as_bytes().to_vec()), "kept");
    assert_eq!(stand_ins.count("coverartarchive"), 1, "the kept one, the Archive not asked again");
    assert_eq!(fetched(&w, "/api/covers/release-group/not-an-id").await.0, StatusCode::NOT_FOUND);
    assert_eq!(stand_ins.asked().len(), 1, "nothing more asked");
}
