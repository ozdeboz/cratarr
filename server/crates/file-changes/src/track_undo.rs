//! A placed track's Undo: what its add keeps, and the Undo that reads it (moved from requests' track fetch, OWN-1 base tier,
//! row 19, a move): beside the trash it uses. Its caller tells the server what changed.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use cratarr_catalogue::catalogue_ext::CatalogueMoves;

/// What Undo needs.
#[derive(Debug, Serialize, Deserialize)]
pub struct Added {
    pub root: PathBuf,
    /// The new track, relative to the root.
    pub added: String,
    /// The track it replaced, in the trash.
    pub trashed: Option<String>,
    /// The replaced file's track, handed to the new one and back by Undo (0101 point 11).
    #[serde(default)]
    pub track: Option<i64>,
    /// The new track's print as placed (`journal::print`; placed untouched, WM.23, it is the print of the file it is made from): its
    /// Undo takes out only that file (decision 0092). None in an Undo kept before the print was: that one takes out what is there,
    /// into the trash.
    #[serde(default)]
    pub wrote: Option<String>,
}

/// An added track's Undo from what its add kept (`file`), at `now`, in the one turn over the libraries' files (`turn`, 0092), where
/// the added track is now (`added`, as the Undo loop finds it: CU17, a Change folder since): the new track to the trash, the one it
/// replaced back, its track handed back where the `catalogue` is given. Only the track it placed: one at its place that changed
/// since is left as it is (decision 0092, "changed since it was written"). The files it changed, for its caller to tell. Blocking.
pub fn undo_at(turn: &cratarr_base::turn::Turn, catalogue: Option<&cratarr_store::catalogue::Catalogue>, now: i64, file: &Path, added: &Path) -> Result<Vec<PathBuf>> {
    {
        let mut a: Added = serde_json::from_slice(&std::fs::read(file).context("That can no longer be undone")?)?;
        a.root = root_now(&a, added);
        if changed_since(&a)? {
            bail!("changed since it was written");
        }
        // Asked first: a run stays listed after the trash let the old track go, and the album must not lose both.
        if let Some(tok) = &a.trashed {
            crate::trash::can_restore_file(&a.root, tok, &a.added)?;
        }
        let taken = taken_out(turn, &a, now)?;
        let mut changed = vec![a.root.join(&a.added)];
        if let Some(tok) = &a.trashed {
            let back = restore_or_retake(turn, &a, tok, taken.as_deref())?;
            // The track back to the file it was (0101 point 11).
            if let (Some(c), Some(track)) = (catalogue, a.track)
                && let Err(e) = c.file().write_blocking(|cat_tx| c.hand_over(cat_tx, &back, &a.root.join(&a.added), track))
            {
                tracing::warn!("track fetch undo: {} not handed its track back: {e:#}", back.display());
            }
            changed.push(back);
        }
        std::fs::remove_file(file).ok();
        Ok(changed)
    }
}

/// The added track to the trash, its token: none where a stop cut its Add off between its two renames (server outside 2), the track
/// it replaces in the trash and the new one not in its place yet, so there is nothing to take out and the old one still comes back.
fn taken_out(turn: &cratarr_base::turn::Turn, a: &Added, now: i64) -> Result<Option<String>> {
    if a.trashed.is_some() && !a.root.join(&a.added).exists() {
        return Ok(None);
    }
    crate::trash::trash_file(turn, &a.root, &a.added, now).map(Some)
}

/// `undo_at`'s way back for the track the added one replaced: from the trash (`tok`), its place in its library. Where it
/// cannot come back, the added track (`taken`, where one was taken out) goes back to its own, so the album keeps one of them, and
/// the restore's failure is the Undo's answer.
fn restore_or_retake(turn: &cratarr_base::turn::Turn, a: &Added, tok: &str, taken: Option<&str>) -> Result<PathBuf> {
    match crate::trash::restore_file(turn, &a.root, tok) {
        Ok(rel) => Ok(a.root.join(rel)),
        Err(e) => {
            if let Some(taken) = taken
                && let Err(again) = crate::trash::restore_file(turn, &a.root, taken)
            {
                tracing::error!("track fetch undo: {} left in the trash: {again:#}", a.added);
            }
            Err(e)
        }
    }
}

/// Its library's folder where the added track is now (`added`: CU17, a Change folder since moved it with the trash in it); where
/// it was, where `added` is not the added track's place under one.
fn root_now(a: &Added, added: &Path) -> PathBuf {
    match added.ancestors().nth(Path::new(&a.added).components().count()) {
        Some(root) if added.ends_with(&a.added) => root.to_path_buf(),
        _ => a.root.clone(),
    }
}

/// Whether the file at the added track's place is no longer the one it placed (its print as placed, `Added::wrote`): a person's
/// own since, a later Better copy's. None there is no change here: its Undo says what it finds.
fn changed_since(a: &Added) -> Result<bool> {
    let at = a.root.join(&a.added);
    match &a.wrote {
        Some(wrote) if at.is_file() => Ok(cratarr_store::journal::print(&at)? != *wrote),
        _ => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a Better copy leaves: `added` in its album, the replaced track `old` named for the trash (paths relative to
    /// the library), and what its Undo reads.
    fn better_copy(tag: &str, added: &str, old: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("cratarr-better-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("A")).unwrap();
        std::fs::write(root.join(added), b"new").unwrap();
        let undo = root.join("undo.json");
        let a = Added { root: root.clone(), added: added.into(), trashed: Some(format!("100/{old}")), track: None, wrote: None };
        std::fs::write(&undo, serde_json::to_vec(&a).unwrap()).unwrap();
        (root, undo)
    }

    fn in_trash(root: &Path, old: &str) {
        let at = root.join(cratarr_catalogue::catalogue_ext::folders::TRASH_DIR).join("100").join(old);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, b"old").unwrap();
    }

    /// `in_trash`'s old track back where it was, named `old` again.
    fn back(root: &Path, old: &str) {
        assert_eq!(std::fs::read(root.join(old)).unwrap(), b"old", "{old} back from the trash");
    }

    #[test]
    fn undo_of_a_better_copy_takes_the_new_track_out_and_puts_the_old_one_back() {
        let (root, undo) = better_copy("plain", "A/new.flac", "A/old.flac");
        in_trash(&root, "A/old.flac");
        undo_at(&cratarr_base::turn::Turn::for_tests(), None, cratarr_core::app::moment::now_secs(), &undo, &root.join("A/new.flac")).unwrap();
        back(&root, "A/old.flac");
        assert!(!root.join("A/new.flac").exists());
        assert!(!undo.exists(), "done once");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_new_track_with_the_old_ones_name_does_not_stand_in_the_way_of_its_undo() {
        let (root, undo) = better_copy("same-name", "A/one.flac", "A/one.flac");
        in_trash(&root, "A/one.flac");
        undo_at(&cratarr_base::turn::Turn::for_tests(), None, cratarr_core::app::moment::now_secs(), &undo, &root.join("A/one.flac")).unwrap();
        back(&root, "A/one.flac");
        std::fs::remove_dir_all(&root).ok();
    }

    /// Server outside 2: a better copy's Add a stop cut off between its two renames, the track it replaces in the trash and the new
    /// one not in its place yet; its run keeps it, its Undo kept first. The Undo puts the old track back, there being nothing to
    /// take out. Never an album left a track short by its Undo.
    #[test]
    fn undo_of_a_better_copy_cut_off_between_its_renames_puts_the_old_one_back() {
        for (tag, added) in [("between", "A/new.flac"), ("between-same-name", "A/old.flac")] {
            let (root, undo) = better_copy(tag, added, "A/old.flac");
            // Not in its place yet.
            std::fs::remove_file(root.join(added)).unwrap();
            in_trash(&root, "A/old.flac");
            undo_at(&cratarr_base::turn::Turn::for_tests(), None, cratarr_core::app::moment::now_secs(), &undo, &root.join(added)).unwrap();
            back(&root, "A/old.flac");
            assert!(!undo.exists(), "done once");
            std::fs::remove_dir_all(&root).ok();
        }
    }

    #[test]
    fn undo_of_a_better_copy_leaves_the_new_track_when_the_trash_has_let_the_old_one_go() {
        for (tag, added) in [("purged", "A/new.flac"), ("purged-same-name", "A/old.flac")] {
            let (root, undo) = better_copy(tag, added, "A/old.flac");
            assert!(undo_at(&cratarr_base::turn::Turn::for_tests(), None, cratarr_core::app::moment::now_secs(), &undo, &root.join(added)).unwrap_err().to_string().contains("no longer in the trash"), "{tag}");
            assert_eq!(std::fs::read(root.join(added)).unwrap(), b"new", "{tag}");
            assert!(undo.exists(), "{tag}: still its Undo, to say why again");
            std::fs::remove_dir_all(&root).ok();
        }
    }

    #[test]
    fn undo_of_a_better_copy_leaves_the_new_track_when_a_file_is_back_at_the_old_name() {
        let (root, undo) = better_copy("taken", "A/new.flac", "A/old.flac");
        in_trash(&root, "A/old.flac");
        std::fs::write(root.join("A/old.flac"), b"someone else's").unwrap();
        assert!(undo_at(&cratarr_base::turn::Turn::for_tests(), None, cratarr_core::app::moment::now_secs(), &undo, &root.join("A/new.flac")).unwrap_err().to_string().contains("exists again"));
        assert_eq!(std::fs::read(root.join("A/new.flac")).unwrap(), b"new");
        assert_eq!(std::fs::read(root.join("A/old.flac")).unwrap(), b"someone else's");
        std::fs::remove_dir_all(&root).ok();
    }

    /// A file where its folder was passes the look first: only the restore itself finds out.
    #[test]
    fn the_new_track_goes_back_where_the_old_ones_restore_fails_after_all() {
        let (root, undo) = better_copy("late", "A/new.flac", "B/old.flac");
        in_trash(&root, "B/old.flac");
        std::fs::write(root.join("B"), b"a file where its folder was").unwrap();
        undo_at(&cratarr_base::turn::Turn::for_tests(), None, cratarr_core::app::moment::now_secs(), &undo, &root.join("A/new.flac")).unwrap_err();
        assert_eq!(std::fs::read(root.join("A/new.flac")).unwrap(), b"new", "back in its album");
        assert!(root.join(cratarr_catalogue::catalogue_ext::folders::TRASH_DIR).join("100/B/old.flac").is_file(), "the old one where it was");
        std::fs::remove_dir_all(&root).ok();
    }

    /// An added track's Undo where its library's folder is now (CU17: a Change folder since, the trash in it moved with it, as the
    /// Undo loop finds the track): the new one out and the old one back there. Red first: it acted at the folder's old path.
    #[test]
    fn an_added_tracks_undo_acts_where_its_library_is_now() {
        let (root, _) = better_copy("moved", "A/new.flac", "A/old.flac");
        in_trash(&root, "A/old.flac");
        let now = root.with_file_name(format!("cratarr-better-moved-now-{}", std::process::id()));
        std::fs::remove_dir_all(&now).ok();
        std::fs::rename(&root, &now).unwrap();

        let undone = undo_at(&cratarr_base::turn::Turn::for_tests(), None, cratarr_core::app::moment::now_secs(), &now.join("undo.json"), &now.join("A/new.flac"));
        assert_eq!(std::fs::read(now.join("A/old.flac")).ok().as_deref(), Some(&b"old"[..]), "{undone:?}");
        assert!(!now.join("A/new.flac").exists(), "the new one out");
        std::fs::remove_dir_all(&now).ok();
    }

    /// An added track's Undo with its print as placed takes out that track, still as placed, and puts the old one back.
    #[test]
    fn an_added_tracks_undo_takes_out_the_one_it_placed() {
        let (root, undo) = better_copy("as-placed", "A/new.flac", "A/old.flac");
        in_trash(&root, "A/old.flac");
        let mut a: Added = serde_json::from_slice(&std::fs::read(&undo).unwrap()).unwrap();
        a.wrote = Some(cratarr_store::journal::print(&root.join("A/new.flac")).unwrap());
        std::fs::write(&undo, serde_json::to_vec(&a).unwrap()).unwrap();
        undo_at(&cratarr_base::turn::Turn::for_tests(), None, cratarr_core::app::moment::now_secs(), &undo, &root.join("A/new.flac")).unwrap();
        back(&root, "A/old.flac");
        assert!(!root.join("A/new.flac").exists(), "the one it placed out");
        std::fs::remove_dir_all(&root).ok();
    }
}
