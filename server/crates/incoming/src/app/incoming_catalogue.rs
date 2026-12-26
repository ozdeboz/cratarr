#[cfg(test)]
mod lines_now_tests;
use cratarr_domain::ids::FolderKey;
use std::sync::atomic::Ordering;
use anyhow::Result;
use cratarr_store::catalogue::Catalogue;
use cratarr_catalogue::catalogue_ext::folders::CopiesMoving;
use cratarr_catalogue::catalogue_ext::folders::TRASH_DIR;
use cratarr_catalogue::catalogue_ext::served::item_at;
use cratarr_catalogue::catalogue_ext::served::album_lengths_in;
use cratarr_catalogue::catalogue_ext::CatalogueMoves;
use std::sync::atomic::AtomicU64;
use std::sync::Arc;

/// What incoming asks of the catalogue.
pub trait IncomingCatalogue {
    /// An album action is moving a copy's files, until this goes. Passes do not stop for one, and `identify` pairs what has
    /// arrived with its gone row, so a pass sees a copy half way with nothing saying it lacks anything for now: no copy leaves
    /// its record meanwhile. What really differs goes at the first build after.
    fn copies_moving(&self) -> CopiesMoving;

    /// An album folder (or file) Cratarr moved into the trash of its folder: its rows follow it there, keep their
    /// track ids, and are marked trashed with the trash token. Their server links go. Blocking.
    fn mark_trashed(&self, folder: FolderKey, rel: &str, token: &str) -> Result<usize>;

    /// Undo `mark_trashed`: the rows go back to where the files are again. Blocking.
    fn unmark_trashed(&self, folder: FolderKey, rel: &str, token: &str) -> Result<usize>;

    /// Files Cratarr moved itself (adopting an album, say): their rows follow, track ids and tags kept, so nothing is
    /// read again and no playlist entry is lost. The caller tells the library once all of a record's moved
    /// (`changed_outside_pass`). Blocking.
    fn move_files(&self, from_folder: i64, from: &str, to_folder: i64, to: &str) -> Result<usize>;

    /// The server's track id for each file of a folder, `None` where not known (yet). Blocking.
    fn track_ids(&self, source: &str, folder: FolderKey, rels: &[String]) -> Result<Vec<Option<String>>>;

    /// The length of each audio file in an album folder (`dir`, relative to `folder`), by path. Read-only; blocking.
    fn album_lengths(&self, folder: FolderKey, dir: &str) -> Result<std::collections::HashMap<String, u64>>;

    /// Its `moving`, read by a handle's method (an accessor the move made).
    fn moving(&self) -> &Arc<AtomicU64>;
}

impl IncomingCatalogue for Catalogue {
    fn copies_moving(&self) -> CopiesMoving {
        self.moving().fetch_add(1, Ordering::SeqCst);
        CopiesMoving(self.moving().clone())
    }

    fn mark_trashed(&self, folder: FolderKey, rel: &str, token: &str) -> Result<usize> {
        self.catalogue_file().write_blocking(|cat_tx| self.rekey(cat_tx, folder.number(), rel, folder.number(), &format!("{}/{token}", TRASH_DIR), Some(token)))
    }

    fn unmark_trashed(&self, folder: FolderKey, rel: &str, token: &str) -> Result<usize> {
        self.catalogue_file().write_blocking(|cat_tx| self.rekey(cat_tx, folder.number(), &format!("{}/{token}", TRASH_DIR), folder.number(), rel, None))
    }

    fn move_files(&self, from_folder: i64, from: &str, to_folder: i64, to: &str) -> Result<usize> {
        self.catalogue_file().write_blocking(|cat_tx| self.rekey(cat_tx, from_folder, from, to_folder, to, None))
    }

    fn track_ids(&self, source: &str, folder: FolderKey, rels: &[String]) -> Result<Vec<Option<String>>> {
        let db = self.reader()?;
        rels.iter().map(|rel| item_at(&db, source, folder, rel)).collect()
    }

    fn album_lengths(&self, folder: FolderKey, dir: &str) -> Result<std::collections::HashMap<String, u64>> {
        album_lengths_in(&*self.reader()?, folder, dir)
    }

    fn moving(&self) -> &Arc<AtomicU64> {
        &self.moving_field()
    }
}

#[cfg(test)]
#[path = "incoming_catalogue_tests.rs"]
mod incoming_catalogue_tests;
