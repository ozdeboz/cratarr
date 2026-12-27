//! The record's picture in Cratarr's own store, on every surface (SCENARIOS-COUPLING COU.11, COU.12 (b), COU.20; SCENARIOS-DC1
//! FA14): Change cover on the one path, its Undo and Reset, Replace's cover question, 0.17's picks at the step; no file written.

use cratarr_domain::ids::AccountId;
use std::collections::HashMap;
use std::sync::Arc;

use cratarr_domain::can::{May, Viewer};

use cratarr_records::app::covers::PickCover;
use cratarr_store::catalogue::Catalogue;
use cratarr_served::serve::Serve;
use super::testing::{Lib, png};
use super::testing::uploaded;
use cratarr_discography::discography_catalogue::{CatalogueCovers, CatalogueReferences, CatalogueForgetting};
use crate::app::app_catalogue::AppCatalogue;
use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueTracks};
use cratarr_requests::app::requests_catalogue::RequestsCatalogue;

const MUSIC: usize = 0;
const IN: usize = 1;

fn root() -> Viewer {
    Viewer::new("root", true, None, May::default(), None)
}

/// Every record-level surface's picture of `album`: the page's and OpenSubsonic's by album (the resolver), the list's size and the
/// device's small one (each against the same picture made so), and a song's (OpenSubsonic's `getCoverArt` by song id, the media
/// notification's `/api/cover/{song}`), as bytes.
async fn surfaces(serve: &Arc<Serve>, album: &str) -> Vec<(&'static str, Option<Vec<u8>>)> {
    let page = cratarr_discography::pictures::cover_bytes(&serve.library, serve.catalogue(), album).await.unwrap().map(|(_, b)| b);
    let song = serve.library.songs_of_albums(&[album.to_string()]).unwrap().into_iter().next().expect("a song").id;
    let by_song = crate::serve::cover::answered(&serve.library, serve.catalogue(), &song, None, &axum::http::HeaderMap::new()).await.unwrap();
    let by_song = axum::body::to_bytes(by_song.into_body(), usize::MAX).await.unwrap().to_vec();
    let chosen_for_song = cratarr_discography::pictures::has_chosen_cover(serve.catalogue(), album).unwrap();
    vec![("page and getCoverArt by album", page), ("getCoverArt by song", Some(by_song)), ("a song shows its record's chosen cover", Some(vec![u8::from(chosen_for_song)]))]
}

/// COU.11 (FA14): Change cover keeps the chosen picture in Cratarr's store, a hand fact with its source, who and when; every
/// surface shows it, from the one resolver, its stamp moved; no file changes; Undo gives back the cover shown before; Reset drops the
/// choice and the files' picture shows; a copy shown as a copy shows its own files' picture; the services off, it still shows.
/// Red first: Change cover wrote the picture into and beside every copy's files, and nothing kept the choice.
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
#[tokio::test]
async fn a_chosen_cover_is_kept_and_shown_everywhere_without_a_file() {
    let lib = Lib::new("cou11");
    let (theirs, inside, picked, again) = (png(10), png(20), png(200), png(220));
    lib.night_ferry(MUSIC, Some(&inside), Some(&theirs));
    let (album, record) = (lib.album(), lib.record());
    let before = lib.files();
    let stamp = |l: &Lib| l.serve.library.cover_stamps().get(&album).cloned();
    let was = stamp(&lib);
    assert_eq!(cratarr_discography::pictures::cover_bytes(&lib.serve.library, lib.serve.catalogue(), &album).await.unwrap().map(|(_, b)| b), Some(theirs.clone()), "the files' picture first");
    let path = lib.path();
    let pick = PickCover { catalogue: lib.serve.catalogue.clone(), records: lib.records.clone(), record, picture: Some((picked.clone(), "coverartarchive".into())) };
    let answer = path.run(&root(), None, &pick).await.unwrap();
    let kept = lib.cat.kept_cover(record).unwrap().expect("kept in the store");
    assert_eq!((kept.bytes.clone(), kept.source.as_str(), kept.how.as_str(), kept.who.as_ref().map(AccountId::as_str)), (picked.clone(), "coverartarchive", "hand", Some("root")));
    for (surface, shows) in surfaces(&lib.serve, &album).await {
        let want = if surface.starts_with("a song") { vec![1] } else { picked.clone() };
        assert_eq!(shows, Some(want), "{surface}");
    }
    let small = cratarr_discography::pictures::small_cover(&lib.serve.library, lib.serve.catalogue(), &album, 160, 75).await.unwrap().unwrap();
    assert_eq!(small, cratarr_media::serve::art::jpeg_at(&picked, 160, 75).unwrap(), "the device's covers feed");
    assert_ne!(stamp(&lib), was, "its stamp moves: each surface and the device take it at once");
    assert_eq!(lib.files(), before, "no file changes: every byte and every folder's listing as before");
    // A copy's library by its folder's id (CU17), never its root's path.
    let music = MUSIC.to_string();
    assert_eq!(lib.serve.library.copy_cover_bytes(&album, &music).await.unwrap().map(|(_, b)| b), Some(theirs.clone()), "a copy as a copy: its own files' picture");
    // The services off: the kept bytes still show (T-COU-7).
    let one = cratarr_store::app::switches::TEST_STATE.write().await;
    let were = [cratarr_store::app::switches::MUSICBRAINZ, cratarr_store::app::switches::DISCOGS]
        .map(|s| (s, cratarr_store::app::switches::set_for_tests(&one, s, false)));
    assert_eq!(cratarr_discography::pictures::cover_bytes(&lib.serve.library, lib.serve.catalogue(), &album).await.unwrap().map(|(_, b)| b), Some(picked.clone()), "with the services off");
    for (s, was) in were {
        cratarr_store::app::switches::set_for_tests(&one, s, was);
    }
    drop(one);
    // Undo: the cover shown before.
    let token = answer.undo.expect("its Undo");
    let undone = path.undo(&root(), &[token], &HashMap::new()).await;
    assert!(undone.refused.is_empty(), "{undone:?}");
    assert_eq!(cratarr_discography::pictures::cover_bytes(&lib.serve.library, lib.serve.catalogue(), &album).await.unwrap().map(|(_, b)| b), Some(theirs.clone()), "Undo: the files' picture again");
    // Picked again, then Reset: the files' picture shows; then picked once more over it.
    path.run(&root(), None, &PickCover { catalogue: lib.serve.catalogue.clone(), records: lib.records.clone(), record, picture: Some((picked.clone(), "upload".into())) }).await.unwrap();
    let reset = path.run(&root(), None, &PickCover { catalogue: lib.serve.catalogue.clone(), records: lib.records.clone(), record, picture: None }).await.unwrap();
    assert!(reset.undo.is_some(), "a Reset is a Change too");
    assert_eq!(cratarr_discography::pictures::cover_bytes(&lib.serve.library, lib.serve.catalogue(), &album).await.unwrap().map(|(_, b)| b), Some(theirs.clone()), "Reset: the files' picture");
    path.run(&root(), None, &PickCover { catalogue: lib.serve.catalogue.clone(), records: lib.records.clone(), record, picture: Some((again.clone(), "upload".into())) }).await.unwrap();
    assert_eq!(cratarr_discography::pictures::cover_bytes(&lib.serve.library, lib.serve.catalogue(), &album).await.unwrap().map(|(_, b)| b), Some(again.clone()));
    assert_eq!(lib.files(), before, "still no file changed");
}

/// S11 (0.20, the transactions; the owner, 2026-12-17, by question): a cover changed is all or nothing on the catalogue's file,
/// the new one kept and the one before set aside as a candidate in one transaction, so a stop at any of its writes leaves the cover
/// chosen before and the candidates as they were. Red first: keeping and setting aside were two transactions, and a stop between
/// them chose the new cover and lost the one before.
#[test]
fn a_cover_changed_is_kept_with_the_one_before_or_not_at_all() {
    let lib = Lib::new("s11-cover");
    lib.night_ferry(MUSIC, None, None);
    let record = lib.record();
    let (first, second) = (uploaded(png(1), 100), uploaded(png(2), 200));
    cratarr_records::app::covers::set_cover(&lib.serve.catalogue, &lib.records, record, Some(first.clone())).unwrap();
    let state = |l: &Lib| (l.cat.kept_cover(record).unwrap().map(|c| c.bytes), l.cat.cover_candidates(record).unwrap());
    let before = state(&lib);
    assert_eq!(before.0, Some(first.bytes.clone()), "the first chosen");
    let mut stops = 0;
    for n in 1..50 {
        lib.cat.fail_write_at_for_tests(Some(n));
        let done = cratarr_records::app::covers::set_cover(&lib.serve.catalogue, &lib.records, record, Some(second.clone()));
        lib.cat.fail_write_at_for_tests(None);
        if done.is_ok() {
            break;
        }
        stops += 1;
        assert_eq!(state(&lib), before, "stopped at its write {n}: the cover chosen before and the candidates as they were");
    }
    assert!(stops > 0, "a stop was met");
    let (kept, candidates) = state(&lib);
    assert_eq!(kept, Some(second.bytes.clone()), "run whole: the new one chosen");
    assert!(candidates.contains(&(first.source.clone(), first.at)), "and the one before a candidate: {candidates:?}");
}

/// COU.11's merge and retention (T-COU-20, RT01): of two records' picks meeting in a merge, the later stays and the other is kept as
/// a candidate; a record forgotten takes its picks with it. Red first: no store.
#[test]
fn a_merge_keeps_the_later_pick_and_retention_forgets_it() {
    let cat = Catalogue::open(None).unwrap();
    let (a, b) = (cat.record_for_tests("Night Ferry", 0), cat.record_for_tests("Night Ferry (Remaster)", 0));
    cat.file().write_blocking(|tx| cat.keep_cover(tx, a, &uploaded(png(1), 100))).unwrap();
    cat.file().write_blocking(|tx| cat.keep_cover(tx, b, &uploaded(png(2), 200))).unwrap();
    cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, b, a)).unwrap();
    assert_eq!(cat.kept_cover(a).unwrap().map(|c| c.bytes), Some(png(2)), "the later pick stays, whichever way the merge runs");
    assert_eq!(cat.cover_candidates(a).unwrap(), [("upload".to_string(), 100)], "the other kept as a candidate");
    assert_eq!(cat.kept_cover(b).unwrap().map(|c| c.at), Some(200), "the merged id answers as the one it went into");
    // RT01: a record forgotten takes its pick and candidates with it.
    let quiet = cat.record_for_tests("Far Shore", 0);
    cat.file().write_blocking(|tx| cat.keep_cover(tx, quiet, &uploaded(png(3), 300))).unwrap();
    let now = cratarr_core::app::moment::now_secs();
    cat.file().write_blocking(|cat_tx| cat.forget_quiet(cat_tx, 1, &Default::default())).unwrap();
    let gone = cat.file().write_blocking(|cat_tx| cat.forget_quiet(cat_tx, now + 400 * 86_400, &Default::default())).unwrap();
    assert!(gone.contains(&quiet), "forgotten: {gone:?}");
    let kept: i64 = cat.db_for_tests().query_row("SELECT count(*) FROM record_covers WHERE record = ?1", [quiet], |r| r.get(0)).unwrap();
    assert_eq!(kept, 0, "its pick forgotten with it");
    assert!(cat.kept_cover(a).unwrap().is_some(), "a record in use keeps its own");
}

/// COU.12 (b) (T-COU-8, T-COU-15): Replace's cover question. (b1) no hand pick: "keep the old one" makes the old copy's picture the
/// record's chosen cover, kept before the old files go; (b2) "take the new copy's": no choice made, the new files' picture shows;
/// (b3) a hand's pick stays whichever is asked. Nothing is written into the new copy. Red first: `keep_cover` wrote the old picture
/// into and beside the new copy, and a pick lived in the files only.
#[test]
fn one_picture_everywhere_and_the_pick_wins() {
    let lib = Lib::new("cou12b");
    let (old, new, picked) = (png(30), png(60), png(90));
    let old_dir = lib.night_ferry(MUSIC, None, Some(&old));
    let new_dir = lib.night_ferry(IN, Some(&new), None);
    let record = lib.record();
    let before = std::fs::read_dir(&new_dir).unwrap().count();
    // (b1)
    assert!(cratarr_incoming::app::incoming::keep_cover(&lib.cat, record, &old_dir, "files@MUSIC").unwrap(), "(b1) kept");
    let kept = lib.cat.kept_cover(record).unwrap().unwrap();
    assert_eq!((kept.bytes, kept.how.as_str(), kept.source.as_str()), (old.clone(), "kept", "files@MUSIC"));
    assert_eq!(std::fs::read_dir(&new_dir).unwrap().count(), before, "(b1) nothing beside the new files");
    assert!(cratarr_media::serve::art::cover_file(&new_dir).is_none());
    // (b2): no choice: the new files' picture shows once the old copy goes (here, its kept cover let go: the answer "take the new").
    lib.cat.file().write_blocking(|tx| lib.cat.drop_cover(tx, record)).unwrap();
    std::fs::remove_dir_all(&old_dir).unwrap();
    lib.cat.walk_all();
    lib.cat.file().write_blocking(|cat_tx| lib.cat.identify(cat_tx)).unwrap();
    lib.built();
    assert_eq!(lib.cat.kept_cover(record).unwrap(), None, "(b2) no choice made");
    // (b3): a hand's pick stays, whichever is asked.
    let hand = cratarr_discography::discography_catalogue::covers::Cover { mime: "image/png".into(), bytes: picked.clone(), source: "upload".into(), who: Some(AccountId::from_raw("root")), at: 5, how: "hand".into(), run: None, change: None };
    lib.cat.file().write_blocking(|tx| lib.cat.keep_cover(tx, record, &hand)).unwrap();
    assert!(!cratarr_incoming::app::incoming::keep_cover(&lib.cat, record, &new_dir, "files@IN").unwrap(), "(b3) the hand's pick untouched");
    assert_eq!(lib.cat.kept_cover(record).unwrap().map(|c| c.bytes), Some(picked));
}

/// COU.12 (c) (T-COU-15, T-COU-22): "Two Piers", its pictures inside its files only; the placed `01 Pier.flac`, no picture inside,
/// sorts first by path: the record's cover is the picture inside `02 Landing.flac`, on every surface. Red first: the copy's picture was
/// its first track's by path, the placed one with none.
#[tokio::test]
async fn a_placed_file_is_no_source_of_its_records_picture() {
    let lib = Lib::new("cou12c");
    let picture = png(120);
    let dir = lib.roots[MUSIC].join("Glass Harbour/Two Piers (2018)");
    std::fs::create_dir_all(&dir).unwrap();
    let (pier, landing) = (cratarr_catalogue::tags::fixtures::flac(&dir, "01 Pier"), cratarr_catalogue::tags::fixtures::flac(&dir, "02 Landing"));
    assert!(cratarr_file_changes::covers_inside::replace(&cratarr_base::turn::Turn::for_tests(), std::slice::from_ref(&landing), Some((&picture, "image/png"))).is_empty());
    let record = lib.cat.record_for_tests("Two Piers", 0);
    lib.cat.file().write_blocking(|cat_tx| lib.cat.place_file(cat_tx, cratarr_domain::ids::FolderKey::of_row(0), "Glass Harbour/Two Piers (2018)/01 Pier.flac", record, None, (1, 1))).unwrap();
    lib.cat.walk_all();
    lib.cat.pretend_read_for_tests();
    for (path, title, n) in [(&pier, "Pier", "1"), (&landing, "Landing", "2")] {
        let rel = format!("Glass Harbour/Two Piers (2018)/{}", path.file_name().unwrap().to_string_lossy());
        lib.cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), &rel, &[("album", "Two Piers"), ("albumartist", "Glass Harbour"), ("title", title), ("tracknumber", n)]);
    }
    lib.cat.file().write_blocking(|cat_tx| lib.cat.identify(cat_tx)).unwrap();
    lib.built();
    let album = lib.album();
    assert_eq!(cratarr_discography::pictures::cover_bytes(&lib.serve.library, lib.serve.catalogue(), &album).await.unwrap().map(|(_, b)| b), Some(picture.clone()), "the picture inside the files that speak");
    assert!(lib.serve.library.cover_stamps().get(&album).is_some_and(|s| !s.is_empty()), "a stamp: OpenSubsonic and the device show it");
}

/// COU.12 (a) (D.1's pictures row, T-COU-7): "Low Tide", had, no picture in its files or beside them; the Cover Art Archive has its
/// release group's front: every surface shows it, kept in Cratarr's store as it first answered, said as its source; it stays with
/// the Archive off (nothing asked again); a hand's pick wins over it. Red first: the page alone showed what the cover cache held,
/// OpenSubsonic and the device none.
#[tokio::test]
async fn a_record_with_no_picture_shows_the_first_to_answer() {
    let lib = Lib::new("cou12a");
    lib.night_ferry(MUSIC, None, None);
    let (album, record) = (lib.album(), lib.record());
    lib.cat.file().write_blocking(|cat_tx| lib.cat.set_reference(cat_tx, &album, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", "G305"), "files")).unwrap();
    assert_eq!(cratarr_discography::pictures::cover_bytes(&lib.serve.library, lib.serve.catalogue(), &album).await.unwrap(), None, "no picture of its own");
    let front = png(77);
    let asked = std::sync::atomic::AtomicUsize::new(0);
    let fetch = |p: cratarr_records::app::cover_cache::Picture| {
        asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let front = front.clone();
        async move { Ok(matches!(p, cratarr_records::app::cover_cache::Picture::Group(g) if g == "G305").then_some(front)) }
    };
    let shown = cratarr_records::app::cover_cache::first_answer_with(lib.cat.clone(), &album, &fetch).await.unwrap();
    assert_eq!(shown.map(|(b, _)| b), Some(front.clone()));
    let kept = lib.cat.kept_cover(record).unwrap().unwrap();
    assert_eq!((kept.how.as_str(), kept.source.as_str()), ("first", "coverartarchive"), "kept, said as its source");
    lib.built();
    for (surface, shows) in surfaces(&lib.serve, &album).await.into_iter().take(2) {
        assert_eq!(shows, Some(front.clone()), "{surface}: one picture everywhere");
    }
    assert!(cratarr_records::app::cover_cache::first_answer_with(lib.cat.clone(), &album, &fetch).await.unwrap().is_none(), "kept: not asked again");
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 1);
    // A hand's pick over it.
    let picked = png(150);
    lib.path().run(&root(), None, &PickCover { catalogue: lib.serve.catalogue.clone(), records: lib.records.clone(), record, picture: Some((picked.clone(), "upload".into())) }).await.unwrap();
    assert_eq!(cratarr_discography::pictures::cover_bytes(&lib.serve.library, lib.serve.catalogue(), &album).await.unwrap().map(|(_, b)| b), Some(picked));
}

// ---- COU.21: Change cover from any https image an administrator gives, by name, public only

/// An 8 × 8 picture of one colour, as JPEG, its file padded to `size` bytes (a 400 KB image).
fn jpeg(red: u8, size: usize) -> Vec<u8> {
    let img = image::RgbImage::from_pixel(8, 8, image::Rgb([red, 90, 40]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
    let mut bytes = out.into_inner();
    bytes.resize(size.max(bytes.len()), 0);
    bytes
}

/// COU.21's names, as the test's world resolves them: the public ones at a public address (dialled at the fake), the others at
/// home (192.168.1.20), loopback, link-local (fe80::/10) and unique-local (fc00::/7).
const WORLD: [(&str, &[&str]); 7] = [
    ("images.example.org", &["93.184.216.34"]),
    ("cdn.example.org", &["93.184.216.35"]),
    ("f4.bcbits.com", &["93.184.216.36"]),
    ("nas.example.org", &["192.168.1.20"]),
    ("loop.example.org", &["127.0.0.1"]),
    ("ll.example.org", &["fe80::1"]),
    ("ula.example.org", &["fc00::1"]),
];

/// The stand-in hosts: one fake on this machine answering by the name asked (its Host), each ask noted as `name/path`.
struct Hosts {
    port: u16,
    asked: Arc<std::sync::Mutex<Vec<String>>>,
}

impl Hosts {
    async fn start(nf: Vec<u8>, bandcamp: Vec<u8>) -> Hosts {
        use axum::http::StatusCode;
        use axum::http::header::{CONTENT_TYPE, HOST, LOCATION};
        use axum::response::IntoResponse;
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let noted = asked.clone();
        let app = axum::Router::new().fallback(move |req: axum::extract::Request| {
            let (noted, nf, bandcamp) = (noted.clone(), nf.clone(), bandcamp.clone());
            async move {
                let host = req.headers().get(HOST).and_then(|h| h.to_str().ok()).unwrap_or_default().split(':').next().unwrap_or_default().to_string();
                let path = req.uri().path().to_string();
                noted.lock().unwrap().push(format!("{host}{path}"));
                let image = |b: Vec<u8>| ([(CONTENT_TYPE, "image/jpeg")], b).into_response();
                let moved = |to: &str| (StatusCode::FOUND, [(LOCATION, to.to_string())]).into_response();
                match (host.as_str(), path.as_str()) {
                    ("images.example.org", "/nf.jpg") => image(nf),
                    ("f4.bcbits.com", "/img/a1_10.jpg") => image(bandcamp),
                    ("images.example.org", "/page.html") => ([(CONTENT_TYPE, "text/html")], "<html>a page, not a picture</html>").into_response(),
                    ("images.example.org", "/huge.jpg") => image(vec![0xFF; cratarr_records::app::covers::MOST_BYTES + 1]),
                    ("images.example.org", "/moved.jpg") => moved("https://cdn.example.org/nf.jpg"),
                    ("cdn.example.org", "/nf.jpg") => moved("https://nas.example.org/c.jpg"),
                    ("images.example.org", "/loop.jpg") => moved("https://images.example.org/loop.jpg"),
                    // A name at home: its picture, were it ever asked.
                    _ => image(nf),
                }
            }
        });
        Hosts { port: cratarr_core::app::reach::testing::fake(app).await, asked }
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

fn alice() -> Viewer {
    Viewer::new("alice", false, None, May::default(), None)
}

/// A run of root's once it has ended.
async fn ended(id: u64) -> cratarr_runner::Task {
    for _ in 0..3000 {
        if let Some(t) = cratarr_runner::runner().of("root").into_iter().find(|t| t.id == id && t.finished.is_some()) {
            return t;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("run {id} did not end");
}

/// COU.21 (the owner, 2026-11-22: "Any image address, in 0.18"): root's address by name, any public https host (nf.jpg, a Bandcamp
/// image), is fetched inside its run: `choose` answers at once with the run, unfinished and nothing asked yet (the handler answers
/// 202 with it, lookups are jobs); the picture is then kept in the record's store as a hand pick (COU.11), every surface shows it,
/// no file changes, and one Undo gives back the cover shown before. Red first: 0.17's "From an address" fetched only the candidates'
/// hosts and refused anything else ("That image is not one of the album's covers to choose from").
#[tokio::test]
async fn an_administrators_address_is_fetched_in_its_run() {
    let lib = Lib::new("cou21-taken");
    let (theirs, nf, bandcamp) = (png(15), jpeg(180, 400 * 1024), jpeg(60, 50 * 1024));
    lib.night_ferry(MUSIC, Some(&png(25)), Some(&theirs));
    let (album, record) = (lib.album(), lib.record());
    let before = lib.files();
    let hosts = Hosts::start(nf.clone(), bandcamp.clone()).await;
    let _world = cratarr_core::app::reach::world::World::set(&WORLD, hosts.port).await;
    let path = Arc::new(lib.path());
    for (address, picture) in [("https://images.example.org/nf.jpg", &nf), ("https://f4.bcbits.com/img/a1_10.jpg", &bandcamp)] {
        let asked = hosts.asked().len();
        let run = cratarr_records::app::covers::choose(path.clone(), lib.serve.catalogue.clone(), lib.records.clone(), cratarr_outside::app::outside::Outside::new(), root(), None, record, address).unwrap_or_else(|e| panic!("{address}: {e}"));
        assert!(run.finished.is_none(), "{address}: answered at once with its run");
        assert_eq!(hosts.asked().len(), asked, "{address}: nothing fetched before the run");
        let run = ended(run.id).await;
        assert_eq!(run.error, None, "{address}: taken");
        let kept = lib.cat.kept_cover(record).unwrap().expect("kept in the store");
        assert_eq!((&kept.bytes, kept.how.as_str(), kept.who.as_ref().map(AccountId::as_str)), (picture, "hand", Some("root")), "{address}");
        for (surface, shows) in surfaces(&lib.serve, &album).await {
            let want = if surface.starts_with("a song") { vec![1] } else { picture.clone() };
            assert_eq!(shows, Some(want), "{address}: {surface}");
        }
        assert_eq!(lib.files(), before, "{address}: no file changes");
        // One Undo: the cover shown before.
        let answer: cratarr_base::app::commands::Answer<Option<String>> = serde_json::from_value(run.result.expect("its answer")).unwrap();
        let undone = path.undo(&root(), &[answer.undo.expect("its Undo")], &HashMap::new()).await;
        assert!(undone.refused.is_empty(), "{address}: {undone:?}");
        assert_eq!(cratarr_discography::pictures::cover_bytes(&lib.serve.library, lib.serve.catalogue(), &album).await.unwrap().map(|(_, b)| b), Some(theirs.clone()), "{address}: Undo, the files' picture again");
    }
    assert_eq!(hosts.asked(), ["images.example.org/nf.jpg", "f4.bcbits.com/img/a1_10.jpg"], "each asked once, in its run");
}

/// COU.21's refusals, each in its own words, nothing kept, no file touched. At once, no run begun, nothing asked: an http address, an
/// address by number, and anyone but an administrator. In the run: a page, an image over the cap, and every name whose address is not
/// public (at home, loopback, link-local, unique-local), judged at the connection after the name resolves, at each hop: moved.jpg's
/// first hop is followed (to a public https name), its second refused as at home; and more than a few hops are not followed. No name
/// at home is ever connected to. Red first: 0.17 refused each as "not one of the album's covers to choose from".
#[tokio::test]
async fn a_private_or_numeric_address_is_never_fetched() {
    const PUBLIC: &str = "Cratarr fetches only from public addresses";
    let lib = Lib::new("cou21-refused");
    lib.night_ferry(MUSIC, None, Some(&png(35)));
    let record = lib.record();
    let before = lib.files();
    let hosts = Hosts::start(jpeg(180, 400 * 1024), jpeg(60, 1024)).await;
    let _world = cratarr_core::app::reach::world::World::set(&WORLD, hosts.port).await;
    let path = Arc::new(lib.path());
    let choose = |v: Viewer, address: &str| cratarr_records::app::covers::choose(path.clone(), lib.serve.catalogue.clone(), lib.records.clone(), cratarr_outside::app::outside::Outside::new(), v, None, record, address);
    for (address, words) in [
        ("http://images.example.org/nf.jpg", "Only https addresses"),
        ("https://192.168.1.20/c.jpg", PUBLIC),
        ("https://[fd00::1]/c.jpg", PUBLIC),
        ("https://93.184.216.34/nf.jpg", PUBLIC),
    ] {
        assert_eq!(choose(root(), address).err().as_deref(), Some(words), "{address}: refused at once");
    }
    let alices = choose(alice(), "https://images.example.org/nf.jpg").err().unwrap_or_default();
    assert!(alices.contains("administrators"), "alice: refused at once: {alices}");
    assert!(hosts.asked().is_empty(), "nothing asked: {:?}", hosts.asked());
    for (address, words) in [
        ("https://images.example.org/page.html", "That address isn't an image"),
        ("https://images.example.org/huge.jpg", "That image is too large"),
        ("https://nas.example.org/c.jpg", PUBLIC),
        ("https://loop.example.org/c.jpg", PUBLIC),
        ("https://ll.example.org/c.jpg", PUBLIC),
        ("https://ula.example.org/c.jpg", PUBLIC),
        ("https://images.example.org/moved.jpg", PUBLIC),
        ("https://images.example.org/loop.jpg", "That address redirects too many times"),
    ] {
        let run = choose(root(), address).unwrap_or_else(|e| panic!("{address}: {e}"));
        assert_eq!(ended(run.id).await.error.as_deref(), Some(words), "{address}");
        assert_eq!(lib.cat.kept_cover(record).unwrap(), None, "{address}: nothing kept");
    }
    assert_eq!(lib.files(), before, "no file touched");
    let asked = hosts.asked();
    assert!(asked.contains(&"cdn.example.org/nf.jpg".to_string()), "moved.jpg's first hop followed: {asked:?}");
    assert!(!asked.iter().any(|a| ["nas.", "loop.", "ll.", "ula."].iter().any(|home| a.starts_with(home))), "no name at home connected to: {asked:?}");
    let loops = asked.iter().filter(|a| *a == "images.example.org/loop.jpg").count();
    assert_eq!(loops, 4, "the address and three hops, no more");
}

/// A cover run's Undo takes its own cover file into its library's trash (decision 0092: deletes into the trash), never for good;
/// its tracks given their old picture back.
#[test]
fn a_cover_runs_undo_takes_its_cover_file_into_the_trash() {
    let lib = Lib::new("undo-trash");
    let (old, new) = (png(10), png(200));
    let dir = lib.night_ferry(MUSIC, Some(&old), None);
    let keep = std::env::temp_dir().join(format!("cratarr-covers-undo-trash-keep-{}", std::process::id()));
    std::fs::remove_dir_all(&keep).ok();
    std::fs::create_dir_all(&keep).unwrap();
    std::fs::write(keep.join("new"), &new).unwrap();
    let tracks = cratarr_file_changes::covers_inside::tracks_of(&dir);
    let kept = cratarr_records::app::covers::Kept { dir: dir.clone(), tracks: tracks.clone(), old_file: None, old_inside: None, new_file: "cover.png".into(), new_mime: Some("image/png".into()) };
    std::fs::write(keep.join("kept.json"), serde_json::to_vec(&kept).unwrap()).unwrap();
    let turn = cratarr_base::turn::Turn::for_tests();
    let builder = crate::app::app_serve::LibraryBuilder::of_server(lib.serve.clone());
    cratarr_record_writes::app::covers::write_kept(&turn, Some(&builder), &keep, || ()).unwrap();
    assert_eq!(std::fs::read(dir.join("cover.png")).unwrap(), new);

    cratarr_record_writes::app::covers::undo_kept(&turn, Some(&lib.serve.catalogue), Some(&builder), &keep, &dir).unwrap();
    assert!(!dir.join("cover.png").exists(), "out of its folder");
    let trash = lib.roots[MUSIC].join(cratarr_catalogue::catalogue_ext::folders::TRASH_DIR);
    let trashed: Vec<Vec<u8>> = std::fs::read_dir(&trash).unwrap().filter_map(|e| std::fs::read(e.unwrap().path().join("Glass Harbour/Night Ferry/cover.png")).ok()).collect();
    assert_eq!(trashed, [new], "into the trash, as the run wrote it");
    assert!(tracks.iter().all(|t| cratarr_media::serve::art::embedded(t).map(|(_, b)| b) == Some(old.clone())), "its tracks' old picture back");
    std::fs::remove_dir_all(&keep).ok();
}
