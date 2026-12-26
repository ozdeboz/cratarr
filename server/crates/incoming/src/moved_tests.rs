//! Tests moved up into this crate from the crates below, by their module (SPLIT-PLAN 3.2): each needs this crate.

/// From `crate::catalogue`'s tests.
#[cfg(test)]
mod catalogue {
    use cratarr_store::catalogue::testing::*;
    use crate::app::incoming_catalogue::IncomingCatalogue;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueTracks};

    #[test]
    fn a_library_keep_and_delete_emptied_is_no_problem() {
        let (a, b, c) = (music(), music(), music());
        let cat = cratarr_catalogue::catalogue::testing::walked_and_read(vec![a.clone(), b.clone(), c.clone()]);
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        // Keep of a's last album: the files and the rows go together.
        std::fs::rename(a.join("A - B (2020)"), b.join("C - D (2021)")).unwrap();
        cat.move_files(0, "A - B (2020)", 1, "C - D (2021)").unwrap();
        // Delete of c's: into its trash, the rows marked.
        let token = cratarr_file_changes::trash::trash(&cratarr_base::turn::Turn::for_tests(), &c, "A - B (2020)", 100).unwrap();
        cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(2), "A - B (2020)", &token).unwrap();
        assert_eq!(cat.walk_all(), Vec::<String>::new());
        for d in [a, b, c] {
            std::fs::remove_dir_all(d).ok();
        }
    }
}
