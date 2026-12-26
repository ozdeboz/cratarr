//! The tests moved with the methods of `analyses_catalogue`.

/// Test helpers, for this module's tests and those moved up to the crates above (SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod catalogue_testing {
    use cratarr_store::files::READ;
    use rusqlite::params;
    use crate::analyses_catalogue::analyses::BeatThisRow;
    use cratarr_store::catalogue::Catalogue;
    use crate::analyses_catalogue::AnalysesCatalogue;

    /// A waveform in three bands of the form this Cratarr makes.
    pub fn a_band_wave() -> crate::analysis::band_wave::BandWave {
        let mut w = vec![crate::analysis::band_wave::FORMAT];
        w.resize(crate::analysis::band_wave::LEN, 9);
        crate::analysis::band_wave::BandWave(w)
    }

    pub fn an_analysis(gain: f32, bin: u16) -> crate::analysis::Analysis {
        crate::analysis::Analysis {
            version: crate::analysis::VERSION,
            duration_secs: 200.0,
            loudness_lufs: -18.0 - gain,
            track_gain_db: gain,
            track_peak: 0.9,
            blocks: cratarr_domain::analysis::Loudness(vec![(bin, 40)]),
            bpm: Some(120.0),
            bpm_confidence: 0.9,
            waveform: vec![7; crate::analysis::WAVEFORM_BINS],
            complete: Some(true),
            beats: None,
            rhythm: None,
        }
    }

    /// A folder's first file given an analysis, with its shape, and Beat this!'s beats.
    pub fn heard(cat: &Catalogue, folder: i64) -> (String, BeatThisRow) {
        let (_, one, _, size, mtime) = cat.unanalysed(10).unwrap().into_iter().find(|t| t.0 == folder && t.1.ends_with("One.mp3")).unwrap();
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime, &an_analysis(-3.0, 500))).unwrap();
        let row = BeatThisRow { folder: cratarr_domain::ids::FolderKey::of_row(folder), rel: one.clone(), size, mtime, beats: vec![500, 1_000], downbeats: vec![500] };
        cat.file().write_blocking(|cat_tx| cat.store_beat_this(cat_tx, std::slice::from_ref(&row))).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.store_band_wave(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime, &a_band_wave())).unwrap());
        (one, row)
    }

    /// How many rows of a file's shape, beats and waveform in three bands are kept at a place.
    pub fn parts_at(cat: &Catalogue, folder: i64, rel: &str) -> (i64, i64, i64) {
        let count = |table: &str| cat.db().query_row(&format!("SELECT COUNT(*) FROM {table} WHERE folder = ?1 AND rel = ?2"), params![folder, rel], |r| r.get(0)).unwrap();
        (count("analysis_shape"), count("beat_this"), count("analysis_band_wave"))
    }

    /// A file of track 7 in catalogue folder 0, read, its tags and analysis kept (C39).
    pub fn read_file_in(cat: &Catalogue) {
        let db = cat.db();
        db.execute("INSERT INTO files (folder, rel, size, mtime, track, state, format) VALUES (0, 'A/1.flac', 10, 5, 7, ?1, 'FLAC')", [READ]).unwrap();
        db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, 'A/1.flac', 0, 'TITLE', 'title', 'One')", []).unwrap();
        db.execute("INSERT INTO analysis (folder, rel, size, mtime, version, analysed_at) VALUES (0, 'A/1.flac', 10, 5, ?1, 1)", [crate::analysis::VERSION]).unwrap();
        db.execute("INSERT INTO source_ids (source, track_id, library, folder, rel, seen) VALUES ('jf', 'x1', 'Music', 0, 'A/1.flac', 1)", []).unwrap();
    }
}

#[cfg(test)]
mod catalogue_tests {
    use std::path::PathBuf;
    use anyhow::Result;
    use rusqlite::params;
    use cratarr_store::files::PENDING;
    use cratarr_store::files::READ;
    use crate::analyses_catalogue::analyses::BAND_WAVE_MARK;
    use crate::analyses_catalogue::analyses::KEPT_BAND_WAVE;
    use crate::analyses_catalogue::analyses::without_band_wave_sql;
    use crate::analyses_catalogue::testing::{a_band_wave, an_analysis, heard, parts_at, read_file_in};
    use cratarr_store::catalogue::Catalogue;
    use cratarr_store::catalogue::testing::gone_a_day;
    use cratarr_catalogue::catalogue::testing::identified;
    use cratarr_store::catalogue::testing::music;
    use cratarr_store::catalogue::testing::read_as_audio;
    use cratarr_catalogue::catalogue::testing::track_in_first;
    use cratarr_catalogue::catalogue::testing::walked_and_read;
    use crate::analyses_catalogue::AnalysesCatalogue;
    use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueScan, CatalogueLinks, CatalogueMoves, CatalogueServedRows};
    use cratarr_catalogue::serve::served_catalogue::ServedCatalogue;

    /// C39: a copy's rows are its original's: on the same track, read, its tags and analysis kept, so no pass reads or analyses it
    /// again; it came now, shares as it was copied, and names no other server's item. A walk's row there first gives way.
    #[test]
    fn a_copy_is_not_analysed_again() {
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music"), PathBuf::from("/own")]).unwrap();
        read_file_in(&cat);
        assert!(cat.file().write_blocking(|cat_tx| cat.store_band_wave(cat_tx, cratarr_domain::ids::FolderKey::of_row(0), "A/1.flac", 10, 5, &a_band_wave())).unwrap());
        cat.db().execute("INSERT INTO files (folder, rel, size, mtime, state) VALUES (1, 'A/1.flac', 10, 5, 0)", []).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.copy_rows(cat_tx, &[((0, "A/1.flac".into()), (1, "A/1.flac".into()), true)])).unwrap(), 1);
        let db = cat.db();
        let (track, state, shared, came): (Option<i64>, i64, i64, Option<i64>) =
            db.query_row("SELECT track, state, shared, came FROM files WHERE folder = 1 AND rel = 'A/1.flac'", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap();
        assert_eq!((track, state, shared), (Some(7), READ, 1), "the same track, read, shared");
        assert!(came.is_some_and(|c| c > 5), "come now");
        let title: String = db.query_row("SELECT value FROM tags WHERE folder = 1 AND rel = 'A/1.flac' AND name = 'title'", [], |r| r.get(0)).unwrap();
        assert_eq!(title, "One");
        let named: i64 = db.query_row("SELECT count(*) FROM source_ids WHERE folder = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(named, 0, "no other server's item");
        drop(db);
        let waiting = cat.unanalysed(10).unwrap();
        assert!(!waiting.iter().any(|(f, rel, ..)| (*f, rel.as_str()) == (1, "A/1.flac")), "not analysed again: {waiting:?}");
        assert_eq!(cat.without_band_wave(10).unwrap(), Vec::new(), "nor its waveform in three bands worked out again");
    }

    /// OQ1: a record waiting whose names another record in a main library has is another edition there, by its names alone; one
    /// only elsewhere, itself, or another name is none.
    #[test]
    fn another_edition_is_found_by_its_names_in_the_main_libraries() {
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music"), PathBuf::from("/incoming")]).unwrap();
        let kept = cat.record_for_tests("Night Ferry", 10);
        let waiting = cat.record_for_tests("Night Ferry", 12);
        let other = cat.record_for_tests("Day Ferry", 10);
        cat.copy_for_tests(kept, cratarr_domain::ids::FolderKey::of_row(0));
        cat.copy_for_tests(other, cratarr_domain::ids::FolderKey::of_row(0));
        cat.copy_for_tests(waiting, cratarr_domain::ids::FolderKey::of_row(1));
        assert_eq!(cat.other_edition_in(waiting, &[cratarr_domain::ids::FolderKey::of_row(0)]).unwrap(), Some(0), "Music has another edition");
        assert_eq!(cat.other_edition_in(waiting, &[cratarr_domain::ids::FolderKey::of_row(1)]).unwrap(), None, "only itself there");
        assert_eq!(cat.other_edition_in(other, &[cratarr_domain::ids::FolderKey::of_row(0)]).unwrap(), None, "another name");
        assert_eq!(cat.other_edition_in(waiting, &[]).unwrap(), None);
    }

    /// M1: the pass's question of which files have no waveform in three bands reads `analysis_band_wave`'s index of forms
    /// alone: no wave, and nothing of `analysis_shape`, whose rows hold the visuals' signals (250 KB each: 0.16.2's question read
    /// 1.3 GB behind them every ten minutes). With the shape's table away, it answers as before.
    #[test]
    fn the_band_wave_question_reads_the_index_alone() {
        use crate::{analysis::band_wave::FAILED, analysis::band_wave::FORMAT};
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        let todo = cat.unanalysed(10).unwrap();
        for (folder, rel, _, size, mtime) in &todo {
            cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(*folder), rel, *size, *mtime, &an_analysis(-3.0, 500))).unwrap();
        }
        let (folder, one, _, size, mtime) = todo.iter().find(|t| t.1.ends_with("One.mp3")).unwrap().clone();
        assert!(cat.file().write_blocking(|cat_tx| cat.store_band_wave(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime, &a_band_wave())).unwrap());
        let plan: Vec<String> = {
            let db = cat.db();
            let mut st = db.prepare(&format!("EXPLAIN QUERY PLAN {}", without_band_wave_sql())).unwrap();
            st.query_map(params![READ, FORMAT, FAILED, 10], |r| r.get::<_, String>(3)).unwrap().map(Result::unwrap).collect()
        };
        assert!(plan.iter().any(|p| p.contains("USING COVERING INDEX analysis_band_wave_form")), "{plan:?}");
        assert!(!plan.iter().any(|p| p.contains("analysis_shape")), "{plan:?}");
        let wanted = |cat: &Catalogue| cat.without_band_wave(10).unwrap().into_iter().map(|t| t.1).collect::<Vec<_>>();
        let before = wanted(&cat);
        assert_eq!(before.len(), 1, "{before:?}");
        assert!(!before.contains(&one));
        cat.db().execute_batch("ALTER TABLE analysis_shape RENAME TO analysis_shape_away").unwrap();
        assert_eq!(wanted(&cat), before, "the shape's table away, the same answer");
        std::fs::remove_dir_all(&d).ok();
    }

    /// P6.3 (W6): with the part `band_wave` marked by hand, the pass's question still reads no shape (K3: run with the shape
    /// fenced off), and the copy of a file's kept wave reads one shape row by its key (folder, rel), the file being worked on alone,
    /// and nothing else of the shape: its one question of the shape searches by the key (its plan), and the copy, fenced, reads
    /// the shape by its key's columns and writes the wave alone.
    #[test]
    fn the_wave_copy_reads_one_row_by_its_key() {
        let cat = Catalogue::open(None).unwrap();
        let fence = cat.fence_for_tests(cratarr_core::db::fence::Fence { read_not: &["analysis_shape"], write_only: Some(&[]) });
        cat.without_band_wave(10).expect("the pass's question reads no shape");
        let seen = fence.seen();
        drop(fence);
        assert!(seen.refused.is_empty() && !seen.read.contains("analysis_shape") && seen.read.contains("analysis_band_wave"), "{seen:?}");
        let plan: Vec<String> = {
            let db = cat.db();
            let mut st = db.prepare(&format!("EXPLAIN QUERY PLAN {KEPT_BAND_WAVE}")).unwrap();
            st.query_map(params![0, "A/1.flac"], |r| r.get::<_, String>(3)).unwrap().map(Result::unwrap).collect()
        };
        assert!(!plan.is_empty() && plan.iter().all(|p| p.starts_with("SEARCH analysis_shape USING") && p.ends_with("(folder=? AND rel=?)")), "{plan:?}");
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![PathBuf::from("/music")]).unwrap();
        read_file_in(&cat);
        cat.db().execute("INSERT INTO analysis_shape (folder, rel, bands, band_wave, spectrum) VALUES (0, 'A/1.flac', x'00', ?1, x'00')", [a_band_wave().0]).unwrap();
        let fence = cat.fence_for_tests(cratarr_core::db::fence::Fence::default());
        assert!(cat.file().write_blocking(|cat_tx| cat.copy_kept_band_wave(cat_tx, cratarr_domain::ids::FolderKey::of_row(0), "A/1.flac", 10, 5)).unwrap(), "copied");
        let seen = fence.seen();
        drop(fence);
        assert!(seen.read.contains("analysis_shape"), "{seen:?}");
        let shape: Vec<&String> = seen.columns.iter().filter(|c| c.starts_with("analysis_shape.")).collect();
        assert_eq!(shape, ["analysis_shape.band_wave", "analysis_shape.folder", "analysis_shape.rel"], "the wave by its key alone: {seen:?}");
        assert_eq!(seen.written, std::collections::BTreeSet::from(["analysis_band_wave".to_string()]), "the wave written alone");
    }

    /// M1, 0.17's step's part `band_wave`: the waves 0.16 kept in `analysis_shape` copied apart once, a batch at a time, each
    /// with its form (current, the mark of a failure, an older form); a start cut off after a batch goes on at the next and
    /// copies each once; the shape's rows, signals and all, are read and never written; done, the part does not run again.
    #[test]
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn the_band_waves_move_apart_once_a_batch_at_a_time() {
        use crate::{analysis::band_wave::FAILED, analysis::band_wave::FORMAT};
        let cat = Catalogue::open(None).unwrap();
        let current = a_band_wave().0;
        {
            let db = cat.db();
            let mut put = db.prepare("INSERT INTO analysis_shape (folder, rel, bands, band_wave, spectrum) VALUES (?1, ?2, zeroblob(300000), ?3, x'0102')").unwrap();
            let waves = [Some(current.clone()), Some(vec![FAILED]), None, Some(vec![FORMAT, 1, 2]), Some(current.clone()), Some(current.clone()), Some(current.clone())];
            for (n, wave) in waves.into_iter().enumerate() {
                put.execute(params![if n == 6 { -2 } else { 0 }, format!("A/{n}.flac"), wave]).unwrap();
            }
        }
        let shapes = |cat: &Catalogue| -> Vec<(i64, i64, String, i64, Option<Vec<u8>>, Option<Vec<u8>>)> {
            let db = cat.db();
            let mut st = db.prepare("SELECT rowid, folder, rel, length(bands), band_wave, spectrum FROM analysis_shape ORDER BY rowid").unwrap();
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))).unwrap().map(Result::unwrap).collect()
        };
        let apart = |cat: &Catalogue| -> Vec<(i64, String, u8)> {
            let db = cat.db();
            let mut st = db.prepare("SELECT folder, rel, form FROM analysis_band_wave ORDER BY folder, rel").unwrap();
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect()
        };
        let marked = |cat: &Catalogue| cat.meta(BAND_WAVE_MARK);
        let before = shapes(&cat);
        let cut = cat.band_waves_apart(2, &|| anyhow::bail!("stopped")).unwrap_err();
        assert_eq!(cut.to_string(), "stopped");
        assert_eq!(apart(&cat), [(-2, "A/6.flac".to_string(), FORMAT), (0, "A/0.flac".to_string(), FORMAT)], "the first batch, kept");
        assert_eq!(marked(&cat), None, "not done");
        assert_eq!(cat.band_waves_apart(2, &|| Ok(())).unwrap(), Some(6));
        let each = |rel: &str, form: u8| (0, rel.to_string(), form);
        assert_eq!(
            apart(&cat),
            [(-2, "A/6.flac".to_string(), FORMAT), each("A/0.flac", FORMAT), each("A/1.flac", FAILED), each("A/3.flac", 0), each("A/4.flac", FORMAT), each("A/5.flac", FORMAT)],
            "each once, by its form; none where there was none"
        );
        let same: i64 = cat.db().query_row("SELECT count(*) FROM analysis_band_wave w JOIN analysis_shape s USING (folder, rel) WHERE w.band_wave = s.band_wave", [], |r| r.get(0)).unwrap();
        assert_eq!(same, 6, "the waves as they were");
        assert_eq!(shapes(&cat), before, "the shape's rows read, never written");
        assert_eq!(marked(&cat).as_deref(), Some(r#"{"band_waves":6}"#));
        cat.db().execute("DELETE FROM analysis_band_wave WHERE rel = 'A/4.flac'", []).unwrap();
        assert_eq!(cat.band_waves_apart(2, &|| Ok(())).unwrap(), None, "done: not again");
        assert_eq!(apart(&cat).len(), 5);
    }

    /// P1.3 (W1): the part `band_wave` says how far it is at the first batch past every 5,000 waves, never more often and never
    /// once its mark is set, then its closing line; cut off at 6,000, the next start counts the waves already apart and says
    /// no count again.
    #[test]
    fn band_wave_says_how_far_it_is_every_five_thousand() {
        const ROWS: u64 = 12_001;
        let made = || {
            let cat = Catalogue::open(None).unwrap();
            let wave = a_band_wave().0;
            let mut db = cat.db();
            let tx = db.transaction().unwrap();
            {
                let mut put = tx.prepare("INSERT INTO analysis_shape (folder, rel, band_wave) VALUES (0, ?1, ?2)").unwrap();
                for n in 0..ROWS {
                    put.execute(params![format!("A/{n:05}.flac"), wave]).unwrap();
                }
            }
            tx.commit().unwrap();
            drop(db);
            cat
        };
        let so_far = |lines: &[String]| -> Vec<u64> {
            lines.iter().filter_map(|l| l.strip_prefix("library: 0.17's step: waveforms in three bands apart so far band_waves=")?.parse().ok()).collect()
        };
        let cat = made();
        let lines = cratarr_core::diagnostics::testing::logged_lines(|| crate::analyses_catalogue::analyses::band_waves(&cat).unwrap());
        assert_eq!(so_far(&lines), [5_000, 10_000], "at the first batch past 5,000 and 10,000: {lines:#?}");
        assert!(so_far(&lines).iter().all(|n| *n < ROWS), "none once the mark is set");
        assert_eq!(lines.first().map(String::as_str), Some("library: 0.17's step, part band_wave"), "{lines:#?}");
        assert!(lines.last().is_some_and(|l| l.starts_with("library: 0.17's step: the waveforms in three bands apart from the visuals' signals band_waves=12001")), "{lines:#?}");
        assert_eq!(cat.meta(BAND_WAVE_MARK).as_deref(), Some(r#"{"band_waves":12001}"#));

        let cut = made();
        let batches = std::cell::Cell::new(0);
        let first = cratarr_core::diagnostics::testing::logged_lines(|| {
            cut.band_waves_apart(500, &|| {
                batches.set(batches.get() + 1);
                if batches.get() == 12 { anyhow::bail!("stopped") } else { Ok(()) }
            })
            .unwrap_err();
        });
        let copied: i64 = cut.db().query_row("SELECT count(*) FROM analysis_band_wave", [], |r| r.get(0)).unwrap();
        assert_eq!(copied, 6_000, "cut off inside the part");
        let again = cratarr_core::diagnostics::testing::logged_lines(|| crate::analyses_catalogue::analyses::band_waves(&cut).unwrap());
        let said = so_far(&again);
        assert!(said.first().is_some_and(|n| *n >= 6_000), "the waves apart before counted: {again:#?}");
        assert!(said.len() <= 3, "{again:#?}");
        let all: Vec<u64> = so_far(&first).into_iter().chain(said).collect();
        assert!(all.windows(2).all(|w| w[0] / 5_000 < w[1] / 5_000), "one line per 5,000, no count again: {all:?}");
        assert!(all.iter().all(|n| *n < ROWS), "none once the mark is set: {all:?}");
    }

    #[test]
    fn beats_are_kept_beside_their_analysis_and_only_for_the_file_as_it_was() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        let todo = cat.unanalysed(10).unwrap();
        let (folder, one, path, size, mtime) = todo.iter().find(|t| t.1.ends_with("One.mp3")).unwrap().clone();
        let two = todo.iter().find(|t| t.1.ends_with("Two.flac")).unwrap().clone();
        assert_eq!(cat.file_to_analyse(cratarr_domain::ids::FolderKey::of_row(folder), &one), Some((path, size, mtime)));
        assert_eq!(cat.beats_of(cratarr_domain::ids::FolderKey::of_row(folder), &one), None, "no analysis");
        // An analysis from before beats were kept: none worked out.
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime, &an_analysis(-3.0, 500))).unwrap();
        assert_eq!(cat.beats_of(cratarr_domain::ids::FolderKey::of_row(folder), &one), Some(None));
        // Not for the file as it was before: nothing kept.
        let b = crate::analysis::Beats(vec![244, 1, 0, 0, 255, 232, 3, 0, 0, 128]);
        assert!(!cat.file().write_blocking(|cat_tx| cat.store_beats(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size + 1, mtime, &b, false)).unwrap());
        assert_eq!(cat.beats_of(cratarr_domain::ids::FolderKey::of_row(folder), &one), Some(None));
        assert!(cat.file().write_blocking(|cat_tx| cat.store_beats(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime, &b, false)).unwrap());
        assert_eq!(cat.beats_of(cratarr_domain::ids::FolderKey::of_row(folder), &one), Some(Some(b.clone())));
        assert_eq!(b.each().collect::<Vec<_>>(), vec![(0.5, 255), (1.0, 128)]);
        // The rest of the analysis is as it was; its reads leave the beats out.
        let back = cat.analysis_of(cratarr_domain::ids::FolderKey::of_row(folder), &one).unwrap();
        assert_eq!((back.track_gain_db, back.waveform.len(), back.beats), (-3.0, 512, None));
        // None (no tempo) is an answer, not "not worked out"; and a whole analysis keeps its beats too.
        let none = crate::analysis::Analysis { beats: Some(crate::analysis::Beats::default()), ..an_analysis(-5.0, 480) };
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(two.0), &two.1, two.3, two.4, &none)).unwrap();
        assert_eq!(cat.beats_of(cratarr_domain::ids::FolderKey::of_row(two.0), &two.1), Some(Some(crate::analysis::Beats::default())));
        // An analysis without a shape row (none is written so; an older build's might be) gets one for its beats.
        cat.db().execute("DELETE FROM analysis_shape WHERE folder = ?1 AND rel = ?2", params![folder, one]).unwrap();
        assert_eq!(cat.beats_of(cratarr_domain::ids::FolderKey::of_row(folder), &one), Some(None));
        assert!(!cat.file().write_blocking(|cat_tx| cat.store_beats(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime + 1, &b, false)).unwrap(), "still only for the file as analysed");
        assert!(cat.file().write_blocking(|cat_tx| cat.store_beats(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime, &b, true)).unwrap());
        assert!(cat.beats_are_beat_this(cratarr_domain::ids::FolderKey::of_row(folder), &one));
        assert!(cat.file().write_blocking(|cat_tx| cat.store_beats(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime, &b, false)).unwrap());
        assert!(!cat.beats_are_beat_this(cratarr_domain::ids::FolderKey::of_row(folder), &one), "the analysis' own again");
        assert_eq!(cat.beats_of(cratarr_domain::ids::FolderKey::of_row(folder), &one), Some(Some(b.clone())));
        // A file changed since has none.
        std::fs::write(d.join(&one), b"changed").unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        assert_eq!(cat.beats_of(cratarr_domain::ids::FolderKey::of_row(folder), &one), None);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_file_whose_bands_fail_is_marked_and_not_tried_again_until_it_changes() {
        use crate::{
            analysis::band_wave::BandWave, analysis::band_wave::FAILED, analysis::band_wave::FORMAT, analysis::band_wave::LEN,
        };
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        let todo = cat.unanalysed(10).unwrap();
        let (folder, one, _, size, mtime) = todo.iter().find(|t| t.1.ends_with("One.mp3")).unwrap().clone();
        let two = todo.iter().find(|t| t.1.ends_with("Two.flac")).unwrap().clone();
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime, &an_analysis(-3.0, 500))).unwrap();
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(two.0), &two.1, two.3, two.4, &an_analysis(-5.0, 480))).unwrap();
        let wanted = |cat: &Catalogue| cat.without_band_wave(10).unwrap().into_iter().map(|t| t.1).collect::<Vec<_>>();
        assert_eq!(wanted(&cat).len(), 2);
        // One fails: marked, and the pass no longer asks for it; the other, worked out, neither.
        assert!(cat.file().write_blocking(|cat_tx| cat.store_band_wave_failed(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime)).unwrap());
        assert!(cat.band_wave_of(cratarr_domain::ids::FolderKey::of_row(folder), &one).unwrap().unwrap().failed());
        let mut w = vec![FORMAT];
        w.resize(LEN, 9);
        assert!(cat.file().write_blocking(|cat_tx| cat.store_band_wave(cat_tx, cratarr_domain::ids::FolderKey::of_row(two.0), &two.1, two.3, two.4, &BandWave(w))).unwrap());
        assert!(wanted(&cat).is_empty());
        // An older form's mark is not this one's: asked for again.
        assert!(cat.file().write_blocking(|cat_tx| cat.store_band_wave(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime, &BandWave(vec![FAILED - 1]))).unwrap());
        assert_eq!(wanted(&cat), vec![one.clone()]);
        // A new analysis of a file lets go of the waveform worked out of it before (M1, as the shape's row did): asked for again.
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(two.0), &two.1, two.3, two.4, &an_analysis(-5.0, 480))).unwrap();
        assert_eq!(cat.band_wave_of(cratarr_domain::ids::FolderKey::of_row(two.0), &two.1), Some(None));
        assert_eq!(wanted(&cat).len(), 2);
        std::fs::remove_dir_all(&d).ok();
    }

    /// The 0.19 foundation's "analyse again" (the owner 2026-12-02: production's 72 files whose slow genre sat inside a joined value):
    /// an analysed file whose genres, split by its library's encoding, take another tempo rule than as written is the job's; one
    /// whose split leaves the rule is not. Marked, it is the pass's again while what it shows stays; worked out, it is done; a file
    /// with no analysis is not marked (the pass's already).
    #[test]
    fn a_file_whose_split_genres_change_its_tempo_rule_is_analysed_again() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        let todo = cat.unanalysed(10).unwrap();
        assert!(todo.len() >= 2, "{todo:?}");
        for (folder, rel, _, size, mtime) in &todo {
            cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(*folder), rel, *size, *mtime, &an_analysis(-3.0, 500))).unwrap();
        }
        assert!(cat.unanalysed(10).unwrap().is_empty());
        let (folder, one) = (todo[0].0, todo[0].1.clone());
        let (other_folder, other) = (todo[1].0, todo[1].1.clone());
        {
            let db = cat.db();
            db.execute("DELETE FROM tags WHERE name = 'genre'", []).unwrap();
            let genre = |folder: i64, rel: &str, value: &str| {
                db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (?1, ?2, 900, 'GENRE', 'genre', ?3)", params![folder, rel, value]).unwrap();
            };
            genre(folder, &one, "Ambient; Dub");
            genre(other_folder, &other, "Techno; Ambient");
        }
        assert_eq!(cat.tempo_changed_by_split().unwrap(), [(folder, one.clone())], "Plain as written, Slow split; Dance either way");

        assert_eq!(cat.file().write_blocking(|cat_tx| cat.analyse_again(cat_tx, &[(folder, one.clone()), (folder, "Nowhere/01.flac".into())])).unwrap(), 1, "an analysed file only");
        let again = cat.unanalysed(10).unwrap();
        assert_eq!(again.iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), [one.as_str()], "the pass's again");
        assert!(cat.analysis_of(cratarr_domain::ids::FolderKey::of_row(folder), &one).is_some(), "what it shows stays until the pass works it out");
        assert_eq!(cat.analysis_counts().unwrap().0, todo.len() as u64 - 1, "counted as to do");
        let (f, r, _, size, mtime) = &again[0];
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(*f), r, *size, *mtime, &an_analysis(-3.0, 500))).unwrap();
        assert!(cat.unanalysed(10).unwrap().is_empty(), "worked out: done");
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.analyse_again(cat_tx, &[(folder, one)])).unwrap(), 1, "asked again: marked again");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_parked_folder_keeps_its_beats_and_shape_and_a_forgotten_one_leaves_none() {
        let (a, b) = (music(), music());
        let cat = walked_and_read(vec![a.clone(), b.clone()]);
        let (one, _) = heard(&cat, 0);
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![b.clone()])).unwrap();
        assert_eq!(parts_at(&cat, 0, &one), (0, 0, 0), "parked, with its files");
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone(), b.clone()])).unwrap();
        assert_eq!(parts_at(&cat, 0, &one), (1, 1, 1), "back, with them");
        assert!(cat.beat_this_of(cratarr_domain::ids::FolderKey::of_row(0), &one).is_some());
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![b.clone()])).unwrap();
        std::fs::remove_dir_all(a.join("A - B (2020)")).unwrap();
        std::fs::write(a.join("other.mp3"), "x").unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone(), b.clone()])).unwrap();
        let left: i64 = cat
            .db()
            .query_row("SELECT (SELECT COUNT(*) FROM analysis_shape) + (SELECT COUNT(*) FROM beat_this) + (SELECT COUNT(*) FROM analysis_band_wave)", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0, "its files gone from its path: forgotten, and all of theirs with them");
        std::fs::remove_dir_all(&a).ok();
        std::fs::remove_dir_all(&b).ok();
    }

    #[test]
    fn a_changed_file_is_served_as_it_was_read_until_it_is_read_again() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        let folder = cat.unanalysed(10).unwrap()[0].0;
        let before = cat.served_fingerprint().unwrap();
        let rows = cat.served_rows(cratarr_domain::ids::FolderKey::of_row(folder)).unwrap();
        let one = rows.iter().find(|r| r.rel.ends_with("One.mp3")).unwrap().rel.clone();
        cat.db().execute("UPDATE files SET format = 'mp3' WHERE format IS NULL", []).unwrap();
        // Changed on disk (Cratarr's own write, or another's): waiting to be read, served as it was.
        std::fs::write(d.join(&one), b"its tags written again").unwrap();
        cat.walk_all();
        let state: i64 = cat.db().query_row("SELECT state FROM files WHERE rel = ?1", [&one], |r| r.get(0)).unwrap();
        assert_eq!(state, PENDING);
        assert!(cat.served_rows(cratarr_domain::ids::FolderKey::of_row(folder)).unwrap().iter().any(|r| r.rel == one), "still served");
        let pending = cat.served_fingerprint().unwrap();
        assert_ne!(pending, before, "its new size is the library's to build");
        // Read again as it is now: the same size and time, but read, so built again with its new tags.
        cat.db().execute("UPDATE files SET state = ?1 WHERE rel = ?2", params![READ, one]).unwrap();
        assert_ne!(cat.served_fingerprint().unwrap(), pending, "its new tags are the library's to build");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_reread_reads_cratarrs_own_write_at_once() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        let (folder, one, path, size, mtime) = cat.unanalysed(10).unwrap().into_iter().find(|t| t.1.ends_with("One.mp3")).unwrap();
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime, &an_analysis(-3.0, 500))).unwrap();
        std::fs::write(&path, b"its tags written again, its audio as it was").unwrap();
        assert_eq!(cat.reread(&[path.clone(), d.join("not known.mp3")]).unwrap(), 1, "the file the catalogue knows");
        let (state, size_now): (i64, i64) =
            cat.db().query_row("SELECT state, size FROM files WHERE folder = ?1 AND rel = ?2", params![folder, one], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_ne!(state, PENDING, "read now, not at the next pass");
        assert_eq!(size_now as u64, std::fs::metadata(&path).unwrap().len());
        assert!(cat.analysis_of(cratarr_domain::ids::FolderKey::of_row(folder), &one).is_some(), "its analysis carried over");
        assert!(cat.last_pass().is_some(), "the library builds from it");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_measured_length_is_served_only_from_a_whole_decode() {
        let d = music();
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap();
        cat.attach_gains(std::sync::Arc::new(crate::analyses_catalogue::analyses::Gains));
        cat.walk_all();
        read_as_audio(&cat);
        let todo = cat.unanalysed(10).unwrap();
        let (folder, one) = (todo[0].0, todo.iter().find(|t| t.1.ends_with("One.mp3")).unwrap().clone());
        let two = todo.iter().find(|t| t.1.ends_with("Two.flac")).unwrap().clone();
        let served = |end: &str| cat.served_rows(cratarr_domain::ids::FolderKey::of_row(folder)).unwrap().into_iter().find(|r| r.rel.ends_with(end)).unwrap();
        // Night Lights: the header says ten times the length a whole decode found.
        cat.db().execute("UPDATE files SET duration_ms = 2000000 WHERE rel = ?1", params![one.1]).unwrap();
        let measured = |complete| crate::analysis::Analysis { duration_secs: 200.0, complete, ..an_analysis(-3.0, 500) };
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one.1, one.3, one.4, &measured(Some(true)))).unwrap();
        assert_eq!(served("One.mp3").duration_ms, Some(200_000), "a whole decode");
        // Contact Note: the decoder stopped early. Neither its length nor its gain is served.
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one.1, one.3, one.4, &measured(Some(false)))).unwrap();
        let row = served("One.mp3");
        assert_eq!((row.duration_ms, row.analysis.is_none()), (Some(2_000_000), true), "stopped early");
        // From before it was known: as before, the header's length and the gain.
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one.1, one.3, one.4, &measured(None))).unwrap();
        let row = served("One.mp3");
        assert_eq!((row.duration_ms, row.analysis.is_some()), (Some(2_000_000), true), "not known");
        // A second off is the header's to keep.
        cat.db().execute("UPDATE files SET duration_ms = 201000 WHERE rel = ?1", params![two.1]).unwrap();
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &two.1, two.3, two.4, &measured(Some(true)))).unwrap();
        assert_eq!(served("Two.flac").duration_ms, Some(201_000));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn analyses_kept_whole_move_their_shape_apart_once_and_read_the_same() {
        let d = music();
        let file = d.join("catalogue.sqlite");
        let (folder, one, size, mtime) = {
            let cat = cratarr_catalogue::catalogue::testing::open_with_folders(Some(&file), vec![d.clone()]).unwrap();
            cat.walk_all();
            read_as_audio(&cat);
            let (folder, one, _, size, mtime) = cat.unanalysed(10).unwrap().into_iter().find(|t| t.1.ends_with("One.mp3")).unwrap();
            cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(folder), &one, size, mtime, &an_analysis(-3.0, 500))).unwrap();
            let (shape_waveform, kept_whole): (Vec<u8>, Option<Vec<u8>>) = cat
                .db()
                .query_row("SELECT s.waveform, a.waveform FROM analysis a JOIN analysis_shape s USING (folder, rel) WHERE a.rel = ?1", [&one], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap();
            assert_eq!((shape_waveform.len(), kept_whole), (crate::analysis::WAVEFORM_BINS, None), "kept apart from the start");
            // As a build before the move kept it: whole, the blocks as JSON, no shape row, no mark.
            cat.db()
                .execute_batch(&format!(
                    "UPDATE analysis SET waveform = x'{}', blocks = '[[500,40],[501,2]]';
                     DELETE FROM analysis_shape; DELETE FROM meta WHERE key = 'analysis_shape';",
                    "07".repeat(crate::analysis::WAVEFORM_BINS)
                ))
                .unwrap();
            (folder, one, size, mtime)
        };
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(Some(&file), vec![d.clone()]).unwrap();
        let a = cat.analysis_of(cratarr_domain::ids::FolderKey::of_row(folder), &one).unwrap();
        assert_eq!((a.waveform.len(), a.waveform[0], a.blocks.0.clone()), (crate::analysis::WAVEFORM_BINS, 7, vec![(500, 40), (501, 2)]));
        let (whole, mark): (i64, String) = cat
            .db()
            .query_row("SELECT (SELECT count(*) FROM analysis WHERE waveform IS NOT NULL OR blocks IS NOT NULL), (SELECT value FROM meta WHERE key = 'analysis_shape')", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!((whole, mark.as_str()), (0, "apart"));
        let temp_store: i64 = cat.db().query_row("PRAGMA temp_store", [], |r| r.get(0)).unwrap();
        assert_eq!(temp_store, 2, "temporary storage stays in memory after the vacuum: the image has no /tmp");
        // The album's gain reads the moved blocks; the file as it is is analysed again only when changed.
        assert!(cat.unanalysed(10).unwrap().iter().all(|t| t.1 != one));
        let _ = (size, mtime);
        drop(cat);
        // Opened again: nothing to do.
        let again = cratarr_catalogue::catalogue::testing::open_with_folders(Some(&file), vec![d.clone()]).unwrap();
        assert_eq!(again.analysis_of(cratarr_domain::ids::FolderKey::of_row(folder), &one).unwrap().blocks.0, vec![(500, 40), (501, 2)]);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_retired_file_leaves_no_beats() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        identified(&cat);
        let (one, _) = heard(&cat, 0);
        assert_eq!(parts_at(&cat, 0, &one), (1, 1, 1));
        std::fs::remove_file(d.join(&one)).unwrap();
        cat.walk_all();
        gone_a_day(&cat);
        identified(&cat);
        assert_eq!(parts_at(&cat, 0, &one), (0, 0, 0));
        std::fs::remove_dir_all(&d).ok();
    }

    /// A file renamed or moved outside Cratarr is the same sound under another name: what was worked out of it goes with it, or its
    /// waveform is out of view until the pass has gone over it again, and what it left stays behind with nothing to say whose it is.
    #[test]
    fn a_file_moved_outside_cratarr_keeps_what_was_worked_out_of_its_sound() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        identified(&cat);
        let (one, _) = heard(&cat, 0);
        std::fs::rename(d.join("A - B (2020)"), d.join("A - B (2020) moved")).unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        assert_eq!(identified(&cat), (2, 0), "recognised");
        let moved = one.replace("A - B (2020)", "A - B (2020) moved");
        assert_eq!(cat.analysis_of(cratarr_domain::ids::FolderKey::of_row(0), &moved).map(|a| a.waveform.len()), Some(crate::analysis::WAVEFORM_BINS), "its analysis, as it is the file it was");
        assert_eq!(parts_at(&cat, 0, &moved), (1, 1, 1), "its shape, beats and waveform in three bands");
        assert_eq!(parts_at(&cat, 0, &one), (0, 0, 0), "nothing left behind");
        let left: i64 = cat.db().query_row("SELECT count(*) FROM analysis WHERE rel = ?1", [&one], |r| r.get(0)).unwrap();
        assert_eq!(left, 0);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_folder_that_reads_empty_keeps_its_rows_and_says_so_and_nothing_is_lost_when_it_is_back() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        identified(&cat);
        let rel = "A - B (2020)/01 One.mp3";
        let one = track_in_first(&cat, rel).unwrap();
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "jf", "music", &[("j-1".into(), 0, rel.into())], 1)).unwrap();
        let (size, mtime): (i64, i64) = cat.db().query_row("SELECT size, mtime FROM files WHERE rel = ?1", [rel], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        cat.file().write_blocking(|cat_tx| cat.store_analysis(cat_tx, cratarr_domain::ids::FolderKey::of_row(0), rel, size as u64, mtime, &an_analysis(-3.0, 500))).unwrap();
        // The mount not up: a folder there, readable, nothing in it.
        let away = d.with_extension("away");
        let _ = std::fs::remove_dir_all(&away);
        std::fs::rename(&d, &away).unwrap();
        std::fs::create_dir_all(&d).unwrap();

        let problems = cat.walk_all();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains(&d.display().to_string()), "{problems:?}");
        assert_eq!(cat.status().unwrap().files, 2, "the library lists what it listed");
        assert_eq!(cat.track_of_source("jf", "j-1"), Some(cratarr_domain::ids::TrackId::from_raw(one)), "its links to the servers stand");
        let gone: i64 = cat.db().query_row("SELECT COUNT(*) FROM files WHERE gone_at IS NOT NULL", [], |r| r.get(0)).unwrap();
        assert_eq!(gone, 0, "so no day's wait runs out on them");
        identified(&cat);
        assert_eq!(track_in_first(&cat, rel), Some(one));
        assert!(cat.analysis_of(cratarr_domain::ids::FolderKey::of_row(0), rel).is_some());

        std::fs::remove_dir_all(&d).unwrap();
        std::fs::rename(&away, &d).unwrap();
        assert!(cat.walk_all().is_empty(), "back: nothing to say");
        assert_eq!(track_in_first(&cat, rel), Some(one));
        assert!(cat.analysis_of(cratarr_domain::ids::FolderKey::of_row(0), rel).is_some(), "nothing to analyse again");
        std::fs::remove_dir_all(&d).ok();
    }
}
