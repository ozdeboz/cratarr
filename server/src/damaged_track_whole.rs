//! A Keep that meets a damaged track (the owner, 2026-12-26: "Look first, then add everything"), through the router `main` serves: the
//! record waits in Incoming whole while a good copy of that track is looked for on Soulseek; heard and good, it takes the damaged one's
//! place, and everything is added at once. slskd is the fetchers' own stand-in (`slskd::scripted`).

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use cratarr_app::app::app_serve::AppServe;
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueScan, CatalogueTracks};
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use cratarr_core::app::reach::stand_ins::{Asked, StandIns};
use cratarr_fetchers::slskd::scripted::Scripted;
use cratarr_requests::fixtures::gate::{CLEAN, TIDE_TABLES, above_cd, decoded, gate_cases_once};
use serde_json::{Value, json};

use crate::whole_router::Whole;

/// Its two files in Incoming, and the folder it is kept into.
const FILES: [&str; 2] = ["01 Slack Water.flac", "02 Neap.flac"];

/// A server with "Tide Tables" waiting in Incoming, two tracks above CD quality, some cut short; slskd's one peer offers both, and gives
/// the file at `gives`. The record's id.
struct Waiting {
    w: Whole,
    me: String,
    album: String,
    gives: std::path::PathBuf,
    state: cratarr_records::app::references::TestState,
    slskd_was: bool,
    _stand_ins: StandIns,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        cratarr_store::app::switches::set_for_tests(self.state.held(), cratarr_store::app::switches::SLSKD, self.slskd_was);
    }
}

/// `cut`: the tracks cut short, from 1.
async fn waiting(name: &str, cut: &[usize]) -> Waiting {
    let state = cratarr_records::app::references::TestState::set().await;
    let stand_ins = StandIns::set(Arc::new(|_: &Asked| Some((404, String::new())))).await.with_musicbrainz_ws();
    let w = Whole::open_with_incoming(name).await;
    w.app.library.set_saved_template(Some(cratarr_domain::naming::Template::default()));
    let inc = w.incoming_dir();
    let dir = format!("{}/{}", TIDE_TABLES.artist, TIDE_TABLES.album);
    std::fs::create_dir_all(inc.join(&dir)).unwrap();
    for (n, file) in FILES.iter().enumerate() {
        above_cd(&TIDE_TABLES, n + 1, &inc.join(&dir).join(file));
    }
    for n in cut {
        let file = inc.join(&dir).join(FILES[n - 1]);
        let whole = std::fs::read(&file).unwrap();
        std::fs::write(&file, &whole[..whole.len() / 2]).unwrap();
    }
    let cat = w.app.library.catalogue();
    cat.walk_all();
    cat.pretend_read_for_tests();
    let folder = cat.folders().id_of(&inc).expect("Incoming's folder");
    for (n, file) in FILES.iter().enumerate() {
        let rel = format!("{dir}/{file}");
        cat.execute_for_tests(&format!("UPDATE files SET duration_ms = {} WHERE rel = '{rel}'", TIDE_TABLES.tracks[n].1 * 1000));
        let number = (n + 1).to_string();
        cat.tag_for_tests(folder, &rel, &[("album", TIDE_TABLES.album), ("albumartist", TIDE_TABLES.artist), ("artist", TIDE_TABLES.artist), ("title", TIDE_TABLES.tracks[n].0), ("tracknumber", &number), ("date", "2012")]);
    }
    cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
    w.served.refresh(crate::run::job::Builder::Job(crate::run::job::Job::for_tests())).unwrap();
    let album = w.served.library.album_in(folder, &dir).unwrap().expect("its record");
    let downloads = w.dir().with_extension("slskd");
    std::fs::create_dir_all(&downloads).unwrap();
    let file = |n: usize| json!({ "filename": format!(r"music\Glass Harbour\Tide Tables\{}", FILES[n - 1]), "size": 1000, "extension": "flac", "length": TIDE_TABLES.tracks[n - 1].1 });
    let offered = json!({ "username": "peer-s", "hasFreeUploadSlot": true, "queueLength": 0, "uploadSpeed": 100, "files": [file(1), file(2)] });
    let gives = w.dir().with_extension("gives.flac");
    let slskd = Scripted::new().real_clock().answers(vec![offered]).writes_to(&downloads, Some(&gives));
    let slskd_was = cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::SLSKD, true);
    let me = w.session("me");
    let (status, set) = w.json(&me, Method::PUT, "/api/settings/slskd", json!({ "url": slskd.url(), "key": "a-key", "folder": downloads.display().to_string() })).await;
    assert_eq!(status, StatusCode::OK, "slskd set up: {set}");
    let waiting = Waiting { w, me, album, gives, state, slskd_was, _stand_ins: stand_ins };
    waiting.gives(2);
    waiting
}

impl Waiting {
    /// The peer gives a good copy of track `n` from now on.
    fn gives(&self, n: usize) {
        std::fs::copy(gate_cases_once().join(CLEAN).join(TIDE_TABLES.folder()).join(TIDE_TABLES.file(n)), &self.gives).unwrap();
    }

    /// One round of the queue of fetched tracks, as its schedule runs it.
    async fn round(&self) {
        cratarr_requests::app::track_intake::round_for_tests(&self.w.app.bulk_queue, &self.w.app, crate::run::job::Job::for_tests()).await;
    }

    /// The record kept into Music: its job once `done` holds of it (twenty seconds at most), as the page's queue lists it.
    async fn job(&self, done: impl Fn(&Value) -> bool) -> Value {
        let mut job = Value::Null;
        for _ in 0..200 {
            let (_, jobs) = self.w.json(&self.me, Method::GET, "/api/incoming/jobs", Value::Null).await;
            job = jobs.as_array().into_iter().flatten().find(|j| j["album_id"] == self.album.as_str()).cloned().unwrap_or_default();
            if done(&job) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        job
    }

    async fn keep(&self) -> Value {
        let listed = crate::incoming_jobs_whole::incoming_record(&self.w, &self.me, TIDE_TABLES.album).await;
        let (status, kept) = self.w.json(&self.me, Method::POST, &format!("/api/incoming/keep/cratarr/{listed}"), json!({})).await;
        assert!(status.is_success(), "{status} {kept}");
        self.job(|j| !j["why"].is_null() || j["state"] == "done").await
    }

    /// The music files under `root`, by name.
    fn music(root: &Path) -> Vec<String> {
        let mut found: Vec<String> = cratarr_file_changes::moves::files_under(root).into_iter().filter(|f| f.ends_with(".flac")).map(|f| f.rsplit('/').next().unwrap().to_string()).collect();
        found.sort();
        found
    }
}

/// The Keep stops at the cut file and waits, saying which track and what it does about it: nothing moved, everything still in
/// Incoming. The peer's copy, found by the file's own names and length, is fetched with no tick more and heard, and takes the damaged
/// one's place; the Keep begins again by itself and the whole record is in Music, its second track whole.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE)")]
async fn a_damaged_track_is_mended_before_its_record_is_added() {
    let d = waiting("damaged-track", &[2]).await;
    let (music, inc) = (d.w.dir().to_path_buf(), d.w.incoming_dir());
    let job = d.keep().await;
    assert_eq!(
        (job["state"].as_str(), job["why"].as_str()),
        (Some("waiting"), Some("Track 2, \"Neap\", is damaged. A good copy is looked for on Soulseek; the whole record is added once it is there.")),
        "{job}"
    );
    assert_eq!((Waiting::music(&music), Waiting::music(&inc)), (Vec::new(), FILES.map(str::to_string).to_vec()), "nothing moved, the record whole in Incoming");

    d.round().await;
    let job = d.job(|j| j["state"] == "done" || j["state"] == "failed").await;
    assert_eq!((job["state"].as_str(), job["why"].clone()), (Some("done"), Value::Null), "{job}, its fetch: {:?}", cratarr_requests::app::track_intake::view(&d.w.app.bulk_queue).items);
    assert_eq!((Waiting::music(&music).len(), Waiting::music(&inc)), (2, Vec::new()), "everything in one go");
    let second = cratarr_file_changes::moves::files_under(&music).into_iter().find(|f| f.contains("Neap")).expect("its second track");
    assert_eq!(decoded(&music.join(second)), (0, u64::from(TIDE_TABLES.tracks[1].1)), "whole");
}

/// Both its tracks cut short: the Keep meets the second only once the first is mended, so they are looked for one after the other, each
/// said while it waits, and nothing is in Music before both are whole.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE)")]
async fn two_damaged_tracks_are_mended_one_after_the_other() {
    let d = waiting("damaged-two", &[1, 2]).await;
    let (music, inc) = (d.w.dir().to_path_buf(), d.w.incoming_dir());
    let says = |j: &Value, track: &str| j["why"].as_str().is_some_and(|w| w.starts_with(track));
    let first = d.keep().await;
    assert!(first["state"] == "waiting" && says(&first, "Track 1, \"Slack Water\", is damaged."), "{first}");
    d.gives(1);
    d.round().await;
    let second = d.job(|j| says(j, "Track 2")).await;
    assert!(second["state"] == "waiting" && says(&second, "Track 2, \"Neap\", is damaged."), "{second}");
    assert_eq!((Waiting::music(&music), Waiting::music(&inc).len()), (Vec::new(), 2), "nothing moved between the two");
    d.gives(2);
    d.round().await;
    let done = d.job(|j| j["state"] == "done" || j["state"] == "failed").await;
    assert_eq!((done["state"].as_str(), Waiting::music(&inc)), (Some("done"), Vec::new()), "{done}");
    let kept = cratarr_file_changes::moves::files_under(&music).into_iter().filter(|f| f.ends_with(".flac"));
    let mut lengths: Vec<(u32, u64)> = kept.map(|f| decoded(&music.join(f))).collect();
    lengths.sort();
    assert_eq!(lengths, [(0, u64::from(TIDE_TABLES.tracks[1].1)), (0, u64::from(TIDE_TABLES.tracks[0].1))], "both whole");
}

/// The wish taken back: the waiting Keep cancelled, as any conversion is, looks for nothing more, and the record stays in Incoming as
/// it was, its damaged file too.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE)")]
async fn a_keep_that_waits_for_a_good_copy_is_taken_back() {
    let d = waiting("damaged-back", &[2]).await;
    let inc = d.w.incoming_dir();
    let job = d.keep().await;
    assert_eq!(job["state"], "waiting", "{job}");
    let looked = || cratarr_requests::app::track_intake::view(&d.w.app.bulk_queue).items.len();
    assert_eq!(looked(), 1, "its good copy looked for");
    let (status, cancelled) = d.w.json(&d.me, Method::POST, &format!("/api/incoming/jobs/{}/cancel", job["id"]), Value::Null).await;
    assert_eq!((status, looked()), (StatusCode::OK, 0), "nothing looked for any more: {cancelled}");
    assert_eq!(Waiting::music(&inc), FILES.map(str::to_string).to_vec(), "as it was");
    assert!(d.job(|j| j.is_null()).await.is_null(), "no Keep waits");
}
