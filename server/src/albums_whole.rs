//! A record's own routes through the router `main` serves, on Cratarr's own library: several records' tracks in one call, the
//! records whose folders share a name, a record marked classical, its references read and checked by hand, its chosen cover let go,
//! and its Renumber looked at. Each test reaches routes no test had reached (0.20's gate: routes-untested.txt). The world is SCENARIOS-DC1b LC11's (`lists_dc1b`): Night Ferry's track 3 by Glass Harbour, in MUSIC.

use axum::body::Body;
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::lists_dc1b::{send, world};
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueLines};
use cratarr_discography::discography_catalogue::CatalogueCovers;
use cratarr_app::app::app_serve::AppServe;
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use cratarr_requests::app::requests_data::UserDataRequests;

/// Several records' tracks in one call, in the order asked: Night Ferry's one track, Two Rooms' one.
#[tokio::test]
async fn several_records_tracks_are_read_in_one_call() {
    let l = world("al-tracks").await;
    let two_song = l.w.app.library.catalogue().track_of_line(&l.two).unwrap();
    let two = l.w.served.library.songs_by_id(std::slice::from_ref(&two_song)).unwrap().pop().unwrap().album_id;
    let asked = json!({ "albums": [{ "source": "cratarr", "id": l.night_ferry() }, { "source": "cratarr", "id": two }] });
    let (status, read) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/albums/tracks", asked).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    let names: Vec<&str> = read["tracks"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Track 3", "Track 1"], "{read}");
    assert_eq!(read["tracks"][0]["id"], l.night_song.as_str(), "{read}");
}

/// Two artist folders whose names fold alike ("Glass Harbour", "Glass Härbour"): one group of the two, to keep one.
#[tokio::test]
async fn records_whose_folders_share_a_name_are_grouped() {
    let l = world("al-duplicates").await;
    let twin = l.w.dir().join("Glass Härbour/Night Ferry/03 Track 3.wav");
    std::fs::create_dir_all(twin.parent().unwrap()).unwrap();
    std::fs::write(&twin, crate::rights_dc1b::silence()).unwrap();
    let (status, found) = send(&l.w, &l.w.session("me"), Method::GET, "/api/albums/duplicates", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{found}");
    assert_eq!(found["groups"].as_array().map(Vec::len), Some(1), "{found}");
    assert_eq!(found["groups"][0]["albums"].as_array().map(Vec::len), Some(2), "{found}");
}

/// A record marked classical by hand: classical now, its mark kept; a mark that is none of the marks refused.
#[tokio::test]
async fn a_record_is_marked_classical() {
    let l = world("al-classical").await;
    let path = format!("/api/albums/cratarr/{}/classical", l.night_ferry());
    let me = l.w.session("me");
    let (status, marked) = send(&l.w, &me, Method::PUT, &path, json!({ "mark": "classical" })).await;
    assert_eq!(status, StatusCode::OK, "{marked}");
    assert_eq!((&marked["classical"], &marked["classical_mark"]), (&json!(true), &json!("classical")), "{marked}");
    let (status, refused) = send(&l.w, &me, Method::PUT, &path, json!({ "mark": "baroque" })).await;
    assert!(status.is_client_error(), "{status} {refused}");
}

/// A record's references as kept, asking no outside source: its title and artist, none counting, not checked by hand.
#[tokio::test]
async fn a_records_references_are_read() {
    let l = world("al-references").await;
    let album = l.night_ferry();
    let (status, refs) = send(&l.w, &l.w.session("me"), Method::GET, &format!("/api/albums/cratarr/{album}/references"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{refs}");
    assert_eq!((&refs["album"], &refs["title"], &refs["artist"]), (&json!(album), &json!("Night Ferry"), &json!("Glass Harbour")), "{refs}");
    assert_eq!((&refs["counting"], &refs["by_hand"]), (&Value::Null, &json!(false)), "{refs}");
}

/// A record's references checked by hand: so kept, and read so after.
#[tokio::test]
async fn a_records_references_are_checked_by_hand() {
    let l = world("al-by-hand").await;
    let path = format!("/api/albums/cratarr/{}/references", l.night_ferry());
    let me = l.w.session("me");
    let (status, checked) = send(&l.w, &me, Method::PUT, &path, json!({ "by_hand": true })).await;
    assert_eq!(status, StatusCode::OK, "{checked}");
    assert_eq!(checked["by_hand"], true, "{checked}");
    let (_, read) = send(&l.w, &me, Method::GET, &path, Value::Null).await;
    assert_eq!(read["by_hand"], true, "{read}");
}

/// A PNG of `side` pixels square.
fn png(side: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(side, side, image::Rgb([40, 90, 140])).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// A record's chosen cover (an upload, kept in Cratarr's store) let go: answered with its Undo, and none kept, so the files' picture
/// shows again.
#[tokio::test]
async fn a_records_chosen_cover_is_let_go() {
    let l = world("al-cover-reset").await;
    let album = l.night_ferry();
    let path = format!("/api/albums/cratarr/{album}/covers");
    let me = l.w.session("me");
    let record = cratarr_domain::ids::served::record_number(&album).unwrap();
    let kept = || l.w.served.catalogue().kept_cover(record).unwrap().filter(|c| c.chosen()).map(|c| c.bytes);
    let (status, chosen) = l.w.send(("cookie", &me), Method::PUT, &path, Body::from(png(4))).await;
    assert_eq!(status, StatusCode::OK, "{chosen}");
    assert_eq!(kept(), Some(png(4)), "the upload kept as the chosen cover");
    let (status, reset) = send(&l.w, &me, Method::DELETE, &path, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{reset}");
    assert!(reset["undo"].is_string(), "an Undo: {reset}");
    assert_eq!(kept(), None, "no chosen cover kept");
}

/// Renumber's look at a record matched to no release: begun as a task, whose preview numbers it by its files' own order, asking
/// no outside source.
#[tokio::test]
async fn a_records_renumber_is_looked_at() {
    let l = world("al-renumber").await;
    let me = l.w.session("me");
    let (status, started) = send(&l.w, &me, Method::POST, &format!("/api/albums/cratarr/{}/renumber/look", l.night_ferry()), Value::Null).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{started}");
    let task = l.w.finished(&me, &started["task"]["id"]).await;
    assert!(task["error"].is_null(), "{task}");
    assert_eq!((&task["result"]["from"], task["result"]["tracks"].as_array().map(Vec::len)), (&json!("files"), Some(1)), "{task}");
}

/// An administrator's Delete of what came for a request closes it as rejected (W4), of a record whose tracks were known long before
/// it was asked for too: Night Ferry's track 3 in MUSIC for a year, alice's request an hour ago, its copy in Incoming now.
#[tokio::test]
async fn a_deleted_arrival_closes_the_request_of_a_record_known_before() {
    const NIGHT: &str = "Glass Harbour/Night Ferry/03 Track 3.wav";
    let w = crate::entities_dc1b::world("al-arrival", &[]).await.w;
    let (music, inc) = (w.dir().to_path_buf(), w.incoming_dir());
    let cat = w.app.library.catalogue();
    let (m, i) = (cat.folders().id_of(&music).expect("MUSIC's folder"), cat.folders().id_of(&inc).expect("Incoming's folder"));
    let now = cratarr_core::now();
    cat.execute_for_tests(&format!("UPDATE tracks SET born = {}", now - 365 * 86_400));
    cat.came_for_tests(m, now - 365 * 86_400);
    cat.came_for_tests(i, now);
    w.served.refresh(crate::run::job::Builder::Job(crate::run::job::Job::for_tests())).unwrap();
    let song = cat.track_of_line(&cat.line_of(m, NIGHT).unwrap()).unwrap();
    let album = w.served.library.songs_by_id(&[song]).unwrap().pop().expect("Night Ferry's song").album_id;
    let ud = &w.served.userdata;
    let asked = cratarr_store::userdata::Request {
        id: 0,
        user: cratarr_domain::ids::AccountId::from_raw("alice"),
        album_key: cratarr_domain::ids::AlbumKey::from_raw("night-ferry"),
        artist_key: "glass-harbour".into(),
        release_group: None,
        album: "Night Ferry".into(),
        artist: "Glass Harbour".into(),
        year: None,
        cover: None,
        at: now - 3_600,
        status: "approved".into(),
        reason: None,
        decided_by: None,
        decided_at: None,
        fetched: None,
        record: cratarr_domain::ids::served::record_number(&album),
    };
    let id = ud.file().write_blocking(|ud_tx| ud.add_request(ud_tx, &asked)).unwrap();
    let from = json!({ "from": i.number().to_string() });
    let (status, deleted) = send(&w, &w.session("me"), Method::POST, &format!("/api/albums/cratarr/{album}/delete"), from).await;
    assert_eq!(status, StatusCode::OK, "{deleted}");
    assert!(!inc.join(NIGHT).exists() && music.join(NIGHT).exists(), "the arrival went, MUSIC's stays");
    assert_eq!(ud.request(id).unwrap().unwrap().status, "rejected", "its request with it");
}
