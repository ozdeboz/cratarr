//! The crates' facts as their build makes them (OWN-1: building them is the top's; its tests' watcher is
//! `testing::watched_at_once`): what a build keeps, lets go and shapes, and when the first is built.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::app::device_index::testing::{served, with_album};
use cratarr_store::catalogue::testing::{facts_grown_old, music};
use cratarr_catalogue::catalogue::testing::TAG_BATCH;
use crate::app::app_catalogue::testing::catalogue_walked;
use cratarr_store::catalogue::Catalogue;
use crate::app::app_catalogue::record_glue::HOLD_OLD_WHILE_BUILDING;
use cratarr_domain::settings::LibraryKind as CopyKind;
use cratarr_index::serve::view::{ServeView, StandInForTests};

use crate::app::testing::watched_at_once;
use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueLinks, CatalogueTracks, CatalogueCrateFacts};

/// `cat`'s facts watched at once by a stand-in server, which the test holds while they read it.
fn watched(cat: &Catalogue) -> Arc<dyn ServeView> {
    let server = StandInForTests::server();
    watched_at_once(cat, Arc::downgrade(&server));
    server
}

/// A catalogue of `folders`, its files walked, its facts watched at once by the stand-in server it hands the test to hold.
fn walked_and_watched(folders: Vec<PathBuf>) -> (Catalogue, Arc<dyn ServeView>) {
    let (cat, server) = catalogue_walked(folders);
    watched_at_once(&cat, Arc::downgrade(&server));
    (cat, server)
}

/// The heap profile's facts list (0.19, memory): built by pushes it doubles, 65,536 places for 36,066 files, ~18 MB of empty
/// places held for the facts' life. Measured: its places (capacity) against its files (length). Red: 8 places for 5 files.
#[test]
fn the_crate_facts_list_holds_a_place_per_file_and_no_more() {
    let root = music();
    std::fs::create_dir_all(root.join("A")).unwrap();
    for n in 1..=5 {
        std::fs::write(root.join(format!("A/{n:02}.mp3")), "a").unwrap();
    }
    let (cat, _server) = walked_and_watched(vec![root.clone()]);
    let facts = cat.crate_facts_for_request().unwrap();
    assert_eq!(facts.len(), 7, "its five and the two `music()` puts there");
    assert_eq!(facts.capacity(), facts.len(), "{} places for {} files", facts.capacity(), facts.len());
    std::fs::remove_dir_all(&root).ok();
}

/// 0.19 memory (stage C): a build of the crate facts holds each word once, the files pointing at it (`share_words` as the
/// build calls it, after the words' step): two files saying Jazz hold one copy of it.
#[test]
fn a_crate_facts_build_holds_one_copy_of_a_word_two_files_say() {
    let d = music();
    let (cat, _server) = walked_and_watched(vec![d.clone()]);
    for rel in ["A - B (2020)/01 One.mp3", "A - B (2020)/02 Two.flac"] {
        cat.db().execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, ?1, 0, 'GENRE', 'genre', 'Jazz')", [rel]).unwrap();
    }
    let facts = cat.crate_facts_for_request().unwrap();
    let jazz: Vec<&Arc<str>> = facts.iter().filter_map(|f| f.genres.iter().find(|g| &***g == "Jazz")).collect();
    assert_eq!(jazz.len(), 2, "both files say Jazz: {facts:?}");
    assert!(Arc::ptr_eq(jazz[0], jazz[1]), "one copy of the word, both files pointing at it");
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn crate_facts_are_kept_until_what_they_are_read_from_changes_and_a_while_has_passed() {
    let d = music();
    let (cat, _server) = walked_and_watched(vec![d.clone()]);
    let first = cat.crate_facts_for_request().unwrap();
    assert!(!first.is_empty());
    assert!(Arc::ptr_eq(&first, &cat.crate_facts_for_request().unwrap()), "nothing changed: the same facts");
    cat.db().execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, ?1, 0, 'GENRE', 'genre', 'Jazz')", [&first[0].rel]).unwrap();
    assert!(Arc::ptr_eq(&first, &cat.crate_facts_for_request().unwrap()), "a change just after: still the same (0.9.7)");
    facts_grown_old(&cat);
    let again = cat.crate_facts_for_request().unwrap();
    assert!(!Arc::ptr_eq(&first, &again), "a change a while after: read again");
    assert_eq!(again.iter().find(|f| f.rel == first[0].rel).unwrap().genres, cratarr_rules::crates::word_list(["Jazz"]));
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn what_a_pass_over_an_unchanged_library_writes_leaves_the_crate_facts_kept() {
    let d = music();
    let (cat, _server) = walked_and_watched(vec![d.clone()]);
    cat.pretend_read_for_tests();
    cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
    let first = cat.crate_facts_for_request().unwrap();
    // A pass with nothing to do, to its end: `link_source` writes its time every five minutes, whatever it found.
    assert!(cat.walk_all().is_empty());
    assert_eq!(cat.read_tags_batch(TAG_BATCH).unwrap(), 0);
    cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
    cat.set_meta("pass:cratarr", "1");
    // A media server's links, and what a track writes as it is first played: nothing a fact reads.
    cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "jellyfin", "lib", &[("t1".into(), 0, first[0].rel.clone())], 100)).unwrap();
    cat.db().execute("INSERT INTO analysis_shape (folder, rel, spectrum) VALUES (0, ?1, x'00')", [&first[0].rel]).unwrap();
    facts_grown_old(&cat);
    assert!(Arc::ptr_eq(&first, &cat.crate_facts_for_request().unwrap()), "nothing they are read from changed");
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn the_crate_facts_are_read_beside_the_catalogue_not_under_its_lock() {
    let d = music();
    let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(Some(&d.join("catalogue.sqlite")), vec![d.clone()]).unwrap());
    let _server = watched(&cat);
    cat.walk_all();
    // A writer in the middle of something long, as far as the read can tell.
    let lock = cat.db();
    let (c, (tell, told)) = (cat.clone(), std::sync::mpsc::channel());
    std::thread::spawn(move || tell.send(c.crate_facts_for_request().unwrap().len()));
    let read = told.recv_timeout(Duration::from_secs(20));
    drop(lock);
    assert_eq!(read, Ok(2));
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn the_crate_facts_before_are_let_go_before_the_new_ones_are_read() {
    let d = music();
    let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap());
    let _server = watched(&cat);
    cat.walk_all();
    let before = Arc::downgrade(&cat.crate_facts_for_request().unwrap());
    assert_eq!(before.strong_count(), 1, "only what is kept holds them");
    cat.db().execute("UPDATE files SET bitrate = 320", []).unwrap();
    facts_grown_old(&cat);
    // In memory the read has only the catalogue's own connection: held here, it stops just before its first row.
    let lock = cat.db();
    let c = cat.clone();
    let reading = std::thread::spawn(move || c.crate_facts_for_request().unwrap().len());
    let waited = std::time::Instant::now();
    // (b) lets it go before its read: waited for; (a) holds it, as a moment shows.
    let patience = Duration::from_secs(if HOLD_OLD_WHILE_BUILDING { 1 } else { 20 });
    while before.strong_count() > 0 && waited.elapsed() < patience {
        std::thread::sleep(Duration::from_millis(5));
    }
    let gone = before.strong_count() == 0;
    drop(lock);
    assert_eq!(reading.join().unwrap(), 2);
    // SCENARIOS-S3.1: (a) holds the version before while the next is built (readers get it at once); one build at a time, so at
    // most two are held. (b) lets it go first, as 0.9.7 did.
    assert_eq!(gone, !HOLD_OLD_WHILE_BUILDING, "the version before held while the next is built: {HOLD_OLD_WHILE_BUILDING}");
    std::fs::remove_dir_all(&d).ok();
}

/// The crates' facts wait for the library's first check since it opened (built or not): read before it, every file's facts
/// would hold none of its credits or release types, and a device's first index would be settled from them.
#[test]
fn no_facts_before_the_librarys_first_check_then_its_credits() {
    let s = served("before-check", &[CopyKind::Main]);
    crate::app::testing::served_at_once(&s.cat, &s.serve);
    with_album(&s, 0, "A", "Record", "Someone", &["One"]);
    assert!(s.cat.crate_facts_for_request().is_err(), "none yet: they would credit no one");
    s.built();
    let facts = s.cat.crate_facts_for_request().unwrap();
    assert!(!facts.is_empty() && facts.iter().all(|f| !f.credits.is_empty()), "after the check, each file with its credits");
}
