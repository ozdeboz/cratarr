//! Playing's methods on the catalogue, as an extension trait the move made.

mod served;
use anyhow::Result;
use cratarr_discography::label_join;

use cratarr_store::catalogue::Catalogue;
use cratarr_domain::ids::FolderKey;
use cratarr_catalogue::catalogue_ext::served::FileRow;
use cratarr_catalogue::catalogue_ext::served::file_of_in;
use cratarr_catalogue::catalogue_ext::served::files_of;
use cratarr_catalogue::catalogue_ext::served::track_of_source;
use cratarr_catalogue::catalogue_ext::served::track_of_source_in;
use cratarr_catalogue::catalogue_ext::{CatalogueTags, CatalogueLinks, CatalogueServedRows};
use rusqlite::params;
use cratarr_discography::discography_catalogue::records::OPENED;

/// What playing asks of the catalogue.
pub trait PlayingCatalogue {
    /// Where a label stands (LBL.7, MATCH.8 (e)): known, joined into another (the live one it answers as), or none here. Blocking.
    fn label_stands(&self, label: i64) -> Result<cratarr_domain::label::Stands>;

    /// What the catalogue knows of each of these tracks, by a source's ids, in order (a player's queue sent by ids
    /// only). Ids it cannot place leave the facts empty. Blocking.
    fn source_rows(&self, source: &str, ids: &[String]) -> Result<Vec<FileRow>>;

    /// `track_of_source`, a failure to read said (M4: a cover's route answers it apart from "no cover"). Blocking.
    fn track_of_source_read(&self, source: &str, item: &str) -> Result<Option<cratarr_domain::ids::TrackId>>;

    /// Each of these server tracks and what may play of it, nearest first: Cratarr's own ids every present file, another
    /// server's the one its item names, each with its length; up to the first it has no file of. Which plays is the
    /// listener's (`Listener::among`). In one hold of the catalogue (0.10.2: the slow answers of 2026-10-30): a wind
    /// through the queue looked up its 64 tracks with three takes of the lock each, 192 waits behind whatever else held
    /// it, before its headers went. Blocking.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn files_of_sources(&self, items: &[(&str, &str)]) -> Vec<(i64, Vec<(i64, String, Option<u64>)>)>;

    /// Where a track is now: its folder id and relative path; `None` when it is gone, trashed or retired. Blocking.
    fn genres_of_ids(&self, source: &str, ids: &[String]) -> Vec<Vec<String>>;

    /// The file that plays a track. A track is named by its id (I3), never a bare number:
    ///
    /// ```compile_fail
    /// # use cratarr_playing::app::playing_catalogue::PlayingCatalogue;
    /// fn played(cat: &cratarr_store::catalogue::Catalogue) {
    ///     let _ = cat.file_of(3_i64);
    /// }
    /// ```
    ///
    /// ```no_run
    /// # use cratarr_playing::app::playing_catalogue::PlayingCatalogue;
    /// fn played(cat: &cratarr_store::catalogue::Catalogue) {
    ///     let _ = cat.file_of(cratarr_domain::ids::TrackId::from_raw(3));
    /// }
    /// ```
    fn file_of(&self, track: cratarr_domain::ids::TrackId) -> Option<(i64, String)>;

    /// `file_of`, a failure to read said (M4). Blocking.
    fn file_of_read(&self, track: cratarr_domain::ids::TrackId) -> Result<Option<(i64, String)>>;

    /// A record's page opened at `at` (RT01, C54): kept six months from then, and its kept lists thirty days. Never earlier than it
    /// was opened before. Never waits on the writer (Z11): while it is busy (a build's record pass holds it for minutes) the mark is
    /// skipped, which only shortens the keep by this one visit. Whether it was marked. Blocking.
    fn opened(&self, record: i64, at: i64) -> Result<bool>;
}

impl PlayingCatalogue for Catalogue {
    fn label_stands(&self, label: i64) -> Result<cratarr_domain::label::Stands> {
        label_join::stands(&*self.reader()?, label)
    }

    fn source_rows(&self, source: &str, ids: &[String]) -> Result<Vec<FileRow>> {
        let places: Vec<Option<(i64, String)>> = ids.iter().map(|id| self.track_of_source(source, id).and_then(|t| self.file_of(t))).collect();
        self.rows_at(source, &places)
    }

    fn track_of_source_read(&self, source: &str, item: &str) -> Result<Option<cratarr_domain::ids::TrackId>> {
        Ok(track_of_source_in(&*self.reader()?, source, item)?.map(cratarr_domain::ids::TrackId::from_raw))
    }

    fn files_of_sources(&self, items: &[(&str, &str)]) -> Vec<(i64, Vec<(i64, String, Option<u64>)>)> {
        self.catalogue_file().read_or_default("files_of_sources", |db| {
            items
                .iter()
                .map_while(|(source, item)| {
                    let track = track_of_source(&db, source, item)?;
                    let files = if *source == cratarr_core::source::CRATARR { files_of(&db, track) } else { served::place_of_source(&db, source, item).into_iter().collect() };
                    let files: Vec<_> = files
                        .into_iter()
                        .map(|(folder, rel)| {
                            let duration_ms = served::duration_of(&db, FolderKey::of_row(folder), &rel);
                            (folder, rel, duration_ms)
                        })
                        .collect();
                    (!files.is_empty()).then_some((track, files))
                })
                .collect()
        })
    }

    /// Each of these server tracks' genres (`genres_of_file`), in order; none for a track not linked to a file. Blocking.
    fn genres_of_ids(&self, source: &str, ids: &[String]) -> Vec<Vec<String>> {
        ids.iter()
            .map(|id| match self.track_of_source(source, id).and_then(|t| self.file_of(t)) {
                Some((folder, rel)) => self.genres_of_file(FolderKey::of_row(folder), &rel),
                None => Vec::new(),
            })
            .collect()
    }

    fn file_of(&self, track: cratarr_domain::ids::TrackId) -> Option<(i64, String)> {
        let track = track.number();
        self.catalogue_file().read_blocking("file_of", |c| Ok(file_of_in(c, track)?)).unwrap_or_else(|e| {
            tracing::warn!(target: "library", track, "a track's file not read: {e}");
            None
        })
    }

    fn file_of_read(&self, track: cratarr_domain::ids::TrackId) -> Result<Option<(i64, String)>> {
        let track = track.number();
        Ok(file_of_in(&*self.reader()?, track)?)
    }

    fn opened(&self, record: i64, at: i64) -> Result<bool> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        // SE1 by type: a write only if the writer is free now.
        match self.catalogue_file().try_write_blocking(|tx| Ok(tx.execute(OPENED, params![record, at])?)) {
            None => Ok(false),
            Some(written) => written.map(|_| true),
        }
    }
}

#[cfg(test)]
mod tests;
