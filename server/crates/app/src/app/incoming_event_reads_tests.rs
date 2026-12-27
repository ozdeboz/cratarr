//! SCENARIOS-RN2 RN2.2, events first, rounds as backfill: an arrival whose files name its MusicBrainz release begins its record's own
//! reads at once, one job a record (`references::event_reads`), every question on MusicBrainz' turn; the global rounds read the same
//! stores, so they skip what the event read within its freshness. Folder 0 is the Music library and folder 1 an Incoming one, as
//! `main` sets the kinds; each test's catalogue numbers its records above a floor of its own, so its records are its alone.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use crate::app::testing::{arrival, reads_job, release_id, release_json, served, settled};
use cratarr_discography::discography_data::{UserDataReleaseTypes, UserDataMusicBrainz, UserDataWorks};

const DAY: i64 = 86_400;

/// RN2.2 (red first): "Nightfall" arrives in Incoming, its files naming its MusicBrainz release. The record pass's arrivals
/// (`arrival_job::arrivals_found`) begin its own reads at once, one job keyed by the record: its release's facts and works (so its
/// composer, what confirms it classical, is kept within minutes of its arrival, not at the next global pass) and its group's types,
/// each asked of MusicBrainz once. The global rounds read the same stores: the works round's and the originals round's sets hold it,
/// so they skip it within its freshness; the next arrival pass begins nothing for it. Never a read twice within its freshness; never
/// a source switched off asked (Discogs is off here: nothing of it asked).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_arrival_reads_its_own_release_at_once() {
    use cratarr_core::{app::reach::stand_ins::Asked, app::reach::stand_ins::StandIns};
    let state = cratarr_records::app::references::TestState::set().await;
    let was = cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, false);
    let r = release_id(1);
    let answer = {
        let r = r.clone();
        move |a: &Asked| (a.source == "musicbrainz" && a.path == format!("/ws/2/release/{r}")).then(|| (200, release_json(&r)))
    };
    let stand_ins = StandIns::set(Arc::new(move |a: &Asked| answer(a).or(Some((404, String::new()))))).await;
    let served = served(71_000);
    let nightfall = arrival(&served, "Nightfall", 3, &r);
    cratarr_incoming::app::arrival_job::arrivals_found(&crate::app::app_served::record_reader(&served)).await;
    assert!(reads_job(nightfall).is_some(), "the arrival begins its record's own reads at once, as a job keyed by it");
    settled(nightfall).await;
    let asked: Vec<Asked> = stand_ins.asked().into_iter().filter(|a| a.source == "musicbrainz").collect();
    assert_eq!(asked.len(), 1, "its release asked once, its facts and its group's types from the one answer (O7): {asked:#?}; the job: {:?}", reads_job(nightfall));
    assert!(asked.iter().all(|a| a.path == format!("/ws/2/release/{r}")), "{asked:#?}");
    assert!(stand_ins.asked().iter().all(|a| a.source != "discogs"), "Discogs switched off: asked nothing");
    let ud = served.userdata.clone();
    assert!(ud.mb_release(&r).unwrap().is_some(), "its release's facts kept");
    let works = ud.mb_works().unwrap();
    let work = works.get(&format!("{r}-work")).expect("its work kept: what confirms it classical");
    assert!(work.1.contains("Ada Composer"), "with its composer: {work:?}");
    let now = cratarr_core::app::moment::now_secs();
    assert!(ud.mb_releases_asked(now - 180 * DAY, now - 30 * DAY).unwrap().contains(&r), "the works round skips it within its freshness");
    assert!(ud.release_types_asked("mb:", now - 90 * DAY).unwrap().contains(&r), "the originals round skips it within its freshness");
    let id = reads_job(nightfall).map(|t| t.id);
    cratarr_incoming::app::arrival_job::arrivals_found(&crate::app::app_served::record_reader(&served)).await;
    assert_eq!(reads_job(nightfall).map(|t| t.id), id, "the next arrival pass begins nothing: read within its freshness");
    assert_eq!(stand_ins.asked().iter().filter(|a| a.source == "musicbrainz").count(), 1, "nothing asked twice");
    cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, was);
}

/// RN2.2 (red first; kind 8, M3): Lidarr's "rename all" brings arrivals in one pass, several files each. The arrivals begin one job a
/// record, keyed by it, never one a file; a second pass while they run begins none. Every question goes through MusicBrainz' turn:
/// the asks come at its pace, never closer than the turn's own spacing (read from its policy), however many jobs wait on it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_burst_of_arrivals_is_one_job_a_record_at_the_turns_pace() {
    use cratarr_core::{app::reach::stand_ins::Asked, app::reach::stand_ins::StandIns};
    let state = cratarr_records::app::references::TestState::set().await;
    let was = cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, false);
    let times: Arc<Mutex<Vec<Instant>>> = Arc::default();
    let answer = {
        let times = times.clone();
        move |a: &Asked| {
            if a.source != "musicbrainz" {
                return Some((404, String::new()));
            }
            times.lock().unwrap().push(Instant::now());
            let id = a.path.trim_start_matches("/ws/2/release/").to_string();
            Some((200, release_json(&id)))
        }
    };
    let stand_ins = StandIns::set(Arc::new(answer)).await;
    let served = served(72_000);
    let records: Vec<i64> = (1..=5).map(|n| arrival(&served, &format!("Renamed {n}"), 4, &release_id(100 + n))).collect();
    cratarr_incoming::app::arrival_job::arrivals_found(&crate::app::app_served::record_reader(&served)).await;
    let jobs: Vec<Option<u64>> = records.iter().map(|r| reads_job(*r).map(|t| t.id)).collect();
    if !jobs.iter().all(Option::is_some) {
        let mut due = Vec::new();
        for r in &records {
            due.push(format!("{:?}", cratarr_records::app::references::reads_due(&served.library, &served.catalogue, &served.userdata, *r, cratarr_domain::event_reads::Event::Arrival).await));
        }
        panic!("each arrival's reads begun: {jobs:?}; what each would read now: {due:?}");
    }
    let mut ids: Vec<u64> = jobs.iter().flatten().copied().collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), records.len(), "one job a record, never one a file: {jobs:?}");
    cratarr_incoming::app::arrival_job::arrivals_found(&crate::app::app_served::record_reader(&served)).await;
    let again: Vec<Option<u64>> = records.iter().map(|r| reads_job(*r).map(|t| t.id)).collect();
    assert_eq!(again, jobs, "a second pass while they run begins none: each followed");
    for r in &records {
        settled(*r).await;
    }
    let asked = stand_ins.asked().into_iter().filter(|a| a.source == "musicbrainz").count();
    assert_eq!(asked, records.len(), "each record's release once, its group from the same answer (O7)");
    let mut at = times.lock().unwrap().clone();
    at.sort();
    let apart = cratarr_outside::app::turn::MUSICBRAINZ.apart;
    for w in at.windows(2) {
        assert!(w[1] - w[0] + Duration::from_millis(20) >= apart, "two asks {:?} apart, closer than the turn's {apart:?}", w[1] - w[0]);
    }
    cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::DISCOGS, was);
}
