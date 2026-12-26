//! What Health's missing tracks lead to, through the router `main` serves, on Cratarr's own library: lost track ids started
//! afresh, a held library's next scan let through (They are gone), and a playlist's missing line pointed at the file found for
//! it. No outside service is asked. Each test reaches a route no test had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::lists_dc1b::{send, world};
use crate::whole_router::Whole;
use cratarr_playing::app::playing_data::PlayingData;
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueScan};
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use cratarr_base::app::base_catalogue::BaseCatalogue;

/// Lost track ids started afresh (0101, the owner: a lost catalogue.sqlite stops Cratarr until this or a restore), the
/// administrators': alice is refused and nothing changes; the administrator's answer numbers from the next million above every
/// old id, counts what still names an old track (alice's bookmark), and lets new ids be given out again.
#[tokio::test]
async fn lost_track_ids_are_started_afresh() {
    let l = world("missing-fresh").await;
    let alice = cratarr_domain::ids::AccountId::from_raw("alice");
    l.w.served.userdata.file().write_blocking(|ud_tx| l.w.served.userdata.set_bookmark(ud_tx, &alice, &l.night_song, None, 90_000, "", None)).unwrap();
    let cat = l.w.app.library.catalogue();
    cat.set_ids_lost(true);
    let (status, _) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/catalogue/fresh-ids", Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "the administrators' alone");
    assert!(cat.ids_lost(), "refused: still stopped");
    let (status, fresh) = send(&l.w, &l.w.session("me"), Method::POST, "/api/catalogue/fresh-ids", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{fresh}");
    assert_eq!(fresh["from"], 1_000_001, "{fresh}");
    assert!(fresh["references"].as_array().is_some_and(|r| r.contains(&json!(["bookmark", 1]))), "alice's bookmark names an old track: {fresh}");
    assert!(!cat.ids_lost(), "new ids given out again");
    assert_eq!(cat.top_id().unwrap(), 1_000_000, "the next id above every old one");
}

/// They are gone (SCENARIOS-LS LS03), the administrators': a library not held is refused; one whose scan misses 11 of its 12
/// files at once is held, nothing of it recorded gone; alice is refused; the administrator's yes lets its next scan through, the
/// 11 recorded gone and the hold cleared.
#[tokio::test]
async fn a_held_librarys_next_scan_is_let_through() {
    let w = Whole::open_own("missing-held").await;
    w.served.accounts.users.create("alice", "alice pw", false).unwrap();
    let file = |i: usize| w.dir().join(format!("Tide Tables/Disc/{i:02} Track.wav"));
    for i in 0..12 {
        std::fs::create_dir_all(file(i).parent().unwrap()).unwrap();
        std::fs::write(file(i), crate::rights_dc1b::silence()).unwrap();
    }
    let cat = w.app.library.catalogue();
    cat.walk_all();
    let folder = cat.folders().id_of(w.dir()).expect("Music's folder");
    let present = || cat.status().unwrap().folders.iter().find(|f| f.path == w.dir().display().to_string()).map(|f| f.files);
    assert_eq!(present(), Some(12));
    let (me, body) = (w.session("me"), json!({ "folder": folder.number().to_string() }));
    let (status, refused) = send(&w, &me, Method::POST, "/api/missing/accept", body.clone()).await;
    assert!(status.is_client_error(), "not held: refused, {status} {refused}");
    for i in 1..12 {
        std::fs::remove_file(file(i)).unwrap();
    }
    cat.walk_all();
    assert!(cat.holds().unwrap().contains_key(&folder.number()), "11 of 12 missed at once: held");
    assert_eq!(present(), Some(12), "nothing recorded gone");
    let (status, _) = send(&w, &w.session("alice"), Method::POST, "/api/missing/accept", body.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "the administrators' alone");
    let (status, accepted) = send(&w, &me, Method::POST, "/api/missing/accept", body.clone()).await;
    assert_eq!((status, &accepted), (StatusCode::OK, &body), "{accepted}");
    cat.walk_all();
    assert!(cat.holds().unwrap().is_empty(), "the hold cleared");
    assert_eq!(present(), Some(1), "the 11 recorded gone");
}

/// A playlist's missing line pointed at the file found for it (Health's missing tracks; no repair offered it): bob, whose
/// playlist it isn't, changes nothing; alice's own "Lanterns" has its gone line become the found file's, in its place, with an
/// undo.
#[tokio::test]
async fn a_playlists_missing_line_is_pointed_at_its_file() {
    let l = world("missing-relink").await;
    let (gone, found) = ("Beckon/Lanterns/09 Track 9.wav", "Beckon/Lanterns (Found)/09 Track 9.wav");
    std::fs::remove_file(l.w.dir().join(gone)).unwrap();
    let to = l.w.dir().join(found);
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::write(&to, crate::rights_dc1b::silence()).unwrap();
    l.made(Some("alice"), "Lanterns", &[gone.to_string(), l.two.clone()]).await;
    let store = l.w.app.playlists.stores().store_for(Some("alice")).unwrap();
    let body = json!({ "playlist": "Lanterns", "from": gone, "to": found });
    let (status, _) = send(&l.w, &l.w.session("bob"), Method::POST, "/api/repairs/relink", body.clone()).await;
    assert!(!status.is_success(), "not bob's: {status}");
    assert_eq!(store.entries("Lanterns").await.unwrap(), vec![gone.to_string(), l.two.clone()], "unchanged");
    let (status, repaired) = send(&l.w, &l.w.session("alice"), Method::POST, "/api/repairs/relink", body).await;
    assert_eq!(status, StatusCode::OK, "{repaired}");
    assert_eq!(repaired["playlists"], json!(["Lanterns"]), "{repaired}");
    assert!(repaired["undo"].as_str().is_some_and(|u| !u.is_empty()), "{repaired}");
    assert_eq!(store.entries("Lanterns").await.unwrap(), vec![found.to_string(), l.two.clone()], "the gone line the found file's, in its place");
}
