//! Base's methods on the journal, as an extension trait the move made.

mod entries;
use cratarr_domain::ids::AccountId;
use anyhow::{Result, anyhow};
use cratarr_core::db::file::JournalTx;
use cratarr_domain::change::{Change, ChangeId, UndoState};
use cratarr_domain::steps::{Planned, State as StepState};
use rusqlite::{OptionalExtension, params};

use cratarr_store::journal::Journal;
use cratarr_store::entries::COLUMNS;
use cratarr_store::entries::Kept;
use cratarr_store::entries::STEP_COLUMNS;
use cratarr_store::entries::StepKept;
use crate::app::base_moved::BaseMoved;
/// What base asks of the journal.
pub trait BaseJournal {
    /// Write-ahead (§0's `intend`): `c` kept before its command applies, `waiting` or `running` as its state says, its id
    /// given now (the token the answer carries at once). A Change already kept with its account's key is that one: the id
    /// and `false`.
    fn intend_change(&self, tx: &JournalTx, c: &Change) -> Result<(ChangeId, bool)>;

    /// Write-ahead with its steps (SE1b, SCENARIOS-S3: a change that crosses a boundary): `c` kept as `intend_change` keeps it,
    /// and its steps planned with it in the same transaction, each pending, in their order. A resend (its key kept) plans nothing
    /// anew: the steps are the first's.
    fn intend_with_steps(&self, tx: &JournalTx, c: &Change, steps: &[Planned]) -> Result<(ChangeId, bool)>;

    /// A change's steps as kept, in their order (none: a change of one store, or none planned). On its reader.
    fn steps_of(&self, id: ChangeId) -> Result<Vec<StepKept>>;

    /// A step done (`pending` to `done`): false where it was not pending (done already: its done mark is the first's).
    fn step_done(&self, tx: &JournalTx, id: ChangeId, place: u32) -> Result<bool>;

    /// A step's try failed at `now`, and why: counted, and due again by the steps' rule (`steps::again_at`). Its tries now; none
    /// where it was not pending.
    fn step_failed(&self, tx: &JournalTx, id: ChangeId, place: u32, cause: &str, now: i64) -> Result<Option<u32>>;

    /// A done step's undo failed at `now` (its change dropped), and why: counted and due again as a step's try is. Its tries now;
    /// none where it was not done.
    fn undo_failed(&self, tx: &JournalTx, id: ChangeId, place: u32, cause: &str, now: i64) -> Result<Option<u32>>;

    /// A person's Try again on a stuck step (SE1b): due at once (`now`), its tries kept. False where it is neither pending nor done.
    fn step_retry(&self, tx: &JournalTx, id: ChangeId, place: u32, now: i64) -> Result<bool>;

    /// A change dropped by a person (SE1b, `running` to `undoing`, by them), in its caller's transaction (S11): its steps not run
    /// never will be (`dropped`); its done ones are undone next, last first, their tries counted afresh. False where it was no
    /// longer running (one drop goes on).
    fn drop_change(&self, tx: &JournalTx, id: ChangeId, by: Option<&AccountId>) -> Result<bool>;

    /// A done step's undo, as it came out: `undone`, or `not_undone` with why. False where it was not done (marked once).
    fn step_undone(&self, tx: &JournalTx, id: ChangeId, place: u32, outcome: &StepState) -> Result<bool>;

    /// A try failed of a step in `state`: counted, its cause kept, due again by the steps' rule. Read and written in its caller's
    /// transaction (S11).
    fn failed(&self, tx: &JournalTx, id: ChangeId, place: u32, state: &str, cause: &str, now: i64) -> Result<Option<u32>>;

    /// The steps stuck (`steps::stuck`: failed `steps::TRIES_MOST` times or more, pending in a change being applied or done in one
    /// being dropped), oldest change first: what Health shows, with their change and their cause. On its reader.
    fn stuck_steps(&self) -> Result<Vec<StepKept>>;

    /// Its job starts (`waiting` to `running`): false when an Undo cancelled it first, and the job doesn't run (CP8).
    fn start_change(&self, tx: &JournalTx, id: ChangeId) -> Result<bool>;

    /// It applied: open for its Undo, at the rev its own change-log rows took, its command's answer kept. False when it was
    /// not running (cancelled, or settled already).
    fn change_applied(&self, tx: &JournalTx, id: ChangeId, rev: i64, answer: &str) -> Result<bool>;

    /// It never happened (refused or failed before its store's write, or a stop the start found unapplied): gone.
    fn forget_change(&self, tx: &JournalTx, id: ChangeId) -> Result<()>;

    /// An Undo of it before its job started (`waiting` to `undone`): nothing was applied. False when the job started first.
    fn cancel_change(&self, tx: &JournalTx, id: ChangeId, at: i64, by: Option<&AccountId>) -> Result<bool>;

    /// Take it for undoing (`open` to `undoing`): true for the one Undo that goes on; any other changes nothing (CP3).
    fn claim_undo(&self, tx: &JournalTx, id: ChangeId, by: Option<&AccountId>) -> Result<bool>;

    /// Hand a claim back (its Undo was refused or failed): it can be undone again.
    fn release_undo(&self, tx: &JournalTx, id: ChangeId) -> Result<()>;

    /// Its Undo done, at the rev it took: undone by whoever claimed it.
    fn change_undone(&self, tx: &JournalTx, id: ChangeId, at: i64, rev: i64) -> Result<bool>;

    /// A Change as kept; none when it isn't (never was, forgotten, or a kind this build doesn't know).
    fn change_entry(&self, id: ChangeId) -> Result<Option<Kept>>;

    /// The Change `account` sent with `key` (an `Idempotency-Key`), if one was: a resend finds it (ID2).
    fn change_by_key(&self, account: Option<&AccountId>, key: &str) -> Result<Option<ChangeId>>;

    /// The Changes a stop left between their intent and their end (`running`), or in their Undo (`undoing`), oldest first: for
    /// the start to settle by what their stores show.
    fn unsettled(&self) -> Result<Vec<Kept>>;

    /// The kept changes as they must read after the move (`Moved::change`, Q25): what a day's Undo holds against the stores.
    /// `events` and `file_runs` are left: an old link to a gone album finds "was deleted" by its old id, and a run's ids only
    /// match each other. Both are in the report, as left. Blocking.
    fn move_changes(&self, tx: &JournalTx, moved: &cratarr_store::moved::Moved) -> Result<cratarr_store::moved::Report>;
}

impl BaseJournal for Journal {
    fn intend_change(&self, tx: &JournalTx, c: &Change) -> Result<(ChangeId, bool)> {
        if !matches!(c.state, UndoState::Waiting | UndoState::Running) {
            return Err(anyhow!("a Change is intended waiting or running"));
        }
        // SE1: written ahead, or the one its key found, in its caller's transaction (S11).
        entries::intend_in(tx, c)
    }

    fn intend_with_steps(&self, tx: &JournalTx, c: &Change, steps: &[Planned]) -> Result<(ChangeId, bool)> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        if !matches!(c.state, UndoState::Waiting | UndoState::Running) {
            return Err(anyhow!("a Change is intended waiting or running"));
        }
        let (id, new) = entries::intend_in(tx, c)?;
        if new {
            let mut put = tx.prepare_cached("INSERT INTO change_steps (change, place, kind, what, data) VALUES (?1, ?2, ?3, ?4, ?5)")?;
            for (place, s) in steps.iter().enumerate() {
                put.execute(params![id.0, place as i64, s.kind.name(), s.what, s.data])?;
            }
        }
        Ok((id, new))
    }

    fn steps_of(&self, id: ChangeId) -> Result<Vec<StepKept>> {
        // SE2: the base's tables read here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(&format!("SELECT {STEP_COLUMNS} FROM change_steps WHERE change = ?1 ORDER BY place"))?;
        let rows = st.query_map([id.0], entries::step_kept)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows.into_iter().flatten().collect())
    }

    fn step_done(&self, tx: &JournalTx, id: ChangeId, place: u32) -> Result<bool> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        Ok(tx.execute("UPDATE change_steps SET state = 'done', cause = NULL WHERE change = ?1 AND place = ?2 AND state = 'pending'", params![id.0, place])? == 1)
    }

    fn step_failed(&self, tx: &JournalTx, id: ChangeId, place: u32, cause: &str, now: i64) -> Result<Option<u32>> {
        self.failed(tx, id, place, "pending", cause, now)
    }

    fn undo_failed(&self, tx: &JournalTx, id: ChangeId, place: u32, cause: &str, now: i64) -> Result<Option<u32>> {
        self.failed(tx, id, place, "done", cause, now)
    }

    fn step_retry(&self, tx: &JournalTx, id: ChangeId, place: u32, now: i64) -> Result<bool> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        Ok(tx.execute("UPDATE change_steps SET next_at = ?3 WHERE change = ?1 AND place = ?2 AND state IN ('pending', 'done')", params![id.0, place, now])? == 1)
    }

    fn drop_change(&self, tx: &JournalTx, id: ChangeId, by: Option<&AccountId>) -> Result<bool> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        if tx.execute("UPDATE entries SET state = 'undoing', undone_by = ?2 WHERE id = ?1 AND state = 'running'", params![id.0, by.map(AccountId::as_str)])? == 0 {
            return Ok(false);
        }
        tx.execute("UPDATE change_steps SET state = 'dropped' WHERE change = ?1 AND state = 'pending'", [id.0])?;
        tx.execute("UPDATE change_steps SET tries = 0, next_at = 0, cause = NULL WHERE change = ?1 AND state = 'done'", [id.0])?;
        Ok(true)
    }

    fn step_undone(&self, tx: &JournalTx, id: ChangeId, place: u32, outcome: &StepState) -> Result<bool> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let why = match outcome {
            StepState::Undone => None,
            StepState::NotUndone(why) => Some(why.as_str()),
            other => return Err(anyhow!("an undo comes out undone or not undone, not {}", other.name())),
        };
        Ok(tx.execute(
            "UPDATE change_steps SET state = ?3, why = ?4, cause = NULL WHERE change = ?1 AND place = ?2 AND state = 'done'",
            params![id.0, place, outcome.name(), why],
        )? == 1)
    }

    fn failed(&self, tx: &JournalTx, id: ChangeId, place: u32, state: &str, cause: &str, now: i64) -> Result<Option<u32>> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let tries: Option<u32> = tx
            .query_row("SELECT tries FROM change_steps WHERE change = ?1 AND place = ?2 AND state = ?3", params![id.0, place, state], |r| r.get(0))
            .optional()?;
        let Some(tries) = tries.map(|t| t + 1) else { return Ok(None) };
        tx.execute(
            "UPDATE change_steps SET tries = ?3, next_at = ?4, cause = ?5 WHERE change = ?1 AND place = ?2",
            params![id.0, place, tries, cratarr_domain::steps::again_at(tries, now), cause],
        )?;
        Ok(Some(tries))
    }

    fn stuck_steps(&self) -> Result<Vec<StepKept>> {
        // SE2: the base's tables read here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(&format!(
            "SELECT {STEP_COLUMNS} FROM change_steps WHERE tries >= ?1 AND (
               (state = 'pending' AND change IN (SELECT id FROM entries WHERE state = 'running'))
               OR (state = 'done' AND change IN (SELECT id FROM entries WHERE state = 'undoing')))
             ORDER BY change, place"
        ))?;
        let rows = st.query_map([cratarr_domain::steps::TRIES_MOST], entries::step_kept)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows.into_iter().flatten().collect())
    }

    fn start_change(&self, tx: &JournalTx, id: ChangeId) -> Result<bool> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        Ok(tx.execute("UPDATE entries SET state = 'running' WHERE id = ?1 AND state = 'waiting'", [id.0])? == 1)
    }

    fn change_applied(&self, tx: &JournalTx, id: ChangeId, rev: i64, answer: &str) -> Result<bool> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        Ok(tx.execute("UPDATE entries SET state = 'open', rev = ?2, answer = ?3 WHERE id = ?1 AND state = 'running'", params![id.0, rev, answer])? == 1)
    }

    fn forget_change(&self, tx: &JournalTx, id: ChangeId) -> Result<()> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        tx.execute("DELETE FROM entries WHERE id = ?1 AND state IN ('waiting', 'running')", [id.0])?;
        Ok(())
    }

    fn cancel_change(&self, tx: &JournalTx, id: ChangeId, at: i64, by: Option<&AccountId>) -> Result<bool> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        Ok(tx.execute(
            "UPDATE entries SET state = 'undone', undone_at = ?2, undone_by = ?3 WHERE id = ?1 AND state = 'waiting'",
            params![id.0, at, by.map(AccountId::as_str)],
        )? == 1)
    }

    fn claim_undo(&self, tx: &JournalTx, id: ChangeId, by: Option<&AccountId>) -> Result<bool> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        Ok(tx.execute("UPDATE entries SET state = 'undoing', undone_by = ?2 WHERE id = ?1 AND state = 'open'", params![id.0, by.map(AccountId::as_str)])? == 1)
    }

    fn release_undo(&self, tx: &JournalTx, id: ChangeId) -> Result<()> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        tx.execute("UPDATE entries SET state = 'open', undone_by = NULL WHERE id = ?1 AND state = 'undoing'", [id.0])?;
        Ok(())
    }

    fn change_undone(&self, tx: &JournalTx, id: ChangeId, at: i64, rev: i64) -> Result<bool> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        Ok(tx.execute("UPDATE entries SET state = 'undone', undone_at = ?2, undo_rev = ?3 WHERE id = ?1 AND state = 'undoing'", params![id.0, at, rev])? == 1)
    }

    fn change_entry(&self, id: ChangeId) -> Result<Option<Kept>> {
        // SE2: the base's tables read here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let db = self.reader()?;
        let row = db.query_row(&format!("SELECT {COLUMNS} FROM entries WHERE id = ?1"), [id.0], entries::kept).optional()?;
        Ok(row.flatten())
    }

    fn change_by_key(&self, account: Option<&AccountId>, key: &str) -> Result<Option<ChangeId>> {
        // SE2: the base's tables read here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let db = self.reader()?;
        let id: Option<i64> = db
            .query_row("SELECT id FROM entries WHERE coalesce(account, '') = coalesce(?1, '') AND key = ?2", params![account.map(AccountId::as_str), key], |r| r.get(0))
            .optional()?;
        Ok(id.map(ChangeId))
    }

    fn unsettled(&self) -> Result<Vec<Kept>> {
        // SE2: the base's tables read here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let db = self.reader()?;
        let mut st = db.prepare(&format!("SELECT {COLUMNS} FROM entries WHERE state IN ('running', 'undoing') ORDER BY id"))?;
        let rows = st.query_map([], entries::kept)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows.into_iter().flatten().collect())
    }

    fn move_changes(&self, tx: &JournalTx, moved: &cratarr_store::moved::Moved) -> Result<cratarr_store::moved::Report> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let rows: Vec<(i64, String)> = tx.prepare("SELECT id, change FROM changes")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        let (n, mut walk) = (rows.len() as u64, cratarr_store::moved::Walk::default());
        for (id, text) in rows {
            let mut change: serde_json::Value = serde_json::from_str(&text)?;
            let was = change.clone();
            moved.change(&mut change, &mut walk);
            if change != was {
                tx.execute("UPDATE changes SET change = ?2 WHERE id = ?1", params![id, change.to_string()])?;
            }
        }
        let mut report = cratarr_store::moved::Report::default();
        report.walked("journal: changes", n, walk);
        for table in ["events", "file_runs"] {
            // SE2: each count made as its table's owner (`file_runs` is above the base).
            let _owner = cratarr_core::db::owned::acting_for(table);
            let held: i64 = tx.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))?;
            report.table(&format!("journal: {table} (left)"), held as u64, held as u64, 0);
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests;
