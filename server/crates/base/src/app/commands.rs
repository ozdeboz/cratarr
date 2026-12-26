//! The one command path (SCENARIOS-GF §0; DOMAIN-CORE §11 and D.2): every Change goes through [`Commands::run`] (`decide()`,
//! intend, apply, applied: the answer `{ result, undo?, rev }`, its token at once) and every Undo through [`Commands::undo`], the
//! one route's (`POST /api/undo`). One per app, its kinds registered at the start. A kind joins by its [`Undoable`] alone (AP1):
//! no route, token, table, folder or rights rule of its own.
//!
//! - **The rev at once** (CP9): a command writes its own change-log rows in its apply's transaction and answers their rev; the
//!   catalogue's records it changed are logged here before the answer (two files: committed before the answer, not one
//!   transaction), so the served library's refresh never logs them twice.
//! - **Who may undo** is `change::may_undo`, judged at the Undo with the kind's right held now; every refusal is one of §0's four,
//!   answered before anything is changed.
//! - **An Undo before its Change applied** (CP8): queued and not started, it cancels the job; running, a 409.
//! - **A stop between the steps** settles at the next start by what the kind's store shows ([`Commands::settle`]).

use cratarr_domain::ids::AccountId;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, RwLock};

use cratarr_domain::can::{Decision, Viewer, Why};
use cratarr_domain::change::{Change, ChangeId, ChangeKind, Facts, Go, Refusal, UndoState, may_undo};
use cratarr_domain::steps;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use cratarr_core::app::error::ToggleError;
use cratarr_store::{journal::Journal, journal::Kept};
use crate::app::base_journal::BaseJournal;

/// A future the path awaits (inside the HTTP handlers: `Send`).
pub type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// What a command answers (§0; D.2): its result, the token of its Undo at once, and the rev its own change-log rows took (CP9).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct Answer<R> {
    pub result: R,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub undo: Option<String>,
    pub rev: i64,
}

/// What a command means to change, read before it does (write-ahead): what it is about, its name in the server's words, and
/// what undoing it needs.
#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub object: String,
    pub name: String,
    pub data: serde_json::Value,
}

/// What a command will do.
pub enum Plan<R> {
    /// A Change, kept before it applies.
    Change(Planned),
    /// Nothing would change: this answer, with no Change and no token.
    Nothing(R),
}

/// What it did: its result; the rev its own change-log rows took in its write's transaction (the user data's); and the
/// catalogue's records it changed, logged by the path before the answer.
pub struct Applied<R> {
    pub result: R,
    pub rev: Option<i64>,
    pub records: Vec<i64>,
}

/// A command on the path: a kind, `decide()` first, a plan read before it writes, and its write.
pub trait Command: Send + Sync {
    type Result: Serialize + DeserializeOwned + Send;

    fn kind(&self) -> ChangeKind;

    /// `decide()`'s answer for it, before anything is read or written: a right a 403, a state a 409 (`Why::status`).
    fn decide(&self, v: &Viewer) -> Decision;

    /// What it would change, read now.
    fn plan<'a>(&'a self, v: &'a Viewer) -> Boxed<'a, Result<Plan<Self::Result>, ToggleError>>;

    /// Its write as planned: its store's rows and its own change-log rows in one transaction, the Change's id kept with them
    /// where its kind settles by it.
    fn apply<'a>(&'a self, v: &'a Viewer, id: ChangeId, planned: &'a Planned) -> Boxed<'a, Result<Applied<Self::Result>, ToggleError>>;
}

/// What an Undo did: the rev its own change-log rows took, a Redo where its kind has one (a new Change on the path), and the
/// catalogue's records it changed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Undone {
    pub rev: Option<i64>,
    pub redo: Option<ChangeId>,
    pub records: Vec<i64>,
}

/// An Undo that didn't happen: refused (§0's four), or failed on the way, its words said and the Change left not undone, to
/// be tried again (CP3 (e)).
#[derive(Debug)]
pub enum Failed {
    Refused(Refusal),
    Error(ToggleError),
}

impl From<Refusal> for Failed {
    fn from(r: Refusal) -> Self {
        Failed::Refused(r)
    }
}

/// What a kind's store shows of a Change, at a start after a stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shows {
    /// Its write is there (and no Undo of it).
    Applied,
    /// Its write isn't there: never made, or undone.
    NotApplied,
}

/// A kind's Undo (§0's `Undoable`): registered once, found by its kind for each of its Changes.
pub trait Undoable: Send + Sync {
    fn kind(&self) -> ChangeKind;

    /// The right to make this Change, judged now by its command's `decide()`: refused, nobody's Undo of it goes on (21:37).
    fn may(&self, v: &Viewer, c: &Change) -> Decision;

    /// A player's Change: whether `v` controls its player now.
    fn controls(&self, _v: &Viewer, _c: &Change) -> bool {
        false
    }

    /// What its store shows of `c` now (a stop between its intent and its end, or in its Undo).
    fn shows<'a>(&'a self, c: &'a Change) -> Boxed<'a, Result<Shows, ToggleError>>;

    /// Undo `c`, putting back what it changed, or refuse with why: a change on top changes nothing (CP5). `parts`: a run's or
    /// an album action's albums, a batch's items.
    fn undo<'a>(&'a self, path: &'a Commands, c: &'a Change, by: &'a Viewer, parts: Option<&'a [String]>) -> Boxed<'a, Result<Undone, Failed>>;

    /// One step of `c`, a change that crosses a boundary (SE1b, SCENARIOS-S3), run once its earlier steps are done: a store's
    /// through `db::Store::write_step` (its receipt), an outside service's safe twice by nature, files' checked before it acts. A
    /// kind whose changes plan no steps never gets here.
    fn run_step<'a>(&'a self, _path: &'a Commands, _c: &'a Change, _step: &'a cratarr_store::journal::StepKept) -> Boxed<'a, Result<(), ToggleError>> {
        Box::pin(async { Err(ToggleError::Refused("This kind of change has no steps.".into())) })
    }

    /// One done step of `c` undone (SE1b: its change dropped by a person), last first: `Undone`, or `NotUndone` with why where it
    /// can't be (a scrobble sent stays); an error is tried again, backing off. A store's through `db::Store::write_step` at
    /// `steps::undo_place`. A kind whose changes plan no steps never gets here.
    fn undo_step<'a>(&'a self, _path: &'a Commands, _c: &'a Change, _step: &'a cratarr_store::journal::StepKept) -> Boxed<'a, Result<steps::State, ToggleError>> {
        Box::pin(async { Ok(steps::State::NotUndone("This step can't be undone.".into())) })
    }

    /// Every step of `c` done, or undone (its drop): what its stores kept for its steps let go (`db::Store::clear_receipts`).
    /// Nothing by default.
    fn steps_done<'a>(&'a self, _c: &'a Change) -> Boxed<'a, Result<(), ToggleError>> {
        Box::pin(async { Ok(()) })
    }
}

/// An Undo's write at the stores: whether it found what its Change left. Another Change since on top of it (CP5): refused, nothing
/// changed.
pub async fn undone(write: impl FnOnce() -> anyhow::Result<bool> + Send + 'static) -> Result<Undone, Failed> {
    if !cratarr_core::app::error::blocking(write).await.map_err(Failed::Error)? {
        return Err(Failed::Refused(Refusal::ChangedSince(None)));
    }
    Ok(Undone::default())
}

/// An Undo by the opposite Change (`back`), run on the path as `by`'s own: that one's token is the Redo.
pub async fn undone_by<C: Command>(path: &Commands, by: &Viewer, back: &C) -> Result<Undone, Failed> {
    let answer = path.run(by, None, back).await.map_err(Failed::Error)?;
    let redo = answer.undo.as_deref().and_then(ChangeId::of).ok_or(Failed::Refused(Refusal::ChangedSince(None)))?;
    Ok(Undone { rev: Some(answer.rev), redo: Some(redo), records: Vec::new() })
}

/// One Change undone, as the answer names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct UndoneOne {
    pub token: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redo: Option<String>,
}

/// One token (or one part of it) refused, with its status and words (§0's shape).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct RefusedOne {
    pub token: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    pub status: u16,
    pub error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// What an Undo of one or several answers: each undone, each refused, and the rev it made.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct UndoAnswer {
    pub undone: Vec<UndoneOne>,
    pub refused: Vec<RefusedOne>,
    pub rev: i64,
}

/// What `POST /api/undo` answers (TYPED-CONTRACT-T1 rank 9, D3): the Redo tokens and the albums given back, and where the
/// one path undid, each undone, each refused and the rev it made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct UndoReply {
    pub redo: Vec<String>,
    pub restored: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub undone: Option<Vec<UndoneOne>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub refused: Option<Vec<RefusedOne>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub rev: Option<i64>,
}

/// One token's Undo refused alone (TYPED-CONTRACT-T1 rank 9): its status's answer in §0's shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct UndoRefused {
    pub error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub why: Option<String>,
}

/// A Change told as it applies or is undone (CP7, CP8: the page offers Undo again when a Change it was refused for applies).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    pub token: String,
    pub kind: ChangeKind,
    pub who: Option<String>,
    pub undone: bool,
    pub rev: i64,
}

/// A queued Change (CP8): its answer, given at once with its token, and what its job applies when it starts.
pub struct Queued {
    pub answer: Answer<()>,
    pub id: ChangeId,
    pub planned: Planned,
}

/// Where a test stops a command, as a process stopping there would (AP1).
#[cfg(any(test, feature = "test-utils"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// After the intent, before the store's write.
    Intended,
    /// After the store's write, before `applied`.
    Written,
}

/// The clock the path reads windows and times by (a test moves it).
type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The one path: the journal's table of Changes, the kinds' Undos, and where the change log stands.
pub struct Commands {
    journal: Arc<Journal>,
    /// The served library's change log, by core's trait (OWN-1, cut 23): the path's revs, a Change's records logged in it.
    changes: Option<Arc<dyn cratarr_core::serve::changes::ChangeLog>>,
    kinds: RwLock<HashMap<&'static str, Arc<dyn Undoable>>>,
    trash_days: Arc<dyn Fn() -> i64 + Send + Sync>,
    clock: RwLock<Clock>,
    told: tokio::sync::broadcast::Sender<Told>,
    /// One pass over the changes' steps at a time (`resume`): the schedule's, a start's, a person's Try again.
    resuming: tokio::sync::Mutex<()>,
    #[cfg(any(test, feature = "test-utils"))]
    stop: std::sync::Mutex<Option<Stop>>,
}

/// A refusal of `decide()`, as the routes answer it: a right a 403, a state a 409, a hidden upload as if not there.
fn denied(why: Why) -> ToggleError {
    match why.status() {
        403 => ToggleError::Forbidden(why.words().into()),
        404 => ToggleError::Gone(why.words().into()),
        _ => ToggleError::Refused(why.words().into()),
    }
}

/// Whether a token is the one path's (`j<n>`): the route hands it to [`Commands::undo`]. Nothing reads it but the path.
pub fn on_the_path(token: &str) -> bool {
    ChangeId::of(token).is_some()
}

/// An Undo's refusal, where it ends a command (a Redo's): its words.
pub fn refused(r: &Refusal) -> ToggleError {
    match r {
        Refusal::NotYours => ToggleError::Forbidden(r.words().into()),
        _ => ToggleError::Refused(r.words().into()),
    }
}

impl Commands {
    /// The path over `journal`, its revs from `changes` (none: 0), the file kinds' window `trash_days` long.
    pub fn new(journal: Arc<Journal>, changes: Option<Arc<dyn cratarr_core::serve::changes::ChangeLog>>, trash_days: Arc<dyn Fn() -> i64 + Send + Sync>) -> Self {
        Self {
            journal,
            changes,
            kinds: RwLock::default(),
            trash_days,
            clock: RwLock::new(Arc::new(cratarr_core::app::library::epoch_now) as Clock),
            told: tokio::sync::broadcast::channel(64).0,
            resuming: tokio::sync::Mutex::new(()),
            #[cfg(any(test, feature = "test-utils"))]
            stop: std::sync::Mutex::default(),
        }
    }

    /// A kind's Undo, registered at the start by its domain crate.
    pub fn register(&self, kind: Arc<dyn Undoable>) {
        self.kinds.write().unwrap_or_else(|p| p.into_inner()).insert(kind.kind().name(), kind);
    }

    fn kind(&self, kind: ChangeKind) -> Option<Arc<dyn Undoable>> {
        self.kinds.read().unwrap_or_else(|p| p.into_inner()).get(kind.name()).cloned()
    }

    /// Changes as they apply and are undone.
    pub fn subscribe(&self) -> tokio::sync::broadcast::Receiver<Told> {
        self.told.subscribe()
    }

    /// The journal the path keeps its Changes in.
    pub fn journal(&self) -> &Arc<Journal> {
        &self.journal
    }

    fn now(&self) -> i64 {
        (self.clock.read().unwrap_or_else(|p| p.into_inner()))()
    }

    /// The next command stops there, as a process stopping would (tests).
    #[cfg(any(test, feature = "test-utils"))]
    pub fn stop_at(&self, at: Option<Stop>) {
        *self.stop.lock().unwrap_or_else(|p| p.into_inner()) = at;
    }

    #[cfg(any(test, feature = "test-utils"))]
    fn stops(&self, here: Stop) -> bool {
        let mut stop = self.stop.lock().unwrap_or_else(|p| p.into_inner());
        if *stop == Some(here) {
            *stop = None;
            return true;
        }
        false
    }

    /// Where the change log stands now.
    pub fn rev(&self) -> i64 {
        self.changes.as_ref().map_or(0, |c| c.rev())
    }

    /// The records a Change wrote, logged now at one rev, before its answer (CP9); none: where the change log stands.
    fn logged(&self, own: Option<i64>, records: &[i64]) -> Result<i64, ToggleError> {
        let records = match (&self.changes, records.is_empty()) {
            (Some(c), false) => c.log_records_now(records)?,
            _ => None,
        };
        Ok(own.into_iter().chain(records).max().unwrap_or_else(|| self.rev()))
    }

    fn tell(&self, c: &Change, undone: bool, rev: i64) {
        let _ = self.told.send(Told { token: c.id.token(), kind: c.kind, who: c.who.clone(), undone, rev });
    }

    /// Whose a Change is: the viewer's account (none: Cratarr's own).
    fn whose(v: &Viewer) -> Option<String> {
        Some(v.account.clone()).filter(|a| !a.is_empty())
    }

    /// A resend of `key`: its Change's first answer (ID2), or none when the key brought no Change yet.
    fn resent<R: DeserializeOwned>(&self, v: &Viewer, key: Option<&str>) -> Result<Option<Answer<R>>, ToggleError> {
        let Some(key) = key else { return Ok(None) };
        let Some(id) = self.journal.change_by_key(Self::whose(v).as_deref().map(AccountId::from_raw).as_ref() /* I2: base next */, key)? else { return Ok(None) };
        self.again(id).map(Some)
    }

    /// The answer a kept Change gave.
    fn again<R: DeserializeOwned>(&self, id: ChangeId) -> Result<Answer<R>, ToggleError> {
        let kept = self.journal.change_entry(id)?.ok_or_else(|| ToggleError::Refused(cratarr_domain::change::said::NO_LONGER.into()))?;
        match (&kept.change.state, kept.answer) {
            (UndoState::Waiting | UndoState::Running, _) => Err(refused(&Refusal::StillWorking)),
            (_, Some(answer)) => {
                let result = serde_json::from_str(&answer).map_err(|e| anyhow::anyhow!("its answer: {e}"))?;
                Ok(Answer { result, undo: Some(id.token()), rev: kept.change.rev.unwrap_or_default() })
            }
            (_, None) => Err(ToggleError::Refused(cratarr_domain::change::said::NO_LONGER.into())),
        }
    }

    /// A command, on the path: `decide()`, its key (a resend gets its first answer), its plan, the intent kept, its write, its
    /// records logged, `applied`; then its answer with its token and rev.
    pub async fn run<C: Command>(&self, v: &Viewer, key: Option<&str>, c: &C) -> Result<Answer<C::Result>, ToggleError> {
        if let Decision::Deny(why) = c.decide(v) {
            return Err(denied(why));
        }
        if let Some(again) = self.resent(v, key)? {
            return Ok(again);
        }
        let planned = match c.plan(v).await? {
            Plan::Nothing(result) => return Ok(Answer { result, undo: None, rev: self.rev() }),
            Plan::Change(planned) => planned,
        };
        let (id, new) = self.journal.write_blocking(|tx| self.journal.intend_change(tx, &intent(c.kind(), v, &planned, key, UndoState::Running, self.now())))?;
        if !new {
            return self.again(id);
        }
        self.apply(v, id, c, &planned).await
    }

    /// The intended Change applied: its write, its records logged, `applied`, told.
    pub async fn apply<C: Command>(&self, v: &Viewer, id: ChangeId, c: &C, planned: &Planned) -> Result<Answer<C::Result>, ToggleError> {
        #[cfg(any(test, feature = "test-utils"))]
        if self.stops(Stop::Intended) {
            return Err(ToggleError::Refused("stopped".into()));
        }
        let applied = match c.apply(v, id, planned).await {
            Ok(a) => a,
            Err(e) => {
                self.journal.write_blocking(|tx| self.journal.forget_change(tx, id))?;
                return Err(e);
            }
        };
        #[cfg(any(test, feature = "test-utils"))]
        if self.stops(Stop::Written) {
            return Err(ToggleError::Refused("stopped".into()));
        }
        let rev = self.logged(applied.rev, &applied.records)?;
        let answer = serde_json::to_string(&applied.result).map_err(|e| anyhow::anyhow!("its answer: {e}"))?;
        self.journal.write_blocking(|tx| self.journal.change_applied(tx, id, rev, &answer))?;
        if let Some(kept) = self.journal.change_entry(id)? {
            self.tell(&kept.change, false, rev);
        }
        Ok(Answer { result: applied.result, undo: Some(id.token()), rev })
    }

    /// A command its job applies later (CP8): `decide()` and its plan now, the intent kept `waiting`, its answer at once with its
    /// token. [`Commands::start`] applies it when its turn comes, unless an Undo cancelled it first.
    pub async fn queue<C: Command>(&self, v: &Viewer, key: Option<&str>, c: &C) -> Result<Option<Queued>, ToggleError> {
        if let Decision::Deny(why) = c.decide(v) {
            return Err(denied(why));
        }
        let Plan::Change(planned) = c.plan(v).await? else { return Ok(None) };
        let (id, _) = self.journal.write_blocking(|tx| self.journal.intend_change(tx, &intent(c.kind(), v, &planned, key, UndoState::Waiting, self.now())))?;
        Ok(Some(Queued { answer: Answer { result: (), undo: Some(id.token()), rev: self.rev() }, id, planned }))
    }

    /// A queued command's job starts: applied, as `run` applies; none when an Undo cancelled it before it started (it never runs).
    pub async fn start<C: Command>(&self, v: &Viewer, q: Queued, c: &C) -> Result<Option<Answer<C::Result>>, ToggleError> {
        if !self.journal.write_blocking(|tx| self.journal.start_change(tx, q.id))? {
            return Ok(None);
        }
        self.apply(v, q.id, c, &q.planned).await.map(Some)
    }

    /// The one Undo (`POST /api/undo`): each token newest first, each judged by `may_undo` with its kind's right held now and
    /// answered undone or refused in §0's shape; nothing refused changes anything. `parts`: by token, a run's albums or a batch's
    /// items.
    pub async fn undo(&self, v: &Viewer, tokens: &[String], parts: &HashMap<String, Vec<String>>) -> UndoAnswer {
        let mut answer = UndoAnswer::default();
        let mut revs = Vec::new();
        for token in tokens.iter().rev() {
            let refuse = |r: Refusal| RefusedOne { token: token.clone(), part: None, status: r.status(), error: r.words().into(), why: r.why().map(str::to_string) };
            match self.undo_one(v, token, parts.get(token).map(Vec::as_slice)).await {
                Ok((one, rev)) => {
                    answer.undone.push(one);
                    revs.push(rev);
                }
                Err(Failed::Refused(r)) => answer.refused.push(refuse(r)),
                Err(Failed::Error(e)) => answer.refused.push(RefusedOne {
                    token: token.clone(),
                    part: None,
                    status: 409,
                    error: cratarr_core::app::error::plain(e.to_string()),
                    why: None,
                }),
            }
        }
        answer.rev = revs.into_iter().max().unwrap_or_else(|| self.rev());
        answer
    }

    async fn undo_one(&self, v: &Viewer, token: &str, parts: Option<&[String]>) -> Result<(UndoneOne, i64), Failed> {
        let no_longer = || Failed::Refused(Refusal::NoLonger);
        let id = ChangeId::of(token).ok_or_else(no_longer)?;
        let Some(Kept { change: c, .. }) = self.journal.change_entry(id).map_err(|e| Failed::Error(e.into()))? else { return Err(no_longer()) };
        let kind = self.kind(c.kind).ok_or_else(no_longer)?;
        let facts = Facts { now: self.now(), trash_days: (self.trash_days)(), right: kind.may(v, &c), controls: kind.controls(v, &c) };
        let by = Self::whose(v);
        match may_undo(v, &c, &facts)? {
            Go::Cancel => {
                if !self.journal.write_blocking(|tx| self.journal.cancel_change(tx, id, facts.now, by.as_deref().map(AccountId::from_raw).as_ref() /* I2: base next */)).map_err(|e| Failed::Error(e.into()))? {
                    // Its job started first: one outcome, never both (CP8).
                    return Err(Failed::Refused(Refusal::StillWorking));
                }
                let rev = self.rev();
                self.tell(&c, true, rev);
                Ok((UndoneOne { token: token.into(), name: c.name.clone(), redo: None }, rev))
            }
            Go::Undo => {
                if !self.journal.write_blocking(|tx| self.journal.claim_undo(tx, id, by.as_deref().map(AccountId::from_raw).as_ref() /* I2: base next */)).map_err(|e| Failed::Error(e.into()))? {
                    return Err(no_longer());
                }
                let done = match kind.undo(self, &c, v, parts).await {
                    Ok(done) => done,
                    Err(e) => {
                        self.journal.write_blocking(|tx| self.journal.release_undo(tx, id)).map_err(|e| Failed::Error(e.into()))?;
                        return Err(e);
                    }
                };
                let rev = self.logged(done.rev, &done.records).map_err(Failed::Error)?;
                self.journal.write_blocking(|tx| self.journal.change_undone(tx, id, facts.now, rev)).map_err(|e| Failed::Error(e.into()))?;
                self.tell(&c, true, rev);
                let redo = done.redo.filter(|_| c.kind.redo()).map(ChangeId::token);
                Ok((UndoneOne { token: token.into(), name: c.name.clone(), redo }, rev))
            }
        }
    }

    /// At a start: each Change a stop left between its intent and its end, or in its Undo, settled by what its kind's store
    /// shows (AP1, GJ2's rule): written, it applied (open for its Undo); not, its intent is forgotten; an Undo whose write is
    /// there is done, one whose isn't is handed back. A kind not registered is left as it is. How many were settled.
    pub async fn settle(&self) -> Result<usize, ToggleError> {
        let mut n = 0;
        for kept in self.journal.unsettled()? {
            let c = kept.change;
            // SE1b: a change with steps is taken on by its steps (`resume`, below), never settled by what one store shows.
            if !self.journal.steps_of(c.id)?.is_empty() {
                continue;
            }
            let Some(kind) = self.kind(c.kind) else { continue };
            let shows = kind.shows(&c).await?;
            match (&c.state, shows) {
                (UndoState::Running, Shows::Applied) => {
                    let rev = self.rev();
                    self.journal.write_blocking(|tx| self.journal.change_applied(tx, c.id, rev, "null"))?;
                }
                (UndoState::Running, Shows::NotApplied) => self.journal.write_blocking(|tx| self.journal.forget_change(tx, c.id))?,
                (UndoState::Undoing { .. }, Shows::Applied) => self.journal.write_blocking(|tx| self.journal.release_undo(tx, c.id))?,
                (UndoState::Undoing { .. }, Shows::NotApplied) => {
                    self.journal.write_blocking(|tx| self.journal.change_undone(tx, c.id, self.now(), self.rev()))?;
                }
                _ => continue,
            }
            n += 1;
        }
        n += self.resume().await?;
        Ok(n)
    }

    /// SE1b (SCENARIOS-S3: at start, and by its schedule after): each unsettled change with steps taken on, oldest first, per object
    /// in order (a change waits behind an older unsettled one of its object). One being applied runs its first step not done (its
    /// kind's `run_step`), marked done, and the next follows; every step done, its kind lets go what its stores kept for its steps
    /// (`steps_done`) and the change is applied. One a person dropped undoes its done steps, last first (`undo_step`), each marked
    /// as it came out; none left, the change is undone. A step or an undo that fails is counted, said in the log, and waits
    /// (`steps::again_at`), stuck from its fifth failure (Health shows it, and it is still tried). One pass at a time. How many
    /// changes it settled.
    #[allow(clippy::await_holding_invalid_type, reason = "one pass over the changes' steps at a time: a person's Try again never runs a step beside the schedule's pass")]
    #[expect(clippy::excessive_nesting, reason = "over the limit when it was set (decision 0117)")]
    pub async fn resume(&self) -> Result<usize, ToggleError> {
        let _one = self.resuming.lock().await;
        let mut settled = 0;
        for kept in self.journal.unsettled()? {
            let c = kept.change;
            let undoing = matches!(c.state, UndoState::Undoing { .. });
            if !(undoing || c.state == UndoState::Running) || self.journal.steps_of(c.id)?.is_empty() {
                continue;
            }
            let Some(kind) = self.kind(c.kind) else { continue };
            loop {
                let kept_steps = self.journal.steps_of(c.id)?;
                match self.step_next(&c, &kept_steps)? {
                    steps::Next::Run(place) => {
                        let Some(step) = kept_steps.iter().find(|s| s.row.place == place) else { break };
                        let ran = if undoing { kind.undo_step(self, &c, step).await.map(Some) } else { kind.run_step(self, &c, step).await.map(|()| None) };
                        match ran {
                            Ok(None) => {
                                self.journal.write_blocking(|tx| self.journal.step_done(tx, c.id, place))?;
                            }
                            Ok(Some(outcome)) => {
                                self.journal.write_blocking(|tx| self.journal.step_undone(tx, c.id, place, &outcome))?;
                            }
                            Err(e) => {
                                let (cause, now) = (format!("{e}"), self.now());
                                let tries =
                                    if undoing { self.journal.write_blocking(|tx| self.journal.undo_failed(tx, c.id, place, &cause, now))? } else { self.journal.write_blocking(|tx| self.journal.step_failed(tx, c.id, place, &cause, now))? };
                                tracing::warn!(target: "changes", change = c.id.0, step = place, undoing, tries = ?tries, "a change's step failed: {e}");
                                break;
                            }
                        }
                    }
                    steps::Next::Done => {
                        kind.steps_done(&c).await?;
                        let rev = self.rev();
                        if undoing {
                            self.journal.write_blocking(|tx| self.journal.change_undone(tx, c.id, self.now(), rev))?;
                        } else {
                            self.journal.write_blocking(|tx| self.journal.change_applied(tx, c.id, rev, "null"))?;
                        }
                        self.tell(&c, undoing, rev);
                        settled += 1;
                        break;
                    }
                    steps::Next::Until(_) | steps::Next::Behind(_) => break,
                }
            }
        }
        Ok(settled)
    }

    /// What `c`'s steps do now (`steps::next`; `steps::undo_next` for a change being dropped), per object in order: the unsettled
    /// as they stand now (an older one settled in this pass holds nothing back).
    fn step_next(&self, c: &Change, kept: &[cratarr_store::journal::StepKept]) -> Result<steps::Next, ToggleError> {
        let objects: Vec<(ChangeId, String)> = self.journal.unsettled()?.into_iter().map(|k| (k.change.id, k.change.object)).collect();
        let older = steps::behind(c.id, &c.object, &objects);
        let rows: Vec<steps::Row> = kept.iter().map(|s| s.row.clone()).collect();
        Ok(if matches!(c.state, UndoState::Undoing { .. }) { steps::undo_next(&rows, older, self.now()) } else { steps::next(&rows, older, self.now()) })
    }

    /// How many unsettled changes have a step, or an undo, due now (the steps' schedule's tick: a job only where one is).
    fn steps_due(&self) -> Result<usize, ToggleError> {
        let mut due = 0;
        for k in self.journal.unsettled()? {
            let c = k.change;
            if !(c.state == UndoState::Running || matches!(c.state, UndoState::Undoing { .. })) {
                continue;
            }
            let kept = self.journal.steps_of(c.id)?;
            if !kept.is_empty() && matches!(self.step_next(&c, &kept)?, steps::Next::Run(_) | steps::Next::Done) {
                due += 1;
            }
        }
        Ok(due)
    }

    /// What Health shows of the changes' steps (SE1b, `changes:stuck`): each change with a stuck step (its step, its cause, whether
    /// it is the step's undo), oldest first, then each change waiting behind one of them (per object, in order).
    pub fn stuck(&self) -> Result<Vec<Stuck>, ToggleError> {
        let unsettled = self.journal.unsettled()?;
        let named = |id: ChangeId| unsettled.iter().find(|k| k.change.id == id).map(|k| &k.change);
        let mut out = Vec::new();
        let mut stuck = Vec::new();
        for s in self.journal.stuck_steps()? {
            let Some(c) = named(s.change) else { continue };
            if stuck.contains(&c.id) {
                continue;
            }
            stuck.push(c.id);
            let undoing = matches!(c.state, UndoState::Undoing { .. });
            out.push(Stuck { token: c.id.token(), name: c.name.clone(), what: Some(s.what), cause: s.cause, undoing, behind: None });
        }
        let objects: Vec<(ChangeId, String)> = unsettled.iter().map(|k| (k.change.id, k.change.object.clone())).collect();
        for k in &unsettled {
            let c = &k.change;
            let Some(older) = steps::behind(c.id, &c.object, &objects).filter(|o| stuck.contains(o)) else { continue };
            if !stuck.contains(&c.id) {
                out.push(Stuck { token: c.id.token(), name: c.name.clone(), what: None, cause: None, undoing: false, behind: named(older).map(|o| o.name.clone()) });
            }
        }
        Ok(out)
    }

    /// A person's hand in a stuck change (SE1b, Health's Try again and Drop; the owner 12-02), by `steps::may_take`: its stuck step
    /// due now, or the change dropped (its steps not run never will be; its done ones undone, last first, where their kind can);
    /// then taken on at once. A Try again whose step fails again answers its cause. What is not taken is said in the log.
    pub async fn take(&self, v: &Viewer, token: &str, hand: steps::Hand) -> Result<(), NotTaken> {
        let answer = self.take_in(v, token, hand).await;
        if let Err(e) = &answer {
            tracing::info!(target: "changes", token, ?hand, "a hand in a stuck change not taken: {e}");
        }
        answer
    }

    async fn take_in(&self, v: &Viewer, token: &str, hand: steps::Hand) -> Result<(), NotTaken> {
        let settled = || NotTaken::Refused(steps::Refused::Settled);
        let id = ChangeId::of(token).ok_or_else(settled)?;
        let Some(Kept { change: c, .. }) = self.journal.change_entry(id).map_err(NotTaken::of)? else { return Err(settled()) };
        let kind = self.kind(c.kind).ok_or_else(settled)?;
        let undoing = matches!(c.state, UndoState::Undoing { .. });
        let stuck: Vec<u32> =
            self.journal.steps_of(id).map_err(NotTaken::of)?.iter().filter(|s| steps::stuck(&s.row.state, s.row.tries, undoing)).map(|s| s.row.place).collect();
        let facts = Facts { now: self.now(), trash_days: (self.trash_days)(), right: kind.may(v, &c), controls: kind.controls(v, &c) };
        steps::may_take(v, &c, &facts, !stuck.is_empty(), hand).map_err(NotTaken::Refused)?;
        match hand {
            steps::Hand::Retry => {
                for &place in &stuck {
                    self.journal.write_blocking(|tx| self.journal.step_retry(tx, id, place, facts.now)).map_err(NotTaken::of)?;
                }
            }
            steps::Hand::Drop => {
                if !self.journal.write_blocking(|tx| self.journal.drop_change(tx, id, Self::whose(v).as_deref().map(AccountId::from_raw).as_ref() /* I2: base next */)).map_err(NotTaken::of)? {
                    return Err(settled());
                }
            }
        }
        self.resume().await.map_err(NotTaken::Error)?;
        // Tried again and failed again: its cause, now.
        let after = self.journal.steps_of(id).map_err(NotTaken::of)?;
        if hand == steps::Hand::Retry
            && let Some(s) = after.iter().find(|s| stuck.contains(&s.row.place) && steps::stuck(&s.row.state, s.row.tries, undoing))
        {
            return Err(NotTaken::FailedAgain(s.cause.clone().unwrap_or_default()));
        }
        Ok(())
    }
}

/// A change Health shows (SE1b, `changes:stuck`): one whose step is stuck (`what`: that step, `cause`: its last failure,
/// `undoing`: the step's undo, its change dropped), or one waiting behind it (`behind`: the stuck one's name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stuck {
    pub token: String,
    pub name: String,
    pub what: Option<String>,
    pub cause: Option<String>,
    pub undoing: bool,
    pub behind: Option<String>,
}

/// A hand in a stuck change not taken (`Commands::take`): refused (`steps::Refused`, its status and words), tried again and
/// failed again (its cause), or an error on the way.
#[derive(Debug)]
pub enum NotTaken {
    Refused(steps::Refused),
    FailedAgain(String),
    Error(ToggleError),
}

impl NotTaken {
    fn of(e: anyhow::Error) -> Self {
        Self::Error(e.into())
    }
}

impl std::fmt::Display for NotTaken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(r) => f.write_str(r.words()),
            Self::FailedAgain(cause) => f.write_str(cause),
            Self::Error(e) => write!(f, "{e}"),
        }
    }
}

/// The steps' schedule (SE1b): the changes' steps taken on as they come due (`Commands::resume`), a job only where one is due.
pub const STEPS_KIND: &str = "changes:steps";
const STEPS_EVERY: std::time::Duration = std::time::Duration::from_secs(60);

/// Starts the steps' schedule, once, at the server's start; none while the background is paused.
pub fn start_steps(path: Arc<Commands>) {
    let (d, w) = (path.clone(), path);
    let due = move || {
        let d = d.clone();
        async move {
            let n = cratarr_core::run::spawn_blocking(move || d.steps_due()).await.ok()?.ok()?;
            (n > 0).then(|| (format!("{n} changes to finish"), ()))
        }
    };
    let work = move |(): (), _job: Arc<cratarr_runner::Running>| {
        let w = w.clone();
        async move {
            w.resume().await.map_err(|e| anyhow::anyhow!("{e}"))?;
            Ok(())
        }
    };
    let when = cratarr_runner::When::every(STEPS_EVERY).paused(cratarr_store::app::switches::background_paused);
    if let Err(e) = cratarr_runner::runner().every_with(STEPS_KIND, when, due, work) {
        tracing::warn!("the changes' steps: not scheduled: {e}");
    }
}

/// The Change a command intends, `state` waiting or running.
fn intent(kind: ChangeKind, v: &Viewer, planned: &Planned, key: Option<&str>, state: UndoState, at: i64) -> Change {
    Change {
        id: ChangeId(0),
        kind,
        who: Commands::whose(v),
        at,
        object: planned.object.clone(),
        name: planned.name.clone(),
        data: planned.data.to_string(),
        steps: Vec::new(),
        state,
        key: key.map(str::to_string),
        rev: None,
    }
}

/// The path's own test kind (AP1): one record's picked picture, kept as a fact of the record's in the catalogue with the
/// Change that picked it, an administrators' command behind `decide()`, shared to undo. It needs only its kind, its command and
/// its `Undoable`, as AP01's pick will.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use std::sync::Arc;

    use cratarr_domain::can::{Decision, Viewer};
    use cratarr_domain::change::{Change, ChangeId, ChangeKind, Refusal};

    use super::{Boxed, Commands, Failed, Shows, Undoable, Undone};
    use cratarr_core::app::error::ToggleError;
    use cratarr_domain::can::May;

    /// The test clock's start, the stepping kind's changes made at it.
    pub const T0: i64 = 1_800_000_000;

    /// A stand-in kind whose changes plan steps (SE1b): each step run, and each undone, is noted (its change and place); a change
    /// listed in `failing` with a place has its steps from that place fail (an outside service away) while it is listed.
    #[derive(Default)]
    pub struct Stepping {
        pub ran: std::sync::Mutex<Vec<(i64, u32)>>,
        pub undone: std::sync::Mutex<Vec<(i64, u32)>>,
        pub failing: std::sync::Mutex<Vec<(i64, u32)>>,
    }

    impl Undoable for Stepping {
        fn kind(&self) -> ChangeKind {
            ChangeKind::TestPicture
        }

        fn may(&self, _v: &Viewer, _c: &Change) -> Decision {
            Decision::Allow
        }

        fn shows<'a>(&'a self, _c: &'a Change) -> Boxed<'a, Result<Shows, ToggleError>> {
            Box::pin(async { Ok(Shows::NotApplied) })
        }

        fn undo<'a>(&'a self, _path: &'a Commands, _c: &'a Change, _by: &'a Viewer, _parts: Option<&'a [String]>) -> Boxed<'a, Result<Undone, Failed>> {
            Box::pin(async { Err(Failed::Refused(Refusal::NoLonger)) })
        }

        fn run_step<'a>(&'a self, _path: &'a Commands, c: &'a Change, step: &'a cratarr_store::journal::StepKept) -> Boxed<'a, Result<(), ToggleError>> {
            Box::pin(async move {
                if self.failing.lock().unwrap().iter().any(|&(change, from)| change == c.id.0 && step.row.place >= from) {
                    return Err(ToggleError::Refused("Lidarr is away.".into()));
                }
                self.ran.lock().unwrap().push((c.id.0, step.row.place));
                Ok(())
            })
        }

        fn undo_step<'a>(&'a self, _path: &'a Commands, c: &'a Change, step: &'a cratarr_store::journal::StepKept) -> Boxed<'a, Result<cratarr_domain::steps::State, ToggleError>> {
            Box::pin(async move {
                self.undone.lock().unwrap().push((c.id.0, step.row.place));
                Ok(cratarr_domain::steps::State::Undone)
            })
        }
    }

    /// A change of `object` that tells an outside service one thing, intended as its command runs.
    pub fn stepped(object: &str) -> (Change, [cratarr_domain::steps::Planned; 1]) {
        let c = Change {
            id: ChangeId(0),
            kind: ChangeKind::TestPicture,
            who: None,
            at: T0,
            object: object.into(),
            name: "a request taken back".into(),
            data: "{}".into(),
            steps: Vec::new(),
            state: cratarr_domain::change::UndoState::Running,
            key: None,
            rev: None,
        };
        (c, [cratarr_domain::steps::Planned { kind: cratarr_domain::steps::StepKind::Outside, what: "Lidarr told".into(), data: "{}".into() }])
    }

    pub fn alice() -> Viewer {
        Viewer::new("alice", false, None, May { request: true, offline: true, playlists: true, share: true }, None)
    }

    pub fn root() -> Viewer {
        Viewer::new("root", true, None, May::default(), None)
    }

    impl Commands {
        /// The clock moved (tests: a window passing).
        pub fn set_clock(&self, clock: impl Fn() -> i64 + Send + Sync + 'static) {
            *self.clock.write().unwrap_or_else(|p| p.into_inner()) = Arc::new(clock);
        }

    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use cratarr_domain::change::{ChangeId, UndoState};

    use super::testing::{Stepping, T0, stepped};
    use super::*;
    use super::testing::{alice, root};
    use crate::app::base_journal::BaseJournal;

    /// A stand-in change log: standing at 42, a Change's records logged at 43.
    #[derive(Default)]
    struct LogStandIn {
        logged: std::sync::Mutex<Vec<i64>>,
    }

    impl cratarr_core::serve::changes::ChangeLog for LogStandIn {
        fn rev(&self) -> i64 {
            42
        }
        fn log_records_now(&self, records: &[i64]) -> anyhow::Result<Option<i64>> {
            self.logged.lock().unwrap().extend_from_slice(records);
            Ok(Some(43))
        }
    }

    /// The path reads and writes the change log by core's trait alone (OWN-1, cut 23: the served library sits above it).
    #[test]
    fn the_path_holds_the_change_log_by_its_trait() {
        let log = Arc::new(LogStandIn::default());
        let path = Commands::new(Arc::new(Journal::open(None).unwrap()), Some(log.clone()), Arc::new(|| 14));
        assert_eq!(path.rev(), 42, "where the change log stands");
        assert_eq!(path.logged(None, &[7, 9]).unwrap(), 43, "a Change's records logged at its rev");
        assert_eq!(*log.logged.lock().unwrap(), vec![7, 9]);
    }

    /// The path with the stepping kind registered, over a journal of its own, its clock at t0 (moved by the test).
    fn stepping() -> (Arc<Journal>, Commands, Arc<Stepping>, Arc<std::sync::atomic::AtomicI64>) {
        let journal = Arc::new(Journal::open(None).unwrap());
        let path = Commands::new(journal.clone(), None, Arc::new(|| 14));
        let clock = Arc::new(std::sync::atomic::AtomicI64::new(T0));
        let c = clock.clone();
        path.set_clock(move || c.load(std::sync::atomic::Ordering::SeqCst));
        let kind = Arc::new(Stepping::default());
        path.register(kind.clone());
        (journal, path, kind, clock)
    }

    /// SE1b (e), per object, in order (the owner: a cancel's unmonitor stuck, the request asked again: the old unmonitor never
    /// lands after the new monitor): two changes of one object, the older's step failing; the newer's step waits behind it; the
    /// older's answering, both run, the older first.
    #[tokio::test]
    async fn se1b_e_a_newer_change_of_an_object_waits_behind_an_older_ones_step() {
        let (journal, path, kind, clock) = stepping();
        let (older, _) = {
            let (c, s) = stepped("request:7");
            journal.write_blocking(|tx| journal.intend_with_steps(tx, &c, &s)).unwrap()
        };
        let (newer, _) = {
            let (c, s) = stepped("request:7");
            journal.write_blocking(|tx| journal.intend_with_steps(tx, &c, &s)).unwrap()
        };
        let (other, _) = {
            let (c, s) = stepped("request:8");
            journal.write_blocking(|tx| journal.intend_with_steps(tx, &c, &s)).unwrap()
        };
        kind.failing.lock().unwrap().push((older.0, 0));
        assert_eq!(path.resume().await.unwrap(), 1, "another object's change goes on");
        assert_eq!(*kind.ran.lock().unwrap(), [(other.0, 0)], "the older's step failed; the newer's waited behind it");
        kind.failing.lock().unwrap().clear();
        clock.store(cratarr_domain::steps::again_at(1, T0), std::sync::atomic::Ordering::SeqCst);
        assert_eq!(path.resume().await.unwrap(), 2);
        assert_eq!(*kind.ran.lock().unwrap(), [(other.0, 0), (older.0, 0), (newer.0, 0)], "the older first, then the newer");
        assert!(journal.unsettled().unwrap().is_empty(), "every change applied");
    }

    /// SE1b (f), stuck and still tried (the owner, 12-02: shown in Health from the fifth failure, tried at the backoff after): a
    /// step failing five times is on Health's list; the service back, the next try applies its change and the list empties.
    #[tokio::test]
    async fn se1b_f_a_step_failing_five_times_is_stuck_and_still_tried() {
        let (journal, path, kind, clock) = stepping();
        let (id, _) = {
            let (c, s) = stepped("request:9");
            journal.write_blocking(|tx| journal.intend_with_steps(tx, &c, &s)).unwrap()
        };
        kind.failing.lock().unwrap().push((id.0, 0));
        for tries in 1..=5u32 {
            assert_eq!(path.resume().await.unwrap(), 0);
            assert_eq!(journal.steps_of(id).unwrap()[0].row.tries, tries);
            let now = clock.load(std::sync::atomic::Ordering::SeqCst);
            clock.store(cratarr_domain::steps::again_at(tries, now), std::sync::atomic::Ordering::SeqCst);
        }
        assert_eq!(journal.stuck_steps().unwrap().iter().map(|s| s.change).collect::<Vec<_>>(), [id], "stuck from the fifth: Health's list");
        kind.failing.lock().unwrap().clear();
        assert_eq!(path.resume().await.unwrap(), 1, "still tried at its wait: the service back, the change applied");
        assert!(journal.stuck_steps().unwrap().is_empty() && journal.unsettled().unwrap().is_empty());
    }

    /// Five passes, each at its step's wait: a step failing every time is stuck after them, its next wait ahead.
    async fn five_passes(path: &Commands, clock: &std::sync::atomic::AtomicI64) {
        for tries in 1..=5u32 {
            if tries > 1 {
                let now = clock.load(std::sync::atomic::Ordering::SeqCst);
                clock.store(cratarr_domain::steps::again_at(tries - 1, now), std::sync::atomic::Ordering::SeqCst);
            }
            path.resume().await.unwrap();
        }
    }

    /// SE1b (f), a person's hand (the owner, 12-02; SCENARIOS-S3: "retry runs it, drop undoes the change's done steps"): Health's
    /// list holds each stuck change with its step and cause, and one waiting behind it; a change not stuck is still going; Try again
    /// runs its step at once, its wait or not, and answers its cause when it fails again; Drop, to who may undo it, leaves its step
    /// not run unrun and undoes its done one, the change undone and the one behind it let go on; dropped once.
    #[tokio::test]
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    async fn se1b_f_a_stuck_change_is_tried_again_at_once_or_dropped_its_done_steps_undone() {
        use cratarr_domain::steps::{Hand, Planned, Refused, State as StepState, StepKind};
        let (journal, path, kind, clock) = stepping();
        let state = |id: ChangeId| journal.change_entry(id).unwrap().unwrap().change.state;
        let two = |object: &str| {
            let (c, [s]) = stepped(object);
            journal.write_blocking(|tx| journal.intend_with_steps(tx, &c, &[s, Planned { kind: StepKind::Store, what: "the request marked told".into(), data: "{}".into() }])).unwrap().0
        };
        let one = |object: &str| {
            let (c, s) = stepped(object);
            journal.write_blocking(|tx| journal.intend_with_steps(tx, &c, &s)).unwrap().0
        };
        let (tried, dropped) = (two("request:1"), two("request:2"));
        kind.failing.lock().unwrap().extend([(tried.0, 1), (dropped.0, 1)]);
        five_passes(&path, &clock).await;
        let (waits, once) = (one("request:2"), one("request:3"));
        kind.failing.lock().unwrap().push((once.0, 0));
        assert_eq!(path.resume().await.unwrap(), 0, "the stuck wait; one behind them; one failing once");
        let shown: Vec<(String, Option<String>, Option<String>, Option<String>)> =
            path.stuck().unwrap().into_iter().map(|s| (s.token, s.what, s.cause, s.behind)).collect();
        let (told, away, named) = (Some("the request marked told".to_string()), Some("Lidarr is away.".to_string()), Some("a request taken back".to_string()));
        assert_eq!(
            shown,
            [(tried.token(), told.clone(), away.clone(), None), (dropped.token(), told, away, None), (waits.token(), None, None, named)],
            "Health's list: each stuck change with its step and cause, then the one behind"
        );
        assert!(matches!(path.take(&root(), &once.token(), Hand::Retry).await, Err(NotTaken::Refused(Refused::Going))), "not stuck");
        // Try again: at once, though its wait is ahead; failing again, its cause.
        assert!(journal.steps_of(tried).unwrap()[1].row.next_at > clock.load(std::sync::atomic::Ordering::SeqCst));
        assert!(matches!(path.take(&root(), &tried.token(), Hand::Retry).await, Err(NotTaken::FailedAgain(c)) if c == "Lidarr is away."));
        assert_eq!(journal.steps_of(tried).unwrap()[1].row.tries, 6, "run at once");
        kind.failing.lock().unwrap().retain(|&(c, _)| c != tried.0);
        path.take(&root(), &tried.token(), Hand::Retry).await.unwrap();
        assert_eq!(state(tried), UndoState::Open, "the service back: applied");
        // Drop: Undo's rule; its step not run stays unrun, its done one undone, the change undone; the one behind it goes on.
        assert!(matches!(path.take(&alice(), &dropped.token(), Hand::Drop).await, Err(NotTaken::Refused(Refused::NotYours))));
        path.take(&root(), &dropped.token(), Hand::Drop).await.unwrap();
        assert_eq!(*kind.undone.lock().unwrap(), [(dropped.0, 0)]);
        assert_eq!(journal.steps_of(dropped).unwrap().iter().map(|s| s.row.state.clone()).collect::<Vec<_>>(), [StepState::Undone, StepState::Dropped]);
        assert!(matches!(state(dropped), UndoState::Undone { .. }));
        assert_eq!(state(waits), UndoState::Open, "no longer behind it: applied");
        assert!(matches!(path.take(&root(), &dropped.token(), Hand::Drop).await, Err(NotTaken::Refused(Refused::Settled))), "dropped once");
        kind.failing.lock().unwrap().clear();
        let now = clock.load(std::sync::atomic::Ordering::SeqCst);
        clock.store(cratarr_domain::steps::again_at(1, now), std::sync::atomic::Ordering::SeqCst);
        assert_eq!(path.resume().await.unwrap(), 1);
        assert!(path.stuck().unwrap().is_empty() && journal.unsettled().unwrap().is_empty());
    }
}
