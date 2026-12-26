//! What a run on the one path asks of the app (decision 0092): the journal it is kept in, the libraries' folders its files
//! are in, Cratarr's own library where it is open, Incoming's album actions on the same list, and the writers above it of
//! files written whole (a cover, a length's fix). The app implements it (`app_runs`); a run's function takes
//! `app: &Arc<H>` with `H: RunsHost`, so its callers pass the app as before, and the runs name no owner above them
//! (OWN-1 S3).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use cratarr_store::catalogue::Catalogue;

/// An album action's Undo, still to come.
pub type Undoing<'a> = std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<()>> + Send + 'a>>;

/// What a length's writer calls with its copy, as made, before the copy takes the file's place.
pub type CopyMade<'a> = Box<dyn FnOnce(&Path) -> anyhow::Result<()> + 'a>;

pub trait RunsHost: Send + Sync + 'static {
    /// What happened to albums, the runs on the one path among it (`App::journal`).
    fn journal(&self) -> &Arc<cratarr_store::journal::Journal>;
    /// The catalogue of the libraries' folders, where a run's files are and were (`Library::catalogue`).
    fn catalogue(&self) -> Arc<Catalogue>;
    /// The days the trash keeps a deleted album, and a run its Undo as long (Incoming's setting).
    fn trash_days(&self) -> u32;
    /// What an album action is called on the list, and its title (`IncomingService::action_named`).
    fn action_named(&self, e: &cratarr_store::journal::Event) -> (&'static str, String);
    /// An album action undone, by its journal id (`IncomingService::undo`): why not, where it cannot be.
    fn undo_action<'a>(&'a self, key: &'a str, acting: &'a cratarr_domain::serve::who::Acting) -> Undoing<'a>;
    /// Now (epoch s) on the app's clock (PRF-1).
    fn now_secs(&self) -> i64;
    /// Cratarr's own library's catalogue, where that library is open and has it (`Serve::catalogue`).
    fn own_catalogue(&self) -> Option<Arc<Catalogue>>;
    /// Who is told of files Cratarr wrote, and of its library changed, where its own library is open (`Serve::notices`).
    fn notices(&self) -> Option<Arc<dyn cratarr_core::serve::notices::Notices>>;
    /// Cratarr's data folder, where a run keeps the originals of files it writes whole: why not, where its own library is
    /// not open or has none.
    fn data_dir(&self) -> anyhow::Result<PathBuf>;
    /// The one turn over the libraries' files (0092), made where Cratarr is put together: every run takes it before it writes.
    fn turns(&self) -> cratarr_base::turn::Turns;
    /// A cover's change written from what its writer kept in `keep` (`covers::write_kept`), in the turn: `ready` comes where
    /// from there on its Undo puts it all back. Blocking.
    fn write_cover(&self, turn: &cratarr_base::turn::Turn, keep: &Path, ready: Box<dyn FnOnce() + '_>) -> anyhow::Result<()>;
    /// A cover's change put back from what its writer kept (`covers::undo_kept`), in its copy's folder where it is now (`dir`, as
    /// the Undo loop finds it: CU17). Blocking.
    fn undo_cover(&self, turn: &cratarr_base::turn::Turn, keep: &Path, dir: &Path) -> anyhow::Result<()>;
    /// A length's change written into `path` through a copy (`length_fixes::write`; `op`: length, trim, seektable; `ms` a
    /// FLAC's length to set): `ready` has the copy, as made, before it takes the file's place. Blocking.
    fn write_length(&self, turn: &cratarr_base::turn::Turn, op: &str, path: &Path, ms: Option<i64>, ready: CopyMade<'_>) -> anyhow::Result<()>;
    /// A record's chosen cover (`picked`, as its writer kept it) kept in Cratarr's own library as the run's (`run`: its id, who
    /// wrote it), `noted` told its print first (`covers::keep_picked`); no file changes. Blocking.
    fn keep_picked(&self, picked: &Path, run: (Option<i64>, Option<&str>), noted: Box<dyn FnOnce(&str) + '_>) -> anyhow::Result<()>;
    /// A record's chosen cover kept by a run put back: the cover shown before (`kept`), where the store still holds the run's
    /// (`wrote`, its print) (`covers::undo_picked`). Blocking.
    fn undo_picked(&self, kept: &Path, wrote: Option<&str>) -> anyhow::Result<()>;
}
