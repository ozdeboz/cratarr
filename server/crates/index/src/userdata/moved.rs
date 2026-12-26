//! What user data names by a track id that has gone, moved to the id that took its place (decision 0101: one id per track of
//! a record, so an id never splits between copies). One place for it, as two come here: a copy taking a record's tracks at a
//! build (`Serve::built_now`: mostly fresh ids nothing names, but a retired id can come back with its plays), and every pair
//! at once at the first start of 0.16.
//!
//! A table's rows that meet under one key fold by that table's rule: read, group, fold, delete, insert, as `UPDATE OR IGNORE`
//! would lose what clashes. Safe to repeat: once moved, a row names no old id. The first start moves the artists and the albums
//! by the same rules (`walk`).

use cratarr_domain::ids::AccountId;
use std::collections::HashMap;

use anyhow::Result;
use rusqlite::Transaction;

use crate::change_log::{ChangeKind, Op, log};
use cratarr_store::userdata::moved::hold;

/// A device told of a heart on the old id hears it went, and came to the new one, in order. What is no longer on says nothing:
/// the new id's own row says what it is.
pub fn log_moved(tx: &Transaction, moved: &HashMap<String, String>) -> Result<u64> {
    hold(tx, moved)?;
    let logged: Vec<(String, String, String)> = {
        let mut st = tx.prepare(&format!("SELECT account, kind, item FROM change_log WHERE op = '{}' AND seen_by = '' AND item IN (SELECT old FROM temp.moved_ids)", Op::Changed.as_str()))?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?
    };
    for (account, kind, item) in &logged {
        let (Some(kind), Some(to)) = (ChangeKind::of(kind), moved.get(item)) else { continue };
        log(tx, &AccountId::from_raw(account.clone()) /* I2: store next */, kind, item, Op::Deleted, false)?;
        log(tx, &AccountId::from_raw(account.clone()) /* I2: store next */, kind, to, Op::Changed, false)?;
    }
    Ok(logged.len() as u64)
}
