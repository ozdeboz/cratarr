//! The backup's list of shared copies (C41, design step 6): the copies outside Music whose blocks are an original's kept in a main
//! library or anyone's own music (Copy to on one btrfs, `files.shared`; T2b), so the NAS's backup, which keeps the original, need
//! not keep their bytes twice. A copy whose original left (deleted, moved out, or into Incoming), or was replaced or rewritten,
//! is its own, and leaves the list; its Undo, or the original's, puts it back, as the list is written anew from the catalogue
//! each time: after a copy and its Undo, and at the end of every library build, which reads what a Delete, a move or an emptied
//! trash changed (no timer of its own). Music is the first main library (Q16). An original in a trash no longer covers its copy
//! (T2b: the backup errs on the safe side). A plain list (Q16): one copy's path a line, as Cratarr sees it, in the data folder
//! (`LIST`). Nothing here reads it; the NAS's part comes with the release.

use crate::app::backup_list_write::write_for;

/// The list written anew in the background, after a copy is made or undone in `lib`'s libraries; a failure goes to the log.
pub fn refresh(lib: &super::library::Library) {
    let Some(library) = lib.index() else { return };
    let (cat, data) = (lib.catalogue(), lib.data_dir_field().clone().map(std::path::PathBuf::from));
    cratarr_core::run::spawn_blocking(move || {
        if let Err(e) = write_for(&library, &cat, data.as_deref()) {
            tracing::warn!(target: "library", "the backup's list of shared copies was not written: {e:#}");
        }
    });
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use std::path::PathBuf;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_catalogue::catalogue_ext::CatalogueMoves;

    /// The copies the backup's rule covers (T2b): every copy whose original covers it, wherever it lies, Music's too.
    pub fn covered(cat: &Catalogue) -> Vec<(i64, String)> {
        cat.shared_copies(-1, &KEPT).unwrap()
    }

    /// T2b's shape: catalogue folders 0 Music, 1 a second main library, 2 Incoming, 3 Ann's own music, 4 Bob's own music; the kept
    /// ones, as `write_for` gives them.
    pub fn five() -> Catalogue {
        cratarr_catalogue::catalogue::testing::open_with_folders(None, ["/music", "/more", "/incoming", "/own/ann", "/own/bob"].map(PathBuf::from).to_vec()).unwrap()
    }

    /// One record of one track whose original lies in `folder` (its file `copy-<record>/<track>.flac`), copied, sharing its blocks,
    /// to each of `to`. The track's id: records made in turn in a new catalogue, one track each.
    pub fn original_in(cat: &Catalogue, title: &str, folder: i64, to: &[(i64, &str)]) -> String {
        let record = cat.record_for_tests(title, 1);
        cat.copy_for_tests(record, cratarr_domain::ids::FolderKey::of_row(folder));
        let from = format!("copy-{record}/{record}.flac");
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &to.iter().map(|(f, rel)| ((folder, from.clone()), (*f, rel.to_string()), true)).collect::<Vec<_>>())).unwrap();
        from
    }

    pub const KEPT: [i64; 4] = [0, 1, 3, 4];
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use cratarr_store::catalogue::Catalogue;
    use crate::app::backup_list_write::{LIST, part_in, paths, write};
    use super::testing::{KEPT, covered, five, original_in};
    use cratarr_catalogue::catalogue_ext::CatalogueMoves;

    /// Music's record of one track (`copy-<record>/1.flac`, size 1, time 1) and its copy in own music sharing its blocks: listed.
    fn one_shared_copy() -> (Catalogue, i64) {
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music"), PathBuf::from("/own")]).unwrap();
        let record = cat.record_for_tests("Tide Tables", 1);
        cat.copy_for_tests(record, cratarr_domain::ids::FolderKey::of_row(0));
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((0, format!("copy-{record}/1.flac")), (1, "Own/1.flac".into()), true)])).unwrap();
        assert_eq!(paths(&cat, 0, &[0, 1]).unwrap(), [PathBuf::from("/own/Own/1.flac")], "listed");
        (cat, record)
    }

    /// T2.1: Replace gives Music's track to a new file of another size and time and lets the old one go: the copy in own music no
    /// longer shares its blocks with anything in Music, and is its own.
    #[test]
    fn a_copy_whose_original_was_replaced_is_its_own() {
        let (cat, record) = one_shared_copy();
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((0, format!("copy-{record}/1.flac")), (0, "New/1.flac".into()), false)])).unwrap();
        cat.execute_for_tests("UPDATE files SET size = 200, mtime = 20 WHERE folder = 0 AND rel = 'New/1.flac'");
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[((0, format!("copy-{record}/1.flac")), None), ((0, "New/1.flac".into()), Some(1))])).unwrap();
        assert!(paths(&cat, 0, &[0, 1]).unwrap().is_empty(), "its own: backed up");
    }

    /// T2.2: Music's original rewritten in place (a tag write: another size and time on its row): the copy is its own, its own
    /// flag as it was, as the copy itself did not change.
    #[test]
    fn a_copy_whose_original_was_rewritten_is_its_own() {
        let (cat, record) = one_shared_copy();
        cat.execute_for_tests(&format!("UPDATE files SET size = 104, mtime = 30 WHERE folder = 0 AND rel = 'copy-{record}/1.flac'"));
        assert!(paths(&cat, 0, &[0, 1]).unwrap().is_empty(), "its own: backed up");
        cat.execute_for_tests(&format!("UPDATE files SET size = 1, mtime = 1 WHERE folder = 0 AND rel = 'copy-{record}/1.flac'"));
        assert_eq!(paths(&cat, 0, &[0, 1]).unwrap().len(), 1, "the copy's own flag untouched: as before, listed again");
    }

    /// A catalogue whose Music record of `n` tracks has a copy in own music sharing its blocks, each track's: `n` lines listed.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn shared(n: usize) -> Catalogue {
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music"), PathBuf::from("/own")]).unwrap();
        let record = cat.record_for_tests("Tide Tables", n);
        cat.copy_for_tests(record, cratarr_domain::ids::FolderKey::of_row(0));
        let rows: Vec<((i64, String), (i64, String), bool)> = (1..=n).map(|t| ((0, format!("copy-{record}/{t}.flac")), (1, format!("Own/{t}.flac")), true)).collect();
        cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &rows)).unwrap();
        cat
    }

    /// The parts left in a data folder.
    fn parts(data: &Path) -> Vec<String> {
        std::fs::read_dir(data).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".part")).collect()
    }

    /// T12.1: twenty writers at once, of a list of 50 copies and one of 2, into one data folder: the list is one of the two whole,
    /// each line a full path ending in a newline, and no part is left.
    #[test]
    fn two_writes_at_once_leave_a_whole_list() {
        let (fifty, two) = (shared(50), shared(2));
        let data = std::env::temp_dir().join(format!("cratarr-backup-at-once-{}", std::process::id()));
        std::fs::create_dir_all(&data).unwrap();
        // Each list whole, as it alone would be written: its copies' paths in the catalogue's order.
        let text = |cat: &Catalogue| paths(cat, 0, &[0, 1]).unwrap().iter().map(|p| format!("{}\n", p.display())).collect::<String>();
        std::thread::scope(|s| {
            for i in 0..20 {
                let (cat, data) = (if i % 2 == 0 { &fifty } else { &two }, &data);
                s.spawn(move || {
                    for _ in 0..20 {
                        write(cat, 0, &[0, 1], data).unwrap();
                    }
                });
            }
        });
        let list = std::fs::read_to_string(data.join(LIST)).unwrap();
        assert!(list == text(&fifty) || list == text(&two), "one whole list: {} lines", list.lines().count());
        assert!(parts(&data).is_empty(), "no part left: {:?}", parts(&data));
        std::fs::remove_dir_all(&data).ok();
    }

    /// T12.2: a write that fails (its part cannot be made) leaves the old list as it was, and no part.
    #[test]
    fn a_failed_write_keeps_the_old_list() {
        let data = std::env::temp_dir().join(format!("cratarr-backup-fails-{}", std::process::id()));
        std::fs::create_dir_all(&data).unwrap();
        assert_eq!(write(&shared(2), 0, &[0, 1], &data).unwrap(), 2);
        let old = std::fs::read_to_string(data.join(LIST)).unwrap();
        std::fs::create_dir_all(part_in(&data)).unwrap();
        assert!(write(&shared(3), 0, &[0, 1], &data).is_err(), "the part could not be made");
        assert_eq!(std::fs::read_to_string(data.join(LIST)).unwrap(), old, "the old list as it was");
        std::fs::remove_dir(part_in(&data)).unwrap();
        assert!(parts(&data).is_empty(), "no part left");
        std::fs::remove_dir_all(&data).ok();
    }

    /// T2b ("Free anywhere", the owner's (d)): an original kept in anyone's own music or any main library covers its copies: Bob's
    /// FLAC in his own music (RY01's shape) covers Music's copy and Ann's; one in a second main library covers Ann's. The backup's
    /// list leaves out Music's copy (Music is backed up as it is) and holds Ann's.
    #[test]
    fn a_copy_of_an_original_kept_anywhere_shares() {
        let cat = five();
        original_in(&cat, "Drift", 4, &[(0, "Agoria/Drift/1.flac"), (3, "Agoria/Drift/1.flac")]);
        original_in(&cat, "Tide Tables", 1, &[(3, "Glass Harbour/Tide Tables/1.flac")]);
        assert_eq!(
            covered(&cat),
            [(0, "Agoria/Drift/1.flac".to_string()), (3, "Agoria/Drift/1.flac".to_string()), (3, "Glass Harbour/Tide Tables/1.flac".to_string())],
            "Music's copy and Ann's of Bob's original, Ann's of the second main library's"
        );
        assert_eq!(paths(&cat, 0, &KEPT).unwrap(), [PathBuf::from("/own/ann/Agoria/Drift/1.flac"), PathBuf::from("/own/ann/Glass Harbour/Tide Tables/1.flac")]);
    }
}
