//! One track fetched through the router `main` serves: an album's missing track searched on Soulseek, a file fetched, checked and
//! added; and the bulk intake's queue over it (each missing track searched in turn, approved, fetched and added). Each test reaches
//! routes no test had reached (0.20's gate: routes-untested.txt).
//!
//! The outside services are stand-ins, each answering as its published reference has it, its values made up:
//! - slskd: the fetchers' own stand-in (`slskd::scripted`), written from slskd's source (its SearchesController and Transfers API).
//! - MusicBrainz: a release looked up as MusicBrainz's API page has it (/ws/2/release/<MBID>, `inc=recordings+artist-credits+
//!   release-groups`), its keys as its JSON gives them; checked against an answer recorded from MusicBrainz (`tests/fixtures/
//!   recorded`, `the_fetchs_musicbrainz_stand_in_answers_as_recorded`).
//! - AcoustID: a lookup as acoustid.org/webservice's sample has it (`meta=recordings+releasegroups`: `status`, `results` with
//!   `score`, `id` and `recordings`, each with `id`, `title`, `duration` and `releasegroups`).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use cratarr_fetchers::slskd::scripted::Scripted;
use cratarr_requests::fixtures::gate::{CLEAN, TIDE_TABLES, gate_cases_once};
use cratarr_core::app::reach::stand_ins::{Asked, StandIns};
use serde_json::{Value, json};

use crate::whole_router::Whole;

const RELEASE: &str = "00000000-0000-4000-8000-0000000a0001";
const GROUP: &str = "00000000-0000-4000-8000-0000000a0002";
const ARTIST: &str = "00000000-0000-4000-8000-0000000a0003";
/// The release's recordings, track 1's first.
const RECORDINGS: [&str; 3] = ["00000000-0000-4000-8000-0000000a0011", "00000000-0000-4000-8000-0000000a0012", "00000000-0000-4000-8000-0000000a0013"];
/// The one file the peer offers: Slack Water.
const OFFERED: &str = r"music\Glass Harbour\Tide Tables\01 Slack Water.flac";

/// Tide Tables as MusicBrainz looks its release up: three tracks, each its recording, the release's group.
fn release() -> Value {
    let credit = json!([{ "name": TIDE_TABLES.artist, "joinphrase": "", "artist": { "id": ARTIST, "name": TIDE_TABLES.artist, "sort-name": TIDE_TABLES.artist } }]);
    let tracks: Vec<Value> = TIDE_TABLES
        .tracks
        .iter()
        .enumerate()
        .map(|(i, (title, secs))| {
            json!({ "id": format!("00000000-0000-4000-8000-0000000a002{i}"), "position": i + 1, "number": (i + 1).to_string(), "title": title,
                "length": secs * 1000, "artist-credit": credit,
                "recording": { "id": RECORDINGS[i], "title": title, "length": secs * 1000, "artist-credit": credit } })
        })
        .collect();
    json!({ "id": RELEASE, "title": TIDE_TABLES.album, "date": format!("{}-03-05", TIDE_TABLES.year), "status": "Official", "artist-credit": credit,
        "release-group": { "id": GROUP, "title": TIDE_TABLES.album, "primary-type": "Album" },
        "media": [{ "position": 1, "format": "Digital Media", "track-count": tracks.len(), "track-offset": 0, "tracks": tracks }] })
}

/// AcoustID's lookup of Slack Water's file: the release's own recording, sure.
fn heard() -> Value {
    json!({ "status": "ok", "results": [{ "id": "00000000-0000-4000-8000-0000000a0031", "score": 0.97, "recordings": [{
        "id": RECORDINGS[0], "title": TIDE_TABLES.tracks[0].0, "duration": TIDE_TABLES.tracks[0].1,
        "releasegroups": [{ "id": GROUP, "title": TIDE_TABLES.album, "type": "Album" }] }] }] })
}

/// A server with Tide Tables in its Music, track 1 missing, its files naming its release; slskd set up at `slskd`'s stand-in, its
/// completed downloads in `folder`; MusicBrainz and AcoustID answered by stand-ins. The album's id.
struct Fetching {
    w: Whole,
    album: String,
    root: String,
    state: cratarr_records::app::references::TestState,
    _stand_ins: StandIns,
    slskd_was: bool,
}

impl Drop for Fetching {
    fn drop(&mut self) {
        cratarr_store::app::switches::set_for_tests(self.state.held(), cratarr_store::app::switches::SLSKD, self.slskd_was);
    }
}

async fn fetching(name: &str) -> Fetching {
    let offered = json!({ "username": "peer-s", "hasFreeUploadSlot": true, "queueLength": 0, "uploadSpeed": 100,
        "files": [{ "filename": OFFERED, "size": 1000, "extension": "flac", "length": TIDE_TABLES.tracks[0].1 }] });
    fetching_offering(name, vec![offered]).await
}

/// As `fetching`, slskd's searches answered by `answers` (none: nothing found).
async fn fetching_offering(name: &str, answers: Vec<Value>) -> Fetching {
    let state = cratarr_records::app::references::TestState::set().await;
    let stand_ins = StandIns::set(Arc::new(|a: &Asked| {
        Some(match a.source {
            "musicbrainz" if a.path == format!("/ws/2/release/{RELEASE}") => (200, release().to_string()),
            "acoustid" if a.path == "/v2/lookup" => (200, heard().to_string()),
            _ => (404, String::new()),
        })
    }))
    .await
    .with_musicbrainz_ws();
    let w = Whole::open_own_with_data(name).await;
    let album = plant(&w);
    w.served.userdata.file().write_blocking(|ud_tx| w.served.userdata.set_import_choice(ud_tx, cratarr_records::app::references_door::ACOUSTID_KEY, "a-key")).unwrap();
    let folder = w.dir().join("slskd-downloads");
    std::fs::create_dir_all(&folder).unwrap();
    let slskd = Scripted::new()
        .real_clock()
        .answers(answers)
        .writes_to(&folder, Some(&slack_water()));
    // Switched on as the shared switches are in tests (the switches' own store is the process's, not this server's).
    let slskd_was = cratarr_store::app::switches::set_for_tests(state.held(), cratarr_store::app::switches::SLSKD, true);
    let root = w.session("me");
    let (status, set) = w.json(&root, Method::PUT, "/api/settings/slskd", json!({ "url": slskd.url(), "key": "a-key", "folder": folder.display().to_string() })).await;
    assert_eq!(status, StatusCode::OK, "slskd set up: {set}");
    Fetching { w, album, root, state, _stand_ins: stand_ins, slskd_was }
}

/// Slack Water's clean file, as the gate's cases have it.
fn slack_water() -> PathBuf {
    gate_cases_once().join(CLEAN).join(TIDE_TABLES.folder()).join(TIDE_TABLES.file(1))
}

/// Tide Tables' tracks 2 and 3 in the server's Music, each file naming the release and of its track's length: the album's id.
fn plant(w: &Whole) -> String {
    let dir = format!("{}/{}", TIDE_TABLES.artist, TIDE_TABLES.album);
    let copied = crate::credits_dc3a::tide_tables_in(w, &dir, 2..=3);
    crate::credits_dc3a::read(w);
    let cat = w.app.library.catalogue();
    let mut files = Vec::new();
    for (rel, title, n) in copied {
        // Each file its own length, as a read finds it: what places it at its release's track (`track_fetch::place`).
        cat.execute_for_tests(&format!("UPDATE files SET duration_ms = {} WHERE rel = '{}'", TIDE_TABLES.tracks[n - 1].1 * 1000, rel.replace('\'', "''")));
        let tags = [("album", TIDE_TABLES.album), ("albumartist", TIDE_TABLES.artist), ("artist", TIDE_TABLES.artist), ("title", title), ("tracknumber", &n.to_string()), ("musicbrainz_albumid", RELEASE)];
        files.push(crate::credits_dc3a::file(rel, &tags));
    }
    crate::credits_dc3a::tag(w, &files);
    crate::credits_dc3a::album(w, &dir)
}

/// `path` read until `done` holds of its answer (twenty seconds at most): the last answer. A release read in the background
/// (its open answered 202) is no answer until it is read: its 404 then is "not yet", asked again, never a failure while the
/// twenty seconds last (the gate's flaky runs, 2026-12-18: a loaded machine asked before the read was kept).
async fn until(w: &Whole, cookie: &str, path: &str, done: impl Fn(&Value) -> bool) -> Value {
    let started = std::time::Instant::now();
    loop {
        let (status, answer) = w.json(cookie, Method::GET, path, Value::Null).await;
        let waited_out = started.elapsed() > Duration::from_secs(20);
        if status == StatusCode::NOT_FOUND && answer["error"] == cratarr_domain::words::RELEASE_NOT_READ && !waited_out {
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        }
        assert_eq!(status, StatusCode::OK, "{path}: {answer}");
        if done(&answer) || waited_out {
            return answer;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The album's release read, as an administrator's open of it reads it.
async fn release_read(f: &Fetching) {
    let path = format!("/api/albums/cratarr/{}/release", f.album);
    let (status, opened) = f.w.json(&f.root, Method::POST, &path, Value::Null).await;
    assert!(status == StatusCode::OK || status == StatusCode::ACCEPTED, "{opened}");
    let view = until(&f.w, &f.root, &path, |v| v["tracks"].as_array().is_some_and(|t| t.len() == 3)).await;
    assert_eq!(view["release"], RELEASE, "{view}");
}

/// Slack Water searched for on Soulseek: the search's answer once done.
async fn searched(f: &Fetching) -> (String, Value) {
    release_read(f).await;
    let (status, started) = f.w.json(&f.root, Method::POST, "/api/track-search", json!({ "album": { "source": "cratarr", "id": f.album }, "recording": RECORDINGS[0] })).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let id = started["id"].as_str().unwrap_or_else(|| panic!("its id: {started}")).to_string();
    let view = until(&f.w, &f.root, &format!("/api/track-search/{id}"), |v| v["state"] != "searching").await;
    (id, view)
}

/// An album's missing track searched on Soulseek: the search begun, then read until done, the peer's file its one candidate.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE)")]
async fn a_missing_track_is_searched_on_soulseek() {
    let f = fetching("tf-search").await;
    let (_, view) = searched(&f).await;
    assert_eq!(view["state"], "done", "{view}");
    let files: Vec<&str> = view["candidates"].as_array().unwrap_or_else(|| panic!("{view}")).iter().filter_map(|c| c["file"].as_str()).collect();
    assert_eq!(files, [OFFERED], "{view}");
}

/// The search's one candidate fetched: the fetch's id, and its answer once slskd had it and its check ended.
async fn fetched(f: &Fetching) -> (String, Value) {
    let (search, view) = searched(f).await;
    let candidate = view["candidates"][0]["id"].as_u64().unwrap_or_else(|| panic!("a candidate: {view}"));
    let (status, started) = f.w.json(&f.root, Method::POST, &format!("/api/track-search/{search}/fetch"), json!({ "candidate": candidate })).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let id = started["id"].as_str().unwrap_or_else(|| panic!("its id: {started}")).to_string();
    let view = until(&f.w, &f.root, &format!("/api/track-fetch/{id}"), |v| v["state"] == "passed" || v["state"] == "refused").await;
    (id, view)
}

/// The searched file fetched, checked by AcoustID as the release's own recording, and added into its album: Slack Water joins
/// Tide Tables in Music.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE)")]
async fn a_searched_file_is_fetched_checked_and_added() {
    let f = fetching("tf-add").await;
    let (id, view) = fetched(&f).await;
    assert_eq!(view["state"], "passed", "{view}");
    let (status, run) = f.w.json(&f.root, Method::POST, &format!("/api/track-fetch/{id}/add"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{run}");
    let dir = f.w.dir().join(TIDE_TABLES.artist).join(TIDE_TABLES.album);
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.contains(TIDE_TABLES.tracks[0].0)).collect();
    assert_eq!(names.len(), 1, "Slack Water in Tide Tables: {names:?}");
}

/// A stop on this thread as soon as a new run is kept (S11's reds): `between`'s step sees the journal's file runs grow, and arms SE1's
/// fault hook on the journal's next write statement, as a stop there would cut off what follows the run's commit. The runs kept
/// before it.
fn stop_after_a_new_run(journal: &Arc<cratarr_store::journal::Journal>) -> usize {
    let had = journal.file_runs_since(0).unwrap().len();
    let (j, mut armed) = (journal.clone(), false);
    cratarr_store::journal::between(Some(Box::new(move || {
        if !armed && j.file_runs_since(0).map_or(0, |r| r.len()) > had {
            armed = true;
            j.fail_write_at_for_tests(Some(1));
        }
    })));
    had
}

/// The step and the hook taken away.
fn stop_lifted(journal: &cratarr_store::journal::Journal) {
    cratarr_store::journal::between(None);
    journal.fail_write_at_for_tests(None);
}

/// The ids of the fetches whose rows the journal keeps (their queue, `fetch`).
fn fetch_rows(journal: &cratarr_store::journal::Journal) -> Vec<String> {
    journal.intake("fetch").unwrap().1.into_iter().map(|(row, _)| row.id).collect()
}

/// An Add's run and its fetch's row go together (S11: one write on the journal's file): a stop just after the run is kept leaves
/// no row of the fetch, which a restart would read back as a track passed and offer to add again.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE)")]
async fn an_adds_run_and_its_fetchs_row_go_together() {
    let f = fetching("tf-add-stop").await;
    let (id, view) = fetched(&f).await;
    assert_eq!(view["state"], "passed", "{view}");
    let journal = f.w.app.journal.clone();
    let had = stop_after_a_new_run(&journal);
    let (status, run) = f.w.json(&f.root, Method::POST, &format!("/api/track-fetch/{id}/add"), Value::Null).await;
    stop_lifted(&journal);
    assert_eq!(status, StatusCode::OK, "{run}");
    assert_eq!(journal.file_runs_since(0).unwrap().len(), had + 1, "its run kept: {run}");
    assert!(!fetch_rows(&journal).contains(&id), "the fetch's row went with its run");
}

/// A fetch let go: gone, read no more.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE)")]
async fn a_fetch_let_go_is_gone() {
    let f = fetching("tf-drop").await;
    let (id, view) = fetched(&f).await;
    assert_eq!(view["state"], "passed", "{view}");
    let path = format!("/api/track-fetch/{id}");
    let (status, _) = f.w.json(&f.root, Method::DELETE, &path, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, gone) = f.w.json(&f.root, Method::GET, &path, Value::Null).await;
    assert!(status.is_client_error(), "{status} {gone}");
}

/// MusicBrainz' stand-in answers as MusicBrainz does: its release, read with its recordings, credits and release group, shaped as
/// the answer recorded from the service (`recorded`). AcoustID's waits for a recording made with a key (the owner's).
#[test]
fn the_fetchs_musicbrainz_stand_in_answers_as_recorded() {
    let recorded = cratarr_core::app::recorded::recorded("musicbrainz/release-inc-recordings-artist-credits-release-groups");
    assert_eq!(cratarr_core::app::recorded::unlike(&release(), &recorded), Vec::<String>::new());
}

/// The bulk intake's queue as the Library page reads it.
async fn intake(f: &Fetching) -> Value {
    let (status, view) = f.w.json(&f.root, Method::GET, "/api/track-intake", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    view
}

/// The worker's round on this server's queue (the tests' own: the runner holds one schedule of a kind in a process).
async fn intake_round(f: &Fetching) {
    cratarr_requests::app::track_intake::round_for_tests(&f.w.app.bulk_queue, &f.w.app, crate::run::job::Job::for_tests()).await;
}

/// Tide Tables' missing track queued, searched, found and approved in the bulk intake: its round adds it next.
async fn approved(f: &Fetching) {
    let view = queued_and_searched(f).await;
    let id = view["items"][0]["id"].as_str().unwrap_or_else(|| panic!("{view}")).to_string();
    let (status, ticked) = f.w.json(&f.root, Method::POST, "/api/track-intake/approve", json!({ "items": [{ "id": id }] })).await;
    assert_eq!((status, ticked["items"][0]["state"].as_str()), (StatusCode::OK, Some("approved")), "{ticked}");
}

/// Tide Tables' missing track queued in the bulk intake (its release read first, as an open reads it) and searched by the worker's
/// round: the queue after it.
async fn queued_and_searched(f: &Fetching) -> Value {
    release_read(f).await;
    let (status, queued) = f.w.json(&f.root, Method::POST, "/api/track-intake", json!({ "albums": [f.album] })).await;
    assert_eq!(status, StatusCode::OK, "{queued}");
    let items = |v: &Value| v["items"].as_array().map(|i| i.iter().map(|i| (i["recording"].as_str().map(str::to_string), i["state"].as_str().map(str::to_string))).collect::<Vec<_>>());
    assert_eq!(items(&queued), Some(vec![(Some(RECORDINGS[0].to_string()), Some("queued".to_string()))]), "track 1 only: {queued}");
    intake_round(f).await;
    intake(f).await
}

/// An album's missing tracks queued in the bulk intake and searched in turn: Slack Water found on Soulseek, the peer's file its one
/// candidate, preselected; an add naming no album refused.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE)")]
async fn an_albums_missing_tracks_are_queued_and_searched() {
    let f = fetching("ti-search").await;
    let (status, refused) = f.w.json(&f.root, Method::POST, "/api/track-intake", json!({ "albums": [] })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
    let view = queued_and_searched(&f).await;
    let item = &view["items"][0];
    assert_eq!(item["state"], "found", "{view}");
    let files: Vec<&str> = item["candidates"].as_array().unwrap_or_else(|| panic!("{view}")).iter().filter_map(|c| c["file"].as_str()).collect();
    assert_eq!(files, [OFFERED], "{view}");
    assert_eq!(item["chosen"], item["candidates"][0]["id"], "the best preselected: {view}");
}

/// A found track approved in the bulk intake: fetched, checked by AcoustID as the release's own recording and added into its album
/// by the worker's round; the finished items then cleared.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE)")]
async fn a_found_track_is_approved_fetched_and_added() {
    let f = fetching("ti-add").await;
    approved(&f).await;
    intake_round(&f).await;
    let view = intake(&f).await;
    assert_eq!(view["items"][0]["state"], "added", "{view}");
    let dir = f.w.dir().join(TIDE_TABLES.artist).join(TIDE_TABLES.album);
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.contains(TIDE_TABLES.tracks[0].0)).collect();
    assert_eq!(names.len(), 1, "Slack Water in Tide Tables: {names:?}");
    let (status, _) = f.w.json(&f.root, Method::DELETE, "/api/track-intake", Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(intake(&f).await["items"], json!([]), "the finished cleared");
}

/// The bulk intake's Add (its round's) and its fetch's row go together (S11): a stop just after its run is kept, its item Added
/// with it, leaves no row of the fetch.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE)")]
async fn a_rounds_add_and_its_fetchs_row_go_together() {
    let f = fetching("ti-add-stop").await;
    approved(&f).await;
    let journal = f.w.app.journal.clone();
    let had = stop_after_a_new_run(&journal);
    intake_round(&f).await;
    stop_lifted(&journal);
    let view = intake(&f).await;
    assert_eq!(view["items"][0]["state"], "added", "{view}");
    assert_eq!(journal.file_runs_since(0).unwrap().len(), had + 1, "its run kept: {view}");
    assert_eq!(fetch_rows(&journal), Vec::<String>::new(), "the fetch's row went with its run");
}

/// A track Soulseek has not: not found, searched again only at its next time; searched now, queued at once; then dropped.
#[tokio::test]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE)")]
async fn a_track_not_found_is_searched_now_and_dropped() {
    let f = fetching_offering("ti-none", Vec::new()).await;
    let view = queued_and_searched(&f).await;
    let item = &view["items"][0];
    assert_eq!(item["state"], "none", "{view}");
    assert!(item["due"].as_i64().is_some_and(|d| d > 0), "searched again later: {view}");
    let id = item["id"].as_str().unwrap_or_else(|| panic!("{view}")).to_string();
    let (status, now) = f.w.json(&f.root, Method::POST, &format!("/api/track-intake/{id}/now"), Value::Null).await;
    assert_eq!((status, now["items"][0]["state"].as_str(), now["items"][0]["due"].as_i64()), (StatusCode::OK, Some("queued"), Some(0)), "{now}");
    let (status, _) = f.w.json(&f.root, Method::DELETE, &format!("/api/track-intake/{id}"), Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(intake(&f).await["items"], json!([]), "dropped");
}

/// Cratarr's own folder in slskd's completed downloads (`slskd::FOLDER`), Tide Tables' Slack Water and Neap in a folder of the
/// user's there, as the gate's clean case has them (tagged, 5 s and 4 s), beside a picture and a hidden file. That folder.
fn files_put(f: &Fetching) -> PathBuf {
    let own = f.w.dir().join("slskd-downloads").join(cratarr_fetchers::slskd::FOLDER).join(TIDE_TABLES.folder());
    std::fs::create_dir_all(&own).unwrap();
    let from = gate_cases_once().join(CLEAN).join(TIDE_TABLES.folder());
    for n in [1, 2] {
        std::fs::copy(from.join(TIDE_TABLES.file(n)), own.join(TIDE_TABLES.file(n))).unwrap();
    }
    std::fs::write(own.join("cover.jpg"), "a picture").unwrap();
    std::fs::write(own.join(format!(".{}", TIDE_TABLES.file(3))), "hidden").unwrap();
    own
}

/// The files in Cratarr's Soulseek folder a track can be taken from, as listed: each its path, title, artist, album, number and
/// length (in whole seconds), in the order given.
fn files_listed(files: &Value) -> Vec<Value> {
    let listed = files.as_array().unwrap_or_else(|| panic!("a list: {files}"));
    listed.iter().map(|f| json!([f["path"], f["title"], f["artist"], f["album"], f["trackNo"], f["durationSecs"].as_f64().map(f64::round)])).collect()
}

/// The files in Cratarr's Soulseek folder: Slack Water and Neap in path order, each as its tags and length have it, the picture and
/// the hidden file left out; asked for "neap", Neap first.
#[tokio::test]
async fn the_files_in_cratarrs_soulseek_folder_are_listed() {
    let f = fetching("tf-files").await;
    files_put(&f);
    let at = |n: usize| format!("{}/{}", TIDE_TABLES.folder(), TIDE_TABLES.file(n));
    let file = |n: usize| json!([at(n), TIDE_TABLES.tracks[n - 1].0, TIDE_TABLES.artist, TIDE_TABLES.album, n, f64::from(TIDE_TABLES.tracks[n - 1].1)]);
    let (status, files) = f.w.json(&f.root, Method::GET, "/api/track-files", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{files}");
    assert_eq!(files_listed(&files), [file(1), file(2)], "{files}");
    let (status, files) = f.w.json(&f.root, Method::GET, "/api/track-files?q=neap", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{files}");
    assert_eq!(files_listed(&files), [file(2), file(1)], "{files}");
}

/// A file in Cratarr's Soulseek folder taken as Tide Tables' missing Slack Water: copied, checked by AcoustID as the release's own
/// recording and passed, the original left where it was; a path leading out of the folder, or a picture, refused, saying so.
#[tokio::test]
async fn a_file_in_cratarrs_soulseek_folder_is_fetched_and_checked() {
    let f = fetching("tf-file").await;
    let own = files_put(&f);
    release_read(&f).await;
    let take = |path: String| json!({ "path": path, "album": { "source": "cratarr", "id": f.album }, "recording": RECORDINGS[0] });
    let refusals = [("../slack.flac".to_string(), "Not a file in Cratarr's Soulseek folder"), (format!("{}/cover.jpg", TIDE_TABLES.folder()), "Only FLAC and MP3 files are taken in")];
    for (path, words) in refusals {
        let (status, refused) = f.w.json(&f.root, Method::POST, "/api/track-files/fetch", take(path.clone())).await;
        assert_eq!((status, &refused["error"]), (StatusCode::CONFLICT, &json!(words)), "{path}: {refused}");
    }
    let (status, started) = f.w.json(&f.root, Method::POST, "/api/track-files/fetch", take(format!("{}/{}", TIDE_TABLES.folder(), TIDE_TABLES.file(1)))).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let id = started["id"].as_str().unwrap_or_else(|| panic!("its id: {started}")).to_string();
    let view = until(&f.w, &f.root, &format!("/api/track-fetch/{id}"), |v| v["state"] == "passed" || v["state"] == "refused").await;
    assert_eq!(view["state"], "passed", "{view}");
    assert!(own.join(TIDE_TABLES.file(1)).is_file(), "the original stays");
}
