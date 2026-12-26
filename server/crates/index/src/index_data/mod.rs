//! Index's methods on the user data, as an extension trait the move made.

mod account;
pub mod annotations;
pub mod preferences;
use cratarr_core::db::file::UserdataTx;

use anyhow::Result;

use cratarr_store::userdata::moved::walk;
use cratarr_store::userdata::UserData;
use cratarr_store::moved::Report;
use cratarr_store::userdata::albums::BY_BASE;
use cratarr_store::userdata::albums::BY_ID;
use cratarr_store::userdata::albums::HEARD;
use cratarr_store::userdata::albums::REVIEWS;
use cratarr_domain::ids::AccountId;
use crate::change_log::ChangeKind;
use crate::change_log::Op;
#[cfg(any(test, feature = "test-utils"))]
use crate::change_log::Since;
use crate::change_log::log;
use crate::change_log;
use cratarr_store::userdata::Stale;
use cratarr_store::userdata::now;
use cratarr_store::userdata::now_ms;
use std::collections::BTreeMap;
use std::sync::Arc;
use crate::preferences as kept;
use cratarr_domain::userdata::preferences::PreferenceChanged;
/// What index asks of the user data.
pub trait IndexData {
    /// Records merged since (0.17's fold, F2.11; two copies joined, F11.1): what names each that went by its id, (that one, the one it
    /// went into), follows the one it went into, as the first start moved albums' ids (`walk`, each table's own rule where two rows
    /// meet): hearts and ratings, what was added and imported, the found facts and words, a copy's review and what was heard of it, what
    /// was said by hand. One transaction. What moved. Blocking.
    fn follow_records(&self, tx: &UserdataTx, merged: &[(String, String)]) -> Result<Report>;

    /// The change log's counter now: the rev of its last change.
    fn change_rev(&self) -> Result<i64>;

    /// An artist's view changed for `user` alone (LVA.1: their heart, their Out entry).
    fn artist_changed_for(&self, tx: &UserdataTx, user: &AccountId, artist: &str) -> Result<()>;

    /// A label's view changed for `user` alone (LVA.1, LBL.6: their heart).
    fn label_changed_for(&self, tx: &UserdataTx, user: &AccountId, label: &str) -> Result<()>;

    /// `user`'s crates a write changed (CT6): each by its id, changed or deleted, its earlier row gone, one transaction. The rev of
    /// the last.
    fn crates_changed(&self, tx: &UserdataTx, user: &AccountId, rows: &[(String, Op)]) -> Result<i64>;

    /// Whether `account`'s `item` changed later than `at` (epoch ms) already: a write made at `at` then changes
    /// nothing. One at the same time is not older (the same write sent again).
    fn change_is_older(&self, account: &AccountId, kind: ChangeKind, item: &str, at: i64) -> Result<bool>;

    /// `account`'s `item` changed (`op`) at `at` (epoch ms; the device's time, or now): kept as its last change unless
    /// a later one is, and logged.
    fn mark_changed(&self, tx: &UserdataTx, account: &AccountId, kind: ChangeKind, item: &str, op: Op, at: i64) -> Result<()>;

    /// A user's own settings (decision 0051: Radio's and Autoplay's defaults and the like, as the apps keep them) and
    /// their version; version 0 and none while nothing is kept.
    fn settings_of(&self, user: &AccountId) -> Result<(i64, serde_json::Value)>;

    /// A user's settings, kept over the version `base`; the new version, or `Stale` where `base` is not the one kept.
    fn put_settings(&self, tx: &UserdataTx, user: &AccountId, base: i64, settings: &serde_json::Value) -> Result<std::result::Result<i64, Stale>>;

    /// Whether an account keeps its play history (0.9.5, the owner: Personal › Tracking; its settings' `tracking`, on
    /// unless set off). Off: nothing of its listening is kept, sent or learned from; what it said (favourites, ratings,
    /// exclusions) still counts.
    fn tracking(&self, user: &AccountId) -> bool;

    /// Every preference `account` keeps, by key. Blocking.
    fn preferences(&self, account: &AccountId) -> Result<BTreeMap<String, preferences::Preference>>;

    /// Keep `value` as `account`'s `key` when `changed` (epoch ms) is later than the kept change: the latest change wins,
    /// a tie keeps what is kept. A change dated ahead of the server's clock counts as now, as every change a device dates
    /// (`ctx::ChangeAt`), so a device whose clock runs ahead cannot outlast later changes. Answers what is kept afterwards;
    /// a kept change is told to the account's open pages. Blocking.
    fn set_preference(&self, tx: &UserdataTx, account: &AccountId, key: &str, value: &serde_json::Value, changed: i64) -> Result<preferences::Preference>;

    /// The libraries `account` has switched off, as `source/library`. Blocking.
    fn hidden_libraries(&self, account: &AccountId) -> Result<Vec<String>>;

    /// `hidden_libraries` as every stream asks for it: read once and kept until the account changes it, where the change
    /// is told (`set_preference`). The lock held over the read, so a change landing meanwhile cannot leave the old list.
    /// One that cannot be read counts as nothing off, and is asked again.
    fn hidden_libraries_kept(&self, account: &AccountId) -> Arc<Vec<String>>;

    /// `libraries` (each `source/library`) switched off for each of `accounts`, beside what they have off: libraries that start
    /// off for them (0101 point 6: someone's own music, at its making; everyone else's, for an account new here). Only then: one
    /// switched on again stays on. Each account's list read and written once, as one change, in one transaction (RF12, the review of
    /// runs 11 and 12, RB11, RA14), so no other writer's list lands between the read and the write; stamped past the kept change
    /// (now, or the kept one's millisecond and one), so a tie, or one dated ahead, never drops it (run 12's close: root kept Bob's
    /// music on). Its accounts' open pages are told, and their streams read it anew. Blocking.
    fn switch_library_off(&self, tx: &UserdataTx, accounts: &[AccountId], libraries: &[String]) -> Result<()>;

    /// Every kept change of a preference from now on, whoever's.
    fn subscribe_preferences(&self) -> tokio::sync::broadcast::Receiver<PreferenceChanged>;

    /// A cheap summary of the services' words as kept: it changes when they do. A person's own are `hand_words_stamp`'s.
    fn words_stamp(&self) -> Result<i64>;
}

impl IndexData for UserData {
    fn follow_records(&self, tx: &UserdataTx, merged: &[(String, String)]) -> Result<Report> {
        let mut report = Report::default();
        if !merged.is_empty() {
            for place in BY_ID.iter().chain(&BY_BASE).chain([&REVIEWS, &HEARD]) {
                walk(tx, place, merged, &mut report)?;
            }
        }
        Ok(report)
    }

    fn change_rev(&self) -> Result<i64> {
        change_log::rev(&*self.reader()?)
    }

    fn artist_changed_for(&self, tx: &UserdataTx, user: &AccountId, artist: &str) -> Result<()> {
        // SE1 by type: its log entry, and the rev it took, in its caller's transaction.
        log(tx, user, ChangeKind::Artist, artist, Op::Changed, false)?;
        let rev = change_log::rev(tx)?;
        // Told to that account's pages alone (LVA.2), once it commits.
        let (artists_for, told) = (self.artists_for().clone(), cratarr_store::userdata::ArtistFor { user: user.clone(), rev, artist: artist.to_string() });
        tx.after_commit(move || {
            let _ = artists_for.send(told);
        });
        Ok(())
    }

    fn label_changed_for(&self, tx: &UserdataTx, user: &AccountId, label: &str) -> Result<()> {
        Ok(log(tx, user, ChangeKind::Label, label, Op::Changed, false)?)
    }

    fn crates_changed(&self, tx: &UserdataTx, user: &AccountId, rows: &[(String, Op)]) -> Result<i64> {
        for (id, op) in rows {
            log(tx, user, ChangeKind::Crate, id, *op, false)?;
        }
        change_log::rev(tx)
    }

    fn change_is_older(&self, account: &AccountId, kind: ChangeKind, item: &str, at: i64) -> Result<bool> {
        change_log::is_older(&*self.reader()?, account, kind, item, at)
    }

    fn mark_changed(&self, tx: &UserdataTx, account: &AccountId, kind: ChangeKind, item: &str, op: Op, at: i64) -> Result<()> {
        change_log::stamp(tx, account, kind, item, at)?;
        log(tx, account, kind, item, op, false)
    }

    fn settings_of(&self, user: &AccountId) -> Result<(i64, serde_json::Value)> {
        account::settings_in(&*self.reader()?, user)
    }

    fn put_settings(&self, tx: &UserdataTx, user: &AccountId, base: i64, settings: &serde_json::Value) -> Result<std::result::Result<i64, Stale>> {
        // SE1: compared with what is kept and written, in one transaction.
        let kept = crate::preferences::settings_of(tx, user.as_str())?.map(|(version, _)| version);
        if kept.unwrap_or(0) != base {
            return Ok(Err(Stale));
        }
        let version = now_ms().max(base + 1);
        crate::preferences::put_settings(tx, user.as_str(), version, &settings.to_string(), now())?;
        Ok(Ok(version))
    }

    fn tracking(&self, user: &AccountId) -> bool {
        self.reader().map_or(true, |r| annotations::tracking_in(&r, user))
    }

    fn preferences(&self, account: &AccountId) -> Result<BTreeMap<String, preferences::Preference>> {
        let mut out = BTreeMap::new();
        for (key, value, changed) in kept::all(&*self.reader()?, account.as_str())? {
            out.insert(key, preferences::Preference { value: serde_json::from_str(&value).unwrap_or(serde_json::Value::Null), changed });
        }
        Ok(out)
    }

    fn set_preference(&self, tx: &UserdataTx, account: &AccountId, key: &str, value: &serde_json::Value, changed: i64) -> Result<preferences::Preference> {
        let changed = changed.min(cratarr_store::userdata::now_ms());
        // SE1 by type: kept where newer, and what is kept read back, in its caller's transaction; told once it commits.
        let (was_kept, value, changed) = kept::keep_if_newer(tx, account.as_str(), key, &value.to_string(), changed)?;
        if was_kept {
            let (hidden, preferences, told) = (self.hidden().clone(), self.preferences_field().clone(), PreferenceChanged { account: account.clone(), key: key.to_string() });
            tx.after_commit(move || {
                if told.key == preferences::HIDDEN_LIBRARIES {
                    hidden.lock().unwrap_or_else(|p| p.into_inner()).remove(told.account.as_str());
                }
                let _ = preferences.send(told);
            });
        }
        Ok(preferences::Preference { value: serde_json::from_str(&value).unwrap_or(serde_json::Value::Null), changed })
    }

    fn hidden_libraries(&self, account: &AccountId) -> Result<Vec<String>> {
        let value = kept::kept_of(&*self.reader()?, account.as_str(), preferences::HIDDEN_LIBRARIES)?.map(|(v, _)| v);
        Ok(value.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default())
    }

    fn hidden_libraries_kept(&self, account: &AccountId) -> Arc<Vec<String>> {
        let mut kept = self.hidden().lock().unwrap_or_else(|p| p.into_inner());
        if let Some(list) = kept.get(account.as_str()) {
            return list.clone();
        }
        match self.hidden_libraries(account) {
            Ok(list) => kept.entry(account.to_string()).or_insert(Arc::new(list)).clone(),
            Err(e) => {
                tracing::warn!(account = %account, reason = %format!("{e:#}"), "the libraries switched off not read");
                Arc::default()
            }
        }
    }

    fn switch_library_off(&self, tx: &UserdataTx, accounts: &[AccountId], libraries: &[String]) -> Result<()> {
        let mut told = Vec::new();
        // SE1 by type: every account's switch in its caller's transaction (IMMEDIATE dropped: the one writer is the store's).
        for account in accounts {
            let was = kept::kept_of(tx, account.as_str(), preferences::HIDDEN_LIBRARIES)?;
            let mut off: Vec<String> = was.as_ref().and_then(|(v, _)| serde_json::from_str(v).ok()).unwrap_or_default();
            let had = off.len();
            for library in libraries {
                if !off.iter().any(|k| k == library) {
                    off.push(library.clone());
                }
            }
            if off.len() == had {
                continue;
            }
            let changed = cratarr_store::userdata::now_ms().max(was.map_or(0, |(_, at)| at + 1));
            kept::put(tx, account.as_str(), preferences::HIDDEN_LIBRARIES, &serde_json::json!(off).to_string(), changed)?;
            told.push(account.clone());
        }
        let (hidden, preferences) = (self.hidden().clone(), self.preferences_field().clone());
        tx.after_commit(move || {
            {
                let mut hidden = hidden.lock().unwrap_or_else(|p| p.into_inner());
                for account in &told {
                    hidden.remove(account.as_str());
                }
            }
            for account in told {
                let _ = preferences.send(PreferenceChanged { account: account.clone(), key: preferences::HIDDEN_LIBRARIES.to_string() });
            }
        });
        Ok(())
    }

    fn subscribe_preferences(&self) -> tokio::sync::broadcast::Receiver<PreferenceChanged> {
        self.preferences_field().subscribe()
    }

    fn words_stamp(&self) -> Result<i64> {
        let db = self.reader()?;
        let (n, at): (i64, i64) = db.query_row("SELECT count(*), coalesce(max(at), 0) FROM words", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(n.wrapping_mul(31).wrapping_add(at))
    }
}

#[cfg(any(test, feature = "test-utils"))]
mod tests;

/// Test support of the trait's sources, beside their tests: as each source named its own.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    pub use super::tests::offline_testing::*;
}
