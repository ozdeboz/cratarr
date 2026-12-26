//! Crates's methods on the user data, as an extension trait the move made.

pub mod artist_joins;
pub mod labels;
use cratarr_core::db::file::UserdataTx;
use cratarr_domain::ids::AccountId;
use anyhow::Result;
use rusqlite::{OptionalExtension, params};

use cratarr_store::userdata::{UserData, now};
use cratarr_index::change_log::{ChangeKind, Op, log};
use cratarr_domain::ids::CrateId;
use cratarr_index::change_log;
use cratarr_store::userdata::ExcludedArtist;

/// What crates asks of the user data.
pub trait CratesData {
    /// A label put on `user`'s everywhere list (`out`) or taken off it, by its id, with its change-log row, in one transaction (the one
    /// path's Change, CP9): the rev that row took; none where it was so already.
    fn set_label_out(&self, tx: &UserdataTx, user: &AccountId, label: &str, out: bool) -> Result<Option<i64>>;

    /// The rev of `user`'s crate `id`'s last change logged, if one is kept, and the log's floor for crates (rows at or below it
    /// pruned): CT6's stale edit (T-DC1b-19), a pruned row never read as no change.
    fn crate_logged(&self, user: &AccountId, id: &CrateId) -> Result<(Option<i64>, i64)>;

    /// An entry kept as its own list put on `user`'s list (OQ-DC3-6 (b)): its key, its name and its records, as 0.18's step keeps one
    /// (an Undo of a 0.17 Out that resolved to one). Whether it was new. Blocking.
    fn exclude_listed(&self, tx: &UserdataTx, user: &AccountId, key: &str, name: &str, records: &[String]) -> Result<bool>;

    /// An artist excluded everywhere by `user` (decision 0083), by their key; excluded again, the name is the latest
    /// said and the time the first. Whether it is new.
    fn exclude_artist(&self, tx: &UserdataTx, user: &AccountId, key: &str, name: &str) -> Result<bool>;

    /// An artist taken back off `user`'s list: picked again. Whether they were on it.
    fn include_artist(&self, tx: &UserdataTx, user: &AccountId, key: &str) -> Result<bool>;

    /// An artist put on `user`'s everywhere list (`out`) or taken off it, with its change-log row, in one transaction (the one
    /// path's Change, SCENARIOS-GF CP9): the rev that row took; none where they were so already (put on again, the name is the
    /// latest said and nothing is logged).
    fn set_artist_out(&self, tx: &UserdataTx, user: &AccountId, key: &str, name: &str, out: bool) -> Result<Option<i64>>;

    /// The artists `user` excluded everywhere, the newest first.
    fn excluded_artist_list(&self, user: &AccountId) -> Result<Vec<ExcludedArtist>>;

    /// Every account's entries by a name (T-NAMES-8): (account, key, name), what a build resolves to artists once one of the name
    /// exists. Blocking.
    fn excluded_by_name(&self) -> Result<Vec<(String, String, String)>>;

    /// An entry by a name resolved (T-NAMES-8): in one transaction, `user`'s entry of `key` becomes one entry for each of `artists`
    /// (their ids, `ar-<n>`), each keeping when it was made and the name said; one already on the list stays as it is. Its change-log
    /// row, the account's alone. Whether it was there to resolve. Blocking.
    fn resolve_excluded(&self, tx: &UserdataTx, user: &AccountId, key: &str, artists: &[String]) -> Result<bool>;
}

impl CratesData for UserData {
    fn set_label_out(&self, tx: &UserdataTx, user: &AccountId, label: &str, out: bool) -> Result<Option<i64>> {
        // SE2: the crates' tables written here, made as the crates.
        let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
        let had: bool = tx.prepare_cached("SELECT 1 FROM excluded_label WHERE user = ?1 AND label = ?2")?.exists(params![user.as_str(), label])?;
        if had == out {
            return Ok(None);
        }
        if out {
            tx.execute("INSERT INTO excluded_label (user, label, at) VALUES (?1, ?2, ?3)", params![user.as_str(), label, now()])?;
        } else {
            tx.execute("DELETE FROM excluded_label WHERE user = ?1 AND label = ?2", params![user.as_str(), label])?;
        }
        log(tx, user, ChangeKind::Excluded, "labels", Op::Changed, false)?;
        let rev: i64 = tx.query_row("SELECT seq FROM sqlite_sequence WHERE name = 'change_log'", [], |r| r.get(0))?;
        Ok(Some(rev))
    }

    fn crate_logged(&self, user: &AccountId, id: &CrateId) -> Result<(Option<i64>, i64)> {
        change_log::crate_logged(&*self.reader()?, user, id)
    }

    fn exclude_listed(&self, tx: &UserdataTx, user: &AccountId, key: &str, name: &str, records: &[String]) -> Result<bool> {
        // SE2: the crates' tables written here, made as the crates.
        let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
        // SE1: the change and its log entry in one transaction.
        let new = tx.execute(
            "INSERT INTO excluded_artist (user, key, name, at, records) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (user, key) DO NOTHING",
            params![user.as_str(), key, name, now(), records.join(",")],
        )? > 0;
        if new {
            log(tx, user, ChangeKind::Excluded, "artists", Op::Changed, false)?;
        }
        Ok(new)
    }

    fn exclude_artist(&self, tx: &UserdataTx, user: &AccountId, key: &str, name: &str) -> Result<bool> {
        // SE2: the crates' tables written here, made as the crates.
        let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
        // SE1: the change and its log entry in one transaction.
        let had: bool = tx.prepare_cached("SELECT 1 FROM excluded_artist WHERE user = ?1 AND key = ?2")?.exists(params![user.as_str(), key])?;
        tx.execute(
            "INSERT INTO excluded_artist (user, key, name, at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (user, key) DO UPDATE SET name = excluded.name",
            params![user.as_str(), key, name, now()],
        )?;
        log(tx, user, ChangeKind::Excluded, "artists", Op::Changed, false)?;
        Ok(!had)
    }

    fn include_artist(&self, tx: &UserdataTx, user: &AccountId, key: &str) -> Result<bool> {
        // SE2: the crates' tables written here, made as the crates.
        let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
        // SE1: the change and its log entry in one transaction.
        let gone = tx.execute("DELETE FROM excluded_artist WHERE user = ?1 AND key = ?2", params![user.as_str(), key])? > 0;
        if gone {
            log(tx, user, ChangeKind::Excluded, "artists", Op::Changed, false)?;
        }
        Ok(gone)
    }

    fn set_artist_out(&self, tx: &UserdataTx, user: &AccountId, key: &str, name: &str, out: bool) -> Result<Option<i64>> {
        // SE2: the crates' tables written here, made as the crates.
        let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
        // SE1 by type: one transaction, the change with its change-log row (or the name alone, where it was so already).
        let had: bool = tx.prepare_cached("SELECT 1 FROM excluded_artist WHERE user = ?1 AND key = ?2")?.exists(params![user.as_str(), key])?;
        if had == out {
            if out {
                tx.execute("UPDATE excluded_artist SET name = ?3 WHERE user = ?1 AND key = ?2", params![user.as_str(), key, name])?;
            }
            return Ok(None);
        }
        if out {
            tx.execute("INSERT INTO excluded_artist (user, key, name, at) VALUES (?1, ?2, ?3, ?4)", params![user.as_str(), key, name, now()])?;
        } else {
            tx.execute("DELETE FROM excluded_artist WHERE user = ?1 AND key = ?2", params![user.as_str(), key])?;
        }
        log(tx, user, ChangeKind::Excluded, "artists", Op::Changed, false)?;
        let rev: i64 = tx.query_row("SELECT seq FROM sqlite_sequence WHERE name = 'change_log'", [], |r| r.get(0))?;
        Ok(Some(rev))
    }

    fn excluded_artist_list(&self, user: &AccountId) -> Result<Vec<ExcludedArtist>> {
        // SE2: the crates' tables read here, made as the crates.
        let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT key, name, at, records FROM excluded_artist WHERE user = ?1 ORDER BY at DESC, key")?;
        let rows = st.query_map([user.as_str()], |r| {
            Ok(ExcludedArtist { key: r.get(0)?, name: r.get(1)?, at: r.get(2)?, records: r.get::<_, Option<String>>(3)?.map(|l| l.split(',').filter(|s| !s.is_empty()).map(str::to_string).collect()) })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn excluded_by_name(&self) -> Result<Vec<(String, String, String)>> {
        // SE2: the crates' tables read here, made as the crates.
        let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT user, key, name FROM excluded_artist WHERE records IS NULL AND key NOT LIKE 'ar-%' ORDER BY user, key")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn resolve_excluded(&self, tx: &UserdataTx, user: &AccountId, key: &str, artists: &[String]) -> Result<bool> {
        // SE2: the crates' tables written here, made as the crates.
        let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
        let Some((name, at)): Option<(String, i64)> =
            tx.prepare_cached("SELECT name, at FROM excluded_artist WHERE user = ?1 AND key = ?2 AND records IS NULL")?.query_row(params![user.as_str(), key], |r| Ok((r.get(0)?, r.get(1)?))).optional()?
        else {
            return Ok(false);
        };
        tx.execute("DELETE FROM excluded_artist WHERE user = ?1 AND key = ?2", params![user.as_str(), key])?;
        for artist in artists {
            tx.execute("INSERT OR IGNORE INTO excluded_artist (user, key, name, at) VALUES (?1, ?2, ?3, ?4)", params![user.as_str(), artist, name, at])?;
        }
        log(tx, user, ChangeKind::Excluded, "artists", Op::Changed, false)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests;
