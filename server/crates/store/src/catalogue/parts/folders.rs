use cratarr_domain::ids::FolderKey;
use std::path::PathBuf;
#[cfg(any(test, feature = "test-utils"))]
use std::sync::atomic::Ordering;
#[cfg(any(test, feature = "test-utils"))]
use rusqlite::params;
use serde::Serialize;
use super::super::Catalogue;

#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "CatalogueProgress"))]
#[cfg_attr(test, ts(export))]
pub struct Progress {
    /// What the background pass is doing now, if anything: "walking", "reading tags", "linking <server>".
    pub doing: Option<String>,
    /// Epoch seconds of the last completed pass.
    pub last_pass: Option<i64>,
    /// Problems of the last pass (unreadable folders, a server that failed), one line each.
    pub problems: Vec<String>,
}

/// The folders in use, by their ids for life (0101 point 1, the owner 2026-11-04): a folder keeps its id while it is
/// used and takes it again when it comes back; a new one takes an id never given before. So nothing that names a folder
/// by its id (served album ids, Subsonic's music folders, the journal, queued conversions) changes when libraries come
/// and go. The lowest id in use is the folder playlist lines are made from (Music's, 0, since the first start).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InUse(pub std::collections::BTreeMap<FolderKey, PathBuf>);

impl FromIterator<(FolderKey, PathBuf)> for InUse {
    fn from_iter<T: IntoIterator<Item = (FolderKey, PathBuf)>>(iter: T) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl Catalogue {
    /// Tests: a whole pass taken as ended (or not).
    #[cfg(any(test, feature = "test-utils"))]
    pub fn set_passed_for_tests(&self, passed: bool) {
        self.passed.store(passed, Ordering::SeqCst);
    }

    /// Tests elsewhere: a file found wrong, as a read would leave it.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn issue_for_tests(&self, folder: FolderKey, rel: &str, issue: &str, detail: &str) {
        self.db().execute("UPDATE files SET issue = ?3, issue_detail = ?4 WHERE folder = ?1 AND rel = ?2", params![folder.number(), rel, issue, detail]).unwrap();
    }
}
