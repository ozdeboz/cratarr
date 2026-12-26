//! The tests of analyses's methods on the signals store, moved with them.

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::super::*;
    use rusqlite::params;

    /// A catalogue file of `n` shape rows: those with `i % 5 < 3` hold signals (row 7's 2 MB), every row's file present but the
    /// last `orphans`, whose file rows are left out. Made by the catalogue itself, then closed.
    pub fn catalogue(d: &Path, n: usize, orphans: usize) -> PathBuf {
        let file = d.join("catalogue.sqlite");
        {
            let cat = cratarr_store::catalogue::Catalogue::open(Some(&file)).unwrap();
            let db = cat.db_for_tests();
            for i in 0..n {
                let rel = format!("A/{i:04}.flac");
                if i < n - orphans {
                    db.execute("INSERT INTO files (folder, rel, size, mtime) VALUES (0, ?1, 10, 5)", [&rel]).unwrap();
                    db.execute(
                        "INSERT INTO analysis (folder, rel, size, mtime, version, analysed_at) VALUES (0, ?1, 10, 5, 1, 1)",
                        [&rel],
                    )
                    .unwrap();
                }
                let signals: Option<Vec<u8>> = (i % 5 < 3).then(|| {
                    let len = if i == 7 { 2 * 1024 * 1024 } else { 1000 };
                    let mut b = vec![FORMAT];
                    b.extend(std::iter::repeat_n((i % 251) as u8, len));
                    b
                });
                db.execute("INSERT INTO analysis_shape (folder, rel, waveform, bands) VALUES (0, ?1, X'00', ?2)", params![rel, signals]).unwrap();
            }
        }
        file
    }

    pub fn signals(n: u8) -> crate::analysis::signals::Signals {
        crate::analysis::signals::Signals(vec![FORMAT, n, n, n])
    }

    pub const FORMAT: u8 = 3;
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::testing::{catalogue, signals};
    use cratarr_store::catalogue::signals::testing::dir;
    use cratarr_store::catalogue::signals::testing::kept_in_own_file;
    use cratarr_store::catalogue::signals::SignalsStore;
    use cratarr_store::catalogue::signals::file_beside;
    use crate::analyses_signals_store::AnalysesSignalsStore;
    use crate::analyses_catalogue::AnalysesCatalogue;
    use cratarr_catalogue::catalogue_ext::CatalogueTracks;

    /// SE1 (SCENARIOS-S3: writes only inside `write(|tx| …)`, atomic by construction), a statement in a loop (`sweep`: a
    /// DELETE for each file gone). The fault hook fails the second. RED before SE1: the first file's signals are gone, the
    /// second's kept, and the sweep carries on past the failure.
    #[test]
    fn se1_a_sweep_stopped_part_way_sweeps_nothing() {
        let s = SignalsStore::beside(None);
        assert!(s.put(FolderKey::of_row(1), "a.flac", 1, 1, b"a").unwrap());
        assert!(s.put(FolderKey::of_row(1), "b.flac", 1, 1, b"b").unwrap());
        s.store_for_tests().unwrap().fail_write_at_for_tests(Some(2));
        s.sweep(&mut |_, _| true);
        s.store_for_tests().unwrap().fail_write_at_for_tests(None);
        assert!(s.get(FolderKey::of_row(1), "a.flac", 1, 1).is_some() && s.get(FolderKey::of_row(1), "b.flac", 1, 1).is_some(), "all swept or none");
    }

    /// SE0 (SCENARIOS-S3: every store a `db::Store`, its reads on its WAL reader): a read answers while a job holds the
    /// signals' file's writer. RED before SE0: its one connection is its writer, so `get` waits the job out.
    #[test]
    fn se0_a_read_answers_while_the_writer_is_held() {
        let dir = std::env::temp_dir().join(format!("cratarr-se0-signals-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = SignalsStore::beside(Some(&dir.join("catalogue.sqlite")));
        cratarr_core::db::testing::read_while_written(|| store.conn(), || assert!(store.get(FolderKey::of_row(1), "a.flac", 1, 1).is_none()));
        drop(store);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// AN2.5: the visuals keep and read their signals in their own file, never `bands`; a file changed since is not served.
    #[test]
    fn the_visuals_signals_are_kept_in_their_own_file() {
        let d = dir("readers");
        let file = catalogue(&d, 3, 0);
        let cat = cratarr_store::catalogue::Catalogue::open(Some(&file)).unwrap();
        cat.db_for_tests().execute("UPDATE analysis_shape SET bands = NULL", []).unwrap();
        assert!(cat.store_signals(FolderKey::of_row(0), "A/0001.flac", 10, 5, &signals(9)).unwrap(), "kept for the file as analysed");
        assert_eq!(cat.signals_of(FolderKey::of_row(0), "A/0001.flac").flatten().map(|s| s.0), Some(signals(9).0), "read back");
        assert_eq!(kept_in_own_file(&file), vec![(0, "A/0001.flac".to_string())], "in signals.sqlite");
        let bands: i64 = cat.db_for_tests().query_row("SELECT count(*) FROM analysis_shape WHERE bands IS NOT NULL", [], |r| r.get(0)).unwrap();
        assert_eq!(bands, 0, "never in the catalogue's bands");
        assert!(!cat.store_signals(FolderKey::of_row(0), "A/0002.flac", 11, 5, &signals(1)).unwrap(), "never for a file not analysed as it is now");
        cat.db_for_tests().execute("UPDATE files SET size = 12 WHERE rel = 'A/0001.flac'", []).unwrap();
        assert!(cat.signals_of(FolderKey::of_row(0), "A/0001.flac").flatten().is_none(), "a file changed since: not served");
    }

    /// AN2.6: after the step no statement of the catalogue reads or writes `bands` (the column stays in the schema, always NULL), as
    /// 0.17 pinned the old `band_wave`: the visuals' signals are signals.sqlite's alone.
    #[test]
    fn no_statement_reads_or_writes_bands() {
        let code = cratarr_test_utils::code::file(concat!(env!("CARGO_MANIFEST_DIR"), "/../store/src/catalogue/mod.rs")).unwrap() + &cratarr_test_utils::code::module(concat!(env!("CARGO_MANIFEST_DIR"), "/../store/src/catalogue/parts/mod.rs")).unwrap();
        // The column as SQL names it, or as the old shape reads passed it: never a comment's or a log's words ("three bands").
        let as_column = ["\"bands\"", ".bands", "bands =", "bands IS", ", bands", "(bands"];
        let uses: Vec<&str> = code
            .lines()
            .filter(|l| !l.trim_start().starts_with("//") && !l.trim_start().starts_with("--"))
            .filter(|l| as_column.iter().any(|c| l.contains(c)))
            .collect();
        assert!(uses.is_empty(), "the catalogue reads or writes bands: {uses:#?}");
        assert!(code.contains("(\"analysis_shape\", \"bands BLOB\"),"), "the column stays in the schema, always NULL");
    }

    /// AN2.7: the signals' file unopenable (made a folder): the catalogue's other reads answer as ever; the visuals get none, said
    /// once, and never read `bands`.
    #[test]
    fn the_hot_paths_answer_without_the_signals_file() {
        let d = dir("hot");
        let file = catalogue(&d, 3, 0);
        std::fs::create_dir_all(file_beside(&file)).unwrap();
        let cat = cratarr_store::catalogue::Catalogue::open(Some(&file)).unwrap();
        assert!(cat.beats_of(FolderKey::of_row(0), "A/0000.flac").is_some(), "the shape's other reads answer");
        assert!(cat.signals_of(FolderKey::of_row(0), "A/0000.flac").is_some_and(|s| s.is_none()), "no signals, worked out again");
        assert!(!cat.store_signals(FolderKey::of_row(0), "A/0000.flac", 10, 5, &signals(1)).unwrap(), "none kept");
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
    }

}
