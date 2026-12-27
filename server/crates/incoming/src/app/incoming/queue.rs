//! The conversion queue (decision 0013): an album with hi-res files waits here while they are converted to its target's
//! quality limit (decision 0096's amendment), one album and one file at a time (the NAS stays free for the media
//! server), then Keep or Replace runs on it.
//!
//! Each file is converted into `<Incoming folder>/.cratarr-convert/<album>/…`. When all are done, one plan of moves
//! puts the originals in the trash and the converted files in their place; then the action runs, its event carrying
//! what was converted, so Undo puts the originals back. A failure puts them back at once.
//!
//! A damaged file stops it before anything is moved (INC-3). For a Keep a good copy of that track is then looked for (the owner,
//! 2026-12-26: "Look first, then add everything"): the job waits, the record whole in Incoming, until the copy lies in the damaged
//! one's place (`good_copy`), and begins again; so everything goes in at once, or nothing does. Cancelled, nothing is looked for.
//!
//! Safe to interrupt: the jobs are kept in the data folder; a restart finishes each where it was (a converted file is
//! not converted again, the swap repeats safely, an intended action is finished or forgotten by the journal).

use cratarr_domain::ids::FolderKey;
use cratarr_domain::ids::AccountId;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{IncomingDir, IncomingService, KeepResult, Located};
use cratarr_core::app::library::epoch_now;
use cratarr_media::convert::STAGING_DIR;
use cratarr_store::{journal::Converted, journal::EventId};
use cratarr_base::moves::Step;
pub use cratarr_base::app::incoming_base::{Action, JobView, State};
use crate::app::incoming_catalogue::IncomingCatalogue;
use cratarr_base::turn::Turn;
use cratarr_catalogue::catalogue_ext::{CatalogueChanges, CatalogueFolders, CatalogueScan, CatalogueFiles, CatalogueTags};
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;

/// How long a finished job is kept, for the page to say how it went.
const KEEP_FINISHED_SECS: i64 = 600;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: u64,
    pub source: String,
    pub album: cratarr_core::source::Album,
    pub folder: FolderKey,
    pub dir: String,
    pub release_group: Option<String>,
    pub action: Action,
    pub year: Option<String>,
    /// The music files to convert, inside the album folder.
    pub files: Vec<String>,
    /// The quality limit they are converted to: the target library's; jobs from before the limit were to CD.
    #[serde(default = "cd")]
    pub limit: cratarr_domain::convert::Limit,
    /// How many are converted.
    pub done: usize,
    /// How far the one being converted is, 0 to 1 (not written down: it starts again from the file's beginning).
    #[serde(skip)]
    pub part: f32,
    pub state: State,
    /// The album's new folder, as planned when it was queued.
    pub to: String,
    /// The catalogue folder it moves into (decision 0034); jobs from before moves were into Music (0).
    #[serde(default)]
    pub target: i64,
    /// The swap's trash stamp, set before the swap (so a repeat uses the same paths).
    pub swap: Option<i64>,
    /// The action's event, set as soon as it is intended.
    pub event: Option<EventId>,
    pub undo: Option<String>,
    pub why: Option<String>,
    pub finished: Option<i64>,
    /// Who queued it (decision 0051): the journal says who changed the library.
    #[serde(default)]
    pub by: Option<String>,
    /// The library it moves into, as the pages key libraries (`source/library`): a job of a library switched off is
    /// not counted where those switched on are (the owner, 2026-11-02).
    #[serde(default)]
    pub library: Option<String>,
    /// Waiting for its library's layout to be learnt (PL1): passed over until it is known (`wake_queue`), its words in `why`.
    #[serde(default)]
    pub learning: bool,
    /// Waiting for a good copy of this damaged track, in the page's words (`good_copy`): passed over until one lies in its place.
    #[serde(default)]
    pub mending: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Jobs {
    next: u64,
    list: Vec<Job>,
}

pub(super) struct Queue {
    file: Option<PathBuf>,
    /// Nothing is written to `file`: it could be neither read nor set aside at the start, and a swapped album's way back in it is
    /// never written over.
    frozen: bool,
    jobs: std::sync::Mutex<Jobs>,
    wake: std::sync::Arc<tokio::sync::Notify>,
    /// The whole queue after every change, for pages that follow it (`/api/events`).
    tell: tokio::sync::broadcast::Sender<Vec<JobView>>,
}

/// The limit of a job from before a library had one (0.13's Keep converted to CD).
fn cd() -> cratarr_domain::convert::Limit {
    cratarr_domain::convert::CD
}

/// Where a file is converted to: in the staging folder, named `.flac`.
pub fn staged(dir: &str, rel: &str) -> String {
    format!("{STAGING_DIR}/{dir}/{}", flac_name(rel))
}

/// A file's name once converted: the same, ending in `.flac`.
fn flac_name(rel: &str) -> String {
    Path::new(rel).with_extension("flac").to_string_lossy().replace('\\', "/")
}

/// What converting the album's files does: each original into the trash under `stamp`, its converted file in its place.
fn conversions(dir: &str, files: &[String], stamp: i64) -> Vec<Converted> {
    files
        .iter()
        .map(|rel| Converted {
            original: format!("{dir}/{rel}"),
            trashed: format!("{}/{stamp}/{dir}/{rel}", cratarr_catalogue::catalogue_ext::folders::TRASH_DIR),
            converted: format!("{dir}/{}", flac_name(rel)),
        })
        .collect()
}

/// A damaged file (`rel` in its album) in a person's words, by the track its tags say it is; by its name where they name none, as
/// every surface names a track (`track_title`): what " is damaged" follows.
fn damaged_track(rel: &str, tags: &cratarr_domain::naming::Tags) -> String {
    let title = cratarr_rules::names::track_title(tags.first("title"), rel);
    let track = match tags.first("tracknumber").and_then(cratarr_index::serve::library::leading_number) {
        Some(n) => format!("Track {n}, \"{title}\","),
        None => format!("\"{title}\""),
    };
    track
}

/// The swap as moves: every original out first (a converted file may take its name), then the converted files in.
fn swap_steps(root: &Path, dir: &str, files: &[String], converted: &[Converted]) -> Vec<Step> {
    let at = |rel: &str| (root.to_path_buf(), rel.to_string());
    let mut steps: Vec<Step> = converted.iter().map(|c| Step { from: at(&c.original), to: at(&c.trashed) }).collect();
    steps.extend(files.iter().zip(converted).map(|(rel, c)| Step { from: at(&staged(dir, rel)), to: at(&c.converted) }));
    steps
}

/// Where Undo puts a converted file (`c.converted`): the trash, under the swap's stamp plus one, so it never meets the
/// original (which may have its name) and a repeated Undo uses the same path.
pub(super) fn converted_trash(c: &Converted) -> Option<String> {
    let rest = c.trashed.strip_prefix(&format!("{}/", cratarr_catalogue::catalogue_ext::folders::TRASH_DIR))?;
    let (stamp, _) = rest.split_once('/')?;
    let dir_rel = c.converted.as_str();
    Some(format!("{}/{}/{dir_rel}", cratarr_catalogue::catalogue_ext::folders::TRASH_DIR, stamp.parse::<i64>().ok()? + 1))
}

/// Remove an album's staging folder, and the staging root when that is left empty. Blocking.
fn clear_staging(root: &Path, dir: &str) {
    let staging = root.join(STAGING_DIR);
    let _ = std::fs::remove_dir_all(staging.join(dir));
    let mut d = staging.join(dir).parent().map(Path::to_path_buf);
    while let Some(p) = d {
        if !p.starts_with(&staging) || std::fs::remove_dir(&p).is_err() {
            break;
        }
        d = p.parent().map(Path::to_path_buf);
    }
}

/// The jobs kept in `file`, and whether nothing may be written to it (`Queue::open`). Blocking.
fn read(file: &Path) -> (Jobs, bool) {
    let why = match std::fs::read(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Jobs::default(), false),
        Err(e) => e.to_string(),
        Ok(bytes) => match serde_json::from_slice::<Jobs>(&bytes) {
            Ok(jobs) => return (jobs, false),
            Err(e) => e.to_string(),
        },
    };
    (Jobs::default(), !set_aside_unreadable(file, &why))
}

/// A queue that could not be read (`why`) set aside whole under its time (`read`), said in the log as an error, with where it
/// went or why it could not; whether it could be. Blocking.
fn set_aside_unreadable(file: &Path, why: &str) -> bool {
    let aside = cratarr_store::data_file::set_aside(file, epoch_now());
    let (to, then) = match &aside {
        Ok(to) => (to.display().to_string(), "set aside whole, the queue begins empty"),
        Err(e) => (format!("nowhere: {e}"), "not set aside either, nothing is written to it"),
    };
    tracing::error!(file = %file.display(), aside = %to, reason = why, "the conversion queue could not be read: {then}");
    aside.is_ok()
}

impl Queue {
    /// The jobs kept in `file` (none without one, nor before the first job). One that cannot be read (its write cut off) is set
    /// aside whole (`convert-queue.json.unreadable-<time>`), said in the log as an error and on Health while it lies there, and
    /// the queue begins empty, never written over it: it may hold a swapped album's way back. Where it cannot be set aside
    /// either, nothing is written to it (`frozen`, on Health too). Blocking.
    pub(super) fn open(file: Option<PathBuf>) -> Self {
        let (jobs, frozen) = file.as_deref().map_or_else(|| (Jobs::default(), false), read);
        Self { file, frozen, jobs: std::sync::Mutex::new(jobs), wake: Default::default(), tell: tokio::sync::broadcast::channel(16).0 }
    }

    /// The queues set aside beside this one's file (`convert-queue.json.unreadable-<time>`), as its folder holds them now, the
    /// latest first. Blocking.
    pub(super) fn set_aside(&self) -> Vec<(String, Option<i64>)> {
        let Some(file) = self.file.as_deref() else { return Vec::new() };
        let (Some(dir), Some(name)) = (file.parent(), file.file_name().and_then(|n| n.to_str())) else { return Vec::new() };
        cratarr_store::data_file::set_aside_in(dir, name)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Jobs> {
        self.jobs.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Change the jobs and write them down whole (`data_file::write_whole`: on the disk before they take the file's name), unless
    /// nothing may be written to the file (`frozen`).
    fn change<T>(&self, f: impl FnOnce(&mut Jobs) -> T) -> T {
        let mut jobs = self.lock();
        let out = f(&mut jobs);
        let now = epoch_now();
        jobs.list.retain(|j| j.finished.is_none_or(|at| now - at < KEEP_FINISHED_SECS));
        if let Some(file) = self.file.as_deref().filter(|_| !self.frozen) {
            let written = serde_json::to_vec(&*jobs).map_err(anyhow::Error::from).and_then(|b| Ok(cratarr_store::data_file::write_whole(file, &b)?));
            if let Err(e) = written {
                tracing::warn!("the conversion queue cannot be saved: {e:#}");
            }
        }
        let _ = self.tell.send(views(&jobs, now));
        out
    }

    /// The whole queue after every change. A listener that falls behind reads `views` instead.
    pub(super) fn subscribe(&self) -> tokio::sync::broadcast::Receiver<Vec<JobView>> {
        self.tell.subscribe()
    }

    fn update(&self, id: u64, f: impl FnOnce(&mut Job)) {
        self.change(|jobs| {
            if let Some(j) = jobs.list.iter_mut().find(|j| j.id == id) {
                f(j)
            }
        })
    }

    /// How far job `id`'s current file is, told to the pages; not written down (it changes every percent).
    fn part(&self, id: u64, part: f32) {
        let mut jobs = self.lock();
        if let Some(j) = jobs.list.iter_mut().find(|j| j.id == id) {
            j.part = part;
        }
        let _ = self.tell.send(views(&jobs, epoch_now()));
    }

    fn get(&self, id: u64) -> Option<Job> {
        self.lock().list.iter().find(|j| j.id == id).cloned()
    }

    /// The action of job `id` was intended as `event`.
    pub(super) fn intended(&self, id: u64, event: EventId) {
        self.update(id, |j| j.event = Some(event));
    }

    /// Whether a record's copy in catalogue folder `folder` waits or is being converted.
    pub(super) fn busy(&self, album_id: &str, folder: FolderKey) -> bool {
        self.lock().list.iter().any(|j| j.album.id == album_id && j.folder == folder && matches!(j.state, State::Waiting | State::Converting))
    }

    /// The next job to work on: one cut short first, else the oldest waiting.
    pub(super) fn next(&self) -> Option<u64> {
        let jobs = self.lock();
        let open = |s: State| jobs.list.iter().filter(move |j| j.state == s && !j.learning && j.mending.is_none()).map(|j| j.id).min();
        open(State::Converting).or_else(|| open(State::Waiting))
    }

    pub(super) fn views(&self) -> Vec<JobView> {
        views(&self.lock(), epoch_now())
    }
}

/// The jobs as the page sees them, finished ones only for a while.
fn views(jobs: &Jobs, now: i64) -> Vec<JobView> {
    jobs.list
        .iter()
        .filter(|j| j.finished.is_none_or(|at| now - at < KEEP_FINISHED_SECS))
        .map(|j| JobView {
            id: j.id,
            source: j.source.clone(),
            album_id: j.album.id.clone(),
            title: j.album.title.clone(),
            action: j.action,
            state: j.state,
            done: j.done,
            part: j.part,
            total: j.files.len(),
            folder: j.to.clone(),
            library: j.library.clone(),
            from: j.album.library.clone(),
            place: (j.folder.number(), j.dir.clone()),
            undo: j.undo.clone(),
            why: j.why.clone(),
            by: j.by.clone(),
        })
        .collect()
}

/// How a job ended.
pub enum Outcome {
    Done(Option<String>),
    Failed(String),
    /// Cancelled while converting: the job is gone already.
    Cancelled,
    /// A good copy of this damaged track (in the page's words) is looked for: it waits.
    Mending(String),
}

impl IncomingService {
    /// Queue Keep or Replace of an album whose `files` need converting first. Returns at once.
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    pub(super) fn enqueue(&self, source_id: &str, at: Located, action: Action, year: Option<&str>, files: Vec<String>, limit: cratarr_domain::convert::Limit, to: String, target: i64, acting: &cratarr_domain::serve::who::Acting) -> KeepResult {
        let title = at.album.title.clone();
        // The library its target folder is, as the pages key it.
        let into = self.lib.catalogue().folders().get(cratarr_domain::ids::FolderKey::of_row(target)).cloned();
        let library = self.lib.live().iter().find(|a| a.cfg.id == source_id).and_then(|a| {
            let l = a.placement.libraries.iter().find(|l| into.as_ref().is_some_and(|p| l.folders.iter().any(|f| PathBuf::from(f) == *p)))?;
            Some(format!("{source_id}/{}", l.id))
        });
        self.queue.change(|jobs| {
            jobs.next += 1;
            jobs.list.push(Job {
                id: jobs.next,
                source: source_id.to_string(),
                album: at.album,
                folder: at.dir.folder,
                dir: at.dir.dir,
                release_group: at.dir.release_group,
                action,
                year: year.map(str::to_string),
                files,
                limit,
                done: 0,
                part: 0.0,
                state: State::Waiting,
                to: to.clone(),
                target,
                swap: None,
                event: None,
                undo: None,
                why: None,
                finished: None,
                by: (acting).account().map(ToString::to_string),
                library,
                learning: false,
                mending: None,
            });
        });
        self.queue.wake.notify_one();
        KeepResult { undo: None, title, folder: to, queued: true }
    }

    /// Queue Keep or Replace into `target` while that library's layout is still being learnt (PL1): it waits there, saying so
    /// (`waits`), and is placed by the layout once it is known. Returns at once.
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    pub(super) fn enqueue_waiting(&self, source_id: &str, at: Located, action: Action, year: Option<&str>, target: i64, waits: String, acting: &cratarr_domain::serve::who::Acting) -> KeepResult {
        let queued = self.enqueue(source_id, at, action, year, Vec::new(), cratarr_domain::convert::CD, String::new(), target, acting);
        self.queue.change(|jobs| {
            if let Some(j) = jobs.list.iter_mut().max_by_key(|j| j.id) {
                (j.learning, j.why) = (true, Some(waits));
            }
        });
        queued
    }

    /// The queue looks again (a layout became known: PL1's placings that waited for it go on, each by its library's layout).
    pub(crate) fn wake_queue(&self) {
        let lib = self.lib.clone();
        self.queue.change(|jobs| {
            for j in jobs.list.iter_mut().filter(|j| j.learning) {
                if lib.layout(FolderKey::of_row(j.target)) != cratarr_base::app::library::Layout::Pending {
                    (j.learning, j.why) = (false, None);
                }
            }
        });
        self.queue.wake.notify_one();
    }

    /// The conversion queue as the page sees it.
    pub fn jobs(&self) -> Vec<JobView> {
        self.queue.views()
    }

    /// The whole queue after every change (`jobs` for the first look, and after falling behind).
    pub fn subscribe_jobs(&self) -> tokio::sync::broadcast::Receiver<Vec<JobView>> {
        self.queue.subscribe()
    }

    /// The conversion queue's files set aside in the data folder (`convert-queue.json.unreadable-<time>`), the latest first:
    /// Health's, while any lies there. Blocking.
    pub fn conversion_queues_set_aside(&self) -> Vec<(String, Option<i64>)> {
        self.queue.set_aside()
    }

    /// Whether nothing is written to the conversion queue's file (one neither read nor set aside at the start): Health's.
    pub fn conversion_queue_frozen(&self) -> bool {
        self.queue.frozen
    }

    /// Take a job out of the queue while it waits or converts (a file being converted is finished first, then
    /// dropped). Refused once its files are being swapped in.
    pub async fn cancel(&self, id: u64) -> Result<(), super::ToggleError> {
        let job = self.queue.get(id).ok_or_else(|| super::ToggleError::Refused("that conversion is over".into()))?;
        if job.swap.is_some() || !matches!(job.state, State::Waiting | State::Converting) {
            return Err(super::ToggleError::Refused(format!("{} is already going into {}", job.album.title, self.library_name(&job.source, FolderKey::of_row(job.target)))));
        }
        // Its good copy first: stopped in between, the Keep is still there and says so, never a copy looked for with no Keep.
        self.let_go_copy(&job).await;
        self.queue.change(|jobs| jobs.list.retain(|j| j.id != id));
        if job.state == State::Waiting
            && let Some(root) = self.lib.catalogue().folders().get(job.folder).cloned()
        {
            let dir = job.dir.clone();
            let _ = cratarr_core::run::spawn_blocking(move || clear_staging(&root, &dir)).await;
        }
        Ok(())
    }

    /// No good copy is looked for any more for `job`, where it waits for one.
    async fn let_go_copy(&self, job: &Job) {
        if let (Some(_), Some(copies)) = (&job.mending, self.good_copies.get().cloned()) {
            let id = job.id;
            let _ = cratarr_core::run::spawn_blocking(move || copies.let_go(id)).await;
        }
    }

    /// At the start: each Keep that waited for a good copy begins again on the record as it lies, as a stop may have come between the
    /// copy put in place and the Keep told. Where the track is still damaged, the copy looked for already goes on (`look_for`).
    async fn begin_waiting_again(&self) {
        let waited: Vec<u64> = self.queue.lock().list.iter().filter(|j| j.mending.is_some()).map(|j| j.id).collect();
        for id in waited {
            self.good_copy(id, Ok(())).await;
        }
    }

    /// What became of the good copy the Keep `id` waits for: it lies in the damaged one's place, so the Keep begins again on the
    /// record as it is now; or none could be put there (why), so the Keep ends as one over a damaged track does.
    pub async fn good_copy(&self, id: u64, put: Result<(), String>) {
        let Some(job) = self.queue.get(id).filter(|j| j.mending.is_some()) else { return };
        let files = self.still_to_convert(&job).await;
        self.queue.update(id, |j| {
            let track = j.mending.take().unwrap_or_default();
            match &put {
                Ok(()) => (j.files, j.done, j.part, j.why) = (files, 0, 0.0, None),
                Err(why) => (j.state, j.finished, j.why) = (State::Failed, Some(epoch_now()), Some(format!("{track} is damaged, and no good copy could take its place: {}. Nothing was moved.", why.trim_end_matches('.')))),
            }
        });
        self.queue.wake.notify_one();
    }

    /// The files of a queued album that need converting as it lies now, under the limit it was queued with.
    async fn still_to_convert(&self, job: &Job) -> Vec<String> {
        let Some(root) = self.lib.catalogue().folders().get(job.folder).cloned() else { return job.files.clone() };
        let (dir, limit) = (job.dir.clone(), job.limit);
        cratarr_core::run::spawn_blocking(move || {
            let rels: Vec<String> = cratarr_file_changes::moves::files_under(&root.join(&dir)).into_iter().filter(|f| cratarr_catalogue::walk::is_audio(f)).collect();
            super::to_convert(&root, &dir, &rels, limit)
        })
        .await
        .unwrap_or_default()
    }

    /// Work through the queue, one job at a time, for as long as Cratarr runs.
    pub fn work(self: &std::sync::Arc<Self>) {
        let me = std::sync::Arc::downgrade(self);
        cratarr_core::run::spawn(async move {
            if let Some(svc) = me.upgrade() {
                svc.begin_waiting_again().await;
            }
            loop {
                let Some(svc) = me.upgrade() else { return };
                match svc.queue.next() {
                    Some(id) => svc.run(id).await,
                    None => {
                        // Not holding the service while asleep, so it can go when Cratarr stops.
                        let wake = svc.queue.wake.clone();
                        drop(svc);
                        wake.notified().await;
                    }
                }
            }
        });
    }

    async fn run(&self, id: u64) {
        let Some(job) = self.queue.get(id) else { return };
        // A queued job runs on its own: its work is Cratarr's (no request's); its journal entries are its queuer's (`job.by`, handed
        // down by `run_job`).
        let outcome = self.run_job(job, &cratarr_domain::serve::who::Acting::Cratarr).await;
        let (state, undo, why) = match outcome {
            Outcome::Done(undo) => (State::Done, undo, None),
            Outcome::Failed(why) => (State::Failed, None, Some(why)),
            Outcome::Cancelled => return,
            // It waits, the record whole in Incoming: begun again by `good_copy`, unless that has come already.
            Outcome::Mending(track) => return self.queue.update(id, |j| {
                if j.mending.is_some() {
                    j.why = Some(format!("{track} is damaged. A good copy is looked for on Soulseek; the whole record is added once it is there."));
                    (j.state, j.done, j.part) = (State::Waiting, 0, 0.0);
                }
            }),
        };
        if let Some(w) = &why {
            tracing::warn!("conversion job {id}: {w}");
        }
        self.queue.update(id, |j| {
            j.state = state;
            j.undo = undo;
            j.why = why;
            j.finished = Some(epoch_now());
        });
    }

    #[allow(clippy::await_holding_invalid_type, reason = "0092's one turn over the libraries' files: one change at a time by design")]
    #[expect(clippy::too_many_lines, clippy::excessive_nesting, reason = "over the limit when it was set (decision 0117)")]
    pub async fn run_job(&self, job: Job, acting: &cratarr_domain::serve::who::Acting) -> Outcome {
        let Some(root) = self.lib.catalogue().folders().get(job.folder).cloned() else {
            return Outcome::Failed("that Incoming folder is not in use any more".into());
        };
        // Cut short after its action was intended: the journal knows whether it happened.
        if let Some(event) = job.event {
            self.reconcile_in_turn(acting).await;
            if self.journal.get(event).ok().flatten().is_some_and(|e| e.applied) {
                return Outcome::Done(Some(event.to_string()));
            }
            self.queue.update(job.id, |j| j.event = None);
        }
        let stamp = match job.swap {
            Some(s) => s,
            None => {
                self.queue.update(job.id, |j| j.state = State::Converting);
                for (i, rel) in job.files.iter().enumerate().skip(job.done) {
                    if self.queue.get(job.id).is_none() {
                        let (r, d) = (root.clone(), job.dir.clone());
                        let _ = cratarr_core::run::spawn_blocking(move || clear_staging(&r, &d)).await;
                        return Outcome::Cancelled;
                    }
                    let (input, output, limit) = (root.join(&job.dir).join(rel), root.join(staged(&job.dir, rel)), job.limit);
                    let (tell, mut told) = tokio::sync::watch::channel(0f32);
                    let mut work = cratarr_core::run::spawn_blocking(move || -> anyhow::Result<()> {
                        // Written whole or not at all, and the same input gives the same bytes: one already there is done.
                        if !output.is_file() {
                            cratarr_file_changes::moves::create_dirs_like_parent(output.parent().unwrap_or(Path::new(".")))?;
                            cratarr_media::convert::to_flac_told(&input, &output, limit, |p| {
                                let _ = tell.send(p);
                            })?;
                        }
                        Ok(())
                    });
                    // How far it is, to the pages as it goes: a long file (a 40-minute track) would otherwise show
                    // nothing until it is done.
                    let converted = loop {
                        tokio::select! {
                            r = &mut work => break r.map_err(|e| anyhow::anyhow!("{e}")).and_then(|r| r),
                            Ok(()) = told.changed() => {
                                let p = *told.borrow_and_update();
                                self.queue.part(job.id, p);
                            }
                        }
                    };
                    if let Err(e) = converted {
                        let (r, d) = (root.clone(), job.dir.clone());
                        let _ = cratarr_core::run::spawn_blocking(move || clear_staging(&r, &d)).await;
                        return self.not_converted(&job, rel, &e).await;
                    }
                    self.queue.update(job.id, |j| {
                        j.done = i + 1;
                        j.part = 0.0;
                    });
                }
                if self.queue.get(job.id).is_none() {
                    let (r, d) = (root.clone(), job.dir.clone());
                    let _ = cratarr_core::run::spawn_blocking(move || clear_staging(&r, &d)).await;
                    return Outcome::Cancelled;
                }
                let s = epoch_now();
                self.queue.update(job.id, |j| j.swap = Some(s));
                s
            }
        };
        // The swap: originals into the trash, converted files in their place.
        let converted = conversions(&job.dir, &job.files, stamp);
        let steps = swap_steps(&root, &job.dir, &job.files, &converted);
        let moving = self.lib.catalogue().copies_moving();
        // In the one turn over the libraries' files (0092) from here to the action's end: the originals never go while a run
        // writes, nor the album moves beside one. The conversion above stays outside it.
        let (turn, swapped) = self.swap_in_turn(steps.clone(), moving.clone()).await;
        if let Err(e) = swapped {
            let (r, d) = (root.clone(), job.dir.clone());
            let _ = cratarr_core::run::spawn_blocking(move || clear_staging(&r, &d)).await;
            return Outcome::Failed(format!("the converted files could not take the originals' place: {e:#}"));
        }
        self.rename_rows(job.folder, &converted, false).await;
        drop(moving);
        *self.owned.lock().await = None;
        // The action, on what is now a CD-format album.
        let at = Located {
            source: job.source.clone(),
            album: job.album.clone(),
            dir: IncomingDir { folder: job.folder, dir: job.dir.clone(), release_group: job.release_group.clone() },
            root: root.clone(),
        };
        let by = job.by.clone().map(AccountId::from_raw) /* I2: incoming next */;
        // Replace: the copy that was previewed, not whichever a match finds now.
        let asked = super::MoveAsked { at: &at, into: job.target, year: job.year.as_deref(), converted: converted.clone(), job: Some(job.id), by: by.as_ref() };
        let done = match job.action {
            Action::Keep => self.keep_in_turn(&turn, asked, acting).await,
            Action::Replace => self.replace_in_turn(&turn, asked, acting).await,
        };
        let outcome = match done {
            Ok(r) => Outcome::Done(r.undo),
            Err(e) => {
                // The album stays in Incoming as it was: the originals back, the converted files dropped.
                let (files, t) = (self.files.clone(), turn.clone());
                let back = steps.clone();
                let undone = cratarr_core::run::spawn_blocking(move || files.move_back(&t, &back)).await.map_err(|e| anyhow::anyhow!("{e}")).and_then(|r| r);
                match undone {
                    Ok(()) => self.rename_rows(job.folder, &converted, true).await,
                    Err(b) => tracing::error!("could not put the originals of {} back: {b:#}", job.album.title),
                }
                Outcome::Failed(e.to_string())
            }
        };
        drop(turn);
        // As after one not queued (`keep_now`).
        self.let_old_files_go(acting).await;
        let (r, d) = (root, job.dir.clone());
        let _ = cratarr_core::run::spawn_blocking(move || clear_staging(&r, &d)).await;
        self.lib.catalogue().poke();
        outcome
    }

    /// What comes of `rel` of `job`'s album not converted (`e`), as the page says it (INC-3): a damaged file by its track, in a person's
    /// words, what the decoder said going to the log; for a Keep a good copy of it looked for where one can be. Anything else (no
    /// room, a folder out of reach) as it came.
    async fn not_converted(&self, job: &Job, rel: &str, e: &anyhow::Error) -> Outcome {
        if !cratarr_media::convert::damaged(e) {
            return Outcome::Failed(format!("{rel} could not be converted: {e:#}"));
        }
        let file = format!("{}/{rel}", job.dir);
        tracing::warn!("conversion job {}: {file} is damaged: {e:#}", job.id);
        let (cat, folder, dir) = (self.lib.catalogue(), job.folder, job.dir.clone());
        let read = cratarr_core::run::spawn_blocking(move || cat.album_tags(folder, &dir)).await.ok().and_then(Result::ok).unwrap_or_default();
        let tags = read.into_iter().find(|(r, _)| *r == file).map(|(_, t)| t).unwrap_or_default();
        let track = damaged_track(rel, &cratarr_domain::naming::Tags(tags));
        let damaged = cratarr_base::app::good_copies::Damaged { job: job.id, album: job.album.id.clone(), file: (job.folder.number(), format!("{}/{rel}", job.dir)), by: job.by.clone() };
        // A Replace has a copy in Music already: it says so and stops, as before.
        let looked = match self.good_copies.get().cloned().filter(|_| job.action == Action::Keep) {
            Some(copies) => {
                // It waits before anything is looked for, so an answer that comes at once finds it waiting.
                self.queue.update(job.id, |j| j.mending = Some(track.clone()));
                cratarr_core::run::spawn_blocking(move || copies.look_for(&damaged)).await.unwrap_or_else(|e| Err(e.to_string()))
            }
            None => Err(String::new()),
        };
        match looked {
            // Cancelled just now: what was begun for it is let go too.
            Ok(()) if self.queue.get(job.id).is_none() => {
                self.let_go_copy(&Job { mending: Some(track), ..job.clone() }).await;
                Outcome::Cancelled
            }
            Ok(()) => Outcome::Mending(track),
            Err(why) => {
                self.queue.update(job.id, |j| j.mending = None);
                if !why.is_empty() {
                    tracing::info!("conversion job {}: no good copy looked for: {why}", job.id);
                }
                Outcome::Failed(format!("{track} is damaged: its file can't be read to the end. Nothing was moved."))
            }
        }
    }

    /// A conversion's swap (`steps`: the originals into the trash, the converted files in their place), in the one turn over the
    /// libraries' files, which it hands back for the action after it. `held`: kept to the swap's end.
    #[allow(clippy::await_holding_invalid_type, reason = "0092's one turn over the libraries' files: one change at a time by design")]
    async fn swap_in_turn(&self, steps: Vec<Step>, held: impl Send + 'static) -> (Turn, anyhow::Result<()>) {
        let turn = self.turn().await;
        let (files, t) = (self.files.clone(), turn.clone());
        let swapped = cratarr_core::run::spawn_blocking(move || {
            let _held = held;
            files.move_all(&t, &steps)
        })
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))
        .and_then(|r| r);
        (turn, swapped)
    }

    /// The rows of renamed files (a WAV became FLAC) follow the swap, or go back (`back`); track ids kept.
    async fn rename_rows(&self, folder: FolderKey, converted: &[Converted], back: bool) {
        let (c, converted) = (self.lib.catalogue(), converted.to_vec());
        let done = cratarr_core::run::spawn_blocking(move || -> anyhow::Result<()> {
            for v in converted.iter().filter(|v| v.converted != v.original) {
                let (from, to) = if back { (&v.converted, &v.original) } else { (&v.original, &v.converted) };
                if !c.has_row(folder, to) {
                    c.move_files(folder.number(), from, folder.number(), to)?;
                }
            }
            c.changed_outside_pass();
            Ok(())
        })
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))
        .and_then(|r| r);
        if let Err(e) = done {
            tracing::warn!("catalogue: could not follow the converted files: {e:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::incoming::testing::{folder, put};

    #[test]
    fn a_swap_moves_the_originals_out_before_the_converted_files_take_their_names() {
        let root = folder("queue-swap");
        put(&root, "X/A/01.flac", b"hi-res flac");
        put(&root, "X/A/02.wav", b"hi-res wav");
        let files = vec!["01.flac".to_string(), "02.wav".to_string()];
        put(&root, &staged("X/A", "01.flac"), b"cd flac 1");
        put(&root, &staged("X/A", "02.wav"), b"cd flac 2");
        let converted = conversions("X/A", &files, 100);
        assert_eq!(converted[1].converted, "X/A/02.flac");
        assert_eq!(converted[1].trashed, ".cratarr-trash/100/X/A/02.wav");
        let steps = swap_steps(&root, "X/A", &files, &converted);
        cratarr_file_changes::moves::apply(&cratarr_base::turn::Turn::for_tests(), &steps).unwrap();
        cratarr_file_changes::moves::apply(&cratarr_base::turn::Turn::for_tests(), &steps).unwrap();
        assert_eq!(std::fs::read(root.join("X/A/01.flac")).unwrap(), b"cd flac 1");
        assert_eq!(std::fs::read(root.join("X/A/02.flac")).unwrap(), b"cd flac 2");
        assert!(!root.join("X/A/02.wav").exists());
        assert_eq!(std::fs::read(root.join(".cratarr-trash/100/X/A/01.flac")).unwrap(), b"hi-res flac");
        // A conversion undone where its files still are: converted files to the trash under the next stamp, originals back.
        let at = |rel: &str| (root.clone(), rel.to_string());
        let mut back: Vec<Step> = converted.iter().map(|c| Step { from: at(&c.converted), to: at(&converted_trash(c).unwrap()) }).collect();
        back.extend(converted.iter().map(|c| Step { from: at(&c.trashed), to: at(&c.original) }));
        cratarr_file_changes::moves::apply(&cratarr_base::turn::Turn::for_tests(), &back).unwrap();
        cratarr_file_changes::moves::apply(&cratarr_base::turn::Turn::for_tests(), &back).unwrap();
        assert_eq!(std::fs::read(root.join("X/A/01.flac")).unwrap(), b"hi-res flac");
        assert_eq!(std::fs::read(root.join("X/A/02.wav")).unwrap(), b"hi-res wav");
        assert_eq!(std::fs::read(root.join(".cratarr-trash/101/X/A/02.flac")).unwrap(), b"cd flac 2");
        clear_staging(&root, "X/A");
        assert!(!root.join(STAGING_DIR).exists(), "an empty staging folder goes");
        std::fs::remove_dir_all(&root).ok();
    }

    /// A Keep of `al-1`'s copy at `dir` in the Incoming folder `folder`, its `files` to convert, as it is queued.
    fn keep_waiting(folder: i64, dir: &str, files: &[&str]) -> Job {
        let album = cratarr_core::source::Album {
            id: "al-1".into(),
            title: "A".into(),
            artist: None,
            year: None,
            added: None,
            path: None,
            tracks: 1,
            format: None,
            bitrate_kbps: None,
            duration_secs: None,
            tags: Vec::new(),
            library: Some("/in".into()),
            copies: Vec::new(),
            artists: Vec::new(),
            editions: None,
            release: Default::default(),
        };
        Job {
            id: 1,
            source: "cratarr".into(),
            album,
            folder: FolderKey::of_row(folder),
            dir: dir.into(),
            release_group: None,
            action: Action::Keep,
            year: None,
            files: files.iter().map(|f| (*f).to_string()).collect(),
            limit: cd(),
            done: 0,
            part: 0.0,
            state: State::Waiting,
            to: dir.into(),
            target: 0,
            swap: None,
            event: None,
            undo: None,
            why: None,
            finished: None,
            by: None,
            library: None,
            learning: false,
            mending: None,
        }
    }

    /// Converting the Incoming copy must not block a Delete of the kept one beside it.
    #[test]
    fn a_job_keeps_only_its_own_copy_busy() {
        let job = keep_waiting(2, "A/Album", &["1.flac"]);
        let queue = Queue::open(None);
        queue.change(|jobs| jobs.list.push(job));
        assert!(queue.busy("al-1", FolderKey::of_row(2)));
        assert!(!queue.busy("al-1", FolderKey::of_row(0)), "the record's copy in Music");
        assert!(!queue.busy("al-2", FolderKey::of_row(2)));
        assert_eq!(queue.views()[0].place, (2, "A/Album".to_string()), "the page's job says which copy");
    }

    /// A Keep of two files above CD quality, the second cut short: its server, the two folders, the Keep as queued, and the whole file.
    async fn over_a_damaged_track(name: &str) -> (std::sync::Arc<IncomingService>, [PathBuf; 2], Job, Vec<u8>) {
        use cratarr_media::convert::testing::{sine, write_wav24};
        let (music, inc) = (folder(&format!("{name}-music")), folder(&format!("{name}-inc")));
        let svc = std::sync::Arc::new(super::super::tests::on_disk(&music, &inc).await);
        std::fs::create_dir_all(inc.join("X/A")).unwrap();
        let (tone, one) = (inc.join("X/A/tone.wav"), inc.join("X/A/01.flac"));
        write_wav24(&tone, 96_000, &sine(96_000, 1000.0, 0.5, 1.0, 2));
        cratarr_media::convert::to_flac_told(&tone, &one, cratarr_domain::convert::Limit { bits: 24, rate: 96_000 }, |_| {}).unwrap();
        std::fs::remove_file(&tone).unwrap();
        let whole = read(&inc, "X/A/01.flac");
        put(&inc, "X/A/02.flac", &whole[..whole.len() / 2]);
        let cat = svc.lib.catalogue();
        cat.walk_all();
        cat.tag_for_tests(FolderKey::of_row(1), "X/A/02.flac", &[("title", "Low Tide"), ("tracknumber", "2/9")]);
        let job = keep_waiting(1, "X/A", &["01.flac", "02.flac"]);
        svc.queue.change(|jobs| jobs.list.push(job.clone()));
        (svc, [music, inc], job, whole)
    }

    /// Who fetches good copies, as a test has it: what it does when asked, and what it was told, in order.
    struct Copies {
        asked: Box<dyn Fn(u64) + Send + Sync>,
        told: std::sync::Arc<std::sync::Mutex<Vec<&'static str>>>,
    }

    impl cratarr_base::app::good_copies::GoodCopies for Copies {
        fn look_for(&self, damaged: &cratarr_base::app::good_copies::Damaged) -> Result<(), String> {
            (self.asked)(damaged.job);
            self.told.lock().unwrap().push("look");
            Ok(())
        }

        fn let_go(&self, _: u64) {
            self.told.lock().unwrap().push("let go");
        }
    }

    /// The good copy lies in place before the Keep has begun to wait: it begins again all the same. So does one a stop came to between
    /// the copy put in place and the Keep told, at the next start.
    #[tokio::test]
    async fn a_good_copy_told_at_once_or_before_a_stop_is_not_missed() {
        let (svc, [music, inc], _, whole) = over_a_damaged_track("mended-at-once").await;
        let (weak, runtime, to) = (std::sync::Arc::downgrade(&svc), tokio::runtime::Handle::current(), inc.join("X/A/02.flac"));
        let asked = move |id: u64| {
            std::fs::write(&to, &whole).unwrap();
            runtime.block_on(weak.upgrade().unwrap().good_copy(id, Ok(())));
        };
        svc.hear_good_copies(std::sync::Arc::new(Copies { asked: Box::new(asked), told: Default::default() }));
        svc.run(1).await;
        let job = svc.queue.get(1).unwrap();
        assert_eq!((svc.queue.next(), job.mending, job.why), (Some(1), None, None), "begun again");
        svc.queue.update(1, |j| (j.state, j.mending) = (State::Waiting, Some("Track 2".into())));
        assert_eq!(svc.queue.next(), None, "it waits");
        svc.begin_waiting_again().await;
        assert_eq!(svc.queue.next(), Some(1), "at the next start it begins again");
        for d in [music, inc] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// Cancelled in the moment its good copy begins to be looked for: that is let go last, so nothing is put in place for it.
    #[tokio::test]
    async fn a_keep_cancelled_as_its_good_copy_is_asked_for_leaves_none_looked_for() {
        let (svc, [music, inc], _, _) = over_a_damaged_track("mended-cancelled").await;
        let (weak, runtime, told) = (std::sync::Arc::downgrade(&svc), tokio::runtime::Handle::current(), std::sync::Arc::<std::sync::Mutex<Vec<&'static str>>>::default());
        let asked = move |id: u64| runtime.block_on(weak.upgrade().unwrap().cancel(id)).unwrap_or_else(|_| panic!("cancelled"));
        svc.hear_good_copies(std::sync::Arc::new(Copies { asked: Box::new(asked), told: told.clone() }));
        svc.run(1).await;
        assert!(svc.queue.get(1).is_none(), "off the queue");
        assert_eq!(*told.lock().unwrap(), ["let go", "look", "let go"]);
        for d in [music, inc] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// INC-3: a Keep over a damaged file with nobody to look for a good copy stops before anything is moved, and says which track it is
    /// in a person's words; what the decoder said is the log's.
    #[tokio::test]
    async fn a_keep_names_the_damaged_track_and_moves_nothing() {
        let (svc, [music, inc], job, whole) = over_a_damaged_track("damaged").await;
        let why = match svc.run_job(job, &cratarr_domain::serve::who::Acting::Cratarr).await {
            Outcome::Failed(why) => why,
            Outcome::Done(_) => "done".into(),
            Outcome::Cancelled => "cancelled".into(),
            Outcome::Mending(track) => format!("mending: {track}"),
        };
        assert_eq!(why, "Track 2, \"Low Tide\", is damaged: its file can't be read to the end. Nothing was moved.");
        assert_eq!((read(&inc, "X/A/01.flac").len(), read(&inc, "X/A/02.flac").len()), (whole.len(), whole.len() / 2), "both as they were");
        for d in [music, inc] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    fn read(root: &Path, rel: &str) -> Vec<u8> {
        std::fs::read(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    fn moved(from: (i64, String), to: (i64, String)) -> cratarr_store::journal::TrackMove {
        cratarr_store::journal::TrackMove { track: None, from, to, was: None }
    }

    /// An album of Incoming's (folder 1) converted as `run_job` does it: `X/A/01.flac` and `X/A/02.wav`, each hi-res, in
    /// the trash under stamp 100, their converted files in their place. Its moves into `Y`, its cover's too.
    fn converted_album(inc: &Path) -> (Vec<Converted>, Vec<cratarr_store::journal::TrackMove>) {
        put(inc, "X/A/01.flac", b"hi-res flac");
        put(inc, "X/A/02.wav", b"hi-res wav");
        put(inc, "X/A/cover.jpg", b"cover");
        let files = vec!["01.flac".to_string(), "02.wav".to_string()];
        put(inc, &staged("X/A", "01.flac"), b"cd flac 1");
        put(inc, &staged("X/A", "02.wav"), b"cd flac 2");
        let converted = conversions("X/A", &files, 100);
        cratarr_file_changes::moves::apply(&cratarr_base::turn::Turn::for_tests(), &swap_steps(inc, "X/A", &files, &converted)).unwrap();
        clear_staging(inc, "X/A");
        let to = |n: &str| (0, format!("Y/{n}"));
        let moves = vec![
            moved((1, "X/A/01.flac".into()), to("01 One.flac")),
            moved((1, "X/A/02.flac".into()), to("02 Two.flac")),
            moved((1, "X/A/cover.jpg".into()), to("cover.jpg")),
        ];
        (converted, moves)
    }

    fn adopted(converted: Vec<Converted>, moves: Vec<cratarr_store::journal::TrackMove>) -> cratarr_store::journal::Event {
        cratarr_store::journal::Event::AlbumAdopted {
            source: "cratarr".into(),
            album_id: "al-1".into(),
            title: "A".into(),
            from_dir: (1, "X/A".into()),
            to_dir: (0, "Y".into()),
            moves,
            release_group: None,
            converted,
        }
    }

    /// Written down and moved by its own steps, as Keep and Replace do it: what an Undo finds. Its undo key.
    fn done(svc: &IncomingService, event: &cratarr_store::journal::Event) -> String {
        let id = svc.journal.write_blocking(|tx| svc.journal.intend(tx, 100, event, None)).unwrap();
        cratarr_file_changes::moves::apply(&cratarr_base::turn::Turn::for_tests(), &svc.steps(event).unwrap()).unwrap();
        svc.journal.write_blocking(|tx| svc.journal.applied(tx, id)).unwrap();
        id.to_string()
    }

    #[tokio::test]
    async fn undo_of_a_keep_that_converted_puts_the_originals_back() {
        let (music, inc) = (folder("undo-keep-music"), folder("undo-keep-inc"));
        let svc = super::super::tests::on_disk(&music, &inc).await;
        let (converted, moves) = converted_album(&inc);
        let key = done(&svc, &adopted(converted, moves));
        assert_eq!(read(&music, "Y/01 One.flac"), b"cd flac 1");

        svc.undo(&key, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(read(&inc, "X/A/01.flac"), b"hi-res flac", "the original takes back the name its converted file had");
        assert_eq!(read(&inc, "X/A/02.wav"), b"hi-res wav");
        assert_eq!(read(&inc, "X/A/cover.jpg"), b"cover");
        assert!(!inc.join("X/A/02.flac").exists());
        assert!(!music.join("Y").exists(), "nothing is left in the library");
        assert_eq!(read(&inc, ".cratarr-trash/101/X/A/01.flac"), b"cd flac 1", "the converted files wait in the trash");
        assert_eq!(read(&inc, ".cratarr-trash/101/X/A/02.flac"), b"cd flac 2");
        assert!(!inc.join(".cratarr-trash/100").exists(), "the originals' place in the trash is empty");
        for d in [music, inc] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    #[tokio::test]
    async fn undo_of_a_replace_that_converted_puts_both_albums_back() {
        let (music, inc) = (folder("undo-replace-music"), folder("undo-replace-inc"));
        let svc = super::super::tests::on_disk(&music, &inc).await;
        let (converted, moves) = converted_album(&inc);
        // The old album's first track has the name the new one takes.
        put(&music, "Y/01 One.flac", b"old one");
        put(&music, "Y/02 Two.mp3", b"old two");
        let replaced = ["01 One.flac", "02 Two.mp3"].map(|n| moved((0, format!("Y/{n}")), (0, format!(".cratarr-trash/100/Y/{n}")))).to_vec();
        let event = cratarr_store::journal::Event::AlbumReplaced {
            source: "cratarr".into(),
            album_id: "al-1".into(),
            title: "A".into(),
            from_dir: (1, "X/A".into()),
            to_dir: (0, "Y".into()),
            moves,
            replaced,
            token: "100/Y".into(),
            release_group: None,
            converted,
        };
        let key = done(&svc, &event);
        assert_eq!(read(&music, "Y/01 One.flac"), b"cd flac 1");

        svc.undo(&key, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(read(&music, "Y/01 One.flac"), b"old one");
        assert_eq!(read(&music, "Y/02 Two.mp3"), b"old two");
        assert_eq!(read(&inc, "X/A/01.flac"), b"hi-res flac");
        assert_eq!(read(&inc, "X/A/02.wav"), b"hi-res wav");
        assert_eq!(read(&inc, ".cratarr-trash/101/X/A/02.flac"), b"cd flac 2");
        for d in [music, inc] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// Why relaxing `apply`'s look alone would not do: a step that reached the trash must read as done.
    #[tokio::test]
    async fn an_undo_cut_short_after_a_converted_file_went_is_finished_by_another() {
        let (music, inc) = (folder("undo-cut-music"), folder("undo-cut-inc"));
        let svc = super::super::tests::on_disk(&music, &inc).await;
        let (converted, moves) = converted_album(&inc);
        let event = adopted(converted, moves);
        let key = done(&svc, &event);
        let steps = svc.undo_steps(&event).unwrap();
        cratarr_file_changes::moves::apply(&cratarr_base::turn::Turn::for_tests(), &steps[..2]).unwrap();
        assert_eq!(read(&inc, ".cratarr-trash/101/X/A/02.flac"), b"cd flac 2");

        svc.undo(&key, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(read(&inc, "X/A/01.flac"), b"hi-res flac");
        assert_eq!(read(&inc, "X/A/02.wav"), b"hi-res wav");
        assert!(!music.join("Y").exists());
        for d in [music, inc] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    #[tokio::test]
    async fn undo_after_the_trash_was_emptied_says_so_and_moves_nothing() {
        let (music, inc) = (folder("undo-gone-music"), folder("undo-gone-inc"));
        let svc = super::super::tests::on_disk(&music, &inc).await;
        let (converted, moves) = converted_album(&inc);
        let key = done(&svc, &adopted(converted, moves));
        std::fs::remove_dir_all(inc.join(".cratarr-trash/100")).unwrap();

        assert!(svc.undo(&key, &cratarr_domain::serve::who::Acting::Cratarr).await.is_err());
        assert_eq!(read(&music, "Y/01 One.flac"), b"cd flac 1");
        assert_eq!(read(&music, "Y/02 Two.flac"), b"cd flac 2");
        assert_eq!(read(&music, "Y/cover.jpg"), b"cover");
        for d in [music, inc] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    #[test]
    fn the_queue_survives_a_restart_and_forgets_finished_jobs_after_a_while() {
        let d = std::env::temp_dir().join(format!("cratarr-queue-file-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("convert-queue.json");
        let job = |id, state, finished| Job {
            id,
            source: "jellyfin".into(),
            album: cratarr_core::source::Album {
                id: format!("a{id}"),
                title: "T".into(),
                artist: None,
                year: None,
                added: None,
                path: None,
                tracks: 1,
                format: None,
                bitrate_kbps: None,
                duration_secs: None,
                tags: Vec::new(),
                library: None,
                copies: Vec::new(),
                artists: Vec::new(),
                editions: None,
                release: Default::default(),
            },
            folder: FolderKey::of_row(1),
            dir: "X".into(),
            release_group: None,
            action: Action::Keep,
            year: None,
            files: vec!["01.flac".into()],
            limit: cratarr_domain::convert::CD,
            done: 0,
            part: 0.0,
            state,
            to: "X - T".into(),
            target: 0,
            swap: None,
            event: None,
            undo: None,
            why: None,
            finished,
            by: None,
            library: None,
            learning: false,
            mending: None,
        };
        {
            let q = Queue::open(Some(file.clone()));
            q.change(|j| {
                j.list.push(job(1, State::Waiting, None));
                j.list.push(job(2, State::Converting, None));
                j.list.push(job(3, State::Done, Some(epoch_now() - KEEP_FINISHED_SECS - 1)));
            });
        }
        let q = Queue::open(Some(file));
        assert_eq!(q.views().iter().map(|v| v.id).collect::<Vec<_>>(), vec![1, 2], "the old finished job is gone");
        assert_eq!(q.next(), Some(2), "a job cut short goes first");
        assert!(q.busy("a1", FolderKey::of_row(1)) && q.busy("a2", FolderKey::of_row(1)) && !q.busy("a3", FolderKey::of_row(1)));
        let mut rx = q.subscribe();
        q.update(1, |j| j.done = 1);
        assert_eq!(rx.try_recv().unwrap().iter().find(|v| v.id == 1).map(|v| v.done), Some(1), "every change is told, whole");
        let mut old = serde_json::to_value(job(4, State::Done, None)).unwrap();
        old.as_object_mut().unwrap().remove("limit");
        assert_eq!(serde_json::from_value::<Job>(old).unwrap().limit, cratarr_domain::convert::CD, "a job from 0.13, before the limit, was to CD");
        std::fs::remove_dir_all(&d).ok();
    }

    /// A4.6, 0.19's changes: a queued job acts as Cratarr's own, so the players held while its files leave are every account's
    /// (A3: PlayOn's `cratarrs_own_sweep_lists_every_accounts_players`), and its journal entry is its queuer's (`job.by`), so their
    /// Undo list shows it. Read from the source: no fixture converts an album while another account's player follows one of its
    /// tracks. Passed when written; a guard against falling back.
    /// Its two functions are read wherever they stand (a move changes their file, never them), and `Acting` by any path to it.
    fn queued_as_cratarrs_own_for_its_queuer(action: &str) {
        let crates = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        let run = cratarr_test_utils::code::functions(crates, "fn run(&self, id: u64)").unwrap();
        assert_eq!(run.len(), 1, "the queue's run");
        let as_cratarr = |l: &str| l.contains("self.run_job(job, &") && l.contains("::serve::who::Acting::Cratarr)");
        assert!(run[0].1.lines().any(as_cratarr), "a queued job acts as Cratarr's own");
        let found = cratarr_test_utils::code::functions(crates, "fn run_job(&self, job: Job,").unwrap();
        assert_eq!(found.len(), 1, "the queue's run_job");
        let src = &found[0].1;
        assert!(src.contains("let by = job.by.clone().map(AccountId::from_raw)"), "its entry is its queuer's");
        assert!(
            src.contains("let asked = super::MoveAsked { at: &at, into: job.target, year: job.year.as_deref(), converted: converted.clone(), job: Some(job.id), by: by.as_ref() };"),
            "what the job asked carries its queuer for the entry"
        );
        let call = format!("self.{action}(&turn, asked, acting)");
        assert!(src.contains(&call), "{action} gets the queuer for its entry and Cratarr's own for the players");
    }

    #[test]
    fn a_queued_keep_is_its_queuers_and_holds_every_players_track() {
        queued_as_cratarrs_own_for_its_queuer("keep_in_turn");
    }

    #[test]
    fn a_queued_replace_is_its_queuers_and_holds_every_players_track() {
        queued_as_cratarrs_own_for_its_queuer("replace_in_turn");
    }

    /// A data folder of the test's own.
    fn data_folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cratarr-queue-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The audit of 2026-12-10 (server outside 7): a queue that cannot be read (its write cut off by a power cut) is set aside whole
    /// as `convert-queue.json.unreadable-<time>`, as Soulseek's is, and the queue begins empty. What is written next goes to a new
    /// file, never over the one set aside, which may hold a swapped album's way back (its originals in the trash, its Keep not yet
    /// begun). A restart reads the new one and sets nothing more aside.
    #[test]
    fn an_unreadable_queue_is_set_aside_never_written_over() {
        let d = data_folder("unreadable");
        let file = d.join("convert-queue.json");
        let cut = br#"{"next": 9, "list": [{"id": 8, "source": "cratarr", "album": {"id": "al-1""#;
        std::fs::write(&file, cut).unwrap();
        let q = Queue::open(Some(file.clone()));
        assert!(q.views().is_empty(), "begun empty");
        assert!(!q.frozen, "kept");
        let aside = q.set_aside();
        assert_eq!(aside.len(), 1, "set aside: {aside:?}");
        assert!(aside[0].0.starts_with("convert-queue.json.unreadable-") && aside[0].1.is_some(), "under its time: {aside:?}");
        assert_eq!(std::fs::read(d.join(&aside[0].0)).unwrap(), cut, "whole");
        q.change(|j| j.next = 10);
        assert_eq!(std::fs::read(d.join(&aside[0].0)).unwrap(), cut, "never written over");
        let written: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(written["next"], 10, "the new queue in a file of its own");
        assert_eq!(Queue::open(Some(file)).set_aside(), aside, "a restart sets nothing more aside");
        std::fs::remove_dir_all(&d).ok();
    }

    /// Server outside 7, as Soulseek's P7.2: a queue that can be neither read nor set aside (its data folder refusing the rename) is
    /// frozen: nothing is written to its file while the server runs, even once the folder takes writes again. The tests run as root
    /// in the container, whom no mode refuses: the open runs on a thread of its own as another account (`setresuid` by the system
    /// call, that thread alone, as moves.rs's test).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_queue_neither_read_nor_set_aside_is_frozen() {
        use std::os::unix::fs::PermissionsExt;
        let d = data_folder("frozen");
        let file = d.join("convert-queue.json");
        let cut = br#"{"next": 9, "list": ["#;
        std::fs::write(&file, cut).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
        let f = file.clone();
        let q = std::thread::spawn(move || {
            // SAFETY: plain numbers to a system call that changes the calling thread's account alone; the thread ends with the open.
            if unsafe { libc::geteuid() } == 0 {
                let nobody: libc::uid_t = 65_534;
                let done = unsafe { libc::syscall(libc::SYS_setresuid, nobody, nobody, nobody) };
                assert_eq!(done, 0, "another account: {}", std::io::Error::last_os_error());
            }
            Queue::open(Some(f))
        })
        .join()
        .unwrap();
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(q.frozen, "frozen");
        assert!(q.set_aside().is_empty(), "nothing set aside");
        q.change(|j| j.next = 10);
        assert_eq!(std::fs::read(&file).unwrap(), cut, "nothing written over it");
        std::fs::remove_dir_all(&d).ok();
    }
}
