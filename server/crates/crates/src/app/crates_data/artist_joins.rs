//! The artists put out everywhere as two artists are joined by hand, and as that is undone (MATCH.8): app does both in one
//! transaction with listening's (OWN-3).

use anyhow::Result;
use cratarr_domain::ids::AccountId;
use cratarr_index::change_log::{ChangeKind, Op, log};
use rusqlite::{Connection, params};

/// Each account's entry of `from` is `into`'s, which keeps its own where it has one. Each: the account, the name, since when,
/// whether `into` had one.
pub fn join_outs(tx: &Connection, from: &str, into: &str) -> Result<Vec<(String, String, i64, bool)>> {
    // SE2: the crates' tables written here, made as the crates.
    let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
    let mut joined = Vec::new();
    let outs: Vec<(String, String, i64, bool)> = tx
        .prepare("SELECT o.user, o.name, o.at, EXISTS (SELECT 1 FROM excluded_artist i WHERE i.user = o.user AND i.key = ?2) FROM excluded_artist o WHERE o.key = ?1 ORDER BY o.user")?
        .query_map(params![from, into], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (user, name, at, had) in outs {
        tx.execute("DELETE FROM excluded_artist WHERE user = ?1 AND key = ?2", params![user, from])?;
        if !had {
            tx.execute("INSERT INTO excluded_artist (user, key, name, at) VALUES (?1, ?2, ?3, ?4)", params![user, into, name, at])?;
        }
        log(tx, &AccountId::from_raw(user.clone()) /* I2: store next */, ChangeKind::Excluded, "artists", Op::Changed, false)?;
        joined.push((user, name, at, had));
    }
    Ok(joined)
}

/// What [`join_outs`] did, undone.
pub fn unjoin_outs(tx: &Connection, from: &str, into: &str, joined: &[(String, String, i64, bool)]) -> Result<()> {
    // SE2: the crates' tables written here, made as the crates.
    let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
    for (user, name, at, had) in joined {
        tx.execute("INSERT OR IGNORE INTO excluded_artist (user, key, name, at) VALUES (?1, ?2, ?3, ?4)", params![user, from, name, at])?;
        if !had {
            tx.execute("DELETE FROM excluded_artist WHERE user = ?1 AND key = ?2 AND at = ?3", params![user, into, at])?;
        }
        log(tx, &AccountId::from_raw(user.clone()) /* I2: store next */, ChangeKind::Excluded, "artists", Op::Changed, false)?;
    }
    Ok(())
}
