//! Bulk intake of missing tracks (0.13, the owner, 2026-10-31: "Bulk search, you approve"; decision 0080's amendment):
//! the albums named have each missing track searched in turn, the best file preselected; the administrator approves
//! many at once in one list; each approved file is fetched, gated and added in turn. A queue over single-track intake
//! (`track_fetch`): the same search, the same gate (decoded whole, the recording's length, AcoustID), the same Add to
//! album and Undo. Nothing goes in without a tick, so March 2026's unattended batches cannot happen again; one slskd
//! search at a time, paced.
//!
//! From 0.15 (the plans' lessons from SoulSync and DroppedNeedle) the queue is kept on disk (`track-intake.json` in the
//! data folder; a search or fetch a restart cut short starts again); a track not found is searched again on the
//! Soulseek ladder's waits (`soulseek::wait_after`: never given up; Search now overrides); a user who refuses, errs or
//! keeps it queued too long is remembered for the track, and its next candidate fetched by the same tick; a file that
//! fails the gate is set aside with why (`track-intake-set-aside` in the data folder), and the next candidate tried.
//!
//! From 0.17 (TN, the owner's OQ-T4 (a)) a track whose source could not answer for it (slskd or AcoustID away, or asking to be
//! left alone until a deadline) holds at its step, under its tick, until then, and says why: no try counted, no user failed,
//! nothing set aside, no other candidate fetched. The time it waits for is its `due`, kept with the queue, so a restart asks
//! nothing early.
//!
//! From 0.18 (RN's DI01, DI05) the queue is kept on rows in the journal's file (`bulk` items, each with its steps: search, fetch,
//! check), each item's row written as it changes (never the whole queue, never a percent), its next time and its tries in its
//! step's columns alone (R5). A restart keeps candidates and ticks, follows a fetch under way again by its batch, and sends back
//! only a search cut off. A passed file's Add and its row's Added are one write, the commit that closes its run (R2); the run is kept
//! before the file changes, and the item's next Add takes up a run a stop left (DS5).

#[cfg(any(test, feature = "test-utils"))]
use std::sync::Mutex;
#[cfg(test)]
use std::time::Duration;

#[cfg(any(test, feature = "test-utils"))]
use anyhow::Result;
#[cfg(test)]
use cratarr_requests::app::soulseek::SLSKD_AGAIN;
#[cfg(test)]
use cratarr_domain::failures::Failure;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_store::journal::Journal;

/// Test support, for the tests here and those moved up to the crates above (test-utils).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    // Shared with the tests of the crates above: idle where no test calls it.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]
    use super::*;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use anyhow::Context as _;
    use cratarr_records::app::track_fetch_records::ReleaseTrack;
    use cratarr_outside::{app::turn::ACOUSTID, app::turn::Turn};
    pub use crate::{
        app::track_intake_base::testing::Clock, app::track_intake_base::testing::FakeAcoustid,
        app::track_intake_base::testing::FakeSlskd, app::track_intake_base::testing::slskd_at,
        app::track_intake_base::testing::T0, app::track_intake_base::testing::tone,
    };
    use cratarr_requests::app::track_intake::AlbumRef;
    use cratarr_requests::app::track_intake::BulkQueue;
    use cratarr_requests::app::track_intake::Intake;
    use cratarr_requests::app::track_intake::Item;
    use cratarr_requests::app::track_intake::KIND;
    use cratarr_requests::app::track_intake::Next;
    use cratarr_requests::app::track_intake::State;
    use cratarr_requests::app::track_intake::fetch_with;
    use cratarr_requests::app::track_intake::testing::item;
    use cratarr_requests::app::track_intake::journal;
    use cratarr_requests::app::track_intake::next_of;
    use cratarr_requests::app::track_intake::rows_of;
    use cratarr_requests::app::track_intake::search_with;
    use cratarr_requests::app::track_intake::seq_of;
    use cratarr_requests::app::track_intake::view;

    /// A server started on `dir`, of the test's own: its journal's file `journal.sqlite` there; its bulk queue, read anew from its rows.
    pub fn start_in(dir: &Path) -> Arc<BulkQueue> {
        start_in_on(dir, None)
    }

    /// `start_in`, its App on `clock` where given (PRF-1).
    pub fn start_in_on(dir: &Path, clock: Option<cratarr_core::run::clock::Clock>) -> Arc<BulkQueue> {
        let outside = clock.map_or_else(cratarr_outside::app::outside::Outside::new, cratarr_outside::app::outside::Outside::for_tests_on);
        let journal = Arc::new(Journal::open(Some(&dir.join("journal.sqlite"))).unwrap());
        let made = cratarr_served::serve::testing::made(None, Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap()));
        let served = cratarr_served::serve::Serve::open_made(None, &|_| None, cratarr_served::serve::Made { outside, journal, ..made }).unwrap();
        let soulseek = cratarr_requests::app::soulseek::Soulseek::of(&crate::app::app_base::own_stores(&served), &served.outside, &served.journal, &served.data_dir, &crate::app::discography_db::testing::of(&served), cratarr_requests::app::soulseek_list::SoulseekList::of(&served.outside, &served.data_dir));
        Arc::new(BulkQueue::of(Arc::new(soulseek)))
    }

    /// The test done: its folder gone.
    pub fn done(dir: &Path) {
        std::fs::remove_dir_all(dir).ok();
    }

    /// "Tide Tables"' tracks by Glass Harbour, each ten seconds long.
    pub fn tide_tables() -> Vec<ReleaseTrack> {
        [(1, "Slack Water", "rec-slack"), (2, "Neap", "rec-neap"), (3, "Spring Tide", "rec-spring")]
            .into_iter()
            .map(|(n, title, recording)| cratarr_requests::app::track_fetch::track_for(1, n, title, "Glass Harbour", Some(10_000), recording))
            .collect()
    }

    /// One of "Tide Tables"' tracks queued.
    pub fn waiting(id: &str, t: &ReleaseTrack) -> Item {
        Item {
            album: AlbumRef { source: "cratarr".into(), id: "al-tide".into(), title: "Tide Tables".into(), artist: "Glass Harbour".into() },
            disc: t.disc,
            position: t.position,
            title: t.title.clone(),
            recording: t.recording.clone(),
            ..item(id, State::Queued)
        }
    }

    /// Single-track intake as the server runs it, through the fakes: "Tide Tables" as its release, slskd answered within the test,
    /// AcoustID asked in a turn of its own, slskd's folder and staging in the test's folder. Each search started is noted (its
    /// release read), and each file set aside or added (none is written into a library).
    pub struct Through {
        /// The queue it works for (its Soulseek handle: the searches and fetches it starts are that handle's).
        pub bulk: Arc<BulkQueue>,
        pub slskd: cratarr_fetchers::slskd::Slskd,
        pub folder: PathBuf,
        pub staging: PathBuf,
        pub acoustid: Arc<Turn>,
        pub heard: Arc<crate::app::track_intake_base::testing::FakeAcoustid>,
        pub started: Mutex<Vec<(String, i64)>>,
        pub set_aside: Mutex<Vec<String>>,
        pub added: Mutex<Vec<String>>,
        /// Whose each add was (A4).
        pub added_by: Mutex<Vec<Option<String>>>,
    }

    impl Through {
        pub fn new(bulk: &Arc<BulkQueue>, dir: &Path, slskd: cratarr_fetchers::slskd::Slskd, heard: &Arc<crate::app::track_intake_base::testing::FakeAcoustid>) -> Self {
            Through {
                bulk: bulk.clone(),
                slskd,
                folder: dir.join("slskd"),
                staging: dir.join("staging"),
                // Its App's clock where it was given one (PRF-1).
                acoustid: Arc::new(bulk.soulseek().outside().clock().map_or_else(|| Turn::new(ACOUSTID), |c| Turn::with_clock(ACOUSTID, c))),
                heard: heard.clone(),
                started: Mutex::default(),
                set_aside: Mutex::default(),
                added: Mutex::default(),
                added_by: Mutex::default(),
            }
        }

        /// The gate as the server's, AcoustID asked through its fake.
        fn gate(&self) -> impl FnOnce(PathBuf, ReleaseTrack) -> std::pin::Pin<Box<dyn Future<Output = Result<f32>> + Send>> + Send + 'static {
            let (turn, heard) = (self.acoustid.clone(), self.heard.clone());
            move |file, track| {
                Box::pin(async move {
                    let (asks, heard_too) = (turn.clone(), heard.clone());
                    let lookup = |print: cratarr_outside::acoustid::Print| async move { cratarr_outside::acoustid::lookup_in(&turn, |form| heard.answer(form), "key", &print, &cratarr_outside::app::outside::By::for_tests()).await };
                    // A requested recording's fingerprints asked of the same fake, in the same turn (SKR1.5).
                    let ask = |recording: String| async move { cratarr_outside::acoustid::prints_in(&asks, |form| heard_too.answer(form), "key", &recording, &cratarr_outside::app::outside::By::for_tests()).await };
                    cratarr_requests::app::track_fetch::gate_with(&file, &track, lookup, ask).await
                })
            }
        }
    }

    impl Intake for Through {
        fn search(&self, album: String, recording: String) -> impl Future<Output = Result<String>> + Send {
            self.started.lock().unwrap().push((recording.clone(), self.bulk.soulseek().now()));
            let (track, slskd, sk) = (tide_tables().into_iter().find(|t| t.recording == recording), self.slskd.clone(), self.bulk.soulseek().clone());
            async move { Ok(cratarr_requests::app::track_fetch::search_through(&sk, &album, track.context("That recording is not on the album's release")?, slskd, &cratarr_domain::serve::who::Acting::Cratarr)) }
        }

        fn search_for(&self, wanted: cratarr_requests::app::track_fetch::Wanted) -> impl Future<Output = Result<String>> + Send {
            self.started.lock().unwrap().push((wanted.track.recording.clone(), self.bulk.soulseek().now()));
            let (slskd, sk) = (self.slskd.clone(), self.bulk.soulseek().clone());
            async move { Ok(cratarr_requests::app::track_fetch::search_through(&sk, &wanted.album, wanted.track, slskd, &cratarr_domain::serve::who::Acting::Cratarr)) }
        }

        fn fetch(&self, search: String, candidate: usize) -> impl Future<Output = Result<String>> + Send {
            let (slskd, folder, staging, gate, sk) = (self.slskd.clone(), self.folder.clone(), self.staging.clone(), self.gate(), self.bulk.soulseek().clone());
            async move { cratarr_requests::app::track_fetch::fetch_through(&sk, &search, candidate, slskd, folder, staging, gate, &cratarr_domain::serve::who::Acting::Cratarr).await }
        }

        fn check_again(&self, fetch: &str) -> bool {
            cratarr_requests::app::track_fetch::check_again_with(self.bulk.soulseek(), fetch, self.gate())
        }

        fn set_aside(&self, fetch: &str, why: &str) -> Option<String> {
            self.set_aside.lock().unwrap().push(format!("{fetch}: {why}"));
            None
        }

        fn add(&self, fetch: String, also: cratarr_store::intake::Also, asked_by: Option<String>) -> impl Future<Output = Result<Option<String>>> + Send {
            self.added.lock().unwrap().push(fetch);
            self.added_by.lock().unwrap().push(asked_by);
            // Its Added written in the stand-in run's own transaction, as the server's add writes it (R2).
            let kept = match journal(&self.bulk) {
                Some(j) => j.write_blocking(|tx| also(&j, tx, "added-run")),
                None => Ok(()),
            };
            std::future::ready(kept.map(|()| Some("added-run".to_string())))
        }
    }

    /// Tests elsewhere (TN.5): the bulk queue started on `dir` (`start_in`) with these items on its rows, nothing run.
    pub fn start_with(dir: &Path, items: Vec<Item>) -> Arc<BulkQueue> {
        let next = items.len() as u64;
        start_with_next(dir, items, next)
    }

    /// `start_with`, its next id as given.
    pub fn start_with_next(dir: &Path, items: Vec<Item>, next: u64) -> Arc<BulkQueue> {
        start_with_next_on(dir, items, next, None)
    }

    /// `start_with`, its App on `clock` (PRF-1).
    pub fn start_with_on(dir: &Path, items: Vec<Item>, clock: cratarr_core::run::clock::Clock) -> Arc<BulkQueue> {
        let next = items.len() as u64;
        start_with_next_on(dir, items, next, Some(clock))
    }

    pub fn start_with_next_on(dir: &Path, items: Vec<Item>, next: u64, clock: Option<cratarr_core::run::clock::Clock>) -> Arc<BulkQueue> {
        let j = Journal::open(Some(&dir.join("journal.sqlite"))).unwrap();
        let rows: Vec<_> = items.iter().map(|i| rows_of(i, seq_of(&i.id))).collect();
        j.write_blocking(|tx| j.keep_items(tx, KIND, Some(next), &rows, &[])).unwrap();
        drop(j);
        start_in_on(dir, clock)
    }

    /// Tests elsewhere (TN.5): the bulk worker's next step at `now`, taken as its loop takes it, through `intake`: the item it took.
    pub async fn worked(bulk: &BulkQueue, intake: &Through, now: i64) -> Option<String> {
        match next_of(&view(bulk).items, now)? {
            Next::Search(id) => {
                search_with(bulk, &id, intake).await;
                Some(id)
            }
            Next::Fetch(id) => {
                fetch_with(bulk, &id, intake).await;
                Some(id)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use cratarr_domain::ids::AccountId;
    use super::*;

    // ---- TN: a track held for its source (the owner's OQ-T4 (a)), through slskd and AcoustID fakes on tokio's paused clock

    use std::collections::{HashMap, VecDeque};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use serde_json::{Value, json};

    use super::testing::*;
    use cratarr_requests::app::track_intake::BulkQueue;
    use cratarr_requests::app::track_intake::Item;
    use cratarr_requests::app::track_intake::KIND;
    use cratarr_requests::app::track_intake::Next;
    use cratarr_requests::app::track_intake::Queue;
    use cratarr_requests::app::track_intake::State;
    use cratarr_requests::app::track_intake::activity;
    use cratarr_requests::app::track_intake::added_also;
    use cratarr_requests::app::track_intake::testing::candidate;
    use cratarr_requests::app::track_intake::class_word;
    use cratarr_requests::app::track_intake::drop_item;
    use cratarr_requests::app::track_intake::fetch_with;
    use cratarr_requests::app::track_intake::item_of;
    use cratarr_requests::app::track_intake::journal;
    use cratarr_requests::app::track_intake::next_of;
    use cratarr_requests::app::track_intake::now;
    use cratarr_requests::app::track_intake::on_hold;
    use cratarr_requests::app::track_intake::queue;
    use cratarr_requests::app::track_intake::search_with;
    use cratarr_requests::app::track_intake::tick;
    use cratarr_requests::app::track_intake::view;
    use cratarr_requests::app::track_intake::wake_in;
    use cratarr_requests::app::track_intake::with_item;
    use cratarr_requests::app::track_intake::written;

    /// A folder of the test's own, empty.
    fn fresh(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cratarr-intake-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The journal the queue is kept in.
    pub(crate) fn kept_in(bulk: &BulkQueue) -> Arc<Journal> {
        journal(bulk).expect("started")
    }

    /// The server stopped: the queue's memory gone, its store left on disk.
    pub(crate) fn stop(bulk: &BulkQueue) {
        *bulk.queue.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// G2.3 (the bulk queue holds Soulseek's handle; its journal is its server's: no locator). (e) Two servers in one process, each
    /// with its journal; the thread keeps B's (`start_in`). A bulk item queued through A's handle is recorded in A's journal, never
    /// in B's. RED before: the queue kept its rows in the thread's journal (the process's otherwise).
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn g23_the_bulk_queue_records_in_its_servers_journal() {
        let _one = cratarr_store::app::switches::TEST_STATE.write().await;
        let (da, db) = (fresh("g23-a"), fresh("g23-b"));
        let journal = Arc::new(Journal::open(Some(&da.join("journal.sqlite"))).unwrap());
        let a = cratarr_served::serve::Serve::open_made(None, &|_| None, cratarr_served::serve::Made { journal, ..cratarr_served::serve::testing::made(None, Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap())) }).unwrap();
        let _b = start_in(&db);
        let bulk = BulkQueue::of(Arc::new(cratarr_requests::app::soulseek::Soulseek::of(&crate::app::app_base::own_stores(&a), &a.outside, &a.journal, &a.data_dir, &crate::app::discography_db::testing::of(&a), cratarr_requests::app::soulseek_list::SoulseekList::of(&a.outside, &a.data_dir))));
        bulk.queue(|q| {
            q.next = 1;
            q.items.push(waiting("ti-1", &tide_tables()[0]));
        });
        let (in_a, in_b) = (stored(&da), stored(&db));
        done(&db);
        std::fs::remove_dir_all(&da).ok();
        assert!(in_a.contains_key("ti-1"), "(e) recorded in A's journal: {:?}", in_a.keys());
        assert!(!in_b.contains_key("ti-1"), "(e) never in B's: {:?}", in_b.keys());
    }

    /// The queue as its rows hold it (read through a connection of its own), its items by id.
    pub(crate) fn stored(dir: &Path) -> HashMap<String, Item> {
        let j = Journal::open(Some(&dir.join("journal.sqlite"))).unwrap();
        j.intake(KIND).unwrap().1.iter().map(|(r, s)| item_of(r, s).unwrap()).map(|i| (i.id.clone(), i)).collect()
    }

    /// A Soulseek user's answer: their copy of a track of "Tide Tables", ten seconds long, a slot free or not.
    fn offers(user: &str, n: u32, title: &str, free: bool) -> Value {
        let file = json!({ "filename": format!("Glass Harbour\\Tide Tables\\0{n} {title}.flac"), "size": 1000, "extension": "flac", "length": 10 });
        json!({ "username": user, "files": [file], "hasFreeUploadSlot": free, "queueLength": 0, "uploadSpeed": 100 })
    }

    /// TN.7's never, in the store as written: no track Failed or Refused, no user held to one, nothing set aside.
    fn nothing_failed(items: &HashMap<String, Item>, intake: &Through) {
        for i in items.values() {
            assert!(!matches!(i.state, State::Failed | State::Refused), "{}: {:?}, {:?}", i.id, i.state, i.why);
            assert!(i.failed.is_empty() && i.set_aside.is_empty(), "{}: no user held to it, nothing set aside", i.id);
        }
        assert!(intake.set_aside.lock().unwrap().is_empty(), "nothing set aside");
    }

    /// TN.7 (the owner's OQ-T4 (a); TN.13's "the bulk queue counts no try"): `track-intake.json` with ti-1 approved (candidate 0,
    /// peer-a's), ti-2 queued (searched twice before, found nothing), ti-3 approved and fetched to its check. slskd answers ti-1's
    /// enqueue 503 (away), AcoustID ti-3's lookup code 14, slskd ti-2's search 503 (away: a 429 is 0.17's round 1.3's, asked again in
    /// slskd's lane, never a hold). Then, on disk: ti-1 stays Approved with candidate 0, held `SLSKD_AGAIN` (300 s) from its 503 and
    /// fetched under its tick at its time, from peer-a again; ti-2 waits Queued 300 s from its 503, its misses as they were, then is
    /// searched; ti-3
    /// waits at its check with its staged file until AcoustID's deadline, then is gated on that file, nothing fetched again; each
    /// says why. Never Failed or Refused, a user in
    /// `failed`, a file set aside, the next candidate (peer-b's) fetched, a question to a source before its deadline.
    #[tokio::test(start_paused = true)]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn slskd_away_holds_the_track_and_fails_nothing() {
        // Its App on a clock of its own (PRF-1): no pin, the switches' state read beside the other readers.
        let _one = cratarr_store::app::switches::TEST_STATE.read().await;
        let clock = Clock::given_at_t0();
        let d = fresh("held");
        let tracks = tide_tables();
        let slskd = Arc::new(FakeSlskd {
            clock: Some(clock.given()),
            // ti-1's and ti-3's searches found; ti-2's met by slskd not up (503); found after it.
            searches: Mutex::new(VecDeque::from([(200, None), (200, None), (503, None)])),
            // ti-1's enqueue met by slskd not up (503); ti-3's taken; ti-1's taken at its time.
            batches: Mutex::new(VecDeque::from([503, 201])),
            found: HashMap::from([
                ("Glass Harbour Slack Water", json!([offers("peer-a", 1, "Slack Water", true), offers("peer-b", 1, "Slack Water", false)])),
                ("Glass Harbour Neap", json!([offers("peer-a", 2, "Neap", true)])),
                ("Glass Harbour Spring Tide", json!([offers("peer-b", 3, "Spring Tide", true)])),
            ]),
            folder: d.join("slskd"),
            file: tone(&d),
            ..Default::default()
        });
        let heard = Arc::new(FakeAcoustid { limits: Mutex::new(VecDeque::from([true])), clock: Some(clock.given()), ..Default::default() });
        let (slack_a, spring_b) = ("Glass Harbour\\Tide Tables\\01 Slack Water.flac".to_string(), "Glass Harbour\\Tide Tables\\03 Spring Tide.flac".to_string());

        // Given: ti-1 and ti-3 found and ticked (ti-1 its candidate 0, peer-a's, before peer-b's), ti-2 queued with two misses.
        let bulk = &start_with_on(&d, vec![waiting("ti-1", &tracks[0]), Item { misses: 2, ..waiting("ti-2", &tracks[1]) }, waiting("ti-3", &tracks[2])], clock.given());
        let intake = Through::new(bulk, &d, slskd_at("http://192.168.1.20:5031", &slskd), &heard);
        search_with(bulk, "ti-1", &intake).await;
        search_with(bulk, "ti-3", &intake).await;
        queue(bulk, |q| tick(q, &[("ti-1".into(), Some(0)), ("ti-3".into(), None)]));
        let ticked = view(bulk).items;
        let users = |i: &Item| i.candidates.iter().map(|c| c.user.clone()).collect::<Vec<_>>();
        assert_eq!((ticked[0].state, ticked[0].chosen, users(&ticked[0])), (State::Approved, Some(0), vec!["peer-a".to_string(), "peer-b".into()]));
        assert_eq!((ticked[2].state, ticked[2].chosen), (State::Approved, Some(0)));

        // When: slskd answers ti-1's enqueue 503, AcoustID ti-3's lookup code 14, slskd ti-2's search 503.
        fetch_with(bulk, "ti-1", &intake).await;
        fetch_with(bulk, "ti-3", &intake).await;
        search_with(bulk, "ti-2", &intake).await;

        // Then, in the store: each held at its step until its source's time, saying why, counted from its source's answer (the
        // searches took their time on the clock first): ti-1's from its enqueue's 503, ti-2's from its search's as the queue read it,
        // at its next look (a second at most), ti-3's from AcoustID's 429.
        let asked = slskd.asked.lock().unwrap().clone();
        let enqueued = asked.iter().find(|(m, p, ..)| m == "POST" && p.ends_with("/batches")).map(|(_, _, at, _)| *at).unwrap();
        let searched = asked.iter().find(|(m, p, _, b)| m == "POST" && p.ends_with("/searches") && b["searchText"] == "Glass Harbour Neap").map(|(_, _, at, _)| *at).unwrap();
        let limited = heard.asked.lock().unwrap()[0].0;
        let held = stored(&d);
        let (ti1, ti2, ti3) = (&held["ti-1"], &held["ti-2"], &held["ti-3"]);
        let (due_1, due_2, due_3) = (ti1.due, ti2.due, ti3.due);
        assert_eq!((ti1.state, ti1.chosen, due_1), (State::Approved, Some(0), enqueued + 300), "ti-1 at its tick, the same candidate");
        assert!(ti1.why.as_deref().is_some_and(|w| w == "Soulseek would not fetch it: it is busy"), "{:?}", ti1.why);
        assert_eq!((ti2.state, ti2.misses), (State::Queued, 2), "ti-2: no try counted");
        assert!((300..=301).contains(&(due_2 - searched)), "ti-2 held {} s after its 503", due_2 - searched);
        assert!(ti2.why.as_deref().is_some_and(|w| w == "Soulseek would not search: it is busy"), "{:?}", ti2.why);
        assert_eq!((ti3.state, due_3, ti3.why.as_deref()), (State::Checking, limited + 60, Some("AcoustID asked Cratarr to wait")), "ti-3 at its check");
        let fid = queue(bulk, |q| q.items[2].fetch.clone()).expect("ti-3's fetch kept");
        assert!(cratarr_requests::app::track_fetch::staged(bulk.soulseek(), &fid) && d.join("staging").join(&fid).join("03 Spring Tide.flac").exists(), "ti-3's staged file kept");
        nothing_failed(&held, &intake);
        let items = view(bulk).items;
        assert_eq!((next_of(&items, limited), next_of(&items, due_3 - 1)), (None, None), "nothing taken up before its time");
        assert_eq!(wake_in(&items, limited), Some(Duration::from_secs(60)), "the worker waits on for them");
        assert_eq!(slskd.batches_asked(), [("peer-a".to_string(), slack_a.clone()), ("peer-b".into(), spring_b)]);
        assert_eq!(heard.asked.lock().unwrap().len(), 1);

        // AcoustID's deadline: ti-3 gated on the file it staged, nothing fetched again, and added.
        clock.to(due_3 - T0).await;
        assert_eq!(next_of(&view(bulk).items, due_3), Some(Next::Fetch("ti-3".into())));
        fetch_with(bulk, "ti-3", &intake).await;
        assert_eq!((stored(&d)["ti-3"].state, stored(&d)["ti-3"].undo.as_deref()), (State::Added, Some("added-run")));
        assert_eq!(*intake.added.lock().unwrap(), [fid], "the file staged before it held, checked again");
        assert_eq!(slskd.batches_asked().len(), 2, "nothing fetched again");
        // Asked again once, not before its deadline: the check's own work (reading the staged file) runs the clock on a little first.
        let again = heard.asked.lock().unwrap().iter().map(|(at, _)| *at).collect::<Vec<_>>();
        assert!(again.len() == 2 && again[0] == limited && again[1] >= due_3, "AcoustID asked again at its deadline: {again:?}");

        // slskd's time: ti-1 fetched under its tick, the same candidate (peer-a's), never the next (peer-b's); then ti-2 searched;
        // neither before.
        let due = due_1.max(due_2);
        clock.to(due_1.min(due_2) - 1 - T0).await;
        assert_eq!(next_of(&view(bulk).items, due_1.min(due_2) - 1), None, "neither before slskd's time");
        clock.to(due - T0).await;
        assert_eq!(next_of(&view(bulk).items, due), Some(Next::Fetch("ti-1".into())));
        fetch_with(bulk, "ti-1", &intake).await;
        assert_eq!(next_of(&view(bulk).items, clock.given().now_secs()), Some(Next::Search("ti-2".into())));
        search_with(bulk, "ti-2", &intake).await;
        assert_eq!(stored(&d)["ti-2"].state, State::Found);
        let neap: Vec<i64> = slskd.searches_asked().into_iter().filter(|(w, _)| w == "Glass Harbour Neap").map(|(_, at)| at).collect();
        assert!(neap.len() == 2 && neap[0] == searched && neap[1] >= due_2, "ti-2 asked again at slskd's time: {neap:?}");
        let last = stored(&d);
        assert_eq!((last["ti-1"].state, last["ti-1"].chosen), (State::Added, Some(0)));
        let slack: Vec<(String, String)> = slskd.batches_asked().into_iter().filter(|(_, f)| f.contains("Slack Water")).collect();
        assert_eq!(slack, [("peer-a".to_string(), slack_a.clone()), ("peer-a".to_string(), slack_a)], "the same candidate under its tick, never peer-b's");
        nothing_failed(&last, &intake);
        assert!(slskd.violations.lock().unwrap().is_empty(), "{:?}", slskd.violations.lock().unwrap());
        assert!(heard.violations.lock().unwrap().is_empty(), "{:?}", heard.violations.lock().unwrap());
        done(&d);
    }

    /// TN.9 (OQ-T3), the bulk queue's half: slskd held until t0+300 (away at ti-2's search: a 429 is asked again in slskd's lane, 0.17's
    /// round 1.3), ti-2 queued with its two
    /// misses and the user who failed it, ti-1 held at its tick for slskd away until t0+300. The server stops at t0+60 and starts at
    /// t0+120: ti-2 reads back Queued with its misses and `failed`, ti-1 at its tick with its candidate (changed by RN's DQ4: a restart
    /// keeps ticks; 0.17 sent it back to Queued), each with its time; nothing is asked before t0+300, not even a release; then ti-1 is
    /// the next to fetch and ti-2 is searched. Never a held item failed by the restart, nor its deadline lengthened.
    #[tokio::test(start_paused = true)]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn a_restart_mid_pause_asks_nothing_early() {
        // Its App on a clock of its own (PRF-1): no pin, the switches' state read beside the other readers.
        let _one = cratarr_store::app::switches::TEST_STATE.read().await;
        let clock = Clock::given_at_t0();
        let d = fresh("restart");
        let tracks = tide_tables();
        let slskd = Arc::new(FakeSlskd {
            clock: Some(clock.given()),
            // ti-1's search found; ti-2's met by slskd not up (503); both found after it.
            searches: Mutex::new(VecDeque::from([(200, None), (503, None)])),
            // ti-1's enqueue met by slskd not up.
            batches: Mutex::new(VecDeque::from([503])),
            found: HashMap::from([
                ("Glass Harbour Slack Water", json!([offers("peer-a", 1, "Slack Water", true)])),
                ("Glass Harbour Neap", json!([offers("peer-a", 2, "Neap", true), offers("peer-b", 2, "Neap", true)])),
            ]),
            folder: d.join("slskd"),
            ..Default::default()
        });
        let heard = Arc::new(FakeAcoustid { clock: Some(clock.given()), ..Default::default() });
        let bulk = &start_with_on(&d, vec![waiting("ti-1", &tracks[0]), Item { misses: 2, failed: vec!["peer-b".into()], ..waiting("ti-2", &tracks[1]) }], clock.given());
        let intake = Through::new(bulk, &d, slskd_at("http://192.168.1.20:5032", &slskd), &heard);
        search_with(bulk, "ti-1", &intake).await;
        queue(bulk, |q| tick(q, &[("ti-1".into(), Some(0))]));
        fetch_with(bulk, "ti-1", &intake).await;
        search_with(bulk, "ti-2", &intake).await;
        // Each held 300 s from slskd's 503 (the searches took their time on the clock first): ti-1's from its enqueue's, ti-2's
        // from its search's as the queue read it, at its next look (a second apart).
        let asked = slskd.asked.lock().unwrap().clone();
        let enqueued = asked.iter().rfind(|(m, p, ..)| m == "POST" && p.ends_with("/batches")).map(|(_, _, at, _)| *at).unwrap();
        let searched = asked.iter().find(|(m, p, _, b)| m == "POST" && p.ends_with("/searches") && b["searchText"] == "Glass Harbour Neap").map(|(_, _, at, _)| *at).unwrap();
        let before = stored(&d);
        let (due_1, due_2) = (before["ti-1"].due, before["ti-2"].due);
        assert_eq!((before["ti-1"].state, due_1), (State::Approved, enqueued + 300));
        assert_eq!((before["ti-2"].state, before["ti-2"].misses), (State::Queued, 2));
        assert!((300..=301).contains(&(due_2 - searched)), "ti-2 held {} s after its 503", due_2 - searched);

        // The server stops at t0+60 and starts at t0+120: the queue read anew from its store.
        clock.to(60).await;
        stop(bulk);
        clock.to(120).await;
        let back = view(bulk).items;
        assert_eq!((back[0].id.as_str(), back[0].state, back[0].chosen, back[0].due), ("ti-1", State::Approved, Some(0), due_1), "at its tick, with its time");
        let ti2 = &back[1];
        assert_eq!((ti2.state, ti2.misses, ti2.failed.clone(), ti2.due), (State::Queued, 2, vec!["peer-b".to_string()], due_2), "misses, failed and deadline kept");
        assert_eq!(ti2.why, before["ti-2"].why, "still saying why");
        let asked = (intake.started.lock().unwrap().len(), slskd.asked.lock().unwrap().len());
        for at in [120, 200, 299] {
            clock.to(at).await;
            let items = view(bulk).items;
            assert_eq!(next_of(&items, T0 + at), None, "nothing taken up at t0+{at}");
            assert!(wake_in(&items, T0 + at).is_some(), "the worker waits on at t0+{at}");
        }
        assert_eq!((intake.started.lock().unwrap().len(), slskd.asked.lock().unwrap().len()), asked, "nothing asked before its time, not even a release");

        // At its time ti-1's tick is taken up again (the next to fetch), and ti-2 is searched, slskd asked then.
        let due = due_1.max(due_2);
        clock.to(due - T0).await;
        assert_eq!(next_of(&view(bulk).items, due), Some(Next::Fetch("ti-1".into())));
        queue(bulk, |q| q.items.retain(|i| i.id != "ti-1"));
        assert_eq!(next_of(&view(bulk).items, due), Some(Next::Search("ti-2".into())));
        search_with(bulk, "ti-2", &intake).await;
        let after = stored(&d);
        assert_eq!((after["ti-2"].state, after["ti-2"].failed.clone()), (State::Found, vec!["peer-b".to_string()]));
        assert!(slskd.searches_asked().iter().skip(2).all(|(_, at)| *at >= due_2), "{:?}", slskd.searches_asked());
        assert!(after.values().all(|i| !matches!(i.state, State::Failed | State::Refused)), "nothing failed by the restart");
        assert!(slskd.violations.lock().unwrap().is_empty(), "{:?}", slskd.violations.lock().unwrap());
        done(&d);
    }

    /// TN.16's queue: one item refused, with only the fields an item must have.
    const RAW: &str = r#"{"next":2,"items":[{"id":"i1","album":{"source":"cratarr","id":"al-7","title":"Partial Shore","artist":"Glass Harbour"},"disc":1,"position":3,"title":"Tideline","recording":"00000000-0000-4000-8000-000000000501","state":"refused","why":"no one holds it"}]}"#;

    /// TN.16, the bulk queue's half: a queue's items on rows read back after the turns as they were (each item's state, misses,
    /// due, failed, set_aside and why), a round leaves them be (its track refused: finished, nothing searched or dropped), and the
    /// rows written again hold every field each had, as it had it, and none for a pause (the deadline is `due`; `paused_until` a
    /// view).
    #[tokio::test]
    async fn the_queues_read_back_unchanged_after_the_turns() {
        let _one = cratarr_store::app::switches::TEST_STATE.write().await;
        let d = fresh("tn16");
        let raw = RAW;
        let given: Queue = serde_json::from_str(raw).unwrap();
        let bulk = &start_with_next(&d, given.items, given.next);
        let fixture: Value = serde_json::from_str(raw).unwrap();
        let had = fixture["items"].as_array().unwrap();
        let read = view(bulk).items;
        assert_eq!(read.len(), had.len(), "read whole");
        let len = |v: &Value| v.as_array().map_or(0, Vec::len);
        for (i, f) in read.iter().zip(had) {
            let state: State = serde_json::from_value(f["state"].clone()).unwrap();
            let was = (f["id"].as_str().unwrap(), state, f["misses"].as_u64().unwrap_or(0) as u32, f["due"].as_i64().unwrap_or(0), len(&f["failed"]), len(&f["set_aside"]), f["why"].as_str());
            assert_eq!((i.id.as_str(), i.state, i.misses, i.due, i.failed.len(), i.set_aside.len(), i.why.as_deref()), was);
        }
        let now = now();
        assert_eq!((next_of(&read, now), wake_in(&read, now)), (None, None), "a round leaves it be");
        queue(bulk, |_| ());
        let back = stored(&d);
        let written: Vec<Value> = had.iter().map(|f| serde_json::to_value(&back[f["id"].as_str().unwrap()]).unwrap()).collect();
        assert_eq!(kept_in(bulk).intake(KIND).unwrap().0, fixture["next"].as_u64().unwrap());
        const FIELDS: [&str; 15] = ["id", "album", "disc", "position", "title", "recording", "state", "candidates", "chosen", "why", "undo", "failed", "misses", "due", "set_aside"];
        for (w, f) in written.iter().zip(had) {
            for (k, v) in f.as_object().unwrap() {
                assert_eq!(&w[k], v, "{k} as it was");
            }
            let other: Vec<&String> = w.as_object().unwrap().keys().filter(|k| !FIELDS.contains(&k.as_str())).collect();
            assert!(other.is_empty(), "no field for the pause: {other:?}");
        }
        for (row, steps) in kept_in(bulk).intake(KIND).unwrap().1 {
            assert!(!row.fields.as_object().unwrap().keys().any(|k| k.contains("pause")), "no field for the pause in its row");
            assert_eq!(steps.iter().filter(|s| s.next_at != 0).count(), usize::from(back[&row.id].due != 0), "its due in one step's column");
        }
        done(&d);
    }

    // ---- RN: the bulk queue on rows (SCENARIOS-RN DS4-DS7, DQ2, DQ4)

    /// A file run as the gate's add keeps one: `run:<id>`, written in `tx` with what `also` writes (R2).
    fn a_run(journal: &Journal, tx: &cratarr_core::db::file::JournalTx, also: cratarr_store::intake::Also) -> Result<String> {
        let run = cratarr_store::journal::FileRun { what: "track".into(), title: "Missing tracks · Tide Tables".into(), records: Vec::new(), files: Vec::new(), failed: Vec::new(), planned: Vec::new() };
        let id = journal.record_run(tx, now(), &run, Some(&AccountId::from_raw("root")), 30 * 86_400)?;
        let undo = format!("run:{id}");
        also(journal, tx, &undo)?;
        Ok(undo)
    }

    /// DS5 (kind 3): ti-3 passed its gate; its Add is a file run of one file into its record, and ti-3's Added row is written in the
    /// commit that closes that run. (a) Cut inside it (a stop before its commit): ti-3 not Added after the start, and its Add goes once
    /// more at its next turn. The real Add's run is kept before its file changes, so after such a stop it is listed, cut off, and that
    /// next Add takes it up rather than making another (the owner, 2026-12-16, by question: "Adopt the run"; the app's `track_add`
    /// tests); the stand-in run here is all in that commit, so none is left. (b) Kept: one run, and ti-3 Added with that run's Undo,
    /// after the start too. Never an Added item whose Undo names no run, nor two runs for one item; a run whose item is not Added only
    /// between a stop and the item's next turn.
    #[tokio::test]
    async fn an_add_and_its_run_are_one_write() {
        let _one = cratarr_store::app::switches::TEST_STATE.write().await;
        let d = fresh("ds5");
        let t = tide_tables();
        let bulk = &start_with(&d, vec![Item { state: State::Checking, fetch: Some("f-3".into()), search: Some("s-3".into()), chosen: Some(0), ..waiting("ti-3", &t[2]) }]);
        let journal = kept_in(bulk);
        let runs = |j: &Journal| j.file_runs_since(0).unwrap().into_iter().map(|r| r.0).collect::<Vec<_>>();
        let item = || queue(bulk, |q| q.items.iter().find(|i| i.id == "ti-3").cloned()).unwrap();

        // (a) Cut inside the transaction that ends the run and marks ti-3 Added.
        let (also, rows) = added_also(item());
        cratarr_store::intake::cut_next_write();
        assert!(journal.write_blocking(|tx| a_run(&journal, tx, also)).is_err(), "cut off before its commit");
        assert!(rows.lock().unwrap().is_some(), "written inside, not kept");
        stop(bulk);
        let back = stored(&d);
        assert_eq!((back["ti-3"].state, back["ti-3"].undo.clone()), (State::Checking, None), "not Added");
        assert!(runs(&journal).is_empty(), "no run");
        // Its next turn: added once.
        let (also, rows) = added_also(item());
        let undo = journal.write_blocking(|tx| a_run(&journal, tx, also)).unwrap();
        written(bulk, "ti-3", rows.lock().unwrap().take().unwrap(), |i| (i.state, i.undo, i.fetch) = (State::Added, Some(undo.clone()), None));

        // (b) Kept: after the start, one run and ti-3 Added with that run's Undo.
        stop(bulk);
        let back = stored(&d);
        let kept = runs(&journal);
        assert_eq!(kept.len(), 1, "one run for one item");
        assert_eq!((back["ti-3"].state, back["ti-3"].undo.clone()), (State::Added, Some(format!("run:{}", kept[0]))), "Added with its run's Undo");
        assert_eq!(view(bulk).items[0].state, State::Added, "read back so");
        done(&d);
    }

    /// DS6: ti-4's search held by MusicBrainz's 503 until t0+40 (no try counted), ti-5's third search found nothing (misses 3, due
    /// a day on). The rows, the queue and the runner's view of the same work say the same next time and tries; and the journal's file
    /// has one column each for a step's next time and its tries. Never two columns holding a step's next time, nor a hold counted as a
    /// try.
    #[tokio::test]
    async fn a_steps_time_and_tries_are_kept_once() {
        // Its App on a clock of its own at t0 (PRF-1): no pin, the switches' state read beside the other readers.
        let _one = cratarr_store::app::switches::TEST_STATE.read().await;
        let clock = Clock::given_at_t0();
        let d = fresh("ds6");
        let t = tide_tables();
        let mut ti4 = Item { misses: 1, ..waiting("ti-4", &t[0]) };
        on_hold(&mut ti4, State::Queued, "MusicBrainz asked Cratarr to wait".into(), T0 + 40, "paused");
        let ti5 = Item { state: State::None, misses: 3, due: T0 + cratarr_requests::app::soulseek::wait_after(3), ..waiting("ti-5", &t[1]) };
        let bulk = &start_with_on(&d, vec![ti4, ti5], clock.given());
        let rows: HashMap<String, Vec<cratarr_store::intake::StepRow>> = kept_in(bulk).intake(KIND).unwrap().1.into_iter().map(|(r, s)| (r.id, s)).collect();
        let search = |id: &str| rows[id].iter().find(|s| s.step == "search").cloned().unwrap();
        assert_eq!((search("ti-4").next_at, search("ti-4").tries, search("ti-4").failure.as_deref()), (T0 + 40, 1, Some("paused")), "held: its time, no try counted");
        assert_eq!((search("ti-5").next_at, search("ti-5").tries), (T0 + 86_400, 3));
        let jobs = activity(bulk);
        let job = |id: &str| jobs.iter().find(|r| r.id == format!("intake:{id}")).cloned().unwrap();
        assert_eq!((job("ti-4").at, job("ti-4").tries), (Some(T0 + 40), Some(1)), "the job reads the step");
        assert_eq!((job("ti-5").at, job("ti-5").tries), (Some(T0 + 86_400), Some(3)));
        let queued = view(bulk).items;
        assert_eq!(queued.iter().map(|i| (i.due, i.misses)).collect::<Vec<_>>(), [(T0 + 40, 1), (T0 + 86_400, 3)], "the queue reads the step");
        // The schema: a step's next time and its tries, one column each in the journal's file.
        let db = rusqlite::Connection::open(d.join("journal.sqlite")).unwrap();
        let mut timing = Vec::new();
        for table in ["intake_items", "intake_steps", "jobs", "source_pauses", "intake_marks"] {
            let cols: Vec<String> = db.prepare(&format!("SELECT name FROM pragma_table_info('{table}')")).unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
            for c in cols.iter().filter(|c| ["next", "due", "tries", "misses", "attempt", "run_at", "retry"].iter().any(|w| c.contains(w))) {
                timing.push(format!("{table}.{c}"));
            }
        }
        assert_eq!(timing, ["intake_steps.tries", "intake_steps.next_at"], "one column each");
        let fields = kept_in(bulk).intake(KIND).unwrap().1.into_iter().flat_map(|(r, _)| r.fields.as_object().unwrap().keys().cloned().collect::<Vec<_>>()).collect::<Vec<_>>();
        assert!(!fields.iter().any(|k| k == "due" || k == "misses"), "none in an item's own fields: {fields:?}");
        done(&d);
    }

    /// DS7 (kind 4): the worker marking ti-6 Checking while root ticks ti-7, drops ti-8 and adds a track, all at once from four threads:
    /// each change is in the rows and none lost; no page's call meets "database is locked". A pin of 0.17's one lock, on the rows.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn the_worker_and_the_routes_write_at_once() {
        let _one = cratarr_store::app::switches::TEST_STATE.write().await;
        let d = fresh("ds7");
        let t = tide_tables();
        let candidates = vec![candidate(0, "peer-a"), candidate(1, "peer-b")];
        let found = |id: &str, n: usize| Item { state: State::Found, candidates: candidates.clone(), chosen: Some(0), search: Some(format!("s-{id}")), ..waiting(id, &t[n]) };
        let bulk = &start_with(&d, vec![Item { state: State::Fetching, fetch: Some("f-6".into()), ..found("ti-6", 0) }, found("ti-7", 1), found("ti-8", 2)]);
        let first = t[0].clone();
        let at = |f: Box<dyn FnOnce(&BulkQueue) + Send>| {
            let owned = bulk.clone();
            std::thread::spawn(move || {
                for _ in 0..50 {
                    std::thread::yield_now();
                }
                f(&owned);
            })
        };
        let threads = [
            at(Box::new(|bulk| with_item(bulk, "ti-6", |i| i.state = State::Checking))),
            at(Box::new(|bulk| queue(bulk, |q| tick(q, &[("ti-7".into(), Some(1))])))),
            at(Box::new(|bulk| drop_item(bulk, "ti-8"))),
            at(Box::new(move |bulk| {
                queue(bulk, |q| {
                    q.next += 1;
                    let id = format!("ti-{}", q.next + 6);
                    q.items.push(Item { id, ..waiting("ti-x", &first) });
                })
            })),
        ];
        for th in threads {
            th.join().expect("no page met a locked database");
        }
        let back = stored(&d);
        assert_eq!(back["ti-6"].state, State::Checking, "the worker's change kept");
        assert_eq!((back["ti-7"].state, back["ti-7"].chosen), (State::Approved, Some(1)), "the tick kept");
        assert!(!back.contains_key("ti-8"), "the dropped item gone");
        assert_eq!(back.len(), 3, "the added one kept: {:?}", back.keys().collect::<Vec<_>>());
        stop(bulk);
        assert_eq!(view(bulk).items.len(), 3, "read back as written");
        done(&d);
    }

    /// DQ2 (TN.7 on the rows): ti-11's check (one file set aside before) meets AcoustID's code 14 with Retry-After 120; ti-12's fetch
    /// meets slskd away. Each is held at its step: ti-11 at its check, its tries as before, its class paused, its next time AcoustID's
    /// deadline; ti-12 at its tick, away, its next time `SLSKD_AGAIN` on. Nobody failed, nothing set aside, no other candidate fetched.
    /// Never a try counted, nor a hold kept as a user's or a file's failure.
    #[tokio::test]
    async fn a_hold_keeps_its_step_and_counts_no_try() {
        // Its App on a clock of its own at t0 (PRF-1): no pin, the switches' state read beside the other readers.
        let _one = cratarr_store::app::switches::TEST_STATE.read().await;
        let clock = Clock::given_at_t0();
        let d = fresh("dq2");
        let t = tide_tables();
        let candidates = vec![candidate(0, "peer-a"), candidate(1, "peer-b")];
        let mut ti11 = Item { state: State::Checking, candidates: candidates.clone(), chosen: Some(0), fetch: Some("f-11".into()), set_aside: vec!["an earlier file".into()], ..waiting("ti-11", &t[0]) };
        let mut ti12 = Item { state: State::Approved, candidates, chosen: Some(0), ..waiting("ti-12", &t[1]) };
        on_hold(&mut ti11, State::Checking, "AcoustID asked Cratarr to wait".into(), T0 + 120, class_word(&Failure::Paused { until: T0 + 120 }));
        on_hold(&mut ti12, State::Approved, "slskd could not be reached".into(), T0 + SLSKD_AGAIN, class_word(&Failure::Away(String::new())));
        let bulk = &start_with_on(&d, vec![ti11, ti12], clock.given());
        let rows: HashMap<String, Vec<cratarr_store::intake::StepRow>> = kept_in(bulk).intake(KIND).unwrap().1.into_iter().map(|(r, s)| (r.id, s)).collect();
        let at = |id: &str, step: &str| rows[id].iter().find(|s| s.step == step).cloned().unwrap();
        let check = at("ti-11", "check");
        assert_eq!((check.state.as_str(), check.tries, check.failure.as_deref(), check.next_at), ("held", 1, Some("paused"), T0 + 120), "at its check, no try counted");
        let fetch = at("ti-12", "fetch");
        assert_eq!((fetch.state.as_str(), fetch.tries, fetch.failure.as_deref(), fetch.next_at), ("held", 0, Some("away"), T0 + SLSKD_AGAIN), "at its tick");
        let back = stored(&d);
        for i in back.values() {
            assert!(i.failed.is_empty() && !matches!(i.state, State::Failed | State::Refused), "{}: nobody failed", i.id);
            assert_eq!(i.chosen, Some(0), "{}: no other candidate", i.id);
        }
        assert_eq!(back["ti-11"].set_aside.len(), 1, "nothing more set aside");
        let paused: Vec<String> = kept_in(bulk).intake(KIND).unwrap().1.iter().flat_map(|(r, _)| r.fields.as_object().unwrap().keys().filter(|k| k.contains("until") || k.contains("pause")).cloned().collect::<Vec<_>>()).collect();
        assert!(paused.is_empty(), "no second deadline beside the step's: {paused:?}");
        done(&d);
    }

    /// DQ4: ti-14 Found with three candidates (peer-x's preselected), ti-15 approved with candidate 2. After a restart both read back
    /// with their candidates and choices: ti-15 is the next to fetch, from candidate 2; root ticks ti-14, which takes peer-x's. Never
    /// "Its search is gone; queue it again.", a Found item back to Queued, nor a failed user's candidate read back.
    #[tokio::test]
    async fn candidates_and_ticks_survive_a_restart() {
        let _one = cratarr_store::app::switches::TEST_STATE.write().await;
        let d = fresh("dq4");
        let t = tide_tables();
        let three = vec![candidate(0, "peer-x"), candidate(1, "peer-y"), candidate(2, "peer-z")];
        let bulk = &start_with(&d, vec![
            Item { state: State::Found, candidates: three.clone(), chosen: Some(0), search: Some("s-14".into()), failed: vec!["peer-w".into()], ..waiting("ti-14", &t[0]) },
            Item { state: State::Approved, candidates: three.clone(), chosen: Some(2), search: Some("s-15".into()), ..waiting("ti-15", &t[1]) },
        ]);
        // The server stops and starts.
        stop(bulk);
        let back = view(bulk).items;
        assert_eq!((back[0].state, back[0].chosen, back[0].candidates.len()), (State::Found, Some(0), 3), "Found, its candidates and choice");
        assert_eq!((back[1].state, back[1].chosen), (State::Approved, Some(2)), "its tick");
        assert!(back.iter().all(|i| i.candidates.iter().all(|c| c.user != "peer-w")), "no failed user's candidate");
        assert_eq!(back[0].candidates[0].offered.filename, three[0].offered.filename, "each candidate's file as offered");
        assert_eq!(next_of(&back, now()), Some(Next::Fetch("ti-15".into())), "ti-15 fetched from its tick");
        queue(bulk, |q| tick(q, &[("ti-14".into(), None)]));
        let ticked = view(bulk).items;
        assert_eq!((ticked[0].state, ticked[0].chosen), (State::Approved, Some(0)), "peer-x's");
        assert!(ticked.iter().all(|i| i.why.as_deref() != Some("Its search is gone; queue it again.")));
        done(&d);
    }

    /// A Soulseek user's copy of "Neap" as the scripted slskd answers a search.
    fn neap_answer(user: &str) -> Value {
        json!({ "username": user, "hasFreeUploadSlot": true, "queueLength": 0, "uploadSpeed": 100,
            "files": [{ "filename": "Glass Harbour\\Tide Tables\\02 Neap.flac", "size": 1000, "extension": "flac", "length": 10 }] })
    }

    /// DS4 (R7): ti-2 fetching from peer-z, the scripted slskd moving its percent from 2 to 100 over a hundred reads, then done; the
    /// gate passing. The journal's file changes by the item's state changes alone (fetching, checking, added, and its run), never per
    /// read; the percent reaches whoever listens (the fetch's live patch) and is read from memory. Never a write per percent, nor the
    /// whole queue written for one item's change.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn a_percent_writes_nothing_and_a_change_writes_its_row() {
        let _one = cratarr_store::app::switches::TEST_STATE.write().await;
        let d = fresh("ds4");
        let t = tide_tables();
        let slskd = cratarr_fetchers::slskd::scripted::Scripted::new().answers(vec![neap_answer("peer-z")]).hold_all(1.0).writes_to(&d.join("slskd"), Some(&tone(&d)));
        let heard = Arc::new(FakeAcoustid::default());
        let bulk = &start_with(&d, vec![waiting("ti-2", &t[1]), waiting("ti-9", &t[0])]);
        let intake = Through::new(bulk, &d, slskd.client(), &heard);
        search_with(bulk, "ti-2", &intake).await;
        queue(bulk, |q| tick(q, &[("ti-2".into(), Some(0))]));
        let j = kept_in(bulk);
        let first_ti9 = j.intake(KIND).unwrap().1.into_iter().find(|(r, _)| r.id == "ti-9").unwrap();
        let mut told = cratarr_requests::app::track_fetch::subscribe(bulk.soulseek());
        // Each step waits for the state it expects, within a bound, never on fixed sleeps (lane C's `all`, 2026-11-21: under load
        // twelve milliseconds a percent read the state before the fetch had followed it).
        async fn until(what: &str, done: impl Fn() -> bool) {
            let started = std::time::Instant::now();
            while !done() {
                assert!(started.elapsed() < Duration::from_secs(20), "never {what} within 20 s");
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }
        let fetch_of = || queue(bulk, |q| q.items.iter().find(|i| i.id == "ti-2").and_then(|i| i.fetch.clone()));
        let percent_of = |f: &str| cratarr_requests::app::track_fetch::fetch_view(bulk.soulseek(), f).map_or(0.0, |v| v.percent);
        let (counts, ()) = tokio::join!(
            async {
                until("a batch going", || !slskd.going().is_empty()).await;
                let batch = slskd.going().first().cloned().unwrap();
                until("its fetch followed", || fetch_of().is_some_and(|f| cratarr_requests::app::track_fetch::fetch_view(bulk.soulseek(), &f).is_some())).await;
                let fid = fetch_of().unwrap();
                let at_start = j.total_changes();
                for p in 2..=100 {
                    slskd.at(&batch, p as f64);
                    until("its percent read", || percent_of(&fid) >= (p as f64).min(99.0)).await;
                }
                let at_end = j.total_changes();
                slskd.release(&batch);
                (at_start, at_end)
            },
            fetch_with(bulk, "ti-2", &intake),
        );
        assert_eq!(counts.0, counts.1, "a hundred reads of its percent wrote nothing");
        until("ti-2 added or ended", || j.intake(KIND).unwrap().1.iter().any(|(r, _)| r.id == "ti-2" && !matches!(r.state.as_str(), "fetching" | "checking"))).await;
        let mut percents = Vec::new();
        loop {
            match told.try_recv() {
                Ok(t) => percents.push(t.view.percent),
                Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => {}
                Err(_) => break,
            }
        }
        assert!(percents.iter().any(|p| *p > 50.0 && *p < 100.0), "the percent reached whoever listens: {percents:?}");
        let rows = j.intake(KIND).unwrap().1;
        assert_eq!(rows.iter().find(|(r, _)| r.id == "ti-2").map(|(r, _)| r.state.as_str()), Some("added"));
        assert!(rows.iter().all(|(r, _)| r.fields.get("percent").is_none()), "no percent kept");
        let ti9 = rows.into_iter().find(|(r, _)| r.id == "ti-9").unwrap();
        assert_eq!(ti9, first_ti9, "the other item's row untouched: never the whole queue written for one item");
        done(&d);
    }

    /// DQ3 (kind 3): ti-13 fetching from peer-z, the scripted slskd holding its batch at 40 %. The server restarts (the queue read
    /// anew from its rows); the fake then completes it. ti-13 reads back Fetching with its fetch, which is followed by its batch: no
    /// new POST; once done it is gated and added once. Never ti-13 back to Queued, a second batch of peer-z for it, nor its tick lost.
    /// (The fetch's own row followed again by its batch after a restart: track_fetch's `a_single_search_and_fetch_survive_a_restart`.)
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn a_fetch_under_way_is_followed_after_a_restart() {
        let _one = cratarr_store::app::switches::TEST_STATE.write().await;
        let d = fresh("dq3");
        let t = tide_tables();
        let slskd = cratarr_fetchers::slskd::scripted::Scripted::new().answers(vec![neap_answer("peer-z")]).hold_all(40.0).writes_to(&d.join("slskd"), Some(&tone(&d)));
        let heard = Arc::new(FakeAcoustid::default());
        // Queued by bob (A4: his run, not Cratarr's own).
        let bulk = &start_with(&d, vec![Item { asked_by: Some("bob".into()), ..waiting("ti-13", &t[1]) }]);
        let intake = Through::new(bulk, &d, slskd.client(), &heard);
        search_with(bulk, "ti-13", &intake).await;
        queue(bulk, |q| tick(q, &[("ti-13".into(), Some(0))]));
        // The fetch begun, then the stop while slskd holds it at 40 %.
        let _ = tokio::time::timeout(Duration::from_millis(1500), fetch_with(bulk, "ti-13", &intake)).await;
        let posts = slskd.posts().len();
        assert_eq!(posts, 1);
        stop(bulk);
        let back = view(bulk).items;
        assert_eq!((back[0].state, back[0].chosen, back[0].fetch.is_some()), (State::Fetching, Some(0), true), "Fetching with its fetch and tick");
        assert_eq!(next_of(&back, now()), Some(Next::Fetch("ti-13".into())), "taken up by the worker");
        for b in slskd.going() {
            slskd.release(&b);
        }
        fetch_with(bulk, "ti-13", &intake).await;
        let after = stored(&d);
        assert_eq!(after["ti-13"].state, State::Added, "gated and added");
        assert_eq!(*intake.added.lock().unwrap(), [back[0].fetch.clone().unwrap()], "added once, its own fetch");
        assert_eq!(*intake.added_by.lock().unwrap(), [Some("bob".to_string())], "added as the account that queued it (A4)");
        assert_eq!(slskd.posts().len(), posts, "no new POST: followed by its batch");
        done(&d);
    }

    /// AC8 (kind 6): a bulk item held for AcoustID until t0+300: its view (`/api/track-intake`), its rows and Activity say the same
    /// state, the same why and the same until. Never two answers for one job's state.
    #[tokio::test]
    async fn activity_and_the_item_say_the_same() {
        // Its App on a clock of its own at t0 (PRF-1): no pin, the switches' state read beside the other readers.
        let _one = cratarr_store::app::switches::TEST_STATE.read().await;
        let clock = Clock::given_at_t0();
        let d = fresh("ac8");
        let t = tide_tables();
        let mut held = Item { state: State::Checking, chosen: Some(0), fetch: Some("f-1".into()), ..waiting("ti-11", &t[2]) };
        on_hold(&mut held, State::Checking, "AcoustID asked Cratarr to wait".into(), T0 + 300, "paused");
        let bulk = &start_with_on(&d, vec![held], clock.given());
        let item = view(bulk).items[0].clone();
        let row = activity(bulk).into_iter().find(|r| r.id == "intake:ti-11").unwrap();
        assert_eq!((item.due, item.why.clone()), (T0 + 300, Some("AcoustID asked Cratarr to wait".to_string())));
        let waits = row.waits.clone().unwrap();
        assert_eq!((row.state, waits.until, waits.what), (cratarr_runner::State::Waiting, Some(item.due), item.why.clone().unwrap()), "one until, one why");
        let step = kept_in(bulk).intake(KIND).unwrap().1[0].1.iter().find(|s| s.step == "check").cloned().unwrap();
        assert_eq!((step.state.as_str(), step.next_at), ("held", item.due), "the rows say it too");
        done(&d);
    }
}
