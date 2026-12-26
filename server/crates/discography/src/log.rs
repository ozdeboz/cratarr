//! The change log's writer (decision 0087; SCENARIOS-DC1 LV1, LV10, LV11): what the catalogue owes the log, read, moved into the user
//! data's change log at a new rev, and told to every page. One a server, made by the top over the three parts it takes: the
//! catalogue that owes, the user data whose log it is, the served library whose pages hear it (decision 0115 point 7).

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::Result;
use cratarr_domain::ids::ArtistId;
use cratarr_domain::ids::served as ids;
use cratarr_index::change_log::{ChangeKind, Op, log_for_everyone};
use cratarr_index::index_data::IndexData;
use cratarr_index::serve::changes::{RecordChanged, RecordsChanged};
use cratarr_index::serve::library::Library;
use cratarr_store::catalogue::Catalogue;
use cratarr_store::userdata::UserData;

use crate::discography_catalogue::{CatalogueArtistJoins, CatalogueOwed, CatalogueLabelJoins};

/// The most owed records moved at once: a burst goes in several, each its own rev (LV12).
const OWED_AT_ONCE: usize = 5_000;

/// The labels' or the artists' owed rows (its number, whom, whether still known) as a page is told them, `served` their id there. One
/// joined into another (`merged`) is gone from its own place, its row naming where it went (MATCH.8, LVA.1, LVA.3); one forgotten is
/// its tombstone.
fn told_of(owed: &[(i64, i64, bool)], merged: &HashMap<i64, i64>, served: fn(i64) -> String) -> Vec<RecordChanged> {
    let told = |(_, one, known): &(i64, i64, bool)| match merged.get(one) {
        Some(into) => RecordChanged { id: served(*one), op: "merged", into: Some(served(*into)) },
        None if *known => RecordChanged { id: served(*one), op: "changed", into: None },
        None => RecordChanged { id: served(*one), op: "forgotten", into: None },
    };
    owed.iter().map(told).collect()
}

/// What is told, as the change log's rows: changed, or gone from its place.
fn rows_of(told: &[RecordChanged]) -> Vec<(String, Op, Option<String>)> {
    told.iter().map(|c| (c.id.clone(), if c.op == "changed" { Op::Changed } else { Op::Deleted }, c.into.clone())).collect()
}

/// What the catalogue owes the change log, moved into it and told.
pub struct RecordLog {
    catalogue: Arc<Catalogue>,
    userdata: Arc<UserData>,
    library: Arc<Library>,
}

impl RecordLog {
    pub fn new(catalogue: Arc<Catalogue>, userdata: Arc<UserData>, library: Arc<Library>) -> Self {
        Self { catalogue, userdata, library }
    }

    /// Labels a view shows that changed (SCENARIOS-DC3 LVA.1, the label twin), moved from what the catalogue owes into the change log,
    /// as the artists' are: one row a label, its latest; one gone `deleted`. A failure is logged; what is owed stays owed. Blocking.
    pub fn labels_logged(&self) {
        loop {
            let owed = match self.catalogue.owed_labels(OWED_AT_ONCE) {
                Ok(owed) if !owed.is_empty() => owed,
                Ok(_) => return,
                Err(e) => {
                    tracing::warn!(target: "library", reason = %format!("{e:#}"), "the labels' changes were not read for the change log");
                    return;
                }
            };
            if let Err(e) = self.log_owed_labels(&owed) {
                tracing::warn!(target: "library", reason = %format!("{e:#}"), "the labels' changes were not logged: owed for the next check");
                return;
            }
            if owed.len() < OWED_AT_ONCE {
                return;
            }
        }
    }

    /// Owed labels into the change log at one rev, moved out of what the catalogue owes, and told to every page: that rev.
    fn log_owed_labels(&self, owed: &[(i64, i64, bool)]) -> Result<i64> {
        let merged = self.catalogue.merged_labels().unwrap_or_default();
        let told = told_of(owed, &merged, ids::label);
        let rev = self.userdata.file().write_blocking(|ud_tx| log_for_everyone(ud_tx, ChangeKind::Label, &rows_of(&told)))?;
        { let cat = &self.catalogue; cat.file().write_blocking(|cat_tx| cat.owed_labels_moved(cat_tx, owed)) }?;
        self.library.changes().tell_labels(RecordsChanged { rev, ids: told });
        Ok(rev)
    }

    /// A label's list read ended (SCENARIOS-DC3 LVA.4, F8), whatever it found or failed: its view changed (`looking` ends, with its
    /// rows or why there are none), so it is owed to the change log and told to every page now, not at the next check. A failure is
    /// logged; what is owed is told at the next check. Blocking.
    pub fn label_list_ended(&self, label: i64) {
        let cat = &self.catalogue;
        if let Err(e) = cat.file().write_blocking(|cat_tx| cat.owe_labels(cat_tx, &[label])).and_then(|_| cat.owed_labels_of(&[label])).and_then(|owed| self.log_owed_labels(&owed)) {
            tracing::warn!(target: "library", label, reason = %format!("{e:#}"), "a label's list read's end was not told: at the next check");
        }
    }

    /// Artists a view shows that changed (SCENARIOS-DC3 LVA.1), moved from what the catalogue owes into the change log, as the
    /// records' are: one row an artist, its latest; one gone `deleted`. A failure is logged; what is owed stays owed. Blocking.
    pub fn artists_logged(&self) {
        loop {
            let owed = match self.catalogue.owed_artists(OWED_AT_ONCE) {
                Ok(owed) if !owed.is_empty() => owed,
                Ok(_) => return,
                Err(e) => {
                    tracing::warn!(target: "library", reason = %format!("{e:#}"), "the artists' changes were not read for the change log");
                    return;
                }
            };
            if let Err(e) = self.log_owed_artists(&owed) {
                tracing::warn!(target: "library", reason = %format!("{e:#}"), "the artists' changes were not logged: owed for the next check");
                return;
            }
            if owed.len() < OWED_AT_ONCE {
                return;
            }
        }
    }

    /// Owed artists into the change log at one rev, moved out of what the catalogue owes, and told to every page: that rev.
    fn log_owed_artists(&self, owed: &[(i64, i64, bool)]) -> Result<i64> {
        let merged = self.catalogue.merged_artists().unwrap_or_default();
        let told = told_of(owed, &merged, ids::artist);
        let rev = self.userdata.file().write_blocking(|ud_tx| log_for_everyone(ud_tx, ChangeKind::Artist, &rows_of(&told)))?;
        { let cat = &self.catalogue; cat.file().write_blocking(|cat_tx| cat.owed_artists_moved(cat_tx, owed)) }?;
        self.library.changes().tell_artists(RecordsChanged { rev, ids: told });
        Ok(rev)
    }

    /// An artist's list read ended (SCENARIOS-DC3 LVA.4, F8), whatever it found or failed: their view changed (`looking` ends, with
    /// its rows or why there are none), so they are owed to the change log and told to every page now, not at the next check. A
    /// failure is logged; what is owed is told at the next check. Blocking.
    pub fn artist_list_ended(&self, artist: ArtistId) {
        let cat = &self.catalogue;
        if let Err(e) = cat.file().write_blocking(|cat_tx| cat.owe_artists(cat_tx, &[artist])).and_then(|_| cat.owed_artists_of(&[artist])).and_then(|owed| self.log_owed_artists(&owed)) {
            tracing::warn!(target: "library", artist = artist.number(), reason = %format!("{e:#}"), "an artist's list read's end was not told: at the next check");
        }
    }

    /// Records a view shows that changed, moved from what the catalogue owes into the change log and told (`Changes`).
    /// A failure is logged; what is owed stays owed for the next check. Blocking.
    pub fn records_logged(&self) {
        loop {
            let owed = match self.catalogue.owed_records(OWED_AT_ONCE) {
                Ok(owed) if !owed.is_empty() => owed,
                Ok(_) => return,
                Err(e) => {
                    tracing::warn!(target: "library", reason = %format!("{e:#}"), "the records' changes were not read for the change log");
                    return;
                }
            };
            if let Err(e) = self.log_owed(&owed) {
                tracing::warn!(target: "library", reason = %format!("{e:#}"), "the records' changes were not logged: owed for the next check");
                return;
            }
            if owed.len() < OWED_AT_ONCE {
                return;
            }
        }
    }

    /// Owed rows into the change log at one rev, moved out of what the catalogue owes, and told: that rev.
    fn log_owed(&self, owed: &[crate::record_log::Owed]) -> Result<i64> {
        use crate::record_log::Now;
        let ids: Vec<RecordChanged> = owed
            .iter()
            .map(|o| match o.now {
                Now::Changed => RecordChanged { id: ids::record(o.record), op: "changed", into: None },
                Now::Merged { into } => RecordChanged { id: ids::record(o.record), op: "merged", into: Some(ids::record(into)) },
                Now::Forgotten => RecordChanged { id: ids::record(o.record), op: "forgotten", into: None },
            })
            .collect();
        // A record merged into another (MATCH.13, F15.5): what the user data names it by (a heart, a rating, its words) follows it, as
        // two copies joined follow (`follow_records`); one followed already moves nothing.
        let merged: Vec<(String, String)> = ids.iter().filter_map(|c| Some((c.id.clone(), c.into.clone()?))).collect();
        if !merged.is_empty() {
            self.userdata.file().write_blocking(|ud_tx| self.userdata.follow_records(ud_tx, &merged))?;
        }
        let rev = self.userdata.file().write_blocking(|ud_tx| log_for_everyone(ud_tx, ChangeKind::Record, &rows_of(&ids)))?;
        { let cat = &self.catalogue; cat.file().write_blocking(|cat_tx| cat.owed_moved(cat_tx, owed)) }?;
        self.library.changes().tell_records(RecordsChanged { rev, ids });
        Ok(rev)
    }

    /// The records a command's Change just wrote, logged now, before its answer (SCENARIOS-GF CP9): their rows owed by the
    /// catalogue's triggers move into the change log at one rev and are told, so the refresh's owed-move never logs them twice.
    /// The rev; none where none was owed. Blocking.
    pub fn log_records_now(&self, records: &[i64]) -> Result<Option<i64>> {
        let owed = self.catalogue.owed_records_of(records)?;
        if owed.is_empty() {
            return Ok(None);
        }
        self.log_owed(&owed).map(Some)
    }
}

/// As the one path, below it, writes to it (SCENARIOS-GF CP9, OWN-1's cut 23).
impl cratarr_core::serve::changes::ChangeLog for RecordLog {
    fn rev(&self) -> i64 {
        self.userdata.change_rev().unwrap_or(0)
    }

    fn log_records_now(&self, records: &[i64]) -> Result<Option<i64>> {
        RecordLog::log_records_now(self, records)
    }
}
