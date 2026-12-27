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
//!
//! From 0.20.2 (the owner, 2026-12-26: "Look first, then add everything") a Keep's damaged track is an item too (`Mends`): a better
//! copy of the file it is, searched by that file's own names and length, the best found ticked by itself, as the Keep was the yes to
//! it; heard as every other; put in the damaged file's place on the one path; and the Keep that waits is told.

use std::sync::Mutex;
use std::time::Duration;

use anyhow::Result;
use serde::Serialize;

use crate::app::requests_host::RequestsHost;
use crate::{app::soulseek::CHECK_AGAIN, app::soulseek::SLSKD_AGAIN};
use crate::{app::track_fetch::Fetching, app::track_fetch::Searching};
use cratarr_outside::app::turn::{class, said};
use cratarr_domain::failures::Failure;
use cratarr_store::{intake::ItemRow, intake::StepRow};
use cratarr_store::journal::Journal;
use cratarr_fetchers::slskd::Candidate;

/// Between two searches: gentle with Soulseek.
const PACE: Duration = Duration::from_secs(3);
/// A search is followed this long at most, a fetch this long (slskd's queues can be slow).
const SEARCH_AT_MOST: Duration = Duration::from_secs(120);
const FETCH_AT_MOST: Duration = Duration::from_secs(45 * 60);
/// Candidates an item shows, best first.
const SHOWN: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, serde::Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "IntakeState"))]
#[serde(rename_all = "lowercase")]
pub enum State {
    Queued,
    Searching,
    Found,
    None,
    Failed,
    Approved,
    Fetching,
    Checking,
    Added,
    Refused,
}

impl State {
    /// Whether nothing more happens to it (one not found is searched again later: not finished).
    fn finished(self) -> bool {
        matches!(self, State::Failed | State::Added | State::Refused)
    }
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AlbumRef {
    pub source: String,
    pub id: String,
    pub title: String,
    pub artist: String,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "IntakeItem"))]
pub struct Item {
    pub id: String,
    #[cfg_attr(test, ts(inline))]
    pub album: AlbumRef,
    pub disc: u32,
    pub position: u32,
    pub title: String,
    pub recording: String,
    pub state: State,
    #[serde(skip_deserializing)]
    pub candidates: Vec<Candidate>,
    /// The candidate preselected (the best), or the one approved.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub chosen: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub why: Option<String>,
    /// Added: its run's Undo (Changes to files, decision 0092's writers' map: a run per approval).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub undo: Option<String>,
    /// Users who failed this track: never asked for it again.
    #[serde(default)]
    pub failed: Vec<String>,
    /// Searches in a row that found nothing, and when it is searched again (epoch s; 0 or unreadable: due). One held for its
    /// source (TN) waits for this too, at whatever step it holds.
    #[serde(default)]
    pub misses: u32,
    #[serde(default)]
    pub due: i64,
    /// Its files set aside, with why.
    #[serde(default)]
    pub set_aside: Vec<String>,
    #[serde(skip)]
    pub search: Option<String>,
    #[serde(skip)]
    pub fetch: Option<String>,
    /// Who asked (decision 0051): the administrator whose route queued it; none where 0.17 kept none.
    #[serde(skip)]
    pub asked_by: Option<String>,
    /// Held for its source (TN.1): the class of what it met, `paused` or `away`, while it holds.
    #[serde(skip)]
    pub failure: Option<String>,
    /// The damaged track of a waiting Keep it is a good copy for; none, an album's missing track.
    #[serde(skip)]
    pub mends: Option<Mends>,
}

/// A damaged track a Keep waits for, as the library has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Mends {
    /// The queued Keep.
    pub job: u64,
    /// The library's track, whose file the good copy replaces.
    pub track: String,
    pub artist: String,
    pub length_ms: Option<i64>,
}

impl Item {
    /// A track of `album` at `place` (its disc and position), queued: nothing done for it yet.
    fn queued(id: String, album: AlbumRef, place: (u32, u32), title: String, recording: String) -> Self {
        Self {
            id,
            album,
            disc: place.0,
            position: place.1,
            title,
            recording,
            state: State::Queued,
            candidates: Vec::new(),
            chosen: None,
            why: None,
            undo: None,
            failed: Vec::new(),
            misses: 0,
            due: 0,
            set_aside: Vec::new(),
            search: None,
            fetch: None,
            asked_by: None,
            failure: None,
            mends: None,
        }
    }

    /// What it is fetched as where it mends a track: a better copy of it (`Wanted::replace`), its recording the file's own where it
    /// names one.
    fn wanted(&self) -> Option<crate::app::track_fetch::Wanted> {
        let m = self.mends.as_ref()?;
        let track = crate::app::track_fetch::track_for(self.disc, self.position, &self.title, &m.artist, m.length_ms, &self.recording);
        Some(crate::app::track_fetch::Wanted { album: self.album.id.clone(), track, replace: Some(m.track.clone()) })
    }
}

#[derive(Debug, Default, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, rename = "Intake"))]
pub struct View {
    pub running: bool,
    pub items: Vec<Item>,
}

#[derive(Default, Serialize, serde::Deserialize)]
pub struct Queue {
    #[serde(skip)]
    running: bool,
    pub next: u64,
    pub items: Vec<Item>,
    /// Each item's rows as last written: an item is written again only where they differ.
    #[serde(skip)]
    kept: std::collections::HashMap<String, (ItemRow, Vec<StepRow>)>,
}

/// The bulk queue's items on rows (DI01).
pub const KIND: &str = "bulk";
/// The worker's schedule on the runner (SCENARIOS-RN2 RN2.1): a look this often for what waited for its time, and at once whenever a
/// route queues, ticks or asks.
pub const WORKER_EVERY: Duration = Duration::from_secs(5);

/// The bulk queue of one server (G2.3: no locator): Soulseek's handle of that server (its slskd, its journal, which keeps the queue's
/// rows), and the queue as read from them. Made in `App::new` beside the handle; its worker's schedule holds it (`start::loops`).
pub struct BulkQueue {
    soulseek: std::sync::Arc<crate::app::soulseek::Soulseek>,
    /// The queue as its server's journal's rows hold it, read at first use.
    pub queue: Mutex<Option<Queue>>,
    /// The app its adds are runs of (Changes to files), as the routes that start the worker give it (weakly: the app holds this).
    host: std::sync::OnceLock<std::sync::Weak<dyn RequestsHost>>,
}

impl BulkQueue {
    /// The bulk queue of the server `soulseek` fetches for.
    pub fn of(soulseek: std::sync::Arc<crate::app::soulseek::Soulseek>) -> Self {
        Self { soulseek, queue: Mutex::new(None), host: std::sync::OnceLock::new() }
    }

    /// Soulseek's handle of its server (its slskd, its journal).
    pub fn soulseek(&self) -> &std::sync::Arc<crate::app::soulseek::Soulseek> {
        &self.soulseek
    }

    /// The queue changed by `f`, its rows written.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn queue<T>(&self, f: impl FnOnce(&mut Queue) -> T) -> T {
        queue(self, f)
    }
}

/// Where the queue is kept: the journal of its server (none without one).
pub fn journal(bulk: &BulkQueue) -> Option<std::sync::Arc<Journal>> {
    bulk.soulseek.journal()
}

/// What a bulk item keeps beside its state and its steps.
#[derive(Serialize, serde::Deserialize)]
struct Fields {
    album: AlbumRef,
    disc: u32,
    position: u32,
    title: String,
    recording: String,
    #[serde(default)]
    candidates: Vec<Candidate>,
    /// Each candidate's file as offered, in its order.
    #[serde(default)]
    offered: Vec<cratarr_fetchers::slskd::Offered>,
    chosen: Option<usize>,
    why: Option<String>,
    undo: Option<String>,
    #[serde(default)]
    failed: Vec<String>,
    #[serde(default)]
    set_aside: Vec<String>,
    search: Option<String>,
    fetch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mends: Option<Mends>,
}

/// The step an item is at, by its state: the one its next time is kept on.
fn step_at(s: State) -> &'static str {
    match s {
        State::Queued | State::Searching | State::Found | State::None | State::Failed => "search",
        State::Approved | State::Fetching => "fetch",
        State::Checking | State::Added | State::Refused => "check",
    }
}

/// A step's state, by the item's.
fn step_state(step: &str, s: State) -> &'static str {
    let order = |n: &str| ["search", "fetch", "check"].iter().position(|x| *x == n).unwrap_or(0);
    let (at, me) = (order(step_at(s)), order(step));
    match s {
        _ if me < at => "done",
        State::Searching | State::Fetching | State::Checking if me == at => "running",
        State::Found if me == at => "done",
        State::Failed | State::Refused if me == at => "failed",
        State::Added => "done",
        _ => "to_do",
    }
}

/// An item as its rows: its state and who asked, its own fields, and its steps up to the one it is at, that one holding its next
/// time; the search its misses (R5: one column each).
pub fn rows_of(i: &Item, seq: i64) -> (ItemRow, Vec<StepRow>) {
    let fields = Fields {
        album: i.album.clone(),
        disc: i.disc,
        position: i.position,
        title: i.title.clone(),
        recording: i.recording.clone(),
        candidates: i.candidates.clone(),
        offered: i.candidates.iter().map(|c| c.offered.clone()).collect(),
        chosen: i.chosen,
        why: i.why.clone(),
        undo: i.undo.clone(),
        failed: i.failed.clone(),
        set_aside: i.set_aside.clone(),
        search: i.search.clone(),
        fetch: i.fetch.clone(),
        mends: i.mends.clone(),
    };
    let at = step_at(i.state);
    let steps = ["search", "fetch", "check"]
        .into_iter()
        .take_while(|s| *s != at)
        .chain([at])
        .map(|step| {
            let here = step == at;
            // Held for its source (TN.7): at its step, its class kept with it, no try counted.
            let held = here && i.due > 0 && i.why.is_some() && i.failure.is_some();
            StepRow {
                step: step.into(),
                state: if held { "held".into() } else { step_state(step, i.state).into() },
                // A search's misses; a fetch's users failed; a check's files set aside: a hold is none of them.
                tries: match step {
                    "search" => i.misses,
                    "fetch" => i.failed.len() as u32,
                    _ => i.set_aside.len() as u32,
                },
                failure: if held { i.failure.clone() } else { None },
                why: None,
                next_at: if here { i.due } else { 0 },
                ..Default::default()
            }
        })
        .collect();
    let item = ItemRow {
        id: i.id.clone(),
        kind: KIND.into(),
        seq,
        state: serde_json::to_value(i.state).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
        asked_by: i.asked_by.clone(),
        fields: serde_json::to_value(fields).unwrap_or_default(),
    };
    (item, steps)
}

/// An item read from its rows. None where its fields cannot be read.
pub fn item_of(row: &ItemRow, steps: &[StepRow]) -> Option<Item> {
    let f: Fields = serde_json::from_value(row.fields.clone()).ok()?;
    let state: State = serde_json::from_value(serde_json::Value::String(row.state.clone())).ok()?;
    let at = steps.iter().find(|s| s.step == step_at(state));
    let candidates = f.candidates.into_iter().zip(f.offered.into_iter().chain(std::iter::repeat_with(Default::default))).map(|(c, offered)| Candidate { offered, ..c }).collect();
    Some(Item {
        id: row.id.clone(),
        album: f.album,
        disc: f.disc,
        position: f.position,
        title: f.title,
        recording: f.recording,
        state,
        candidates,
        chosen: f.chosen,
        why: f.why,
        undo: f.undo,
        failed: f.failed,
        misses: steps.iter().find(|s| s.step == "search").map_or(0, |s| s.tries),
        due: at.map_or(0, |s| s.next_at),
        set_aside: f.set_aside,
        search: f.search,
        fetch: f.fetch,
        asked_by: row.asked_by.clone(),
        failure: at.and_then(|s| s.failure.clone()),
        mends: f.mends,
    })
}

/// What writes an item's rows as Added in its run's own transaction (R2), given the run's Undo; and where those rows are left once
/// written (none: the transaction was not kept).
pub type Written = std::sync::Arc<Mutex<Option<(ItemRow, Vec<StepRow>)>>>;

pub fn added_also(item: Item) -> (cratarr_store::intake::Also, Written) {
    let rows: Written = std::sync::Arc::new(Mutex::new(None));
    let r = rows.clone();
    let also: cratarr_store::intake::Also = Box::new(move |journal, tx, undo| {
        let done = Item { state: State::Added, undo: Some(undo.to_string()), fetch: None, ..item };
        let written = rows_of(&done, seq_of(&done.id));
        journal.keep_items(tx, KIND, None, std::slice::from_ref(&written), &[])?;
        *r.lock().unwrap_or_else(|e| e.into_inner()) = Some(written);
        Ok(())
    });
    (also, rows)
}

/// The id's number: an item's place in the queue.
pub fn seq_of(id: &str) -> i64 {
    id.rsplit('-').next().and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// The queue as a start reads it from its rows (DI05): candidates and ticks kept, a fetch under way followed again by its batch; only
/// a search cut off goes back to Queued (its slskd search went with the stop), at its time where it was held (TN.9).
fn load(journal: Option<&Journal>) -> Queue {
    let mut q = Queue::default();
    let Some(j) = journal else { return q };
    match j.intake(KIND) {
        Ok((next, items)) => {
            q.next = next;
            for (row, steps) in items {
                match item_of(&row, &steps) {
                    Some(mut i) => {
                        if i.state == State::Searching {
                            i.state = State::Queued;
                        }
                        q.kept.insert(i.id.clone(), (row, steps));
                        q.items.push(i);
                    }
                    None => tracing::warn!(target: "library", item = %row.id, "a bulk item's row cannot be read: left as it is"),
                }
            }
        }
        Err(e) => tracing::warn!(target: "library", "the track intake's queue cannot be read: {e:#}"),
    }
    q
}

/// The items whose rows differ from those last written, and those gone: written in one transaction (each item's row as it changes,
/// never the whole queue). On a failure nothing is taken as written, so the next change writes it again.
fn write(bulk: &BulkQueue, q: &mut Queue) {
    let Some(j) = journal(bulk) else { return };
    let rows: Vec<(ItemRow, Vec<StepRow>)> = q.items.iter().map(|i| rows_of(i, seq_of(&i.id))).collect();
    let changed: Vec<(ItemRow, Vec<StepRow>)> = rows.iter().filter(|r| q.kept.get(&r.0.id) != Some(*r)).cloned().collect();
    let gone: Vec<String> = q.kept.keys().filter(|id| !q.items.iter().any(|i| &i.id == *id)).cloned().collect();
    let next_kept = j.mark(&format!("next:{KIND}")).ok().flatten().and_then(|n| n.parse::<u64>().ok());
    if changed.is_empty() && gone.is_empty() && next_kept == Some(q.next) {
        return;
    }
    match j.write_blocking(|tx| j.keep_items(tx, KIND, Some(q.next), &changed, &gone)) {
        Ok(()) => {
            for id in &gone {
                q.kept.remove(id);
            }
            for r in changed {
                q.kept.insert(r.0.id.clone(), r);
            }
        }
        Err(e) => tracing::warn!(target: "library", "the track intake's queue could not be kept: {e:#}"),
    }
}

pub fn queue<T>(bulk: &BulkQueue, f: impl FnOnce(&mut Queue) -> T) -> T {
    let mut g = bulk.queue.lock().unwrap_or_else(|e| e.into_inner());
    let q = g.get_or_insert_with(|| load(journal(bulk).as_deref()));
    let out = f(q);
    write(bulk, q);
    out
}

/// An item's rows as one write made them (its Add with its run, R2): taken as written, nothing written again.
pub fn written(bulk: &BulkQueue, id: &str, rows: (ItemRow, Vec<StepRow>), f: impl FnOnce(&mut Item)) {
    let mut g = bulk.queue.lock().unwrap_or_else(|e| e.into_inner());
    let q = g.get_or_insert_with(|| load(journal(bulk).as_deref()));
    if let Some(i) = q.items.iter_mut().find(|i| i.id == id) {
        f(i);
    }
    q.kept.insert(id.to_string(), rows);
    write(bulk, q);
}

/// The store's time (epoch s), for the tests still on its pin; the queue reads its App's (`Soulseek::now`).
#[cfg(any(test, feature = "test-utils"))]
pub fn now() -> i64 {
    cratarr_core::app::moment::now_secs()
}

pub fn with_item(bulk: &BulkQueue, id: &str, f: impl FnOnce(&mut Item)) {
    queue(bulk, |q| {
        if let Some(i) = q.items.iter_mut().find(|i| i.id == id) {
            f(i);
        }
    });
}

pub fn view(bulk: &BulkQueue) -> View {
    queue(bulk, |q| View { running: q.running, items: q.items.clone() })
}

/// The bulk queue's work as the runner's jobs (Health › Activity, RN's DS6 and AC8): each item searching, fetching or checking, or
/// waiting for its time or its source, read from the same fields its rows hold (its step's next time and tries), so the item, its
/// rows and Activity say one thing. One found waits for a tick and one finished is no job.
pub fn activity(bulk: &BulkQueue) -> Vec<cratarr_runner::Row> {
    let now = bulk.soulseek().now();
    queue(bulk, |q| q.items.iter().filter_map(|i| job_of(i, now)).collect())
}

/// An item as a job, where it is one.
fn job_of(i: &Item, now: i64) -> Option<cratarr_runner::Row> {
    use cratarr_runner::{State as Job, Wait};
    let step = step_at(i.state);
    let held = i.due > now && i.why.is_some() && i.failure.is_some();
    let state = match i.state {
        State::Found | State::Failed | State::Added | State::Refused => return None,
        _ if held => Job::Waiting,
        State::Searching | State::Fetching | State::Checking => Job::Running,
        _ if i.due > now => Job::Scheduled,
        _ => Job::Waiting,
    };
    let tries = match step {
        "search" => i.misses,
        "fetch" => i.failed.len() as u32,
        _ => i.set_aside.len() as u32,
    };
    let what = match i.state {
        State::Searching => "Searching",
        State::Fetching => "Fetching",
        State::Checking => "Checking",
        State::Approved => "Waits to be fetched",
        _ => "Waits to be searched",
    };
    Some(cratarr_runner::Row {
        id: format!("intake:{}", i.id),
        kind: format!("intake:{step}"),
        state,
        what: what.into(),
        detail: Some(format!("{} – {} · {}. {}", i.album.artist, i.album.title, i.position, i.title)),
        done: None,
        of: None,
        unit: None,
        waits: held.then(|| Wait { what: i.why.clone().unwrap_or_default(), until: Some(i.due), source: None }),
        at: (i.due > 0).then_some(i.due),
        last: None,
        tries: Some(tries),
        whose: i.asked_by.clone(),
        started: 0,
        finished: None,
    })
}

/// What the worker does next: an approved file first (what the administrator is waiting for), or one a restart found fetching
/// (followed again by its batch), else the next search; neither before its time where it holds for its source (TN.7).
#[derive(Debug, PartialEq)]
pub enum Next {
    Fetch(String),
    Search(String),
}

pub fn next_of(items: &[Item], now: i64) -> Option<Next> {
    let due = |i: &&Item| i.due <= now;
    // Approved, or held at its check: its tick taken up.
    if let Some(i) = items.iter().filter(due).find(|i| matches!(i.state, State::Approved | State::Checking | State::Fetching)) {
        return Some(Next::Fetch(i.id.clone()));
    }
    items
        .iter()
        .filter(due)
        .find(|i| i.state == State::Queued)
        .or_else(|| items.iter().filter(due).filter(|i| i.state == State::None).min_by_key(|i| i.due))
        .map(|i| Next::Search(i.id.clone()))
}

/// How long until something waits no more when nothing is due now: the first of what waits for its time (a track not found, or one
/// held for its source), a minute at most. None when nothing waits. The worker's schedule takes each up at its look once its time has
/// come (`WORKER_EVERY` at most after it): the tests read the waits here.
pub fn wake_in(items: &[Item], now: i64) -> Option<Duration> {
    items
        .iter()
        .filter(|i| matches!(i.state, State::None | State::Queued | State::Approved | State::Checking | State::Fetching))
        .map(|i| (i.due - now).clamp(1, 60))
        .min()
        .map(|secs| Duration::from_secs(secs as u64))
}

/// At a start (DI05): the queue read from its rows and its worker woken where anything waits (a fetch under way followed again by
/// its batch, a tick taken up, a search at its time).
pub fn resume<H: RequestsHost>(bulk: &std::sync::Arc<BulkQueue>, app: &std::sync::Arc<H>) {
    let host: std::sync::Arc<dyn RequestsHost> = app.clone();
    let _ = bulk.host.set(std::sync::Arc::downgrade(&host));
    if queue(bulk, |q| q.items.iter().any(|i| !i.state.finished() && i.state != State::Found)) {
        run();
    }
}

/// A track searched now, whatever its wait.
pub fn search_now<H: RequestsHost>(bulk: &std::sync::Arc<BulkQueue>, app: &std::sync::Arc<H>, id: &str) -> View {
    search_now_on(bulk, app.clone(), id)
}

/// `search_now`, on its host.
fn search_now_on(bulk: &std::sync::Arc<BulkQueue>, app: std::sync::Arc<dyn RequestsHost>, id: &str) -> View {
    let _ = bulk.host.set(std::sync::Arc::downgrade(&app));
    with_item(bulk, id, |i| {
        if matches!(i.state, State::None | State::Failed | State::Refused) {
            (i.state, i.due, i.why) = (State::Queued, 0, None);
        }
    });
    run();
    view(bulk)
}

/// After the chosen candidate's user failed: the item's next candidate of another user, approved by the same tick, else
/// searched again at once without that user. Whether there is a next one.
fn on_failed(i: &mut Item, why: String) -> bool {
    let Some(user) = i.chosen.and_then(|c| i.candidates.iter().find(|x| x.id == c)).map(|c| c.user.clone()) else {
        (i.state, i.why) = (State::Refused, Some(why));
        return false;
    };
    if !i.failed.contains(&user) {
        i.failed.push(user);
    }
    i.candidates.retain(|c| !i.failed.contains(&c.user));
    (i.why, i.fetch) = (Some(why), None);
    match i.candidates.first() {
        Some(c) => {
            (i.state, i.chosen) = (State::Approved, Some(c.id));
            true
        }
        None => {
            (i.state, i.chosen, i.due) = (State::Queued, None, 0);
            false
        }
    }
}

/// When a track whose source could not answer for it is taken up again, by the failure's class (TN.1): a pause at its deadline
/// (a moment on at least), the source away after `away` seconds. None where the failure says something of the user or the file,
/// or is not understood.
fn held_for(f: &Failure, now: i64, away: i64) -> Option<i64> {
    match f {
        Failure::Paused { until } => Some((*until).max(now + 1)),
        Failure::Away(_) => Some(now + away),
        _ => None,
    }
}

/// AcoustID could not be asked about the file, or slskd for it (away, or paused until a deadline): nothing is known of it or its
/// user, so no user failed, no try counts, and no next candidate is fetched by itself (TN.7, the owner's OQ-T4 (a)). The item
/// holds at its `step` (Queued, its tick's Approved, or Checking with its staged file) until `due`, saying why, and is taken up
/// again then under the same tick.
#[cfg(test)]
fn on_no_verdict(i: &mut Item, step: State, why: String, due: i64) {
    on_hold(i, step, why, due, "away");
}

/// `on_no_verdict`, its class (`paused` or `away`) kept with its step (RN's DQ2).
pub fn on_hold(i: &mut Item, step: State, why: String, due: i64, class: &str) {
    i.failure = Some(class.to_string());
    (i.state, i.why, i.due) = (step, Some(why), due);
    if step != State::Checking {
        i.fetch = None;
    }
}

/// A hold's class as its step keeps it.
pub fn class_word(f: &Failure) -> &'static str {
    match f {
        Failure::Paused { .. } => "paused",
        _ => "away",
    }
}

/// A search that met a failure of class `f`: held Queued where its source could not answer (slskd or MusicBrainz away, or paused),
/// no try counted (TN.7, TN.13); failed with why otherwise, as before.
fn search_failed(i: &mut Item, f: &Failure, why: Option<String>, now: i64) {
    match held_for(f, now, SLSKD_AGAIN) {
        Some(due) => on_hold(i, State::Queued, why.unwrap_or_default(), due, class_word(f)),
        None => (i.state, i.why) = (State::Failed, why),
    }
}

/// The albums' missing tracks (those of their release no file holds) queued, each once; the queue as it is now.
pub async fn add_albums<H: RequestsHost>(bulk: &std::sync::Arc<BulkQueue>, app: &std::sync::Arc<H>, albums: &[String], acting: &cratarr_domain::serve::who::Acting) -> Result<View> {
    add_albums_on(bulk, app.clone(), albums, acting).await
}

/// `add_albums`, on its host. Each album's release as its job kept it (LOOKUPS LK.0b: the add asks MusicBrainz nothing itself): its
/// missing tracks queued at once where kept, else once its job has read it (begun now, or the one running joined).
async fn add_albums_on(bulk: &std::sync::Arc<BulkQueue>, app: std::sync::Arc<dyn RequestsHost>, albums: &[String], acting: &cratarr_domain::serve::who::Acting) -> Result<View> {
    let _ = bulk.host.set(std::sync::Arc::downgrade(&app));
    let asked_by = (acting).account().map(ToString::to_string);
    for album in albums {
        let then = {
            let (a, by, bulk) = (album.clone(), asked_by.clone(), bulk.clone());
            move |release: cratarr_records::app::track_fetch_records::ReleaseView| {
                enqueue(&bulk, &a, &release, by);
                run();
            }
        };
        crate::app::track_fetch::when_read(bulk.soulseek(), album, then).await?;
    }
    run();
    Ok(view(bulk))
}

/// An album's missing tracks (those of its release no file holds) queued, each once.
fn enqueue(bulk: &BulkQueue, album: &str, release: &cratarr_records::app::track_fetch_records::ReleaseView, asked_by: Option<String>) {
    let own = cratarr_core::source::cratarr::KIND.id;
    let album = album.to_string();
    {
        queue(bulk, |q| {
            for t in release.tracks.iter().filter(|t| t.have.is_none()) {
                let there = q.items.iter().any(|i| i.album.id == *album && i.recording == t.recording && !i.state.finished());
                if there {
                    continue;
                }
                q.next += 1;
                let of = AlbumRef { source: own.to_string(), id: album.clone(), title: release.title.clone(), artist: release.artist.clone() };
                let item = Item::queued(format!("ti-{}", q.next), of, (t.disc, t.position), t.title.clone(), t.recording.clone());
                q.items.push(Item { asked_by: asked_by.clone(), ..item });
            }
        });
    }
}

/// The queue as a Keep asks it for a good copy of a damaged track (base's port, handed in at the top).
pub struct Mender(pub std::sync::Arc<BulkQueue>);

impl cratarr_base::app::good_copies::GoodCopies for Mender {
    fn look_for(&self, damaged: &cratarr_base::app::good_copies::Damaged) -> std::result::Result<(), String> {
        let bulk = &self.0;
        let item = mending(bulk, damaged).map_err(|e| said(&e))?;
        queue(bulk, |q| {
            // Once a Keep: asked again (a stop in between), the one under way goes on.
            if q.items.iter().any(|i| i.mends.as_ref().is_some_and(|m| m.job == damaged.job) && !i.state.finished()) {
                return;
            }
            q.next += 1;
            q.items.push(Item { id: format!("ti-{}", q.next), ..item });
        });
        run();
        Ok(())
    }

    fn let_go(&self, job: u64) {
        // At any step: a fetch under way finds its item gone at its end, and puts nothing in place.
        let gone = queue(&self.0, |q| {
            let at = q.items.iter().position(|i| i.mends.as_ref().is_some_and(|m| m.job == job) && !i.state.finished())?;
            Some(q.items.remove(at))
        });
        if let Some(f) = gone.and_then(|i| i.fetch) {
            crate::app::track_fetch::drop_fetch(self.0.soulseek(), &f);
        }
    }
}

/// The item that mends `damaged`: the library's track of that file, by its own names, place and length (a file cut short still says how
/// long it was), and the recording its tags name. Refused where Soulseek can't be asked, or where the record's own copy is another
/// (kept in Music already): a better copy goes into that one alone. Blocking.
fn mending(bulk: &BulkQueue, damaged: &cratarr_base::app::good_copies::Damaged) -> Result<Item> {
    use anyhow::Context as _;
    use cratarr_catalogue::catalogue_ext::CatalogueTags;
    let sk = bulk.soulseek();
    crate::app::track_fetch::slskd_on()?;
    crate::app::track_fetch::slskd_set(&*sk.userdata().context("Cratarr's own library is not open")?)?.context("Soulseek is not set up")?;
    let (library, catalogue) = (sk.index().context("Cratarr's own library is not open")?, sk.catalogue().context("Cratarr's own library is not open")?);
    let (tracks, _, artist, title) = cratarr_base::app::renumber_base::tracks_of_in(&library, &damaged.album)?;
    let track = tracks.iter().find(|t| t.place == damaged.file).context("the library doesn't know that file as the record's")?;
    let dir = damaged.file.1.rsplit_once('/').map_or("", |(dir, _)| dir);
    let read = catalogue.album_tags(cratarr_domain::ids::FolderKey::of_row(damaged.file.0), dir)?;
    let tags = cratarr_domain::naming::Tags(read.into_iter().find(|(rel, _)| *rel == damaged.file.1).map(|(_, t)| t).unwrap_or_default());
    let first = |names: [&str; 2]| names.iter().find_map(|n| tags.first(n)).map(str::to_string);
    let of = AlbumRef { source: cratarr_core::source::cratarr::KIND.id.to_string(), id: damaged.album.clone(), title, artist: artist.clone() };
    let recording = first(["musicbrainz_trackid", "musicbrainz_recordingid"]).filter(|m| cratarr_store::userdata::is_mbid(m)).unwrap_or_default();
    let item = Item::queued(String::new(), of, (track.disc.unwrap_or(1), track.track.unwrap_or(0)), track.title.clone(), recording);
    let mends = Mends { job: damaged.job, track: track.id.clone(), artist: first(["artist", "albumartist"]).unwrap_or(artist), length_ms: Some(i64::from(track.secs) * 1_000).filter(|ms| *ms > 0) };
    Ok(Item { asked_by: damaged.by.clone(), mends: Some(mends), ..item })
}

/// The Keep that waits for this item told how it ended, where it mends a track: a good copy in place, or why there is none.
async fn told_keep(bulk: &BulkQueue, mends: Option<&Mends>, put: std::result::Result<(), String>) {
    if let (Some(m), Some(host)) = (mends, bulk.host.get().and_then(std::sync::Weak::upgrade)) {
        host.good_copy(m.job, put).await;
    }
}

/// These found items approved (with the candidate given, else the one preselected); the queue as it is now.
pub fn approve<H: RequestsHost>(bulk: &std::sync::Arc<BulkQueue>, app: &std::sync::Arc<H>, picked: &[(String, Option<usize>)]) -> View {
    approve_on(bulk, app.clone(), picked)
}

/// `approve`, on its host.
fn approve_on(bulk: &std::sync::Arc<BulkQueue>, app: std::sync::Arc<dyn RequestsHost>, picked: &[(String, Option<usize>)]) -> View {
    let _ = bulk.host.set(std::sync::Arc::downgrade(&app));
    queue(bulk, |q| tick(q, picked));
    run();
    view(bulk)
}

/// These found items ticked: approved with the candidate given, else the one preselected.
pub fn tick(q: &mut Queue, picked: &[(String, Option<usize>)]) {
    for (id, candidate) in picked {
        if let Some(i) = q.items.iter_mut().find(|i| i.id == *id && i.state == State::Found) {
            let c = candidate.or(i.chosen).filter(|c| i.candidates.iter().any(|x| x.id == *c));
            if let Some(c) = c {
                (i.state, i.chosen) = (State::Approved, Some(c));
            }
        }
    }
}

/// One item dropped (its staged file with it); not while it is being fetched.
pub fn drop_item(bulk: &BulkQueue, id: &str) {
    let gone = queue(bulk, |q| {
        let at = q.items.iter().position(|i| i.id == id && !matches!(i.state, State::Fetching | State::Checking | State::Searching))?;
        Some(q.items.remove(at))
    });
    let Some(gone) = gone else { return };
    if let Some(f) = &gone.fetch {
        crate::app::track_fetch::drop_fetch(bulk.soulseek(), f);
    }
    // A Keep that waited for it waits no longer.
    if let (Some(m), Some(host)) = (gone.mends.filter(|_| !gone.state.finished()), bulk.host.get().and_then(std::sync::Weak::upgrade)) {
        cratarr_core::run::spawn(async move { host.good_copy(m.job, Err("it was taken off the list".into())).await });
    }
}

/// The finished items cleared.
pub fn clear_finished(bulk: &BulkQueue) {
    queue(bulk, |q| q.items.retain(|i| !i.state.finished()));
}

/// What the bulk queue asks of single-track intake (`track_fetch`) that needs the running server: a track's search started, a
/// candidate fetched, a check that had no verdict asked again, a file set aside, a passed file added. `Live` is the server's; the
/// tests' stands in, with fakes of slskd and AcoustID behind it.
pub trait Intake: Sync {
    fn search(&self, album: String, recording: String) -> impl Future<Output = Result<String>> + Send;
    /// A search for a good copy of a damaged track, by what its file says it is.
    fn search_for(&self, wanted: crate::app::track_fetch::Wanted) -> impl Future<Output = Result<String>> + Send;
    fn fetch(&self, search: String, candidate: usize) -> impl Future<Output = Result<String>> + Send;
    /// A fetch whose check had no verdict checked again on its staged file: whether there was one.
    fn check_again(&self, fetch: &str) -> bool;
    fn set_aside(&self, fetch: &str, why: &str) -> Option<String>;
    /// The file added to its album: its run's Undo. `also` writes in the run's own transaction, given its Undo (R2). `asked_by`: the
    /// account that queued it, whose run it is (A4); none, Cratarr's own.
    fn add(&self, fetch: String, also: cratarr_store::intake::Also, asked_by: Option<String>) -> impl Future<Output = Result<Option<String>>> + Send;
}

/// Single-track intake as the server of its queue runs it: Cratarr's own work, the queue's (no request's), as before (A2).
/// The queue as its round runs it, with the round's `Job` (H2: what its add builds the album with).
struct Live<'a>(&'a BulkQueue, cratarr_core::run::job::Job);

impl Intake for Live<'_> {
    fn search(&self, album: String, recording: String) -> impl Future<Output = Result<String>> + Send {
        let sk = self.0.soulseek().clone();
        async move { crate::app::track_fetch::search_reading(&sk, &album, &recording, &cratarr_domain::serve::who::Acting::Cratarr).await }
    }

    fn search_for(&self, wanted: crate::app::track_fetch::Wanted) -> impl Future<Output = Result<String>> + Send {
        let sk = self.0.soulseek().clone();
        async move { crate::app::track_fetch::search_for(&sk, wanted, &cratarr_domain::serve::who::Acting::Cratarr).await }
    }

    fn fetch(&self, search: String, candidate: usize) -> impl Future<Output = Result<String>> + Send {
        let (sk, by) = (self.0.soulseek().clone(), cratarr_outside::app::outside::By::job(self.0.soulseek().outside(), &self.1));
        async move { crate::app::track_fetch::fetch(&sk, &search, candidate, &cratarr_domain::serve::who::Acting::Cratarr, by).await }
    }

    fn check_again(&self, fetch: &str) -> bool {
        crate::app::track_fetch::check_again(self.0.soulseek(), fetch, cratarr_outside::app::outside::By::job(self.0.soulseek().outside(), &self.1))
    }

    fn set_aside(&self, fetch: &str, why: &str) -> Option<String> {
        crate::app::track_fetch::set_aside(self.0.soulseek(), fetch, why)
    }

    fn add(&self, fetch: String, also: cratarr_store::intake::Also, asked_by: Option<String>) -> impl Future<Output = Result<Option<String>>> + Send {
        let (host, by) = (self.0.host.get().and_then(std::sync::Weak::upgrade), cratarr_core::run::job::Builder::Job(self.1));
        let acting = self.0.soulseek().accounts().map_or(cratarr_domain::serve::who::Acting::Cratarr, |accounts| accounts.users.acting_as_stored(asked_by.as_deref()));
        // Added as the account that queued it (A4); its round's `Job` builds the album.
        async move { Ok(crate::app::track_fetch::add_with(host.ok_or_else(|| anyhow::anyhow!("Cratarr is starting"))?, &fetch, Some(also), &acting, by).await?.undo) }
    }
}

/// The worker woken: a route queued, ticked or asked. Process-wide until G2.1, the one worker's: a wake meant for another server's
/// queue makes this worker look at its own, which finds nothing due (harmless).
static WAKE: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// The worker woken: its schedule takes up what is due now. The server's start (`start::loops`) alone begins the schedule (RN2.1:
/// `loops()` begins schedules, never a feature its own loop); a route only wakes it, and leaves nothing of its own running.
fn run() {
    WAKE.notify_one();
}

/// The worker (SCENARIOS-RN2 RN2.1): a schedule on the runner, looked at every `WORKER_EVERY` and whenever a route wakes it, its round
/// a job only where an item is due now (`next_of`): it searches or fetches each due, a search at `PACE`, until none is due now; one
/// waiting for its time is taken up at a look once its time has come. One schedule of its kind.
pub fn schedule(bulk: &std::sync::Arc<BulkQueue>) -> std::result::Result<(), String> {
    // Its jobs are the runner's, read from the queue when Activity is (`activity`).
    let shown = bulk.clone();
    cratarr_runner::runner().provide(KIND, std::sync::Arc::new(move || activity(&shown)));
    let (asks, works) = (bulk.clone(), bulk.clone());
    let due = move || {
        let bulk = asks.clone();
        async move { queue(&bulk, |q| next_of(&q.items, bulk.soulseek().now())).map(|_| (KIND.to_string(), ())) }
    };
    let work = move |(), running: std::sync::Arc<cratarr_runner::Running>| {
        let (bulk, job) = (works.clone(), *running.job());
        async move {
            round(&bulk, job).await;
            Ok(())
        }
    };
    cratarr_runner::runner().every_with(KIND, cratarr_runner::When::every(WORKER_EVERY).woken(&WAKE), due, work)
}

/// The worker's round (`schedule`'s work): each item due now searched or fetched in turn, a search at `PACE`, until none is due.
async fn round(bulk: &BulkQueue, job: cratarr_core::run::job::Job) {
    queue(bulk, |q| q.running = true);
    while let Some(next) = queue(bulk, |q| next_of(&q.items, bulk.soulseek().now())) {
        match next {
            Next::Search(id) => {
                search(bulk, &id, job).await;
                tokio::time::sleep(PACE).await;
            }
            Next::Fetch(id) => fetch(bulk, &id, job).await,
        }
    }
    queue(bulk, |q| q.running = false);
}

/// One round of the worker on `app`'s own queue, as its schedule runs one (`round`), for a server's tests: the runner holds one
/// schedule of a kind in a process, so a test's server has its queue's round run by the test.
#[cfg(any(test, feature = "test-utils"))]
pub async fn round_for_tests<H: RequestsHost>(bulk: &std::sync::Arc<BulkQueue>, app: &std::sync::Arc<H>, job: cratarr_core::run::job::Job) {
    let host: std::sync::Arc<dyn RequestsHost> = app.clone();
    let _ = bulk.host.set(std::sync::Arc::downgrade(&host));
    round(bulk, job).await;
}

/// One item searched: its candidates kept, the best preselected.
async fn search(bulk: &BulkQueue, id: &str, job: cratarr_core::run::job::Job) {
    search_with(bulk, id, &Live(bulk, job)).await;
}

/// [`search`], its search started through `intake` (the tests' stands in for the server's).
pub async fn search_with<I: Intake>(bulk: &BulkQueue, id: &str, intake: &I) {
    let Some(item) = queue(bulk, |q| q.items.iter().find(|i| i.id == id).cloned()) else { return };
    with_item(bulk, id, |i| i.state = State::Searching);
    let begun = match item.wanted() {
        Some(wanted) => intake.search_for(wanted).await,
        None => intake.search(item.album.id.clone(), item.recording.clone()).await,
    };
    let sid = match begun {
        Ok(s) => s,
        Err(e) => {
            with_item(bulk, id, |i| search_failed(i, &class(&e), Some(said(&e)), bulk.soulseek().now()));
            return failed_for_good(bulk, id).await;
        }
    };
    let started = std::time::Instant::now();
    let seen = loop {
        match crate::app::track_fetch::search_view(bulk.soulseek(), &sid) {
            Some(v) if v.state != Searching::Searching => break Some(v),
            Some(_) if started.elapsed() < SEARCH_AT_MOST => tokio::time::sleep(Duration::from_secs(1)).await,
            _ => break None,
        }
    };
    with_item(bulk, id, |i| {
        i.search = Some(sid);
        let fresh: Vec<Candidate> = seen.as_ref().map(|v| v.candidates.iter().filter(|c| !i.failed.contains(&c.user)).take(SHOWN).cloned().collect()).unwrap_or_default();
        match seen {
            Some(v) if v.state == Searching::Failed => search_failed(i, &v.failure.unwrap_or(Failure::Other), v.why, bulk.soulseek().now()),
            Some(_) if !fresh.is_empty() => {
                i.candidates = fresh;
                // A Keep's own damaged track: the Keep was the yes to it.
                let ticked = if i.mends.is_some() { State::Approved } else { State::Found };
                (i.state, i.chosen, i.misses, i.why) = (ticked, i.candidates.first().map(|c| c.id), 0, None);
            }
            Some(_) => {
                i.misses += 1;
                i.failure = None;
                (i.state, i.due) = (State::None, bulk.soulseek().now() + crate::app::soulseek::wait_after(i.misses));
            }
            None => (i.state, i.why) = (State::Failed, Some("The search did not finish.".into())),
        }
    });
    failed_for_good(bulk, id).await;
}

/// The Keep told where the item that mends its track ended with nothing put in place.
async fn failed_for_good(bulk: &BulkQueue, id: &str) {
    let ended = queue(bulk, |q| q.items.iter().find(|i| i.id == id && matches!(i.state, State::Failed | State::Refused)).map(|i| (i.mends.clone(), i.why.clone())));
    if let Some((mends @ Some(_), why)) = ended {
        told_keep(bulk, mends.as_ref(), Err(why.unwrap_or_else(|| "it could not be fetched".into()))).await;
    }
}

/// One approved item fetched, gated and, passed, added to its album; one held at its check gated again on its staged file.
pub async fn fetch(bulk: &BulkQueue, id: &str, job: cratarr_core::run::job::Job) {
    fetch_with(bulk, id, &Live(bulk, job)).await;
}

/// [`fetch`], through `intake` (the tests' stands in for the server's).
pub async fn fetch_with<I: Intake>(bulk: &BulkQueue, id: &str, intake: &I) {
    let mends = queue(bulk, |q| q.items.iter().find(|i| i.id == id).and_then(|i| i.mends.clone()));
    fetch_step(bulk, id, intake).await;
    // Put in place: the Keep goes on. Ended without: it is told why.
    if queue(bulk, |q| q.items.iter().any(|i| i.id == id && i.state == State::Added)) {
        return told_keep(bulk, mends.as_ref(), Ok(())).await;
    }
    failed_for_good(bulk, id).await;
}

/// [`fetch_with`]'s step.
async fn fetch_step<I: Intake>(bulk: &BulkQueue, id: &str, intake: &I) {
    let Some((sid, candidate, held, under_way)) = queue(bulk, |q| {
        q.items.iter().find(|i| i.id == id).and_then(|i| {
            let under_way = i.fetch.clone().filter(|f| i.state == State::Fetching && crate::app::track_fetch::fetch_view(bulk.soulseek(), f).is_some());
            Some((i.search.clone()?, i.chosen?, i.fetch.clone().filter(|_| i.state == State::Checking), under_way))
        })
    }) else {
        return with_item(bulk, id, |i| (i.state, i.why) = (State::Failed, Some("Its search is gone; queue it again.".into())));
    };
    // Held at its check (TN.7): its staged file gated again, nothing fetched again. One gone meanwhile is fetched again. One a restart
    // found fetching is followed by its batch (DQ3): no new POST.
    let again = held.as_deref().is_some_and(|f| intake.check_again(f));
    let fid = match held {
        _ if under_way.is_some() => under_way.unwrap_or_default(),
        Some(f) if again => f,
        held => {
            if let Some(f) = held {
                crate::app::track_fetch::drop_fetch(bulk.soulseek(), &f);
            }
            with_item(bulk, id, |i| (i.state, i.fetch) = (State::Fetching, None));
            match intake.fetch(sid, candidate).await {
                Ok(f) => f,
                Err(e) => {
                    let why = said(&e);
                    let f = class(&e);
                    return with_item(bulk, id, |i| match held_for(&f, bulk.soulseek().now(), SLSKD_AGAIN) {
                        // slskd away or paused: nothing known of the user. Held at its tick, the same candidate taken up again later.
                        Some(due) => on_hold(i, State::Approved, why, due, class_word(&f)),
                        // The user refused it or is offline: the next candidate.
                        None => {
                            on_failed(i, why);
                        }
                    });
                }
            }
        }
    };
    with_item(bulk, id, |i| i.fetch = Some(fid.clone()));
    let started = std::time::Instant::now();
    let mut checked = again;
    let done = loop {
        match crate::app::track_fetch::fetch_view(bulk.soulseek(), &fid) {
            Some(v) if matches!(v.state, Fetching::Passed | Fetching::Refused) => break Some(v),
            Some(v) if started.elapsed() < FETCH_AT_MOST => {
                if v.state == Fetching::Checking {
                    checked = true;
                    with_item(bulk, id, |i| i.state = State::Checking);
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            _ => break None,
        }
    };
    // Refused before the check: the user failed (refused, an error, queued too long); after it: the file did, and is
    // set aside with why. Either way the next candidate. For want of an answer, neither did.
    if let Some(v) = done.as_ref().filter(|v| v.state == Fetching::Refused) {
        let why = v.why.clone().unwrap_or_else(|| "It failed".into());
        // No answer (slskd or AcoustID away, or paused): held at its check with its staged file, else at its tick (OQ-T4 (a)).
        let staged = crate::app::track_fetch::staged(bulk.soulseek(), &fid);
        if let Some(due) = v.failure.as_ref().and_then(|f| held_for(f, bulk.soulseek().now(), if staged { CHECK_AGAIN } else { SLSKD_AGAIN })) {
            let word = v.failure.as_ref().map_or("away", class_word);
            if staged {
                return with_item(bulk, id, |i| on_hold(i, State::Checking, why, due, word));
            }
            crate::app::track_fetch::drop_fetch(bulk.soulseek(), &fid);
            return with_item(bulk, id, |i| on_hold(i, State::Approved, why, due, word));
        }
        let aside = if checked { intake.set_aside(&fid, &why) } else { None };
        crate::app::track_fetch::drop_fetch(bulk.soulseek(), &fid);
        return with_item(bulk, id, |i| {
            if let Some(a) = aside {
                i.set_aside.push(a);
            }
            on_failed(i, why);
        });
    }
    match done {
        Some(v) if v.state == Fetching::Passed => {
            // The item as it is once added, its rows written in its run's own transaction (R2): both, or neither.
            let Some(added) = queue(bulk, |q| q.items.iter().find(|i| i.id == id).cloned()) else { return };
            let asked_by = added.asked_by.clone();
            let (also, rows) = added_also(added);
            match intake.add(fid.clone(), also, asked_by).await {
                Ok(undo) => match rows.lock().unwrap_or_else(|e| e.into_inner()).take() {
                    Some(r) => written(bulk, id, r, |i| (i.state, i.undo, i.fetch) = (State::Added, undo, None)),
                    None => with_item(bulk, id, |i| (i.state, i.undo, i.fetch) = (State::Added, undo, None)),
                },
                Err(e) => {
                    tracing::warn!(target: "library", item = %id, reason = %format!("{e:#}"), "a track was not added");
                    with_item(bulk, id, |i| (i.state, i.why) = (State::Refused, Some(said(&e))))
                }
            }
        }
        Some(v) => with_item(bulk, id, |i| (i.state, i.why) = (State::Refused, v.why)),
        None => {
            crate::app::track_fetch::drop_fetch(bulk.soulseek(), &fid);
            with_item(bulk, id, |i| {
                on_failed(i, "The fetch did not finish in time.".into());
            });
        }
    }
}

/// Test support, for the tests here and those moved up to the crates above (test-utils).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    // Shared with the tests of the crates above: idle where no test calls it.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]
    use super::*;

    pub fn item(id: &str, state: State) -> Item {
        let album = AlbumRef { source: "cratarr".into(), id: "al-1".into(), title: "A".into(), artist: "B".into() };
        Item { state, ..Item::queued(id.into(), album, (1, 1), "T".into(), format!("rec-{id}")) }
    }

    pub fn candidate(id: usize, user: &str) -> Candidate {
        Candidate {
            id,
            user: user.into(),
            file: "f.flac".into(),
            format: "flac".into(),
            lossless: true,
            bitrate: None,
            sample_rate: None,
            bit_depth: None,
            size: 1,
            length_ms: None,
            free_slot: true,
            queue: 0,
            speed: 1,
            offered: cratarr_fetchers::slskd::Offered { filename: "f.flac".into(), size: 1, extension: None, bit_rate: None, bit_depth: None, sample_rate: None, length: None, is_locked: false },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use super::testing::*;

    #[test]
    fn an_approved_file_goes_before_the_next_search_and_finished_ones_wait() {
        let items = [item("a", State::Added), item("b", State::Queued), item("c", State::Approved), item("d", State::Queued)];
        assert_eq!(next_of(&items, 0), Some(Next::Fetch("c".into())), "what the administrator approved first");
        assert_eq!(next_of(&items[..2], 0), Some(Next::Search("b".into())));
        assert_eq!(next_of(&[item("a", State::Found), item("b", State::Refused)], 0), None, "found waits for a tick: nothing goes in without one");
        assert!(State::Added.finished() && !State::Found.finished() && !State::None.finished(), "not found: searched again later");
    }

    #[test]
    fn a_track_not_found_is_searched_again_when_its_wait_is_over() {
        let mut none = item("n", State::None);
        none.due = 1_000;
        assert_eq!(next_of(std::slice::from_ref(&none), 999), None);
        assert_eq!(next_of(std::slice::from_ref(&none), 1_000), Some(Next::Search("n".into())));
        assert_eq!(next_of(&[none, item("q", State::Queued)], 5_000), Some(Next::Search("q".into())), "the queued first");
    }

    /// SK2.4 (kind 6): a Soulseek record, the bulk queue's ti-1 and root's single-track fetch start at once: their three POSTs go
    /// one after another through slskd's one lane, and the 429 one meets is asked again, never refused for it (today's "slskd would
    /// not fetch it: 429 …"). The bulk queue's POST is single-track fetch's (`track_intake::fetch` → `track_fetch::fetch`). The
    /// one-user rule is Soulseek's records' alone (SC02.9; the review of part 2, L2): ti-1, of the record's own peer, starts beside
    /// the record's download.
    #[tokio::test]
    async fn the_bulk_queue_and_single_tracks_wait_their_turn_in_slskds_lane() {
        let slskd = cratarr_fetchers::slskd::scripted::Scripted::new().slow(200).busy(1).hold_all(10.0).singles(&[r"z\07 Track.flac", r"z\03 Single.flac"]);
        let d = std::env::temp_dir().join(format!("cratarr-intake-lane-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        let sk = &Arc::new(crate::app::soulseek::Soulseek::without_server());
        crate::app::soulseek::picked_for_tests(sk, "ss-sk24", 9_024, "peer-a");
        let file = |name: &str| cratarr_fetchers::slskd::Offered { filename: format!(r"z\{name}"), size: 1, extension: None, bit_rate: None, bit_depth: None, sample_rate: None, length: None, is_locked: false };
        let client = slskd.client();
        let (record, bulk, single) = tokio::join!(
            crate::app::soulseek::start_for_tests(sk, "ss-sk24", &client, &d),
            crate::app::track_fetch::fetch_through_for_tests(sk, &client, d.clone(), d.join("ti-1"), "peer-a", file("07 Track.flac"), &cratarr_domain::serve::who::Acting::Cratarr, cratarr_outside::app::outside::By::for_tests()),
            crate::app::track_fetch::fetch_through_for_tests(sk, &client, d.clone(), d.join("single"), "peer-s", file("03 Single.flac"), &cratarr_domain::serve::who::Acting::Cratarr, cratarr_outside::app::outside::By::for_tests())
        );
        assert!(record, "the record under way");
        assert!(bulk.is_ok() && single.is_ok(), "neither refused for a 429: {bulk:?} {single:?}");
        assert!(slskd.never_overlapped() && slskd.violations().is_empty(), "{:?}", slskd.violations());
        let mut taken: Vec<String> = slskd.posts().into_iter().filter(|o| o.status == 200).map(|o| o.user).collect();
        taken.sort();
        assert_eq!(taken, ["peer-a", "peer-a", "peer-s"], "three POSTs, one after another");
        let record = crate::app::soulseek::item_for_tests(sk, "ss-sk24").and_then(|i| i.batch).unwrap();
        assert!(slskd.going().contains(&record), "ti-1 of peer-a taken while the record's batch of peer-a downloads");
        assert_eq!(slskd.posts().iter().filter(|o| o.status == 429).count(), 1, "the one 429 asked again");
        assert!(crate::app::soulseek::item_for_tests(sk, "ss-sk24").is_some_and(|i| i.why.is_none() && i.failed.is_empty()));
        std::fs::remove_dir_all(&d).ok();
    }

    /// Changed by design (TN.7, the owner's OQ-T4 (a)): a fetch with no verdict (AcoustID could not be asked) still blames no user
    /// and fetches no other candidate, but is no longer failed: it holds at its check, its fetch kept, until its time, and then the
    /// same tick's file is taken up again.
    #[test]
    fn a_fetch_with_no_verdict_blames_no_user_and_fetches_nothing_more() {
        let mut i = item("v", State::Checking);
        i.candidates = vec![candidate(0, "a"), candidate(1, "b")];
        i.chosen = Some(0);
        i.fetch = Some("f1".into());
        on_no_verdict(&mut i, State::Checking, "AcoustID could not be reached".into(), 1_000);
        assert_eq!((i.state, i.why.as_deref(), i.fetch.as_deref(), i.due), (State::Checking, Some("AcoustID could not be reached"), Some("f1"), 1_000));
        assert!(i.failed.is_empty() && i.set_aside.is_empty() && i.candidates.len() == 2, "no user held to it");
        assert_eq!(next_of(std::slice::from_ref(&i), 999), None, "nothing fetched by itself before its time");
        assert_eq!((next_of(std::slice::from_ref(&i), 1_000), i.chosen), (Some(Next::Fetch("v".into())), Some(0)), "then its own tick's file, no other candidate");
    }

    #[test]
    fn a_failed_user_hands_the_track_to_its_next_candidate_of_another_user() {
        let mut i = item("a", State::Fetching);
        (i.candidates, i.chosen) = (vec![candidate(0, "x"), candidate(1, "x"), candidate(2, "y")], Some(0));
        assert!(on_failed(&mut i, "x is offline".into()));
        assert_eq!((i.state, i.chosen, i.failed.clone(), i.candidates.len()), (State::Approved, Some(2), vec!["x".to_string()], 1), "x's other file too");
        assert!(!on_failed(&mut i, "queued too long".into()));
        assert_eq!((i.state, i.chosen, i.due), (State::Queued, None, 0));
    }

    #[test]
    fn a_kept_queue_reads_back_and_what_a_restart_cut_short_is_searched_again() {
        let raw = r#"{"next":2,"items":[{"id":"ti-2","album":{"source":"cratarr","id":"al-1","title":"A","artist":"B"},"disc":1,"position":3,"title":"T","recording":"r","state":"found","candidates":[]}]}"#;
        let q: Queue = serde_json::from_str(raw).unwrap();
        assert_eq!((q.next, q.items[0].state, q.items[0].misses), (2, State::Found, 0));
    }
}
