//! The one table of Changes (SCENARIOS-GF §0; DOMAIN-CORE §11): every command on the one path keeps its Change here, in the
//! journal's file beside RN's job rows and DI01's, on its one connection. A row is kept for good; what undoing it needs
//! (`data`) goes with its kind's window (T-GF-11). Its id is never handed out again (AUTOINCREMENT), and its token is `j<id>`.
//!
//! - **Write-ahead** (`intend_change`): written before its command applies, as `waiting` (its job not started) or `running`;
//!   then `change_applied` with the rev its own change-log rows took (CP9), or `forget_change`: it never happened.
//! - **One outcome at a time**, each a compare-and-set on its `state`: a job's `start_change` against an Undo's
//!   `cancel_change` (CP8), two Undos' `claim_undo` (CP3); the loser changes nothing.
//! - **A resend finds its Change** by its account and key (`change_by_key`; `intend_change` answers the one already kept).
//! - Named apart from the album events' `intend`, `applied` and `forget` (`journal.rs`), which GF's rest folds into this table.
use cratarr_domain::change::{Change, ChangeId};
use cratarr_domain::steps::{Row as StepRow, StepKind};

/// The table, made when missing: safe at every open.
pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS entries (
  id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, account TEXT, at INTEGER NOT NULL, object TEXT NOT NULL,
  name TEXT NOT NULL, data TEXT NOT NULL, steps TEXT NOT NULL DEFAULT '[]', state TEXT NOT NULL, key TEXT, rev INTEGER,
  answer TEXT, undone_at INTEGER, undone_by TEXT, undo_rev INTEGER);
CREATE UNIQUE INDEX IF NOT EXISTS entries_key ON entries (coalesce(account, ''), key) WHERE key IS NOT NULL;
CREATE TABLE IF NOT EXISTS change_steps (
  change INTEGER NOT NULL, place INTEGER NOT NULL, kind TEXT NOT NULL, what TEXT NOT NULL, data TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'pending', why TEXT, tries INTEGER NOT NULL DEFAULT 0, next_at INTEGER NOT NULL DEFAULT 0, cause TEXT,
  PRIMARY KEY (change, place)) WITHOUT ROWID;
";

/// A change's step as kept (SE1b): its place, state, tries and when it is due (what `steps::next` reads), and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepKept {
    pub change: ChangeId,
    pub row: StepRow,
    pub kind: StepKind,
    pub what: String,
    pub data: String,
    /// Its last failed try's cause.
    pub cause: Option<String>,
}

pub const STEP_COLUMNS: &str = "change, place, kind, what, data, state, why, tries, next_at, cause";

/// A Change as kept, with what its command answered (a resend gets it again) and the rev its Undo took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub change: Change,
    /// Its command's result, as answered (JSON); none before it applied.
    pub answer: Option<String>,
    pub undo_rev: Option<i64>,
}

pub const COLUMNS: &str = "id, kind, account, at, object, name, data, steps, state, key, rev, answer, undone_at, undone_by, undo_rev";
