//! Base's methods on the catalogue, as an extension trait the move made.

pub mod guard;
use anyhow::Result;
use cratarr_catalogue::index_log::moved;

use cratarr_store::catalogue::Catalogue;
use cratarr_catalogue::catalogue_ext::{CatalogueExt, CatalogueChanges};
use cratarr_core::db::file::CatalogueTx;
use cratarr_domain::ids::FolderKey;
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use cratarr_catalogue::folders::HELD;
use cratarr_store::catalogue::parts::folders::InUse;

/// What base asks of the catalogue.
pub trait BaseCatalogue {
    /// Whether the log names anything but covers after `after`, up to and with `upto`. Covers are no rows and have a feed of their
    /// own, and a library's worth of them takes hours: at each a device would ask for a whole build, to hear nothing. Blocking.
    fn index_moved(&self, after: i64, upto: i64) -> Result<bool>;

    /// Each of `moves` (a folder's id for life, its new path) at its new path, with its rows and track ids (CU17: Change folder,
    /// LI5; two exchanged, LI15 (b)): Settings names a library by its id, and its folder follows it there, whatever is there (a
    /// folder of other files is the walk's guard's, LI7). One transaction, the moves as one set; a folder at its path already is
    /// left as it is, so a start replays the settings' paths, and a start cut between the settings' save and the move finishes it.
    /// The path it leaves is kept with the moment (`FOLDER_WAS`), so an Undo of a run written before finds its files. A path another
    /// folder in use holds, one not moving, is refused. Blocking.
    fn move_folders(&self, tx: &CatalogueTx, moves: &[(i64, String)]) -> Result<()>;

    /// Each folder's library kind from now on (CU17, R19a: the walk's guard holds main libraries' and own music's walks, not
    /// Incoming's). A folder of no word is guarded. Set where the tag rules are: a start, a save, the served library's check.
    fn set_folder_kinds(&self, kinds: Vec<(i64, cratarr_domain::settings::LibraryKind)>);

    /// The walks the guard holds (CU17, LS6), each by its folder's id for life (R16). Blocking.
    fn holds(&self) -> Result<BTreeMap<i64, cratarr_domain::issues::Hold>>;

    /// Whether a whole background pass has ended since the start: every library's files read once (PL1).
    fn passed(&self) -> bool;
}

impl BaseCatalogue for Catalogue {
    fn index_moved(&self, after: i64, upto: i64) -> Result<bool> {
        self.beside(|db| moved(db, after, upto))
    }

    fn move_folders(&self, tx: &CatalogueTx, moves: &[(i64, String)]) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        let moves: Vec<(cratarr_domain::ids::FolderId, String)> = moves.iter().map(|(id, to)| (cratarr_domain::ids::FolderId::from_raw(*id), to.clone())).collect();
        let in_use = match cratarr_catalogue::folders::moved(tx, &moves)? {
            std::ops::ControlFlow::Continue(kept) => InUse(kept.into_iter().map(|(id, path)| (FolderKey::in_use(id), path)).collect()),
            std::ops::ControlFlow::Break(early) => return Ok(early),
        };
        // The folders in use as this commits, never before.
        let tell = self.telling();
        tx.after_commit(move || tell.folders_now(in_use));
        Ok(())
    }

    fn set_folder_kinds(&self, kinds: Vec<(i64, cratarr_domain::settings::LibraryKind)>) {
        *self.kinds().write().unwrap_or_else(|p| p.into_inner()) = kinds.into_iter().collect();
    }

    fn holds(&self) -> Result<BTreeMap<i64, cratarr_domain::issues::Hold>> {
        // SE2: the catalogue's folders and meta here, made as the catalogue.
        let _catalogue = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT key, value FROM meta WHERE key LIKE 'held:%'")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows.into_iter().filter_map(|(k, v)| Some((k.strip_prefix(HELD)?.parse().ok()?, serde_json::from_str(&v).ok()?))).collect())
    }

    fn passed(&self) -> bool {
        self.passed_field().load(Ordering::SeqCst)
    }
}
