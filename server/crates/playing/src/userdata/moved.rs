//! What user data names by a track id that has gone, moved to the id that took its place (decision 0101: one id per track of
//! a record, so an id never splits between copies). One place for it, as two come here: a copy taking a record's tracks at a
//! build (`Serve::built_now`: mostly fresh ids nothing names, but a retired id can come back with its plays), and every pair
//! at once at the first start of 0.16.
//!
//! A table's rows that meet under one key fold by that table's rule: read, group, fold, delete, insert, as `UPDATE OR IGNORE`
//! would lose what clashes. Safe to repeat: once moved, a row names no old id. The first start moves the artists and the albums
//! by the same rules (`walk`).

use std::collections::HashMap;

use anyhow::Result;
use rusqlite::{Transaction, params};

/// The apps' saved queues: a list each, a place in it staying the place it was.
pub fn queues(tx: &Transaction, moved: &HashMap<String, String>) -> Result<u64> {
    // SE2 (Q1): as its owner's, as `fold_pairs`'.
    let _owner = cratarr_core::db::owned::acting_for("app_queue");
    let saved: Vec<(String, String, String)> = {
        let mut st = tx.prepare("SELECT user, client, songs FROM app_queue")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?
    };
    let mut n = 0;
    for (user, client, songs) in saved {
        let now = songs.split(',').map(|s| moved.get(s).map_or(s, String::as_str)).collect::<Vec<_>>().join(",");
        if now != songs {
            tx.execute("UPDATE app_queue SET songs = ?3 WHERE user = ?1 AND client = ?2", params![user, client, now])?;
            n += 1;
        }
    }
    Ok(n)
}
