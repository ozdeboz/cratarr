//! What the trait's methods from `store`'s `userdata::labels` read of their own file, as it held it.

use cratarr_domain::ids::AccountId;
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use cratarr_store::userdata::labels::Kept;

pub fn kept_in(tx: &Connection, user: &AccountId, label: &str) -> Result<Kept> {
    // SE2: the crates' tables read here, made as the crates.
    let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
    let heart: Option<Option<i64>> = tx
        .prepare_cached("SELECT starred_at FROM annotation WHERE user = ?1 AND item = ?2 AND kind = 'label' AND starred = 1")?
        .query_row(params![user.as_str(), label], |r| r.get(0))
        .optional()?;
    let out: Option<i64> = tx.prepare_cached("SELECT at FROM excluded_label WHERE user = ?1 AND label = ?2")?.query_row(params![user.as_str(), label], |r| r.get(0)).optional()?;
    Ok(Kept { heart: heart.map(|at| at.unwrap_or(0)), out })
}

/// An account's Out entry of `label` as given: since `at` (epoch s), or none. The caller logs it.
pub fn put_label_out(conn: &Connection, user: &AccountId, label: &str, at: Option<i64>) -> Result<()> {
    // SE2: the crates' tables written here, made as the crates.
    let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
    match at {
        Some(at) => conn.prepare_cached("INSERT INTO excluded_label (user, label, at) VALUES (?1, ?2, ?3) ON CONFLICT (user, label) DO UPDATE SET at = excluded.at")?.execute(params![user.as_str(), label, at])?,
        None => conn.prepare_cached("DELETE FROM excluded_label WHERE user = ?1 AND label = ?2")?.execute(params![user.as_str(), label])?,
    };
    Ok(())
}
