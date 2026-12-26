//! A label's heart and Out entry written together, and logged (OWN-3).

use cratarr_domain::ids::AccountId;
use anyhow::Result;
use rusqlite::Connection;
use cratarr_index::change_log::{ChangeKind, Op, log};
use cratarr_store::userdata::labels::Kept;

/// An account's heart and Out entry of `label` set to `k`, in the caller's transaction: its Out list's change logged where it moved.
pub(super) fn put_in(tx: &Connection, user: &AccountId, label: &str, k: Kept, was: Kept) -> Result<()> {
    cratarr_listening::app::listening_data::put_label_heart(tx, user, label, k.heart)?;
    cratarr_crates::app::crates_data::labels::put_label_out(tx, user, label, k.out)?;
    if k.out != was.out {
        log(tx, user, ChangeKind::Excluded, "labels", Op::Changed, false)?;
    }
    if k.heart != was.heart {
        log(tx, user, ChangeKind::Label, label, Op::Changed, false)?;
    }
    Ok(())
}
