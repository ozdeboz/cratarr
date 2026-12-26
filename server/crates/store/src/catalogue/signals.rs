//! The visuals' signals in their own file (SCENARIOS-AN2): `signals.sqlite` beside the catalogue, keyed by `(folder, rel)` with the
//! file's size and mtime, as `beat_this` keeps its rows (Q-AN2-1, Q-AN2-2). The catalogue's `analysis_shape.bands` stays in its
//! schema, always NULL.

use cratarr_core::serve::notices::FileKey;
use std::path::{Path, PathBuf};

use anyhow::Result;
use rusqlite::{Connection, params};

/// The signals' file beside the catalogue.
pub const FILE: &str = "signals.sqlite";
pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS signals (
  folder INTEGER NOT NULL, rel TEXT NOT NULL, size INTEGER NOT NULL, mtime INTEGER NOT NULL, signals BLOB NOT NULL,
  PRIMARY KEY (folder, rel)) WITHOUT ROWID;";

/// The signals' file beside a catalogue file.
pub fn file_beside(catalogue: &Path) -> PathBuf {
    catalogue.with_file_name(FILE)
}

/// Opens the signals' file, made where missing, with its journal limited (ST1's 8 MiB).
pub fn open(file: Option<&Path>) -> Result<Connection> {
    let conn = cratarr_core::db::open(file)?;
    if file.is_some() {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "journal_size_limit", 8 * 1024 * 1024)?;
    }
    conn.execute_batch(SCHEMA)?;
    Ok(conn)
}

/// The analyses' open step on the catalogue (decision 0115 point 3, as the top lists them): their signals' store beside its file,
/// kept and read through it and told the files it moves or copies (core's `FilesFollowed`, OWN-1 S4), so the catalogue opens and
/// names nothing of the analyses.
pub const OPEN: super::open_steps::Opened = super::open_steps::Opened { name: "the visuals' signals beside the catalogue", run: attach };

fn attach(cat: &super::Catalogue) -> Result<()> {
    let store = std::sync::Arc::new(SignalsStore::beside(cat.catalogue_file.file()));
    cat.attach_signals(store.clone());
    cat.attach_files_followed(store);
    Ok(())
}

/// The visuals' signals as the catalogue keeps and reads them (AN2.5): their own file beside it, never attached to it, opened when
/// the visuals first ask (AN2.7), not at the start. Its path is the catalogue's own, given at its open; a file that can't be opened says
/// so once and keeps none (the visuals work them out again), never a reason to read `bands`.
pub struct SignalsStore {
    file: Option<PathBuf>,
    /// Its writer and its one kept WAL reader (SE0, SCENARIOS-S3: every store a `db::Store`), opened when first asked; none
    /// where the file can't be opened.
    conn: std::sync::OnceLock<Option<cratarr_core::db::Store>>,
}

impl SignalsStore {
    /// Beside the catalogue at `catalogue`; in memory for a catalogue in memory.
    pub fn beside(catalogue: Option<&Path>) -> Self {
        Self { file: catalogue.map(file_beside), conn: std::sync::OnceLock::new() }
    }

    /// The store, opened when first asked; none where it can't be.
    pub fn store(&self) -> Option<&cratarr_core::db::Store> {
        self.conn
            .get_or_init(|| match open(self.file.as_deref()).and_then(|c| cratarr_core::db::Store::new(cratarr_domain::store::StoreName::Signals, self.file.as_deref(), c)).and_then(|s| s.open_readers_now().map(|()| s)) {
                Ok(s) => Some(s),
                Err(e) => {
                    tracing::warn!(target: "library", "the visuals' signals can't be kept or read ({e:#}): they are worked out again");
                    None
                }
            })
            .as_ref()
    }

    /// Whether the visuals opened it yet: a sweep before that has nothing to sweep.
    pub fn opened(&self) -> bool {
        self.conn.get().is_some_and(Option::is_some)
    }
}

impl cratarr_core::serve::notices::FilesFollowed for SignalsStore {
    /// Files that moved (from, to), after the catalogue's own commit: their signals by the new key. Best effort: a row left behind is
    /// served for no file, and swept.
    fn files_moved(&self, moves: &[(FileKey, FileKey)]) {
        if moves.is_empty() || !self.opened() && self.file.as_ref().is_none_or(|f| !f.exists()) {
            return;
        }
        let Some(store) = self.store() else { return };
        let done = store.owned::<cratarr_core::db::marks::Media>().write_blocking(|tx| {
            for ((ff, fr), (tf, tr)) in moves {
                tx.execute("UPDATE OR REPLACE signals SET folder = ?3, rel = ?4 WHERE folder = ?1 AND rel = ?2", params![ff, fr, tf, tr])?;
            }
            Ok(())
        });
        if let Err(e) = done {
            tracing::warn!(target: "library", "moved files' signals not followed ({e:#}): worked out again when they play");
        }
    }

    /// Files copied (original, copy), after the catalogue's own commit: the copy's signals made from the original's. Best effort.
    fn files_copied(&self, copies: &[(FileKey, FileKey)]) {
        if copies.is_empty() || !self.opened() && self.file.as_ref().is_none_or(|f| !f.exists()) {
            return;
        }
        let Some(store) = self.store() else { return };
        let done = store.owned::<cratarr_core::db::marks::Media>().write_blocking(|tx| {
            for ((ff, fr), (tf, tr)) in copies {
                tx.execute(
                    "INSERT OR REPLACE INTO signals (folder, rel, size, mtime, signals) SELECT ?3, ?4, size, mtime, signals FROM signals WHERE folder = ?1 AND rel = ?2",
                    params![ff, fr, tf, tr],
                )?;
            }
            Ok(())
        });
        if let Err(e) = done {
            tracing::warn!(target: "library", "copied files' signals not copied ({e:#}): worked out again when they play");
        }
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    pub fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cratarr-signals-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    pub fn kept_in_own_file(file: &Path) -> Vec<(i64, String)> {
        let c = Connection::open(file_beside(file)).unwrap();
        let mut st = c.prepare("SELECT folder, rel FROM signals ORDER BY folder, rel").unwrap();
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    }
}
