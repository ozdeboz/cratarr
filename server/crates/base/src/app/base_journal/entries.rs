//! What the trait's methods from `store`'s `entries` read of their own file, as it held it.

#[cfg(test)]
use cratarr_domain::ids::AccountId;
use anyhow::Result;
use cratarr_domain::change::{Change, ChangeId, ChangeKind, Step, UndoState};
#[cfg(test)]
use cratarr_domain::steps::Planned;
use cratarr_domain::steps::{Row as StepRow, State as StepState, StepKind};
use rusqlite::{Row, params};

#[cfg(test)]
use cratarr_store::journal::Journal;
use cratarr_store::entries::Kept;
use cratarr_store::entries::StepKept;

/// Written ahead, or the one its account's key found (`intend_change`, `intend_with_steps`): its id, and whether it is new.
pub(super) fn intend_in(tx: &rusqlite::Connection, c: &Change) -> Result<(ChangeId, bool)> {
    // SE2: the base's tables written here, made as the base.
    let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
    let made = tx.execute(
        "INSERT OR IGNORE INTO entries (kind, account, at, object, name, data, steps, state, key) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![c.kind.name(), c.who, c.at, c.object, c.name, c.data, serde_json::to_string(&c.steps)?, state_of(c), c.key],
    )? == 1;
    if made {
        return Ok((ChangeId(tx.last_insert_rowid()), true));
    }
    let id: i64 = tx.query_row(
        "SELECT id FROM entries WHERE coalesce(account, '') = coalesce(?1, '') AND key = ?2",
        params![c.who, c.key],
        |r| r.get(0),
    )?;
    Ok((ChangeId(id), false))
}

/// A step row read back; `None` for a kind this build doesn't know.
pub(super) fn step_kept(r: &Row) -> rusqlite::Result<Option<StepKept>> {
    let Some(kind) = StepKind::of(&r.get::<_, String>(2)?) else { return Ok(None) };
    let state = match r.get::<_, String>(5)?.as_str() {
        "done" => StepState::Done,
        "undone" => StepState::Undone,
        "not_undone" => StepState::NotUndone(r.get::<_, Option<String>>(6)?.unwrap_or_default()),
        "dropped" => StepState::Dropped,
        _ => StepState::Pending,
    };
    Ok(Some(StepKept {
        change: ChangeId(r.get(0)?),
        row: StepRow { place: r.get(1)?, state, tries: r.get(7)?, next_at: r.get(8)? },
        kind,
        what: r.get(3)?,
        data: r.get(4)?,
        cause: r.get(9)?,
    }))
}

fn state_of(c: &Change) -> &'static str {
    match c.state {
        UndoState::Waiting => "waiting",
        UndoState::Running => "running",
        UndoState::Open => "open",
        UndoState::Undoing { .. } => "undoing",
        UndoState::Undone { .. } => "undone",
        UndoState::NoLonger => "no_longer",
    }
}

/// A row read back; `None` for a kind this build doesn't know (it can't be undone here).
pub(super) fn kept(r: &Row) -> rusqlite::Result<Option<Kept>> {
    let kind: String = r.get(1)?;
    let Some(kind) = ChangeKind::of(&kind) else { return Ok(None) };
    let (state, undone_at, by): (String, Option<i64>, Option<String>) = (r.get(8)?, r.get(12)?, r.get(13)?);
    let state = match state.as_str() {
        "waiting" => UndoState::Waiting,
        "running" => UndoState::Running,
        "open" => UndoState::Open,
        "undoing" => UndoState::Undoing { by },
        "undone" => UndoState::Undone { at: undone_at.unwrap_or_default(), by },
        _ => UndoState::NoLonger,
    };
    let steps: String = r.get(7)?;
    let change = Change {
        id: ChangeId(r.get(0)?),
        kind,
        who: r.get(2)?,
        at: r.get(3)?,
        object: r.get(4)?,
        name: r.get(5)?,
        data: r.get(6)?,
        steps: serde_json::from_str::<Vec<Step>>(&steps).unwrap_or_default(),
        state,
        key: r.get(9)?,
        rev: r.get(10)?,
    };
    Ok(Some(Kept { change, answer: r.get(11)?, undo_rev: r.get(14)? }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::base_journal::BaseJournal;

    /// SE1b (SCENARIOS-S3): a change intended with its steps keeps them pending in their order, in the intent's transaction; a step
    /// is done once (a second done mark changes nothing); a failed try counts and waits by the steps' rule; from its fifth failure
    /// it is stuck (Health's list); a resend by its key plans nothing anew.
    #[test]
    fn se1b_a_changes_steps_are_kept_done_once_failed_with_their_wait_and_stuck_at_the_fifth() {
        let j = Journal::open(None).unwrap();
        let steps = [
            Planned { kind: StepKind::Outside, what: "Lidarr told to stop".into(), data: r#"{"group":"g"}"#.into() },
            Planned { kind: StepKind::Store, what: "the request marked told".into(), data: "{}".into() },
        ];
        let c = change(UndoState::Running, Some("K"));
        let (id, new) = j.write_blocking(|tx| j.intend_with_steps(tx, &c, &steps)).unwrap();
        assert!(new);
        let kept = j.steps_of(id).unwrap();
        assert_eq!(kept.iter().map(|s| (s.row.place, s.kind, s.row.state.clone())).collect::<Vec<_>>(), [(0, StepKind::Outside, StepState::Pending), (1, StepKind::Store, StepState::Pending)]);
        assert_eq!(j.write_blocking(|tx| j.intend_with_steps(tx, &c, &steps)).unwrap(), (id, false), "a resend: the first's");
        assert_eq!(j.steps_of(id).unwrap().len(), 2, "its steps not planned anew");
        assert!(j.write_blocking(|tx| j.step_done(tx, id, 0)).unwrap());
        assert!(!j.write_blocking(|tx| j.step_done(tx, id, 0)).unwrap(), "done once");
        assert_eq!(j.write_blocking(|tx| j.step_failed(tx, id, 0, "late", 100)).unwrap(), None, "a done step doesn't fail");
        for n in 1..=5 {
            assert_eq!(j.write_blocking(|tx| j.step_failed(tx, id, 1, "Lidarr away", 1_000)).unwrap(), Some(n));
        }
        let s = &j.steps_of(id).unwrap()[1];
        assert_eq!((s.row.tries, s.row.next_at, s.cause.as_deref()), (5, cratarr_domain::steps::again_at(5, 1_000), Some("Lidarr away")));
        assert_eq!(j.stuck_steps().unwrap().iter().map(|s| (s.change, s.row.place)).collect::<Vec<_>>(), [(id, 1)], "stuck from the fifth");
        assert!(j.write_blocking(|tx| j.step_done(tx, id, 1)).unwrap());
        assert!(j.stuck_steps().unwrap().is_empty(), "done: no longer stuck");
    }

    /// SE1b (f), a person's hand: a stuck step's Try again makes it due at once, its tries kept; a dropped change's steps not run
    /// are dropped (never run, never stuck), its done ones count their undo's tries afresh, stuck from the fifth too; an undo is
    /// marked once; one drop goes on.
    #[test]
    fn se1b_f_a_dropped_changes_steps_not_run_never_run_and_its_undo_counts_afresh() {
        let j = Journal::open(None).unwrap();
        let step = |what: &str| Planned { kind: StepKind::Store, what: what.into(), data: "{}".into() };
        let (id, _) = j.write_blocking(|tx| j.intend_with_steps(tx, &change(UndoState::Running, Some("K")), &[step("one"), step("two"), step("three")])).unwrap();
        assert!(j.write_blocking(|tx| j.step_done(tx, id, 0)).unwrap());
        for _ in 0..5 {
            j.write_blocking(|tx| j.step_failed(tx, id, 1, "away", 1_000)).unwrap();
        }
        assert_eq!(j.stuck_steps().unwrap().iter().map(|s| (s.change, s.row.place)).collect::<Vec<_>>(), [(id, 1)]);
        assert!(j.write_blocking(|tx| j.step_retry(tx, id, 1, 1_005)).unwrap());
        let s = &j.steps_of(id).unwrap()[1];
        assert_eq!((s.row.next_at, s.row.tries), (1_005, 5), "due at once, its tries kept");
        assert!(j.write_blocking(|tx| j.drop_change(tx, id, Some(&AccountId::from_raw("root")))).unwrap());
        assert!(!j.write_blocking(|tx| j.drop_change(tx, id, Some(&AccountId::from_raw("root")))).unwrap(), "one drop goes on");
        let kept = j.steps_of(id).unwrap();
        assert_eq!(
            kept.iter().map(|s| (s.row.state.clone(), s.row.tries)).collect::<Vec<_>>(),
            [(StepState::Done, 0), (StepState::Dropped, 5), (StepState::Dropped, 0)]
        );
        assert!(j.stuck_steps().unwrap().is_empty(), "a dropped step is never stuck");
        for n in 1..=5 {
            assert_eq!(j.write_blocking(|tx| j.undo_failed(tx, id, 0, "held open", 2_000)).unwrap(), Some(n));
        }
        assert_eq!(
            j.stuck_steps().unwrap().iter().map(|s| (s.change, s.row.place, s.cause.clone())).collect::<Vec<_>>(),
            [(id, 0, Some("held open".to_string()))],
            "its undo stuck"
        );
        assert!(j.write_blocking(|tx| j.step_undone(tx, id, 0, &StepState::Undone)).unwrap());
        assert!(!j.write_blocking(|tx| j.step_undone(tx, id, 0, &StepState::Undone)).unwrap(), "undone once");
        assert!(j.write_blocking(|tx| j.step_undone(tx, id, 1, &StepState::Done)).is_err(), "an undo never comes out done");
        assert!(j.stuck_steps().unwrap().is_empty());
    }

    fn change(state: UndoState, key: Option<&str>) -> Change {
        Change {
            id: ChangeId(0),
            kind: ChangeKind::ArtistOut,
            who: Some("alice".into()),
            at: 1_800_000_000,
            object: "artist:glass harbour".into(),
            name: "Glass Harbour excluded everywhere".into(),
            data: r#"{"out":true}"#.into(),
            steps: Vec::new(),
            state,
            key: key.map(str::to_string),
            rev: None,
        }
    }

    /// §0's store: write-ahead, then applied at its rev with its answer; a claim taken once (CP3); a start against a cancel, one
    /// outcome (CP8); a resend by its key finds its Change; an id never given twice. Red first: new (no table of Changes; today's
    /// `claim_change` holds the playlists' alone).
    #[test]
    fn a_change_is_kept_claimed_once_and_found_by_its_key() {
        let j = Journal::open(None).unwrap();
        let (id, new) = j.write_blocking(|tx| j.intend_change(tx, &change(UndoState::Running, Some("K")))).unwrap();
        assert!(new);
        assert_eq!(j.write_blocking(|tx| j.intend_change(tx, &change(UndoState::Running, Some("K")))).unwrap(), (id, false), "a resend: the one kept");
        assert_eq!(j.change_by_key(Some(&AccountId::from_raw("alice")), "K").unwrap(), Some(id));
        assert_eq!(j.change_by_key(Some(&AccountId::from_raw("bob")), "K").unwrap(), None, "a key is its account's");
        let (bobs, _) = j.write_blocking(|tx| j.intend_change(tx, &Change { who: Some("bob".into()), ..change(UndoState::Running, Some("K")) })).unwrap();
        assert_ne!(bobs, id, "a key is its account's");
        assert_eq!(j.change_entry(id).unwrap().unwrap().change.state, UndoState::Running);
        assert!(j.write_blocking(|tx| j.change_applied(tx, id, 41, r#"{"key":"glass harbour"}"#)).unwrap());
        assert!(!j.write_blocking(|tx| j.change_applied(tx, id, 42, "{}")).unwrap(), "applied once");
        let kept = j.change_entry(id).unwrap().unwrap();
        assert_eq!((kept.change.state.clone(), kept.change.rev, kept.answer.as_deref()), (UndoState::Open, Some(41), Some(r#"{"key":"glass harbour"}"#)));
        // Two Undos: one claims, the other changes nothing; a claim handed back can be claimed again.
        assert!(j.write_blocking(|tx| j.claim_undo(tx, id, Some(&AccountId::from_raw("alice")))).unwrap());
        assert!(!j.write_blocking(|tx| j.claim_undo(tx, id, Some(&AccountId::from_raw("alice")))).unwrap());
        assert_eq!(j.change_entry(id).unwrap().unwrap().change.state, UndoState::Undoing { by: Some("alice".into()) });
        j.write_blocking(|tx| j.release_undo(tx, id)).unwrap();
        assert!(j.write_blocking(|tx| j.claim_undo(tx, id, Some(&AccountId::from_raw("alice")))).unwrap());
        assert!(j.write_blocking(|tx| j.change_undone(tx, id, 1_800_000_100, 43)).unwrap());
        assert!(!j.write_blocking(|tx| j.claim_undo(tx, id, Some(&AccountId::from_raw("alice")))).unwrap(), "undone: no second Undo");
        let kept = j.change_entry(id).unwrap().unwrap();
        assert_eq!((kept.change.state, kept.undo_rev), (UndoState::Undone { at: 1_800_000_100, by: Some("alice".into()) }, Some(43)));
        // A queued Change: its start and an Undo's cancel, one outcome whichever comes first.
        let (queued, _) = j.write_blocking(|tx| j.intend_change(tx, &change(UndoState::Waiting, None))).unwrap();
        assert!(j.write_blocking(|tx| j.cancel_change(tx, queued, 1_800_000_200, Some(&AccountId::from_raw("alice")))).unwrap());
        assert!(!j.write_blocking(|tx| j.start_change(tx, queued)).unwrap(), "cancelled: its job never runs");
        let (started, _) = j.write_blocking(|tx| j.intend_change(tx, &change(UndoState::Waiting, None))).unwrap();
        assert!(j.write_blocking(|tx| j.start_change(tx, started)).unwrap());
        assert!(!j.write_blocking(|tx| j.cancel_change(tx, started, 1_800_000_200, Some(&AccountId::from_raw("alice")))).unwrap(), "started: no cancel");
        let unsettled: Vec<ChangeId> = j.unsettled().unwrap().iter().map(|k| k.change.id).collect();
        assert_eq!(unsettled, [bobs, started], "running (bob's never applied, and the started one): for the start to settle");
        // Forgotten: gone, and its id never given again.
        j.write_blocking(|tx| j.forget_change(tx, started)).unwrap();
        assert!(j.change_entry(started).unwrap().is_none());
        let (next, _) = j.write_blocking(|tx| j.intend_change(tx, &change(UndoState::Running, None))).unwrap();
        assert!(next.0 > started.0, "{next:?} after {started:?}");
        // A kept Change is never forgotten.
        j.write_blocking(|tx| j.forget_change(tx, id)).unwrap();
        assert!(j.change_entry(id).unwrap().is_some());
    }
}
