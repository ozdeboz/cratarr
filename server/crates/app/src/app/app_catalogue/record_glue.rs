//! What the trait's methods from `store`'s `catalogue::parts::record_glue` read of their own file, as it held it.
use cratarr_core::db::file::CatalogueTx;
use std::sync::Arc;
use anyhow::Result;
use cratarr_store::catalogue::normalise::FolderRules;
use cratarr_store::catalogue::Catalogue;
use cratarr_core::now;
use crate::app::app_catalogue::records;
use cratarr_catalogue::catalogue_ext::served::{AlbumCopy, served_fingerprint};

use cratarr_catalogue::catalogue_ext::folders::said_apart;
use cratarr_discography::serve::served_library::OwnWrite;
use cratarr_discography::discography_data::UserDataDiscogs;
use cratarr_discography::serve::served_library::ServedLibrary;
use cratarr_catalogue::catalogue_ext::{CatalogueChanges, CatalogueTracks};
use crate::app::app_catalogue::AppCatalogue;

/// Whether the facts (and the one similarity's library over them, the crates' `facts_job`) kept before are held while the next are
/// built (SCENARIOS-S3.1, (a): readers get the last version at once, at most two held, one build at a time), or let go first ((b):
/// 0.9.7's bound, one held; readers answer "being prepared" meanwhile). The one place that decides: (a). (b) was tried on 11-28
/// ~22:00 (speed2 and speed6 OOM-killed seconds after a second build, both held) and put back ~00:20 (the owner, "Keep both copies
/// again"): every rebuild stalled the background's readers for its minutes; the build taking the whole-library turn ends the
/// overlap that tipped it instead.
pub const HOLD_OLD_WHILE_BUILDING: bool = true;

/// About how many megabytes the facts hold (SCENARIOS-S3.1: said with each build, so the speed gate and production's log show whether the
/// kept version and the one being built fit the 768 MB beside everything else): each file's own size, its strings and lists, its sound;
/// a word the files share (`share_words`) its text once, each file its pointer to it.
pub(super) fn facts_megabytes(facts: &[cratarr_rules::crates::Facts]) -> u64 {
    let mut texts: std::collections::HashSet<*const u8> = std::collections::HashSet::new();
    let mut bytes = 0usize;
    for f in facts {
        bytes += std::mem::size_of::<cratarr_rules::crates::Facts>()
            + f.rel.len()
            + f.lines.iter().map(|s| s.len() + std::mem::size_of::<String>()).sum::<usize>()
            + f.folders.len() * 8
            + f.sound.as_ref().map_or(0, |s| s.len() * 4);
        for w in f.word_lists().into_iter().flatten() {
            bytes += std::mem::size_of::<Arc<str>>() + if texts.insert(w.as_ptr()) { w.len() } else { 0 };
        }
    }
    (bytes / 1_048_576) as u64
}

/// A stamp of what `Debug` says of a value (the folders in use, their tag rules): equal inputs, equal stamps.
pub(super) fn stamp_of(v: &impl std::fmt::Debug) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{v:?}").hash(&mut h);
    h.finish()
}

/// What the crates' facts take from elsewhere that no build brings them, as one stamp: the library's words (0.9.7,
/// `app::words::stamp`), what Classical is made of (0.10), and Discogs' labels, which were only ever seen because the
/// connection's change count moved all the same.
pub fn said_stamp<S: cratarr_index::serve::view::ServeView + ?Sized>(s: &impl std::ops::Deref<Target = S>) -> i64 {
    let said = s.words_stamp().wrapping_mul(31).wrapping_add(s.classical_stamp());
    said.wrapping_mul(31).wrapping_add(s.userdata().discogs_albums_stamp().unwrap_or(0))
}

/// What `albums`' files name and credit, kept for `records` (each album's, in order: `records::files_references`,
/// `records::record_credits`, `records::record_places`), the credits set apart said once it commits; and what the build did to
/// the print since `before`.
pub(super) fn keep_names(tx: &CatalogueTx, albums: &[AlbumCopy], records: &[Option<i64>], before: String) -> Result<OwnWrite> {
    cratarr_discography::discography_catalogue::records::files_references(tx, albums, records, now())?;
    let apart = cratarr_discography::discography_catalogue::records::record_credits(tx, albums, records, now())?;
    records::record_places(tx, albums, records)?;
    let own = OwnWrite { before, after: served_fingerprint(tx)? };
    tx.after_commit(move || said_apart(&apart));
    Ok(own)
}

/// The records settled, then the library built from the catalogue (OWN-1 S7: the top settles, then asks the build): the build's
/// turn taken first and held throughout, the marks read, the build's first half, the settling its albums need (records given, or
/// what their files name kept), then its second half, `print` (from `Library::change`) noted as what it was built from. A build the
/// marks cannot make declines before anything is settled. Whether it was built whole, and how many folders were built again. A
/// job's or a hand edit's (H2: `by`), never a request's own. Blocking.
///
/// ```compile_fail
/// fn a_request(lib: &cratarr_index::serve::library::Library, cat: &cratarr_store::catalogue::Catalogue) {
///     let _ = cratarr_app::app::app_catalogue::record_glue::settle_and_build(lib, cat, &Default::default(), "");
/// }
/// ```
pub fn settle_and_build(
    lib: &cratarr_index::serve::library::Library,
    _by: cratarr_core::run::job::Builder,
    cat: &Catalogue,
    rules: &FolderRules,
    print: &str,
) -> Result<(bool, usize)> {
    use cratarr_discography::serve::served_library::{Settle, Settled};
    use anyhow::Context as _;
    let turn = lib.turn();
    // S4.14: what changed of the files, read first, so a change made from here on is marked past `upto` and built next time.
    let marks = cat.changed_files().context("reading what changed of the files")?;
    let plan = turn.prepare(cat, rules, marks)?;
    let settled = match plan.settle() {
        Settle::Assign => {
            let (given, own) = cat.file().write_blocking(|cat_tx| cat.assign_records_own(cat_tx, plan.copies())).context("giving the albums their records")?;
            // The records given mark their files (`tracks.record`): how far the marks go after them, or the next build would find every
            // file given a record marked and compare every row again (S4.14).
            let upto = if given > 0 { Some(cat.changed_upto().context("reading how far the marks go")?) } else { None };
            Settled { own, upto }
        }
        Settle::Keep => Settled { own: cat.file().write_blocking(|cat_tx| cat.keep_files_names_own(cat_tx, plan.copies())).context("keeping what the albums' files name")?, upto: None },
    };
    turn.finish(cat, plan, settled, print)
}

/// Files Cratarr wrote itself, their albums built again at once (0.9.8; OWN-1 S7): the build's turn taken first and held
/// throughout, the build's first half, a new track there joined to its album's record by vote alone, then its second half. The
/// number of folders built again; none where the library is not built from the catalogue as it is now in all else. A job's or a
/// hand edit's (H2: `by`). Blocking.
pub fn settle_and_update(
    lib: &cratarr_index::serve::library::Library,
    _by: cratarr_core::run::job::Builder,
    cat: &Catalogue,
    rules: &FolderRules,
    paths: &[std::path::PathBuf],
) -> Result<usize> {
    let turn = lib.turn();
    let Some(plan) = turn.prepare_update(cat, rules, paths)? else { return Ok(0) };
    if let Some(albums) = plan.to_join()
        && let Err(e) = cat.file().write_blocking(|cat_tx| cat.join_records(cat_tx, albums))
    {
        tracing::warn!(target: "library", reason = %format!("{e:#}"), "records could not be joined");
    }
    turn.finish_update(cat, plan)
}
