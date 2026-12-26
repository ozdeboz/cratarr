//! Analyses's methods on the signals store, as an extension trait the move made.
use cratarr_domain::ids::FolderKey;
#[cfg(any(test, feature = "test-utils"))]
use std::path::{Path, PathBuf};

use anyhow::Result;
use rusqlite::{OptionalExtension, params};
use cratarr_store::catalogue::signals::SignalsStore;

/// What analyses asks of the signals store.
pub trait AnalysesSignalsStore {
    /// The store (`store`), for the tests here and the crates' above.
    #[cfg(any(test, feature = "test-utils"))]
    fn store_for_tests(&self) -> Option<&cratarr_core::db::Store>;

    /// Its writer (SE0: the store's, logged when held long); none where the file can't be opened.
    #[cfg(test)]
    fn conn(&self) -> Option<cratarr_core::db::Writing<'_>>;

    /// Its kept reader (SE0): a read beside the writer, never waiting on a write; none where the file can't be opened.
    fn reader(&self) -> Option<Result<cratarr_core::db::Reading<'_>>>;

    /// A file's signals kept for it as it is now (`size`, `mtime`): none where none is, or kept of it as it was.
    fn get(&self, folder: FolderKey, rel: &str, size: i64, mtime: i64) -> Option<Vec<u8>>;

    /// A file's signals kept, as it is now; false where the file can't be kept.
    fn put(&self, folder: FolderKey, rel: &str, size: i64, mtime: i64, signals: &[u8]) -> Result<bool>;

    /// Every key kept, and those of them gone (`gone` says which), dropped (AN2.5's sweep). Only once the visuals opened it. How many.
    fn sweep(&self, gone: &mut dyn FnMut(i64, &str) -> bool) -> usize;
}

impl AnalysesSignalsStore for SignalsStore {
    #[cfg(any(test, feature = "test-utils"))]
    fn store_for_tests(&self) -> Option<&cratarr_core::db::Store> {
        self.store()
    }

    #[cfg(test)]
    #[track_caller]
    fn conn(&self) -> Option<cratarr_core::db::Writing<'_>> {
        self.store().map(cratarr_core::db::Store::writer_for_tests)
    }

    #[track_caller]
    fn reader(&self) -> Option<Result<cratarr_core::db::Reading<'_>>> {
        self.store().map(|s| s.reader_blocking("signals"))
    }

    fn get(&self, folder: FolderKey, rel: &str, size: i64, mtime: i64) -> Option<Vec<u8>> {
        // SE0: on its reader; a reader it can't have reads as today's failed read did (none).
        self.reader()?
            .ok()?
            .query_row("SELECT signals FROM signals WHERE folder = ?1 AND rel = ?2 AND size = ?3 AND mtime = ?4", params![folder.number(), rel, size, mtime], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    fn put(&self, folder: FolderKey, rel: &str, size: i64, mtime: i64, signals: &[u8]) -> Result<bool> {
        let Some(store) = self.store() else { return Ok(false) };
        store.owned::<cratarr_core::db::marks::Media>().write_blocking(|tx| {
            tx.execute(
                "INSERT INTO signals (folder, rel, size, mtime, signals) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (folder, rel) DO UPDATE SET size = excluded.size, mtime = excluded.mtime, signals = excluded.signals",
                params![folder.number(), rel, size, mtime, signals],
            )?;
            Ok(true)
        })
    }

    fn sweep(&self, gone: &mut dyn FnMut(i64, &str) -> bool) -> usize {
        if !self.opened() {
            return 0;
        }
        let Some(store) = self.store() else { return 0 };
        // SE1: every key gone dropped in one transaction, or none: a failed delete stops the sweep and is said (the next
        // sweep tries again), never passed over.
        let swept = store.owned::<cratarr_core::db::marks::Media>().write_blocking(|tx| {
            let mut st = tx.prepare("SELECT folder, rel FROM signals")?;
            let keys = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
            drop(st);
            let mut dropped = 0;
            for (folder, rel) in keys.iter().filter(|(f, r)| gone(*f, r)) {
                dropped += tx.execute("DELETE FROM signals WHERE folder = ?1 AND rel = ?2", params![folder, rel])?;
            }
            Ok(dropped)
        });
        swept.unwrap_or_else(|e| {
            tracing::warn!(target: "library", "the visuals' signals of files gone weren't swept ({e:#}): the next sweep tries again");
            0
        })
    }
}

#[cfg(any(test, feature = "test-utils"))]
#[path = "analyses_signals_store_tests.rs"]
mod analyses_signals_store_tests;

/// Test support of the trait's sources, beside their tests: as each source named its own.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    pub use super::analyses_signals_store_tests::testing::*;
}
