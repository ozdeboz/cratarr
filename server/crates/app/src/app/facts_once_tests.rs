//! The crates' facts as the whole server builds them: the record's words merged into them (`records::app::words::build`), the library built
//! again for the genres that makes. What that holds in memory is counted (`cratarr_test_utils::held`): after one new album the server's
//! rose by 160 MB, twice (2026-12-24).

use std::sync::Arc;

use super::app_catalogue::AppCatalogue;
use super::app_serve::AppServe;
use super::every_copy::{Copies, two_copies};
use cratarr_analyses::analyses_catalogue::AnalysesCatalogue;
use cratarr_base::app::base_data::BaseData;
use cratarr_catalogue::catalogue_ext::{CatalogueChanges, CatalogueCrateFacts};
use cratarr_core::run::job::{Builder, Job};
use cratarr_discography::discography_data::UserDataMusicBrainz;
use cratarr_domain::ids::FolderKey;
use cratarr_records::app::works::{Person, Stored, TrackWorks};
use cratarr_index::serve::view::ServeView;
use cratarr_rules::crates::{CLASSICAL, Facts};
use cratarr_test_utils::held::held;

/// A record's words are read for the merge as it comes to it. Every record's at once held each file's words a second time.
#[test]
fn the_words_are_merged_a_record_at_a_time() {
    const FILES: i64 = 200;
    let serve = super::app_serve::with_catalogue_for_tests(Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, Vec::new()).unwrap()));
    let word = "x".repeat(2000);
    let mut facts: Vec<Facts> = (0..FILES).map(|track| Facts { rel: format!("line {track}"), track: Some(track), tags: cratarr_rules::crates::word_list([word.as_str()]), ..Facts::default() }).collect();
    let album_of = (0..FILES).map(|track| (cratarr_rules::ids::song(track), cratarr_domain::ids::served::record(track / 10))).collect();
    let ((), most, kept) = held(|| cratarr_records::app::words::build(&serve.library, serve.catalogue(), &serve.userdata, &album_of, &mut facts).unwrap());
    let words = FILES as usize * word.len();
    assert!(most - kept < words / 2, "beside what it makes the merge held {} bytes, every file's words being {words}", most - kept);
}

/// Two servers in one process: the words one's facts were built with are its own. The other, whose facts had no words merged into them,
/// was handed the first's for its own record of the same number.
#[test]
fn a_servers_words_are_its_own() {
    let open = || super::app_serve::with_catalogue_for_tests(Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, Vec::new()).unwrap()));
    let (one, other) = (open(), open());
    let mut facts = vec![Facts { rel: "line 1".into(), track: Some(1), genres: cratarr_rules::crates::word_list(["Rock"]), ..Facts::default() }];
    let album_of = std::collections::HashMap::from([(cratarr_rules::ids::song(1), cratarr_domain::ids::served::record(1))]);
    cratarr_records::app::words::build(&one.library, one.catalogue(), &one.userdata, &album_of, &mut facts).unwrap();
    let records = |serve: &cratarr_served::serve::Serve| -> Vec<String> {
        // Its facts there to be read, as its catalogue alone reads them: no words merged.
        serve.catalogue().facts_read_alone_for_tests();
        cratarr_records::app::words::stored(&serve.catalogue).unwrap().records.keys().cloned().collect()
    };
    assert_eq!(records(&one), [cratarr_domain::ids::served::record(1)], "the one its merge was made for has them");
    assert_eq!(records(&other), Vec::<String>::new(), "the other has none");
}

/// The server as the facts read it, the app's view of it: held by the caller for as long as it reads.
fn view(c: &Copies) -> Arc<dyn ServeView> {
    super::app_served::FactsView::of(&c.serve)
}

/// The facts and the library built in turn, as their jobs do, until neither is due: each version of the facts that made. The index
/// Classical is read from is one for the whole process, so a test here has a process of its own (nextest's way).
fn versions(c: &Copies) -> Vec<Arc<Vec<Facts>>> {
    let (cat, job) = (c.serve.catalogue(), Job::for_tests());
    // Past every wait between two builds of the facts.
    let now = cratarr_core::app::moment::now_secs() + 3600;
    let mut made: Vec<Arc<Vec<Facts>>> = cat.crate_facts_kept().into_iter().collect();
    let kept = made.len();
    for _ in 0..6 {
        c.serve.refresh(Builder::Job(job)).unwrap();
        let Some(why) = cat.facts_due(&Arc::downgrade(&view(c)), now).unwrap() else { return made.split_off(kept) };
        let facts = cat.build_crate_facts(&Arc::downgrade(&view(c)), &job, why).unwrap();
        if !made.iter().any(|m| Arc::ptr_eq(m, &facts)) {
            made.push(facts);
        }
    }
    panic!("the facts and the library are due again and again");
}

/// Every file of the record given this genre, by hand on the disk as it were, and found by a pass.
fn retagged(c: &Copies, genre: &str) {
    let cat = c.serve.catalogue();
    for (folder, rel, title, number) in [(0, "Kept/01 One.flac", "One", "1"), (0, "Kept/02 Two.flac", "Two", "2"), (1, "Waiting/one.mp3", "One", "1"), (1, "Waiting/two.mp3", "Two", "2")] {
        let tags = [("album", "Both Shores"), ("albumartist", "The Band"), ("artist", "The Band"), ("title", title), ("tracknumber", number), ("musicbrainz_albumid", "release-1"), ("genre", genre)];
        cat.tag_for_tests(FolderKey::of_row(folder), rel, &tags);
    }
    cat.changed_outside_pass();
}

fn genres(facts: &[Facts]) -> Vec<&str> {
    facts.iter().flat_map(|f| &f.genres).map(|g| &**g).collect()
}

/// The facts' build hands the library every record's genres, and the library is built again for them: of what the facts read only
/// Classical asks a record's genres, so that build is no reason to build them again. It was, for the very same facts.
#[test]
fn a_records_new_genre_builds_the_facts_once() {
    let c = two_copies("facts-once", true);
    let first = versions(&c);
    assert_eq!(first.iter().map(|f| genres(f)).collect::<Vec<_>>(), [["Rock", "Rock"]], "at the start, one version");
    retagged(&c, "Jazz");
    let then = versions(&c);
    assert_eq!(then.iter().map(|f| genres(f)).collect::<Vec<_>>(), [["Jazz", "Jazz"]], "and one for the record's new genre");
    let shown = c.serve.library.work_albums().unwrap();
    assert_eq!(shown.iter().map(|a| a.genres.clone()).collect::<Vec<_>>(), [["Jazz"]], "which the library shows");
}

/// What the facts do read of it: a record whose new genre makes it a classical one is classical in the facts too.
#[test]
fn a_record_its_new_genre_makes_classical_is_so_in_the_facts() {
    let c = two_copies("facts-classical", true);
    let played = Stored { performed: true, tracks: vec![TrackWorks { recording: None, disc: 1, position: 1, works: vec!["work-1".into()] }], ..Stored::default() };
    let composer = [Person { mbid: "composer-1".into(), name: "A Composer".into(), sort_name: None }];
    let work = ("work-1".to_string(), "Sonata".to_string(), serde_json::to_string(&composer).unwrap(), None);
    c.serve.userdata.file().write_blocking(|tx| c.serve.userdata.set_mb_release(tx, "release-1", Some(&serde_json::to_string(&played).unwrap()), &[work], 1)).unwrap();
    let classical = |facts: &[Facts]| facts.iter().map(|f| f.release_types.iter().any(|t| &**t == CLASSICAL)).collect::<Vec<_>>();
    retagged(&c, "Jazz");
    assert_eq!(versions(&c).last().map(|f| classical(f)), Some(vec![false, false]));
    retagged(&c, "Classical");
    assert_eq!(versions(&c).last().map(|f| classical(f)), Some(vec![true, true]), "its works were read, and its genre is one of Classical's now");
    retagged(&c, "Jazz");
    assert_eq!(versions(&c).last().map(|f| classical(f)), Some(vec![false, false]), "and no longer");
}

/// The facts' job asks for room only where it builds them. Facts that stand it noted as read, but not before it had waited for the
/// whole of a build's room: up to 15 s, in five of the runs measured on 2026-12-25 and 26. What is built waits as before.
#[test]
fn facts_that_stand_wait_for_no_room() {
    let c = two_copies("facts-room", true);
    versions(&c);
    retagged(&c, "Jazz");
    let (cat, job, server) = (c.serve.catalogue(), Job::for_tests(), view(&c));
    let (server, now) = (Arc::downgrade(&server), cratarr_core::app::moment::now_secs() + 3600);
    // A minute of the job's work. What is to wait has it on a clock of its own, at once. What is to end has it in real time: the
    // whole-library turn is the process's, and while a test beside this one holds it a paused clock would jump the minute.
    let in_a_minute = |why, room: bool, waits: bool| {
        cratarr_core::memwatch::FULL.set(!room);
        let clock = tokio::runtime::Builder::new_current_thread().enable_all().start_paused(waits).build().unwrap();
        let build = super::facts_job::own_build();
        let ended = clock.block_on(async { tokio::time::timeout(std::time::Duration::from_secs(60), super::facts_job::built(cat, &server, &job, why, &build, || now)).await });
        cratarr_core::memwatch::FULL.set(false);
        ended.map(|done| done.unwrap()).is_ok()
    };
    let due = || {
        c.serve.refresh(Builder::Job(job)).unwrap();
        cat.facts_due(&server, now).unwrap()
    };
    let new_genre = due().expect("due for the files' new genre");
    assert!(!in_a_minute(new_genre, false, true), "a build waits while there is no room");
    assert!(in_a_minute(new_genre, true, false), "and is made once there is");
    let given_back = due().expect("due for the genres the library had of it");
    assert_eq!(given_back, cratarr_domain::facts_due::Why::Genres);
    let kept = cat.crate_facts_kept().unwrap();
    assert!(in_a_minute(given_back, false, false), "it waits for room, though there is nothing to build");
    assert!(Arc::ptr_eq(&cat.crate_facts_kept().unwrap(), &kept), "the facts as they stood");
    assert_eq!(due(), None, "and read with those genres");
}

/// What a service says of a record while the library is built for its genres is not taken for read with them: the facts are due for it
/// at its own time, and have it then.
#[test]
fn a_word_harvested_beside_a_new_genre_reaches_the_facts() {
    let c = two_copies("facts-harvested", true);
    let c = &c;
    versions(c);
    retagged(c, "Jazz");
    let (cat, job) = (c.serve.catalogue(), Job::for_tests());
    c.serve.refresh(Builder::Job(job)).unwrap();
    let why = cat.facts_due(&Arc::downgrade(&view(c)), cratarr_core::app::moment::now_secs() + 3600).unwrap().expect("due for the files' new genre");
    let jazz = cat.build_crate_facts(&Arc::downgrade(&view(c)), &job, why).unwrap();
    let heard = [cratarr_store::userdata::words::RawWord { word: "Shoegaze".into(), kind: "style".into(), weight: 1.0 }];
    c.serve.userdata.file().write_blocking(|tx| c.serve.userdata.set_words(tx, &format!("album:{}", c.album), "discogs", &heard, true, 1)).unwrap();
    // The library built for the genres those facts gave it.
    c.serve.refresh(Builder::Job(job)).unwrap();
    let now = cratarr_core::app::moment::now_secs();
    if let Some(why) = cat.facts_due(&Arc::downgrade(&view(c)), now).unwrap() {
        assert!(Arc::ptr_eq(&cat.build_crate_facts(&Arc::downgrade(&view(c)), &job, why).unwrap(), &jazz), "the genres alone, and they stand");
    }
    assert_eq!(cat.facts_due(&Arc::downgrade(&view(c)), now).unwrap(), None, "a service's word waits its time");
    let why = cat.facts_due(&Arc::downgrade(&view(c)), now + 3600).unwrap().expect("due for the word once that has passed");
    let facts = cat.build_crate_facts(&Arc::downgrade(&view(c)), &job, why).unwrap();
    assert!(facts.iter().all(|f| f.styles.iter().any(|s| &**s == "Shoegaze")), "{:?}", facts.iter().map(|f| &f.styles).collect::<Vec<_>>());
}
