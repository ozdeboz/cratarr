//! SCENARIOS-S2: no loop of background reads. On staging after 0.18's first start, every library build began an arrival job and a
//! record's own reads for every record held in Incoming (1,197); their writes built the library again, and the reads MusicBrainz
//! refused recorded nothing, so every round read them all again: 6,023 `record:reads` jobs and 173 matchings in ~25 minutes at 100%
//! CPU. Here MusicBrainz refuses with a 403 (out of reach: no turn held, so the tests run at its pace, 1.1 s an ask). Folder 1 is the
//! Incoming library; each test's catalogue numbers its records above a floor of its own.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;

use cratarr_core::{app::reach::stand_ins::Asked, app::reach::stand_ins::StandIns};
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_domain::ids::served as ids;
use crate::app::testing::served;
use cratarr_discography::discography_catalogue::CatalogueReferences;
use cratarr_base::app::base_data::BaseData;

const IN2: i64 = 1;

fn release_id(n: u32) -> String {
    format!("5d2e2b3c-0000-4000-8000-{n:012}")
}

/// A record `title` held in Incoming by one file; its files naming `release` where given (a sure reference: no arrival job, its
/// own reads due), else nothing sure (its arrival job due: MusicBrainz' search by its names).
fn arrival(served: &cratarr_served::serve::Serve, title: &str, release: Option<&str>) -> i64 {
    let cat = served.catalogue();
    let record = cat.record_for_tests(title, 0);
    let track = cat.track_for_tests(record, 1);
    cat.file_for_tests(cratarr_domain::ids::FolderKey::of_row(IN2), &format!("{title}/01 Part.flac"), track, 200_000, &[("title", "Part"), ("tracknumber", "1")]);
    if let Some(r) = release {
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &Ref::new("musicbrainz", "release", r), "files")).unwrap());
    }
    record
}

/// MusicBrainz refusing every ask (403: out of reach), Discogs answering nothing; every ask counted.
async fn refusing() -> StandIns {
    StandIns::set(Arc::new(|a: &Asked| Some(if a.source == "musicbrainz" { (403, String::new()) } else { (404, String::new()) }))).await
}

fn reads_job(record: i64) -> Option<cratarr_runner::Task> {
    cratarr_runner::runner().follow(cratarr_records::app::references::READS_KIND, &ids::record(record), "")
}

fn arrival_job(record: i64) -> Option<cratarr_runner::Task> {
    cratarr_runner::runner().follow(cratarr_incoming::app::arrival_job::KIND, &ids::record(record), "")
}

/// Until every job of these records has ended (two minutes at most).
async fn settled(records: &[i64]) {
    for _ in 0..1200 {
        let running = records.iter().any(|r| reads_job(*r).is_some_and(|t| t.finished.is_none()) || arrival_job(*r).is_some_and(|t| t.finished.is_none()));
        if !running {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the jobs of {records:?} never ended");
}

fn musicbrainz_asks(s: &StandIns) -> usize {
    s.asked().iter().filter(|a| a.source == "musicbrainz").count()
}

/// S2.1 (red first): records already seen as arrivals, their jobs run (refused); the library built again begins no arrival job and
/// no `record:reads` job for them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_build_with_no_new_arrival_begins_nothing() {
    let state = cratarr_records::app::references::TestState::set().await;
    let was = cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, false);
    let stand_ins = refusing().await;
    let served = served(81_000);
    let named = arrival(&served, "Unnamed Tapes", None);
    let held = arrival(&served, "Held Release", Some(&release_id(1)));
    let mut arrivals = cratarr_incoming::app::arrival_job::Arrivals::default();
    arrivals.found(&crate::app::app_served::record_reader(&served)).await;
    let first = (arrival_job(named).map(|t| t.id), reads_job(held).map(|t| t.id));
    assert!(first.0.is_some() && first.1.is_some(), "its first build begins the arrival's job and the reads: {first:?}");
    settled(&[named, held]).await;
    let asked = musicbrainz_asks(&stand_ins);
    arrivals.found(&crate::app::app_served::record_reader(&served)).await;
    settled(&[named, held]).await;
    assert_eq!((arrival_job(named).map(|t| t.id), reads_job(held).map(|t| t.id)), first, "built again: no job begun for records already seen");
    assert_eq!(musicbrainz_asks(&stand_ins), asked, "nothing asked again");
    cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, was);
}

/// S2.2 (red first): a record newly held begins its jobs once; the next build (nothing new) nothing more. A record that leaves
/// Incoming and comes back is an arrival again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_arrival_begins_its_jobs_once() {
    let state = cratarr_records::app::references::TestState::set().await;
    let was = cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, false);
    let _stand_ins = refusing().await;
    let served = served(82_000);
    let first = arrival(&served, "Already Here", Some(&release_id(2)));
    let mut arrivals = cratarr_incoming::app::arrival_job::Arrivals::default();
    arrivals.found(&crate::app::app_served::record_reader(&served)).await;
    settled(&[first]).await;
    let new = arrival(&served, "Newly Here", Some(&release_id(3)));
    arrivals.found(&crate::app::app_served::record_reader(&served)).await;
    let begun = reads_job(new).map(|t| t.id);
    assert!(begun.is_some(), "the new arrival's reads begun");
    settled(&[first, new]).await;
    arrivals.found(&crate::app::app_served::record_reader(&served)).await;
    settled(&[first, new]).await;
    assert_eq!(reads_job(new).map(|t| t.id), begun, "the next build, nothing new: nothing more");
    // What is an arrival, build by build: the first build all of them; then only those newly held; one gone and back is new again.
    let mut seen = cratarr_incoming::app::arrival_job::Arrivals::default();
    assert_eq!(seen.newly(vec![1, 2]), [1, 2], "the first build: every record held");
    assert_eq!(seen.newly(vec![1, 2]), Vec::<i64>::new(), "built again: none");
    assert_eq!(seen.newly(vec![1, 2, 3]), [3], "a record newly held");
    assert_eq!(seen.newly(vec![1, 3]), Vec::<i64>::new(), "one leaves: nothing begins");
    assert_eq!(seen.newly(vec![1, 2, 3]), [2], "it comes back: an arrival again");
    cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, was);
}

/// S2.3 (red first), the server: a record's reads refused by MusicBrainz keep their refusal, and the record's next event within the
/// backoff begins nothing and asks nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_record_is_not_read_again_at_once() {
    let state = cratarr_records::app::references::TestState::set().await;
    let was = cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, false);
    let stand_ins = refusing().await;
    let served = served(83_000);
    let r = release_id(4);
    let record = arrival(&served, "Refused Release", Some(&r));
    let first = cratarr_records::app::references::event_reads(&crate::app::app_served::record_reader(&served), record, cratarr_domain::event_reads::Event::Arrival).await.map(|t| t.id);
    assert!(first.is_some(), "its reads begun");
    settled(&[record]).await;
    let asked = musicbrainz_asks(&stand_ins);
    assert!(asked > 0, "MusicBrainz was asked, and refused");
    use cratarr_domain::event_reads::Read;
    for read in [Read::Facts(r.clone()), Read::Group(r.clone())] {
        let kept = served.userdata.refusal(&cratarr_records::app::references::refusal_key(record, &read)).unwrap();
        assert_eq!(kept.map(|(_, times)| times), Some(1), "{read:?}: its refusal kept, once");
    }
    for event in [cratarr_domain::event_reads::Event::Arrival, cratarr_domain::event_reads::Event::Open, cratarr_domain::event_reads::Event::Kept] {
        let again = cratarr_records::app::references::event_reads(&crate::app::app_served::record_reader(&served), record, event).await.map(|t| t.id);
        assert_eq!(again, None, "{event:?} within the backoff: nothing due, no job begun");
        assert_eq!(reads_job(record).map(|t| t.id), first, "{event:?}: its job is still the first");
    }
    settled(&[record]).await;
    assert_eq!(musicbrainz_asks(&stand_ins), asked, "nothing asked again within the backoff");
    cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, was);
}

/// S2.5 (red first): the stall's own shape at the tests' scale. Twelve records in Incoming, MusicBrainz refusing every ask, the
/// library built ten times, each round's jobs left to finish refused between builds (as on staging): one `record:reads` job per
/// record in all, where today each build begins them all again (about 120). Twelve, not 1,197: every ask waits MusicBrainz' turn
/// (1.1 s), so a round of 1,197 refused reads takes ~22 minutes, and while its jobs still run a build only follows them; the
/// backoff's cap is S2.3's domain table's.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_refusing_source_and_ten_builds_cost_one_round() {
    let state = cratarr_records::app::references::TestState::set().await;
    let was = cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, false);
    let _stand_ins = refusing().await;
    let served = served(85_000);
    let records: Vec<i64> = (1..=12).map(|n| arrival(&served, &format!("Stalled {n}"), Some(&release_id(100 + n)))).collect();
    let mut arrivals = cratarr_incoming::app::arrival_job::Arrivals::default();
    let mut jobs: HashMap<i64, BTreeSet<u64>> = HashMap::new();
    for _ in 0..10 {
        arrivals.found(&crate::app::app_served::record_reader(&served)).await;
        for r in &records {
            if let Some(t) = reads_job(*r) {
                jobs.entry(*r).or_default().insert(t.id);
            }
        }
        settled(&records).await;
    }
    let total: usize = jobs.values().map(BTreeSet::len).sum();
    assert_eq!(total, records.len(), "one record:reads job per record in all: {jobs:?}");
    assert!(records.iter().all(|r| arrival_job(*r).is_none()), "no arrival job: each record's files name its release");
    cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, was);
}

/// SCENARIOS-S4 S4.4 (red first): MusicBrainz held, seven records' reads begun: each job begun, at most `AT_ONCE` (4) reading, the
/// other three waiting for the other records' reads, saying so; let go, all seven end, each asked.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_a_few_records_read_at_once() {
    use cratarr_domain::event_reads::AT_ONCE;
    let state = cratarr_records::app::references::TestState::set().await;
    let was = cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, false);
    let stand_ins = refusing().await;
    stand_ins.hold("musicbrainz");
    let served = served(86_000);
    let records: Vec<i64> = (0..7).map(|n| arrival(&served, &format!("Queued Release {n}"), Some(&release_id(40 + n)))).collect();
    for r in &records {
        let begun = cratarr_records::app::references::event_reads(&crate::app::app_served::record_reader(&served), *r, cratarr_domain::event_reads::Event::Arrival).await;
        assert!(begun.is_some(), "{r}: its job begun at its event");
    }
    let waiting = || {
        records
            .iter()
            .filter(|r| {
                cratarr_runner::runner().running(cratarr_records::app::references::READS_KIND, &ids::record(**r)).and_then(|row| row.waits).is_some_and(|w| w.what == cratarr_records::app::references::WAITS_FOR_READS)
            })
            .count()
    };
    let mut seen = 0;
    for _ in 0..100 {
        seen = waiting();
        if seen == records.len() - AT_ONCE && musicbrainz_asks(&stand_ins) > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(seen, records.len() - AT_ONCE, "the ones past the first {AT_ONCE} wait for the other records' reads");
    let open = records.iter().filter(|r| reads_job(**r).is_some_and(|t| t.finished.is_none())).count();
    assert_eq!(open, records.len(), "every job still open: {AT_ONCE} reading, the rest waiting");
    stand_ins.let_go();
    settled(&records).await;
    assert!(musicbrainz_asks(&stand_ins) >= records.len(), "each record asked once let go");
    cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, was);
}
