//! SCENARIOS-RN2 RN2.2, events first, rounds as backfill: an arrival whose files name its MusicBrainz release begins its record's own
//! reads at once, one job a record (`references::event_reads`), every question on MusicBrainz' turn; the global rounds read the same
//! stores, so they skip what the event read within its freshness. Folder 0 is the Music library and folder 1 an Incoming one, as
//! `main` sets the kinds; each test's catalogue numbers its records above a floor of its own, so its records are its alone.

use std::sync::Arc;
use std::time::Duration;

use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_domain::ids::served as ids;
use super::testing::{record_filed, release_id, served_in, settled};
use cratarr_discography::serve::served_library::ServedLibrary;
use cratarr_discography::discography_catalogue::CatalogueReferences;

/// Cratarr's own library built from its catalogue, as a start's check builds it (`Library::change`, `settle_and_build`).
fn build(served: &cratarr_served::serve::Serve) {
    let rules = cratarr_store::catalogue::normalise::FolderRules::default();
    let (_, print) = served.library.change(served.catalogue(), &rules).unwrap();
    crate::app::app_catalogue::record_glue::settle_and_build(&served.library, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()), served.catalogue(), &rules, &print).unwrap();
}

/// A record had in the Music library: `files` files naming release `release` by their tags (the library's release, as MusicBrainz'
/// rounds read it), the library built.
fn had(served: &cratarr_served::serve::Serve, title: &str, files: u32, release: &str) -> i64 {
    let tags = [("album", title), ("albumartist", "Glass Harbour"), ("artist", "Glass Harbour"), ("musicbrainz_albumid", release)];
    let record = record_filed(served, title, files, 0, release, &tags);
    build(served);
    record
}

/// SCENARIOS-RN2 RN2.3 (red first; CHECK-RN2 M5): a record's entity carries its pending reads, its own. "Nightfall", had, its release
/// never read, is in MusicBrainz' works round's set and its types round's, not yet reached: its works and its types are due at the
/// round's next time, the runner's (three hours on). "Daybreak", not had, its release only matched, is in no round's set: nothing,
/// though an event would read it. Background reading paused: due with no time. Its own reads begun by an open, waiting on MusicBrainz'
/// turn while it holds: its own job's state, paused for MusicBrainz until the hold's end, and Activity says the same. Never a time the
/// runner or the store does not hold, a time for a record the round would skip, or a read of them changing what waits (nothing begun,
/// nothing asked).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_records_pending_reads_are_its_own() {
    use cratarr_domain::event_reads::Event;
    use cratarr_records::{
        app::references::pending_reads, app::references::pending_reads_on, app::references::reads_due,
        app::references::READS_KIND,
    };
    use cratarr_store::{
        app::switches::BACKGROUND, app::switches::background_paused, app::switches::DISCOGS, app::switches::set_for_tests,
    };
    use cratarr_core::{app::reach::stand_ins::Asked, app::reach::stand_ins::StandIns};
    use cratarr_domain::waits::{PendingHow, PendingOf, PendingRead};
    let state = cratarr_records::app::references::TestState::set().await;
    let was = set_for_tests(state.held(), DISCOGS, false);
    // MusicBrainz's own not-found, as recorded (the stand-in had sent an empty 404).
    let stand_ins = StandIns::set(Arc::new(|q: &Asked| Some(if q.source == "musicbrainz" { cratarr_core::app::recorded::nothing(q) } else { (404, String::new()) }))).await;
    // Its Music library (folder 0) and Incoming (folder 1) known, so "Nightfall" is had once the library is built.
    let served = served_in(73_000, vec!["/music".into(), "/incoming".into()]);
    let nightfall = had(&served, "Nightfall", 3, &release_id(201));
    assert!(served.library.album_names(&ids::record(nightfall)).unwrap().and_then(|(release, _, _)| release).is_some(), "Nightfall had, its release by its files");
    let daybreak = {
        let cat = served.catalogue();
        let record = cat.record_for_tests("Daybreak", 0);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &Ref::new("musicbrainz", "release", &release_id(202)), "match")).unwrap());
        record
    };
    // A runner of the test's own, MusicBrainz' round on it as `originals::start` begins it, its next round three hours on.
    let runner: &'static cratarr_runner::Runner = Box::leak(Box::new(cratarr_runner::Runner::new()));
    let when = cratarr_runner::When::every(Duration::from_secs(3600)).first(Duration::from_secs(3 * 3600)).paused(background_paused).background().asks_again();
    runner.every_with(cratarr_records::app::originals::KIND, when, || async { None::<(String, ())> }, |(), _| async { Ok(()) }).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let next = runner.schedule_now(cratarr_records::app::originals::KIND).map(|s| s.next);
    let mb = || Some("MusicBrainz".to_string());
    let due = |read| PendingRead { read, how: PendingHow::Due, source: mb(), at: next };
    let rows = runner.rows();
    let pending = pending_reads_on(runner, &crate::app::app_served::record_reader(&served), nightfall).await.unwrap();
    assert_eq!(pending, [due(PendingOf::Works), due(PendingOf::Types)], "in its rounds' sets, not reached: due at the round's next time, the runner's");
    assert!(next.is_some_and(|n| n > cratarr_core::app::moment::now_secs() + 3 * 3600 - 60), "three hours on: {next:?}");
    assert!(!reads_due(&served.library, &served.catalogue, &served.userdata, daybreak, Event::Open).await.unwrap().is_empty(), "an event would read Daybreak's release");
    let skipped = pending_reads_on(runner, &crate::app::app_served::record_reader(&served), daybreak).await.unwrap();
    assert!(skipped.is_empty(), "never a time for a record the round would skip: {skipped:?}");
    assert_eq!(runner.rows(), rows, "a read of them changes nothing that waits");
    assert!(runner.running(READS_KIND, &ids::record(nightfall)).is_none() && cratarr_runner::runner().running(READS_KIND, &ids::record(nightfall)).is_none(), "nothing begun");
    assert_eq!(stand_ins.count("musicbrainz"), 0, "nothing asked");
    set_for_tests(state.held(), BACKGROUND, false);
    let off = |read| PendingRead { read, how: PendingHow::BackgroundOff, source: mb(), at: None };
    let paused_reads = pending_reads_on(runner, &crate::app::app_served::record_reader(&served), nightfall).await.unwrap();
    set_for_tests(state.held(), BACKGROUND, true);
    assert_eq!(paused_reads, [off(PendingOf::Works), off(PendingOf::Types)], "background reading paused: no time");
    // Its own reads, begun by an open, on MusicBrainz' turn while it holds.
    // Its server's turn (the seam: each server's outside services hold their own).
    let shared = served.outside.clone();
    let turn = shared.turn(cratarr_outside::app::outside::Source::MusicBrainz);
    let held = turn.as_held();
    turn.hold_for(Duration::from_secs(3));
    let until = turn.paused_until();
    assert!(cratarr_records::app::references::event_reads(&crate::app::app_served::record_reader(&served), nightfall, Event::Open).await.is_some(), "its own reads begun");
    let key = ids::record(nightfall);
    let mut row = None;
    for _ in 0..200 {
        row = cratarr_runner::runner().running(READS_KIND, &key).filter(|r| r.waits.is_some());
        if row.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let own = pending_reads(&crate::app::app_served::record_reader(&served), nightfall).await.unwrap();
    assert_eq!(own, [PendingRead { read: PendingOf::Own, how: PendingHow::Paused, source: mb(), at: until }], "its own job's state: paused for MusicBrainz until its turn's hold ends; its row: {row:?}");
    let row = row.expect("its job's row");
    assert_eq!(row.words(&|_| "14:05".to_string()), "Reading the record's sources · Paused for MusicBrainz until 14:05", "Activity says the same");
    settled(nightfall).await;
    turn.put_back(held);
    set_for_tests(state.held(), DISCOGS, was);
}
