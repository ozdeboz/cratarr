//! The catalogue (decision 0008): every audio file in the playlist folder and the extra folders, its tags as stored,
//! and each server's id for it, in one SQLite file in the data folder (or in memory without one). Its track ids are the
//! truth everything else names (0101): a lost file is restored from the nightly backup, never made anew in passing (a new
//! one gives out no ids until an administrator starts them afresh; `Library::fresh_track_ids`).
//!
//! Passes run in the background (`run`): walk the folders (size and modification time decide what changed), read
//! the tags of new and changed files a batch at a time, then ask every server for its tracks (paged, then only what
//! changed) and link each to a file. A folder that cannot be read, or that walks to nothing where it had files, keeps its
//! rows and reports it: an unmounted folder must never look like "everything was deleted".
#[cfg(test)]
use std::path::PathBuf;
#[cfg(test)]
use std::path::Path;
#[cfg(test)]
use std::time::Duration;
#[cfg(test)]
use anyhow::Result;
#[cfg(test)]
use rusqlite::params;

/// T2's test of "the same bytes", one test read by two rules of their own (the backup's `SHARED_WITH`, room's `FREE_OF_ROOM`):
/// file `$o` lies on file `$f`'s track with its size and time, as a copy keeps its original's (C38 keeps both), and is present
/// (in a folder in use, neither gone nor in a trash). Text, so that each rule's SQL holds it whole.
macro_rules! same_bytes {
    ($o:literal, $f:literal) => {
        concat!($o, ".track = ", $f, ".track AND ", $o, ".size = ", $f, ".size AND ", $o, ".mtime = ", $f, ".mtime AND ", $o, ".folder >= 0 AND ", $o, ".gone_at IS NULL AND ", $o, ".trashed IS NULL")
    };
}
pub(crate) use same_bytes;
#[cfg(test)]
mod an1_tests;
pub mod changed_files;
pub mod credits;
pub mod editions;
#[cfg(test)]
mod genre_words_tests;
pub mod guard;
pub mod identity;
#[cfg(test)]
mod lines_now_tests;
pub mod provenance;

#[cfg(test)]
// SE2: the file states are the catalogue's.
use cratarr_store::files::{FAILED, PENDING, READ};

#[cfg(test)]
// SE2: the catalogue's clock, its crate's.
use cratarr_core::now;

/// Test helpers, for this module's tests and those moved up to the crates above (SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use anyhow::Result;
    use std::path::PathBuf;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_store::catalogue::testing::album_roots;
    use cratarr_store::catalogue::testing::music;
    use cratarr_store::catalogue::testing::read_as_audio;
    use crate::catalogue_ext::{CatalogueFolders, CatalogueScan, CatalogueTracks};

    /// A catalogue opened with store's steps and the catalogue's own (`open_steps::testing::with_catalogue`), then its `folders`
    /// set in use, as the top sets them. `file`: the database; `None` keeps it in memory (no data folder).
    pub fn open_with_folders(file: Option<&std::path::Path>, folders: Vec<PathBuf>) -> Result<Catalogue> {
        let cat = Catalogue::open_as_is_with(file, &super::open_steps::testing::with_catalogue())?;
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, folders))?;
        Ok(cat)
    }

    /// How many files' tags a pass reads at a time, for the tests here and the crates' above.
    pub const TAG_BATCH: usize = crate::catalogue_ext::folders::TAG_BATCH;

    /// A catalogue of `folders`, walked and its files read as a pass reads them (`read_as_audio`).
    pub fn walked_and_read(folders: Vec<PathBuf>) -> Catalogue {
        let cat = open_with_folders(None, folders).unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        cat
    }

    /// The catalogue's files given their track ids: how many were recognised and how many given new ones.
    pub fn identified(cat: &Catalogue) -> (usize, usize) {
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap()
    }

    /// The track of `rel` in the first folder.
    pub fn track_in_first(cat: &Catalogue, rel: &str) -> Option<i64> {
        cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), rel)
    }

    /// A folder of the test's own.
    pub fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cratarr-an1-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// These files written under `root` (folder `folder`'s), each holding its own path: walked, read as a pass reads them,
    /// each given its tags, and identified.
    pub fn files_read<'t, T: AsRef<[(&'t str, &'t str)]>>(cat: &Catalogue, folder: i64, root: &std::path::Path, files: &[(&str, T)]) {
        for (rel, _) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, rel).unwrap();
        }
        cat.walk_all();
        cat.pretend_read_for_tests();
        for (rel, tags) in files {
            cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(folder), rel, tags.as_ref());
        }
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
    }

    /// A catalogue of one album, "A", of two files, read and identified: (catalogue, its roots).
    pub fn lines_now_album(name: &str) -> (Catalogue, Vec<std::path::PathBuf>) {
        let roots = album_roots("lines-now", name, 2);
        let cat = crate::catalogue::testing::open_with_folders(None, roots.clone()).unwrap();
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        (cat, roots)
    }

    /// One track with a file in Music and one in own music, told apart by their genres.
    pub fn one_track_twice() -> (PathBuf, Catalogue) {
        let root = music();
        let (m, own) = (root.join("Music"), root.join("own"));
        for dir in [&m, &own] {
            std::fs::create_dir_all(dir.join("A")).unwrap();
            std::fs::write(dir.join("A/01.mp3"), "a").unwrap();
        }
        let cat = crate::catalogue::testing::open_with_folders(None, vec![m, own]).unwrap();
        cat.walk_all();
        cat.db().execute("INSERT INTO tracks (id, born) VALUES (77, 5)", []).unwrap();
        cat.give_track_for_tests(cratarr_domain::ids::FolderKey::of_row(0), "A/01.mp3", 77);
        cat.give_track_for_tests(cratarr_domain::ids::FolderKey::of_row(1), "A/01.mp3", 77);
        cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), "A/01.mp3", &[("genre", "Dub")]);
        cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(1), "A/01.mp3", &[("genre", "Jazz")]);
        (root, cat)
    }
}
pub use crate::catalogue_ext::served::{SHARED_WITH, FREE_OF_ROOM, fact_value, FileNow, AlbumCopy, FileRow, AlbumFact, TrackRow, ServedRow, RowAnalysis, served_rows, served_rows_in, cover_prints, CoverDir, served_fingerprint};
pub use cratarr_store::catalogue::{Say, vote_of, Remembered};

/// The catalogue file's open steps, each its owner's (decision 0115 point 3): the top lists them in order and hands them to
/// `Catalogue::open_as_is_with`.
pub mod open_steps {
    /// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
    #[cfg(any(test, feature = "test-utils"))]
    pub mod testing {
        use cratarr_store::catalogue::open_steps::OpenStep;
        use cratarr_store::catalogue::open_steps::testing::Others;
        use cratarr_store::catalogue::open_steps::testing::steps;

        /// Store's steps with the catalogue's own: its library's change log and its files' marks.
        pub fn with_catalogue() -> Vec<OpenStep> {
            steps(Others { library_log: Some(crate::index_log::OPEN), file_marks: Some(crate::changed_files::OPEN), ..Others::default() })
        }
    }

}
pub use crate::catalogue_ext::record_glue::FactsPreparing;
pub use crate::catalogue_ext::folders::Missing;
pub use crate::catalogue_ext::folders::ParkedLibrary;
pub use crate::catalogue_ext::folders::MissingTrack;
pub use cratarr_store::catalogue::parts::folders::Progress;
pub use crate::catalogue_ext::folders::Problem;
pub use crate::catalogue_ext::folders::ProblemKind;
pub use crate::catalogue_ext::folders::FolderStatus;
pub use crate::catalogue_ext::folders::Status;
pub use cratarr_store::catalogue::parts::folders::InUse;
pub use crate::catalogue_ext::folders::RoomRows;
pub use crate::catalogue_ext::folders::RoomCopy;
pub use crate::catalogue_ext::folders::CopiesMoving;
pub use crate::catalogue_ext::folders::link_source;
pub use crate::catalogue_ext::folders::read_tags_paced;
pub use crate::catalogue_ext::folders::run;
pub use crate::catalogue_ext::folders::TRASH_DIR;
pub use crate::catalogue_ext::folders::PASS_EVERY;
#[cfg(test)]
use crate::catalogue_ext::folders::FILE_TABLES;
#[cfg(test)]
use crate::catalogue_ext::served::row_line_of;

#[cfg(test)]
mod tests {
    use super::*;
    use super::testing::*;

    /// A catalogue kept in `d`'s file by reader `reader`, its rows made by `kept`, then opened again by this reader.
    fn kept_by_reader(d: &std::path::Path, reader: &str, kept: impl FnOnce(&Catalogue)) -> Catalogue {
        let file = d.join("catalogue.sqlite");
        {
            let cat = crate::catalogue::testing::open_with_folders(Some(&file), vec![d.to_path_buf()]).unwrap();
            kept(&cat);
            cat.set_meta("reader", reader);
        }
        crate::catalogue::testing::open_with_folders(Some(&file), vec![d.to_path_buf()]).unwrap()
    }

    /// Folder 0's files' kept tags, each its file, its key as the file names it, the field it reads as, and its value; in order.
    fn tags_kept(cat: &Catalogue, tags: &[(&str, &str, &str, &str)]) {
        for (n, (rel, raw, name, value)) in tags.iter().enumerate() {
            cat.db().execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, ?1, ?2, ?3, ?4, ?5)", params![rel, n as i64, raw, name, value]).unwrap();
        }
    }

    /// The files due a read again, by name.
    fn due_again(cat: &Catalogue) -> Vec<String> {
        cat.db().prepare("SELECT rel FROM tags_due ORDER BY rel").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
    }
    use super::testing::one_track_twice;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_store::catalogue::testing::gone_a_day;
    use cratarr_store::catalogue::testing::music;
    use cratarr_store::catalogue::testing::music_and_incoming;
    use cratarr_store::catalogue::testing::read_as_audio;
    use cratarr_store::catalogue::testing::retired;
    use crate::catalogue_ext::{CatalogueFolders, CatalogueScan, CatalogueLinks, CatalogueFiles, CatalogueProblems, CatalogueMoves, CatalogueTracks, CatalogueCrateFacts, CatalogueLines, CatalogueServedRows};
    use crate::catalogue_in_use::CatalogueInUse;

    /// T2.4: one rule says whether the backup's list covers a copy: it asks the original's size and time (`same_bytes!`, the one
    /// test of the same bytes, which room's rule of its own reads too), and the backup's list reads it. T2b: the original is one
    /// (not a copy), present, outside any trash, in a kept library.
    #[test]
    fn the_shared_rule_is_one() {
        assert!(crate::catalogue_ext::served::SHARED_WITH.contains("o.size = f.size") && crate::catalogue_ext::served::SHARED_WITH.contains("o.mtime = f.mtime"), "{SHARED_WITH}");
        assert!(crate::catalogue_ext::served::SHARED_WITH.contains("o.shared = 0") && crate::catalogue_ext::served::SHARED_WITH.contains("o.trashed IS NULL") && crate::catalogue_ext::served::SHARED_WITH.contains("json_each(:kept)"), "{SHARED_WITH}");
        // Found by its head wherever it stands: a move changes its file, never it.
        let found = cratarr_test_utils::code::functions(concat!(env!("CARGO_MANIFEST_DIR"), "/.."), "fn shared_copies(&self").unwrap();
        assert_eq!(found.len(), 1, "fn shared_copies: {:?}", found.iter().map(|(f, _)| f).collect::<Vec<_>>());
        let body = &found[0].1;
        assert!(body.contains("{SHARED_WITH}") && !body.contains("f.shared ="), "shared_copies reads the backup's one rule: {body}");
    }

    #[test]
    fn the_write_ahead_log_is_cut_back_after_a_burst() {
        let d = music();
        let file = d.join("catalogue.sqlite");
        let cat = crate::catalogue::testing::open_with_folders(Some(&file), vec![d.clone()]).unwrap();
        let wal = || std::fs::metadata(d.join("catalogue.sqlite-wal")).map(|m| m.len()).unwrap_or(0);
        // About 26 MB in one transaction, far over the limit.
        cat.db()
            .execute_batch(
                "CREATE TABLE burst (b BLOB);
                 WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 400)
                 INSERT INTO burst SELECT randomblob(65536) FROM n;",
            )
            .unwrap();
        assert!(wal() > 20 << 20, "the burst went through the log: {} bytes", wal());
        cat.db().execute_batch("PRAGMA wal_checkpoint(PASSIVE); DELETE FROM burst; INSERT INTO meta (key, value) VALUES ('x', '1');").unwrap();
        cat.db().execute_batch("PRAGMA wal_checkpoint(PASSIVE); INSERT OR REPLACE INTO meta (key, value) VALUES ('x', '2');").unwrap();
        assert!(wal() <= 8 << 20, "cut back to the limit: {} bytes", wal());
        drop(cat);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn an_albums_length_is_its_files_summed_and_unknown_when_one_is() {
        let d = music();
        let cat = crate::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap();
        cat.walk_all();
        cat.pretend_read_for_tests();
        let facts = cat.album_facts(cratarr_domain::ids::FolderKey::of_row(0)).unwrap();
        let f = facts.iter().find(|f| f.dir == "A - B (2020)").unwrap();
        assert_eq!((f.tracks, f.duration_ms), (2, Some(400_000)));
        cat.db().execute("UPDATE files SET duration_ms = NULL WHERE rel = 'A - B (2020)/02 Two.flac'", []).unwrap();
        let facts = cat.album_facts(cratarr_domain::ids::FolderKey::of_row(0)).unwrap();
        let f = facts.iter().find(|f| f.dir == "A - B (2020)").unwrap();
        assert_eq!((f.tracks, f.duration_ms), (2, None), "one file's length unknown: the album's is");
        std::fs::remove_dir_all(&d).ok();
    }

    /// CPY-8's table 5: an old file that waits for its player stands in Incoming with no row. The walk passes over it and names no
    /// problem; once its waiting ends (it changed: a new download under its name), it is an arrival as any other.
    #[test]
    fn a_file_that_waits_is_no_arrival_until_it_ends() {
        let d = music();
        let cat = crate::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap();
        let waits = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let asked = waits.clone();
        cat.set_waiting_files(std::sync::Arc::new(move |folder, rel, _, _| {
            folder == cratarr_domain::ids::FolderKey::of_row(0) && rel.ends_with("01 One.mp3") && asked.load(std::sync::atomic::Ordering::SeqCst)
        }));
        assert_eq!(cat.walk_all(), Vec::<String>::new(), "no problem to tell");
        assert_eq!(cat.status().unwrap().files, 1, "the other file alone");
        waits.store(false, std::sync::atomic::Ordering::SeqCst);
        cat.walk_all();
        assert_eq!(cat.status().unwrap().files, 2);
        std::fs::remove_dir_all(&d).ok();
    }

    /// The library not changed over yet: the file has its row, which stays as it was, whatever the disk shows meanwhile.
    #[test]
    fn a_known_file_that_waits_is_neither_changed_nor_gone() {
        let d = music();
        let cat = crate::catalogue::testing::walked_and_read(vec![d.clone()]);
        let rows = |cat: &Catalogue| -> Vec<(String, i64, bool)> {
            let db = cat.db();
            let mut st = db.prepare("SELECT rel, size, gone_at IS NOT NULL FROM files ORDER BY rel").unwrap();
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect()
        };
        let before = rows(&cat);
        assert_eq!(before.len(), 2);
        cat.set_waiting_files(std::sync::Arc::new(|_, rel, _, _| rel.ends_with("01 One.mp3")));
        let one = before.iter().find(|r| r.0.ends_with("01 One.mp3")).unwrap().0.clone();
        std::fs::write(d.join(&one), "written through its other name, longer").unwrap();
        cat.walk_all();
        assert_eq!(rows(&cat), before);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_walk_records_new_changed_and_gone_files() {
        let d = music();
        let cat = crate::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap();
        assert!(cat.walk_all().is_empty());
        let s = cat.status().unwrap();
        assert_eq!((s.files, s.tags_pending), (2, 2));
        // Unreadable files are recorded as failed, not retried forever.
        assert_eq!(cat.read_tags_batch(10).unwrap(), 2);
        assert_eq!(cat.read_tags_batch(10).unwrap(), 0);
        let s = cat.status().unwrap();
        assert_eq!(s.tags_failed, 2);
        assert_eq!(s.issues.get("broken"), Some(&2), "unreadable files are classified as broken");
        assert_eq!(cat.problems(10).unwrap().len(), 2);
        // Capped by kind: one of each, whatever the first kind holds.
        cat.db().execute("UPDATE files SET issue = 'no_length' WHERE rel = 'A - B (2020)/02 Two.flac'", []).unwrap();
        let kinds: Vec<&str> = cat.problems(1).unwrap().into_iter().map(|p| p.kind.as_str()).collect();
        assert_eq!(kinds, ["broken", "no_length"]);
        cat.db().execute("UPDATE files SET issue = 'broken' WHERE rel = 'A - B (2020)/02 Two.flac'", []).unwrap();
        // A changed file is read again; a removed one is forgotten.
        std::fs::write(d.join("A - B (2020)/01 One.mp3"), b"changed and longer than before").unwrap();
        std::fs::remove_file(d.join("A - B (2020)/02 Two.flac")).unwrap();
        cat.walk_all();
        let s = cat.status().unwrap();
        assert_eq!((s.files, s.tags_pending), (1, 1));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_cover_file_changed_on_disk_builds_once_and_an_embedded_cover_adds_nothing() {
        let d = music();
        // The other album's cover is inside its files only: no file beside them.
        std::fs::create_dir_all(d.join("C - D (2021)")).unwrap();
        std::fs::write(d.join("C - D (2021)/01 Three.mp3"), b"its cover inside").unwrap();
        std::fs::write(d.join("A - B (2020)/cover.jpg"), b"a picture").unwrap();
        let cat = walked_and_read(vec![d.clone()]);
        let kept: i64 = cat.db().query_row("SELECT count(*) FROM cover_files", [], |r| r.get(0)).unwrap();
        assert_eq!(kept, 1, "the cover beside A - B; none for the embedded one");
        let first = cat.served_fingerprint().unwrap();
        cat.walk_all();
        assert_eq!(cat.served_fingerprint().unwrap(), first, "as it was: no change");
        // Touched only (the same picture, another time): one change, not one each pass.
        let f = std::fs::File::options().write(true).open(d.join("A - B (2020)/cover.jpg")).unwrap();
        f.set_modified(std::time::SystemTime::now() + Duration::from_secs(60)).unwrap();
        drop(f);
        cat.walk_all();
        let touched = cat.served_fingerprint().unwrap();
        assert_ne!(touched, first, "the library builds, the stamp moves");
        cat.walk_all();
        assert_eq!(cat.served_fingerprint().unwrap(), touched, "counted once");
        // Gone: a change again.
        std::fs::remove_file(d.join("A - B (2020)/cover.jpg")).unwrap();
        cat.walk_all();
        assert_ne!(cat.served_fingerprint().unwrap(), touched);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_file_that_comes_back_keeps_its_id_and_one_that_never_does_is_retired() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        identified(&cat);
        let one = track_in_first(&cat, "A - B (2020)/01 One.mp3").unwrap();
        let away = d.join("one.away");
        std::fs::rename(d.join("A - B (2020)/01 One.mp3"), &away).unwrap();
        cat.walk_all();
        std::fs::rename(&away, d.join("A - B (2020)/01 One.mp3")).unwrap();
        cat.walk_all();
        assert_eq!(track_in_first(&cat, "A - B (2020)/01 One.mp3"), Some(one), "back where it was: same id, tags kept");
        std::fs::remove_file(d.join("A - B (2020)/01 One.mp3")).unwrap();
        cat.walk_all();
        gone_a_day(&cat);
        identified(&cat);
        assert!(retired(&cat, one), "unclaimed for a day: retired");
        std::fs::remove_dir_all(&d).ok();
    }

    /// 0101 point 11: a retired track keeps what it was (its tags go with its file), and a file that is it again, days
    /// later and elsewhere, takes its id back rather than a new one.
    #[test]
    fn a_retired_track_keeps_what_it_was_and_comes_back_as_itself() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        identified(&cat);
        let one = track_in_first(&cat, "A - B (2020)/01 One.mp3").unwrap();
        for (n, (name, value)) in [("title", "One"), ("artist", "A"), ("album", "B"), ("musicbrainz_trackid", "rec-1")].into_iter().enumerate() {
            cat.db()
                .execute(
                    "INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, 'A - B (2020)/01 One.mp3', ?1, ?2, ?2, ?3)",
                    params![n as i64, name, value],
                )
                .unwrap();
        }
        assert_eq!(cat.remembered(one).unwrap().title.as_deref(), Some("One"), "from its file while it has one");
        std::fs::remove_file(d.join("A - B (2020)/01 One.mp3")).unwrap();
        cat.walk_all();
        gone_a_day(&cat);
        identified(&cat);
        assert!(retired(&cat, one));
        let r = cat.remembered(one).unwrap();
        assert_eq!(
            (r.title.as_deref(), r.artist.as_deref(), r.album.as_deref(), r.recording.as_deref(), r.duration_ms, r.retired),
            (Some("One"), Some("A"), Some("B"), Some("rec-1"), Some(200_000), true),
            "kept as it retired"
        );
        // The same recording, back elsewhere days later: the old id.
        std::fs::create_dir_all(d.join("Elsewhere")).unwrap();
        std::fs::write(d.join("Elsewhere/1-01 Uno.mp3"), b"again").unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        cat.db()
            .execute(
                "INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, 'Elsewhere/1-01 Uno.mp3', 0, 'musicbrainz_trackid', 'musicbrainz_trackid', 'rec-1')",
                [],
            )
            .unwrap();
        assert_eq!(identified(&cat), (1, 0), "recognised as the retired track: no new id");
        assert_eq!(track_in_first(&cat, "Elsewhere/1-01 Uno.mp3"), Some(one));
        assert!(!retired(&cat, one), "back in use");
        std::fs::remove_dir_all(&d).ok();
    }

    /// 0.18.6: reader 11 names a file's type by its extension where its bytes name none (345 of production's MP3s "no format
    /// could be determined" since 0.18.0): the files that failed are read again at the next open, and only they.
    #[test]
    fn reader_11_rereads_the_failed_files_only() {
        let d = music();
        let cat = kept_by_reader(&d, "10", |cat| {
            for (rel, state) in [("a.mp3", FAILED), ("b.mp3", READ), ("c.flac", FAILED)] {
                cat.db().execute("INSERT INTO files (folder, rel, size, mtime, state, format) VALUES (0, ?1, 1, 1, ?2, 'MP3')", params![rel, state]).unwrap();
            }
        });
        let waiting: Vec<String> = cat.db().prepare("SELECT rel FROM files WHERE state = ?1 ORDER BY rel").unwrap().query_map([PENDING], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(waiting, ["a.mp3", "c.flac"]);
        let due: i64 = cat.db().query_row("SELECT COUNT(*) FROM tags_due", [], |r| r.get(0)).unwrap();
        assert_eq!(due, 0, "a file read before owes no re-read");
        // A pin changed by design: the reader is 12 since 0.19.1 (its re-read is of files whose tags name a field twice; none here).
        assert_eq!(cat.meta("reader").as_deref(), Some(cratarr_store::tags::READER_VERSION.to_string().as_str()));
        drop(cat);
        std::fs::remove_dir_all(&d).ok();
    }

    /// 0.19.1 (YIN YIN, Covert Coup): reader 12 reads a field from the file's primary tag alone where it holds it. The files whose
    /// kept tags hold one field under two tags' keys (ID3v2's TPE1 and the v1 trailer's TrackArtist; an id under ID3v2's and APE's
    /// names) are due again, and only they: a field with two values in one tag (a FLAC's two ALBUMARTIST, two artists) is the file's
    /// own, and a FLAC's two keys for one field (DATE, YEAR) are one tag's. (Two values that fold alike are due by another rule:
    /// `reader_12_rereads_the_files_one_artist_field_spells_two_ways`.)
    #[test]
    fn reader_12_rereads_the_files_one_field_of_two_tags_named() {
        let d = music();
        let cat = kept_by_reader(&d, "11", |cat| {
            for (rel, format) in [("a.mp3", "MP3"), ("b.mp3", "MP3"), ("c.flac", "FLAC"), ("d.mp3", "MP3"), ("e.flac", "FLAC")] {
                cat.db().execute("INSERT INTO files (folder, rel, size, mtime, state, format) VALUES (0, ?1, 1, 1, ?2, ?3)", params![rel, READ, format]).unwrap();
            }
            let tags = [
                ("a.mp3", "TPE1", "artist", "YĪN YĪN"),
                ("a.mp3", "TrackArtist", "artist", "YIN YIN"),
                ("b.mp3", "TPE1", "artist", "Bonobo"),
                ("b.mp3", "TIT2", "title", "Kong"),
                ("c.flac", "ALBUMARTIST", "albumartist", "Holden & Zimpel"),
                ("c.flac", "ALBUMARTIST", "albumartist", "James Holden"),
                ("d.mp3", "MusicBrainz Artist Id", "musicbrainz_artistid", "4ce1c576-305a-4b82-82fa-5e5359056219"),
                ("d.mp3", "MUSICBRAINZ_ARTISTID", "musicbrainz_artistid", "4ce1c576-305a-4b82-82fa-5e5359056219"),
                ("e.flac", "DATE", "date", "2018"),
                ("e.flac", "YEAR", "date", "2018"),
            ];
            tags_kept(cat, &tags);
        });
        let due = due_again(&cat);
        assert_eq!(due, ["a.mp3", "d.mp3"]);
        assert_eq!(cat.meta("reader").as_deref(), Some(cratarr_store::tags::READER_VERSION.to_string().as_str()));
        drop(cat);
        std::fs::remove_dir_all(&d).ok();
    }

    /// 0.19.1 (The Age of Aquarius: a FLAC's two ALBUMARTIST, "Yin Yin" and "YĪN YĪN"): reader 12 also reads again the files whose
    /// kept tags give an artist field two values that fold alike (`alike_key`), so their credit is worked out again as one artist;
    /// two artists under one field (a joint credit's) and one value twice owe nothing.
    #[test]
    fn reader_12_rereads_the_files_one_artist_field_spells_two_ways() {
        let d = music();
        let cat = kept_by_reader(&d, "11", |cat| {
            for rel in ["a.flac", "b.flac", "c.flac"] {
                cat.db().execute("INSERT INTO files (folder, rel, size, mtime, state, format) VALUES (0, ?1, 1, 1, ?2, 'FLAC')", params![rel, READ]).unwrap();
            }
            let tags = [
                ("a.flac", "ALBUMARTIST", "albumartist", "Yin Yin"),
                ("a.flac", "ALBUMARTIST", "albumartist", "YĪN YĪN"),
                ("b.flac", "ALBUMARTIST", "albumartist", "Holden & Zimpel"),
                ("b.flac", "ALBUMARTIST", "albumartist", "James Holden"),
                ("c.flac", "ARTIST", "artist", "Bonobo"),
                ("c.flac", "ARTIST", "artist", "Bonobo"),
            ];
            tags_kept(cat, &tags);
        });
        let due = due_again(&cat);
        assert_eq!(due, ["a.flac"]);
        drop(cat);
        std::fs::remove_dir_all(&d).ok();
    }

    /// Issue #4 (SF3): reader 13 reads again the files whose kept tags give an artist field a name in sort form beside the plain
    /// one ("Beatles, The" and "The Beatles"), so their credit is worked out again as one artist; two artists under one field owe
    /// nothing. Red first.
    #[test]
    fn reader_13_rereads_the_files_one_artist_field_names_in_sort_form() {
        let d = music();
        let cat = kept_by_reader(&d, "12", |cat| {
            for rel in ["a.flac", "b.flac"] {
                cat.db().execute("INSERT INTO files (folder, rel, size, mtime, state, format) VALUES (0, ?1, 1, 1, ?2, 'FLAC')", params![rel, READ]).unwrap();
            }
            let tags = [
                ("a.flac", "ARTIST", "artist", "Beatles, The"),
                ("a.flac", "ARTIST", "artist", "The Beatles"),
                ("b.flac", "ARTIST", "artist", "Bach, Johann Sebastian"),
                ("b.flac", "ARTIST", "artist", "Glenn Gould"),
            ];
            tags_kept(cat, &tags);
        });
        let due = due_again(&cat);
        assert_eq!(due, ["a.flac"]);
        drop(cat);
        std::fs::remove_dir_all(&d).ok();
    }

    /// N7: only lossless copies rank by bit depth and rate, and reading every file again takes hours on the NAS. What
    /// waits for it is served as it was read.
    #[test]
    fn reader_9_rereads_lossless_files_only() {
        let d = music();
        let cat = kept_by_reader(&d, "8", |cat| {
            for (rel, format, kbps) in [("a.flac", "FLAC", 900), ("b.mp3", "MP3", 320), ("c.m4a", "MP4", 1000), ("d.m4a", "MP4", 256), ("e.opus", "OPUS", 128), ("f.wav", "WAV", 1411)] {
                cat.db().execute("INSERT INTO files (folder, rel, size, mtime, state, format, bitrate) VALUES (0, ?1, 1, 1, ?2, ?3, ?4)", params![rel, READ, format, kbps]).unwrap();
            }
        });
        let waiting: Vec<String> = cat.db().prepare("SELECT rel FROM files WHERE state = ?1 ORDER BY rel").unwrap().query_map([PENDING], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(waiting, ["a.flac", "c.m4a", "f.wav"]);
        // Reader 10 (SCENARIOS-CRED CRED.4, T-CRED-26) follows at the same open: its re-read of every other read file waits apart
        // (`tags_due`), never as PENDING (a pin changed by design: the reader is 10; 11 since 0.18.6).
        assert_eq!(cat.meta("reader").as_deref(), Some(cratarr_store::tags::READER_VERSION.to_string().as_str()));
        let due = due_again(&cat);
        assert_eq!(due, ["b.mp3", "d.m4a", "e.opus"], "the files 9 left as read, due 10's re-read");
        assert_eq!(cat.served_rows(cratarr_domain::ids::FolderKey::of_row(0)).unwrap().len(), 6, "served as read until then");
        drop(cat);
        std::fs::remove_dir_all(&d).ok();
    }

    /// What `copy_for` ranks lossless copies by comes from the file, where its read lands.
    #[test]
    fn a_read_keeps_a_files_bit_depth_and_rate() {
        let d = music();
        let (rate, block, bits) = (48_000u32, 6u16, 24u16);
        let audio = vec![0u8; rate as usize * usize::from(block) / 2];
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + audio.len() as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&rate.to_le_bytes());
        wav.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
        wav.extend_from_slice(&block.to_le_bytes());
        wav.extend_from_slice(&bits.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(audio.len() as u32).to_le_bytes());
        wav.extend_from_slice(&audio);
        std::fs::write(d.join("A - B (2020)/03 Three.wav"), wav).unwrap();
        let cat = crate::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap();
        cat.walk_all();
        cat.read_tags_batch(10).unwrap();
        let rows = cat.served_rows(cratarr_domain::ids::FolderKey::of_row(0)).unwrap();
        let row = rows.iter().find(|r| r.rel.ends_with("Three.wav")).expect("read");
        assert_eq!((row.bits, row.rate), (Some(24), Some(48_000)));
        std::fs::remove_dir_all(&d).ok();
    }

    /// Lost track ids (0101, the owner): nothing is given out while they are lost; started afresh, the new ids come above
    /// the floor, so an old id names no new track.
    #[test]
    fn lost_ids_give_nothing_out_and_a_fresh_start_numbers_above_the_old() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        cat.set_ids_lost(true);
        assert_eq!(identified(&cat), (0, 0), "lost: no ids");
        assert_eq!(track_in_first(&cat, "A - B (2020)/01 One.mp3"), None);
        cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, 2_000_000)).unwrap();
        cat.set_ids_lost(false);
        assert_eq!(identified(&cat), (0, 2));
        assert!(track_in_first(&cat, "A - B (2020)/01 One.mp3").unwrap() > 2_000_000, "above every old id");
        assert!(cat.top_id().unwrap() > 2_000_000);
        std::fs::remove_dir_all(&d).ok();
    }

    /// A better copy hands its id over (0101 point 11): the file arriving where Cratarr said takes the track, though no
    /// rule would pair it (another format, another length), and the replaced file's gone row lets go.
    #[test]
    fn a_file_handed_a_track_takes_it() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        identified(&cat);
        let one = track_in_first(&cat, "A - B (2020)/01 One.mp3").unwrap();
        assert_eq!(cat.place_of_path(&d.join("A - B (2020)/01 One.mp3")), Some((0, "A - B (2020)/01 One.mp3".to_string())));
        std::fs::remove_file(d.join("A - B (2020)/01 One.mp3")).unwrap();
        std::fs::write(d.join("A - B (2020)/01 One.flac"), b"better").unwrap();
        cat.file().write_blocking(|cat_tx| cat.hand_over(cat_tx, &d.join("A - B (2020)/01 One.flac"), &d.join("A - B (2020)/01 One.mp3"), one)).unwrap();
        cat.walk_all();
        cat.db().execute("UPDATE files SET state = 1, duration_ms = 260000 WHERE state = 0", []).unwrap();
        assert_eq!(identified(&cat), (1, 0), "handed over: no new id");
        assert_eq!(track_in_first(&cat, "A - B (2020)/01 One.flac"), Some(one));
        let rows: i64 = cat.db().query_row("SELECT COUNT(*) FROM files WHERE track = ?1", [one], |r| r.get(0)).unwrap();
        assert_eq!(rows, 1, "the replaced file's row let go");
        let nowhere = std::env::temp_dir().join("nowhere/x.flac");
        assert!(cat.file().write_blocking(|cat_tx| cat.hand_over(cat_tx, &nowhere, &nowhere, one)).is_err(), "in no library");
        std::fs::remove_dir_all(&d).ok();
    }

    /// Each new file fits the gone rows of both copies: as a whole that is no pair, and fresh ids would split the track.
    #[test]
    fn both_copies_renamed_outside_keep_their_track() {
        let (a, b) = (music(), music());
        let cat = walked_and_read(vec![a.clone(), b.clone()]);
        identified(&cat);
        let (one, two) = ("01 One.mp3", "02 Two.flac");
        let track_of = |name: &str| track_in_first(&cat, &format!("A - B (2020)/{name}")).unwrap();
        let (track_one, track_two) = (track_of(one), track_of(two));
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[((1, format!("A - B (2020)/{one}")), Some(track_one)), ((1, format!("A - B (2020)/{two}")), Some(track_two))])).unwrap();
        for d in [&a, &b] {
            std::fs::rename(d.join("A - B (2020)"), d.join("A - B (2020) [FLAC]")).unwrap();
        }
        cat.walk_all();
        read_as_audio(&cat);
        assert_eq!(identified(&cat), (4, 0), "each paired in its own folder: no new ids");
        for folder in [0, 1] {
            assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(folder), &format!("A - B (2020) [FLAC]/{one}")), Some(track_one));
            assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(folder), &format!("A - B (2020) [FLAC]/{two}")), Some(track_two));
        }
        assert!(!retired(&cat, track_one) && !retired(&cat, track_two));
        std::fs::remove_dir_all(&a).ok();
        std::fs::remove_dir_all(&b).ok();
    }

    /// A copy is a record's files in one directory, so two can sit in one library: a rename above both leaves each new file
    /// fitting both gone rows on every rule, in its own folder too. They are one track's rows: fresh ids would retire it.
    #[test]
    fn both_copies_in_one_folder_renamed_outside_keep_their_track() {
        let d = music();
        let (one, two) = ("01 One.mp3", "02 Two.flac");
        std::fs::create_dir_all(d.join("A/B [MP3]")).unwrap();
        std::fs::rename(d.join("A - B (2020)"), d.join("A/B")).unwrap();
        for name in [one, two] {
            std::fs::copy(d.join("A/B").join(name), d.join("A/B [MP3]").join(name)).unwrap();
        }
        let cat = walked_and_read(vec![d.clone()]);
        identified(&cat);
        let (track_one, track_two) = (track_in_first(&cat, &format!("A/B/{one}")).unwrap(), track_in_first(&cat, &format!("A/B/{two}")).unwrap());
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[((0, format!("A/B [MP3]/{one}")), Some(track_one)), ((0, format!("A/B [MP3]/{two}")), Some(track_two))])).unwrap();
        std::fs::rename(d.join("A"), d.join("A again")).unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        assert_eq!(identified(&cat), (4, 0), "one track's gone rows are one fit: no new ids");
        for dir in ["A again/B", "A again/B [MP3]"] {
            assert_eq!(track_in_first(&cat, &format!("{dir}/{one}")), Some(track_one));
            assert_eq!(track_in_first(&cat, &format!("{dir}/{two}")), Some(track_two));
        }
        assert!(!retired(&cat, track_one) && !retired(&cat, track_two));
        std::fs::remove_dir_all(&d).ok();
    }

    /// A better copy in one directory, the record's other copy in the same library away for a moment: only the file it
    /// replaces lets go, or that copy comes back with a fresh id and the track splits.
    #[test]
    fn a_claim_leaves_another_directorys_gone_copy_alone() {
        let d = music();
        let (rel, copy, better) = ("A - B (2020)/01 One.mp3", "A - B (2020) [MP3]/01 One.mp3", "A - B (2020)/01 One.flac");
        std::fs::create_dir_all(d.join("A - B (2020) [MP3]")).unwrap();
        std::fs::copy(d.join(rel), d.join(copy)).unwrap();
        let cat = walked_and_read(vec![d.clone()]);
        identified(&cat);
        let one = track_in_first(&cat, rel).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[((0, copy.to_string()), Some(one))])).unwrap();
        std::fs::remove_file(d.join(rel)).unwrap();
        std::fs::write(d.join(better), b"better").unwrap();
        cat.file().write_blocking(|cat_tx| cat.hand_over(cat_tx, &d.join(better), &d.join(rel), one)).unwrap();
        let away = d.join("one.away");
        std::fs::rename(d.join(copy), &away).unwrap();
        cat.walk_all();
        cat.db().execute("UPDATE files SET state = 1, duration_ms = 260000 WHERE state = 0", []).unwrap();
        assert_eq!(identified(&cat), (1, 0), "handed over: no new id");
        assert_eq!(track_in_first(&cat, better), Some(one));
        let gone: Vec<String> = {
            let db = cat.db();
            let mut st = db.prepare("SELECT rel FROM files WHERE track = ?1 AND gone_at IS NOT NULL").unwrap();
            st.query_map([one], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
        };
        assert_eq!(gone, vec![copy.to_string()], "the replaced file let go; the other copy's row stayed");
        std::fs::rename(&away, d.join(copy)).unwrap();
        cat.walk_all();
        assert_eq!(track_in_first(&cat, copy), Some(one), "back, the same track");
        std::fs::remove_dir_all(&d).ok();
    }

    /// A mount away for a moment leaves a copy's rows gone: a better file claiming the track in another folder must leave
    /// them, or that copy comes back with a fresh id and the track splits.
    #[test]
    fn a_claim_leaves_another_folders_gone_copy_alone() {
        let (a, b) = (music(), music());
        let cat = walked_and_read(vec![a.clone(), b.clone()]);
        identified(&cat);
        let rel = "A - B (2020)/01 One.mp3";
        let one = track_in_first(&cat, rel).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[((1, rel.to_string()), Some(one))])).unwrap();
        let better = "A - B (2020)/01 One.flac";
        std::fs::remove_file(a.join(rel)).unwrap();
        std::fs::write(a.join(better), b"better").unwrap();
        cat.file().write_blocking(|cat_tx| cat.hand_over(cat_tx, &a.join(better), &a.join(rel), one)).unwrap();
        let away = b.join("one.away");
        std::fs::rename(b.join(rel), &away).unwrap();
        cat.walk_all();
        assert_eq!(cat.file_of_any(cratarr_domain::ids::TrackId::from_raw(one)), Some((0, rel.to_string())), "both away: by folder and path");
        cat.db().execute("UPDATE files SET state = 1, duration_ms = 260000 WHERE state = 0", []).unwrap();
        assert_eq!(identified(&cat), (1, 0), "handed over: no new id");
        assert_eq!(track_in_first(&cat, better), Some(one));
        let rows = |folder: i64| -> i64 { cat.db().query_row("SELECT COUNT(*) FROM files WHERE track = ?1 AND folder = ?2", params![one, folder], |r| r.get(0)).unwrap() };
        assert_eq!((rows(0), rows(1)), (1, 1), "the replaced file let go; the other copy's row stayed");
        std::fs::rename(&away, b.join(rel)).unwrap();
        cat.walk_all();
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), rel), Some(one), "back, the same track");
        std::fs::remove_dir_all(&a).ok();
        std::fs::remove_dir_all(&b).ok();
    }

    /// The stable track ids (0101): a file's, by its library's root and its path there, and a playlist line's, as
    /// served; none for a file with no track, a library not in use, or a line in no folder.
    #[test]
    fn a_file_and_a_line_give_their_stable_track_id() {
        let (root, m, inc) = music_and_incoming();
        let cat = walked_and_read(vec![m.clone(), inc.clone()]);
        identified(&cat);
        let (one, other) = (track_in_first(&cat, "A/01.mp3").unwrap(), cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "X/New/01.flac").unwrap());
        let song = cratarr_rules::ids::song;
        assert_eq!(cat.track_by_path(&m.to_string_lossy(), "A/01.mp3"), Some(song(one)));
        assert_eq!(cat.track_by_path(&inc.to_string_lossy(), "X/New/01.flac"), Some(song(other)));
        assert_eq!(cat.track_by_path(&m.to_string_lossy(), "A/02.mp3"), None, "no such file");
        assert_eq!(cat.track_by_path(&root.join("elsewhere").to_string_lossy(), "A/01.mp3"), None, "no such library");
        assert_eq!(cat.track_of_line("A/01.mp3"), Some(song(one)));
        assert_eq!(cat.track_of_line("../lidarr-music/X/New/01.flac"), Some(song(other)));
        assert_eq!(cat.track_of_line("../elsewhere/01.flac"), None);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_tracks_line_is_its_row_copys() {
        let (root, cat) = one_track_twice();
        let (folders, files) = (cat.folders(), cat.files_of(cratarr_domain::ids::TrackId::from_raw(77)));
        let row = (1, "A/01.mp3".to_string());
        assert_eq!(row_line_of(&folders, &files, Some(&row)).as_deref(), Some("../own/A/01.mp3"));
        assert_eq!(row_line_of(&folders, &files, None).as_deref(), Some("A/01.mp3"), "no library to ask: the first by folder");
        assert_eq!(row_line_of(&folders, &files, Some(&(1, "Gone/01.mp3".to_string()))).as_deref(), Some("A/01.mp3"), "a row from before the file went");
        let own = cratarr_core::source::CRATARR;
        assert_eq!(cat.lines_of(own, &["tr-77".to_string()]).unwrap(), ["A/01.mp3".to_string()].into_iter().collect(), "one line a track, as the crates know it");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn an_unreadable_folder_keeps_its_rows() {
        let d = music();
        let cat = crate::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap();
        cat.walk_all();
        std::fs::rename(&d, d.with_extension("gone")).unwrap();
        let problems = cat.walk_all();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(cat.status().unwrap().files, 2, "an unmounted folder must not look emptied");
        std::fs::remove_dir_all(d.with_extension("gone")).ok();
    }

    /// SCENARIOS-S3.1: only the watcher builds the facts, so with none (no hook set) a read builds nothing: it answers that they are
    /// being prepared, and none is kept (OWN-1: the build on a read goes; a test or a tool builds through the top first).
    #[test]
    fn a_read_with_no_watcher_builds_no_facts() {
        let d = music();
        let cat = crate::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap();
        cat.walk_all();
        let read = cat.crate_facts_for_request();
        assert!(read.as_ref().is_err_and(|e| e.is::<crate::catalogue_ext::record_glue::FactsPreparing>()), "being prepared: {:?}", read.map(|f| f.len()));
        assert!(!cat.facts_ready(), "none built");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_playlists_rows_come_from_the_catalogue_in_order() {
        let d = music();
        let cat = crate::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap();
        cat.walk_all();
        let (one, two) = ("A - B (2020)/01 One.mp3".to_string(), "A - B (2020)/02 Two.flac".to_string());
        let db = cat.db();
        for (n, name, value) in [(0, "title", "One"), (1, "artist", "A"), (2, "artist", "Feat"), (3, "album", "B")] {
            db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, ?1, ?2, ?3, ?3, ?4)", params![one, n, name, value]).unwrap();
        }
        db.execute("UPDATE files SET duration_ms = 61500 WHERE rel = ?1", params![one]).unwrap();
        drop(db);
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "jellyfin", "lib", &[("t1".into(), 0, one.clone())], 100)).unwrap();
        let rows = cat.file_rows("jellyfin", cratarr_domain::ids::FolderKey::of_row(0), &[two.clone(), one.clone(), "gone.mp3".into()]).unwrap();
        assert_eq!(rows.len(), 3, "one row per line, in the playlist's order");
        assert_eq!(rows[0], crate::catalogue_ext::served::FileRow::default(), "a file without tags or a link has no facts");
        assert_eq!(
            rows[1],
            crate::catalogue_ext::served::FileRow {
                track_id: Some("t1".into()),
                title: Some("One".into()),
                artist: Some("A".into()),
                album: Some("B".into()),
                duration_ms: Some(61500),
                ..crate::catalogue_ext::served::FileRow::default()
            },
            "the first value of a tag that has several"
        );
        assert_eq!(rows[2], crate::catalogue_ext::served::FileRow::default());
        // Its tempo: the BPM tag, else the analysis' while the file is as analysed, rounded.
        let db = cat.db();
        db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, ?1, 0, 'bpm', 'bpm', '92,5')", params![two]).unwrap();
        db.execute(
            "INSERT INTO analysis (folder, rel, size, mtime, version, bpm, analysed_at) SELECT folder, rel, size, mtime, 1, 136.97, 0 FROM files WHERE rel = ?1",
            params![one],
        )
        .unwrap();
        drop(db);
        let rows = cat.file_rows("jellyfin", cratarr_domain::ids::FolderKey::of_row(0), &[two.clone(), one.clone()]).unwrap();
        assert_eq!((rows[0].bpm, rows[1].bpm), (Some(93), Some(137)));
        // A whole decode's length where the header said otherwise; an early-stopped decode gives nothing; old rows
        // (complete unknown) keep the header's length.
        let length = |complete: Option<bool>, secs: f64| {
            cat.db().execute("UPDATE analysis SET duration_secs = ?2, complete = ?3 WHERE rel = ?1", params![one, secs, complete]).unwrap();
            let r = cat.file_rows("jellyfin", cratarr_domain::ids::FolderKey::of_row(0), &[one.clone()]).unwrap().remove(0);
            (r.duration_ms, r.bpm)
        };
        assert_eq!(length(Some(true), 408.2), (Some(408_200), Some(137)));
        assert_eq!(length(Some(false), 7.2), (Some(61_500), None));
        assert_eq!(length(None, 7.2), (Some(61_500), Some(137)));
        cat.db().execute("UPDATE analysis SET mtime = mtime + 1 WHERE rel = ?1", params![one]).unwrap();
        assert_eq!(cat.file_rows("jellyfin", cratarr_domain::ids::FolderKey::of_row(0), &[one.clone()]).unwrap()[0].bpm, None, "a file changed since its analysis");
        std::fs::remove_dir_all(&d).ok();
    }

    /// S6, P4: a playlist row's year is its file's date as a fact reads it: a tagger's placeholder (the real library's 0001) is
    /// none, never the year 1; a year somebody wrote on purpose, an opera's 1870, stays.
    #[test]
    fn a_playlist_row_shows_no_year_for_a_placeholder_date() {
        let d = music();
        let cat = testing::open_with_folders(None, vec![d.clone()]).unwrap();
        cat.walk_all();
        let (one, two) = ("A - B (2020)/01 One.mp3".to_string(), "A - B (2020)/02 Two.flac".to_string());
        let db = cat.db();
        db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, ?1, 0, 'date', 'date', '0001-01-01')", params![one]).unwrap();
        db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, ?1, 0, 'originaldate', 'originaldate', '1870')", params![two]).unwrap();
        drop(db);
        let rows = cat.file_rows("jellyfin", cratarr_domain::ids::FolderKey::of_row(0), &[one, two]).unwrap();
        assert_eq!((rows[0].year, rows[1].year), (None, Some(1870)), "a placeholder is no year; 1870 is one");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn crates_see_a_folders_files_newest_first_and_map_server_ids_to_files() {
        let d = music();
        let cat = crate::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap();
        cat.walk_all();
        let (one, two) = ("A - B (2020)/01 One.mp3".to_string(), "A - B (2020)/02 Two.flac".to_string());
        // Two seen later than One.
        let db = cat.db();
        db.execute("INSERT INTO tracks (born) VALUES (100), (200)", []).unwrap();
        db.execute("UPDATE files SET track = (SELECT id FROM tracks WHERE born = 100) WHERE rel = ?1", params![one]).unwrap();
        db.execute("UPDATE files SET track = (SELECT id FROM tracks WHERE born = 200) WHERE rel = ?1", params![two]).unwrap();
        drop(db);
        assert_eq!(cat.files_newest_first().unwrap(), vec![(0, two.clone(), Some(200)), (0, one.clone(), Some(100))]);
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "jellyfin", "lib", &[("t1".into(), 0, one.clone())], 100)).unwrap();
        let found = cat.lines_of("jellyfin", &["t1".into(), "unknown".into()]).unwrap();
        assert_eq!(found, [one].into_iter().collect(), "unknown ids are left out");
        std::fs::remove_dir_all(&d).ok();
    }

    /// 0101 point 1 (the owner, 2026-11-04): a folder keeps its id for life. A folder added, wherever it is asked for in
    /// the list, takes a new id and moves no other; one taken out moves no other either; the ids and the tracks under
    /// them stay put, so what names a folder by its id (album ids, Subsonic's folders, the journal) never points
    /// elsewhere.
    #[test]
    fn a_folder_keeps_its_id_for_life_whatever_comes_and_goes() {
        let (a, b, c) = (music(), music(), music());
        let cat = walked_and_read(vec![a.clone(), b.clone()]);
        identified(&cat);
        let in_b = cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)/01 One.mp3").unwrap();
        let ids = |cat: &Catalogue| [&a, &b, &c].map(|p| cat.folders().id_of(p).map(cratarr_domain::ids::FolderKey::number));
        // Asked for first, the new one still comes after the others.
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![c.clone(), a.clone(), b.clone()])).unwrap();
        cat.walk_all();
        assert_eq!(ids(&cat), [Some(0), Some(1), Some(2)]);
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)/01 One.mp3"), Some(in_b), "b's tracks where they were");
        // The first taken out: no other moves up into its place.
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![b.clone(), c.clone()])).unwrap();
        assert_eq!(ids(&cat), [None, Some(1), Some(2)]);
        assert_eq!(cat.folders().first().map(|(id, _)| id.number()), Some(1), "lines start from the first in use");
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)/01 One.mp3"), Some(in_b));
        // And back: its own id again.
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone(), b.clone(), c.clone()])).unwrap();
        assert_eq!(ids(&cat), [Some(0), Some(1), Some(2)]);
        assert_eq!(cat.status().unwrap().files, 6);
        for d in [&a, &b, &c] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    #[test]
    fn changing_a_folder_drops_only_its_rows() {
        let (a, b) = (music(), music());
        let cat = crate::catalogue::testing::open_with_folders(None, vec![a.clone(), b.clone()]).unwrap();
        cat.walk_all();
        assert_eq!(cat.status().unwrap().files, 4);
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone()])).unwrap();
        assert_eq!(cat.status().unwrap().files, 2);
        std::fs::remove_dir_all(&a).ok();
        std::fs::remove_dir_all(&b).ok();
    }

    #[test]
    fn a_folder_that_moved_with_its_files_keeps_its_rows() {
        let a = music();
        let cat = crate::catalogue::testing::open_with_folders(None, vec![a.clone()]).unwrap();
        cat.walk_all();
        let moved = a.with_extension("moved");
        std::fs::rename(&a, &moved).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![moved.clone()])).unwrap();
        assert_eq!(cat.status().unwrap().files, 2, "same files under the new path: nothing to read again");
        let empty = moved.with_extension("empty");
        std::fs::create_dir_all(&empty).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![empty.clone()])).unwrap();
        assert_eq!(cat.status().unwrap().files, 0, "different files: the rows go");
        std::fs::remove_dir_all(&moved).ok();
        std::fs::remove_dir_all(&empty).ok();
    }

    /// A mount is changed first, so a start finds its library not there and parks it, and Settings names the new place afterwards:
    /// taken for a new folder, every file of it read as new and every id it held lost. A copy of a folder is another matter: the one
    /// parked still holds its files, so it stays what it is, to come back.
    #[test]
    fn a_folder_renamed_first_and_named_after_keeps_its_id_and_its_tracks() {
        let (a, b) = (music(), music());
        let cat = walked_and_read(vec![a.clone(), b.clone()]);
        identified(&cat);
        let one = cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)/01 One.mp3").unwrap();
        let renamed = b.with_extension("renamed");
        std::fs::rename(&b, &renamed).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone()])).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone(), renamed.clone()])).unwrap();
        assert_eq!(cat.folders().id_of(&renamed).map(cratarr_domain::ids::FolderKey::number), Some(1), "its own id");
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)/01 One.mp3"), Some(one), "and its rows");

        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone()])).unwrap();
        let copy = renamed.with_extension("copy");
        std::fs::create_dir_all(copy.join("A - B (2020)")).unwrap();
        for file in ["01 One.mp3", "02 Two.flac"] {
            std::fs::copy(renamed.join("A - B (2020)").join(file), copy.join("A - B (2020)").join(file)).unwrap();
        }
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone(), copy.clone()])).unwrap();
        assert_eq!(cat.folders().id_of(&copy).map(cratarr_domain::ids::FolderKey::number), Some(2), "a folder of its own");
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone(), copy.clone(), renamed.clone()])).unwrap();
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)/01 One.mp3"), Some(one), "the one parked comes back as itself");
        for d in [&a, &renamed, &copy] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// SCENARIOS-S4 S4.14's orphans (0.19, red first; 57 on production, their file rows gone with a folder forgotten before 10-15's
    /// parking): a track no file row holds is retired at the next pass, as one whose last file went is; its id never given again.
    /// Never one a row still holds: a file gone a while (within `GONE_KEEP_SECS`), or under a parked folder.
    #[test]
    fn a_track_no_file_row_holds_retires() {
        let cat = Catalogue::open(None).unwrap();
        cat.db()
            .execute_batch(&format!(
                "INSERT INTO tracks (id, born) VALUES (1, 0), (2, 0), (3, 0);
                 INSERT INTO files (folder, rel, size, mtime, state, track, gone_at) VALUES (0, 'gone.flac', 1, 1, 1, 2, {});
                 INSERT INTO files (folder, rel, size, mtime, state, track) VALUES (-1, 'parked.flac', 1, 1, 1, 3);",
                now()
            ))
            .unwrap();
        identified(&cat);
        let retired = |t: i64| cat.db().query_row("SELECT retired_at IS NOT NULL FROM tracks WHERE id = ?1", [t], |r| r.get::<_, bool>(0)).unwrap();
        assert!(retired(1), "no file row holds it: retired");
        assert!(!retired(2), "its file gone a moment ago: kept, a move may claim it");
        assert!(!retired(3), "its file under a parked folder: kept, the folder may come back");
        identified(&cat);
        assert!(retired(1) && !retired(2) && !retired(3), "a second pass the same");
    }

    /// A1: a place stands in for a file in these tables, so a new one left out of `FILE_TABLES` stays where its file left, as a
    /// waveform once did. `handovers` is the one that is not a file's: it is a promise about a place a file is on its way to, kept
    /// through what lies there now going, and taken along it would be gone before the file came. It goes by the folder's id, which
    /// is for life, so a parked folder finds it on its return, and it ends by itself within the day. `changed_files` (S4.14) is
    /// what changed, not a file's: a move marks the old place and the new one itself (its triggers), and a mark left where a file
    /// went builds that folder once more, as it should.
    #[test]
    fn every_table_by_folder_and_path_goes_with_its_file() {
        const OF_NO_FILE: [&str; 2] = ["handovers", "changed_files"];
        let cat = crate::catalogue::testing::open_with_folders(None, Vec::new()).unwrap();
        let tables: Vec<String> = {
            let db = cat.db();
            let mut st = db
                .prepare(
                    "SELECT m.name FROM sqlite_master m WHERE m.type = 'table'
                       AND EXISTS (SELECT 1 FROM pragma_table_info(m.name) WHERE name = 'folder')
                       AND EXISTS (SELECT 1 FROM pragma_table_info(m.name) WHERE name = 'rel') ORDER BY m.name",
                )
                .unwrap();
            st.query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
        };
        for table in &tables {
            assert!(FILE_TABLES.contains(&table.as_str()) || OF_NO_FILE.contains(&table.as_str()), "{table} goes by folder and path: add it to FILE_TABLES, or say why not");
        }
        let named: Vec<&str> = FILE_TABLES.iter().chain(&OF_NO_FILE).copied().collect();
        assert_eq!(named.len(), tables.len(), "a table named is a table there: {named:?} against {tables:?}");
    }

    /// A library's cover files are parked with it and go when it is forgotten, or they stay for good under an id nothing will hold.
    #[test]
    fn a_librarys_cover_files_go_where_it_goes() {
        let (a, b) = (music(), music());
        std::fs::write(b.join("A - B (2020)/cover.jpg"), b"a picture").unwrap();
        let cat = crate::catalogue::testing::open_with_folders(None, vec![a.clone(), b.clone()]).unwrap();
        cat.walk_all();
        let print = cat.cover_prints().unwrap();
        assert!(print.contains_key(&(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)".to_string())), "{print:?}");
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone()])).unwrap();
        assert!(!cat.cover_prints().unwrap().contains_key(&(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)".to_string())), "parked with its library");
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone(), b.clone()])).unwrap();
        assert_eq!(cat.cover_prints().unwrap(), print, "back with it");

        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone()])).unwrap();
        std::fs::remove_dir_all(&b).unwrap();
        std::fs::create_dir_all(b.join("Other")).unwrap();
        std::fs::write(b.join("Other/01 Other.mp3"), b"other files at its path").unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone(), b.clone()])).unwrap();
        assert_eq!(cat.folders().id_of(&b).map(cratarr_domain::ids::FolderKey::number), Some(2), "a new library");
        assert!(cat.cover_prints().unwrap().is_empty(), "nothing left of the one forgotten");
        for d in [&a, &b] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// SCENARIOS-LS LS02 (red first): Gone retires a track gone within its day at once, what it was kept and its gone row let go, its
    /// record with it; a track with a file stays as it is, and none named retires none.
    #[test]
    fn gone_tracks_retire_at_once_and_what_has_a_file_stays() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        identified(&cat);
        let rel = "A - B (2020)/01 One.mp3";
        let (one, two) = (track_in_first(&cat, rel).unwrap(), track_in_first(&cat, "A - B (2020)/02 Two.flac").unwrap());
        cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), rel, &[("title", "One"), ("artist", "A"), ("album", "B")]);
        std::fs::remove_file(d.join(rel)).unwrap();
        cat.walk_all();
        identified(&cat);
        assert!(!retired(&cat, one), "within its day: waiting");
        assert_eq!(cat.missing().unwrap().gone.iter().map(|t| t.track).collect::<Vec<_>>(), [one], "on the list");
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.retire_gone(cat_tx, &[])).unwrap(), 0, "none named, none retired");
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.retire_gone(cat_tx, &[one, two])).unwrap(), 1, "the gone one; the one with a file skipped");
        assert!(retired(&cat, one), "retired now, not after its day");
        assert!(!retired(&cat, two), "it has a file: as it was");
        assert_eq!(cat.remembered(one).unwrap().title.as_deref(), Some("One"), "what it was, kept");
        let rows_of = |t: i64| cat.db().query_row("SELECT count(*) FROM files WHERE track = ?1", [t], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!((rows_of(one), rows_of(two)), (0, 1), "its gone row let go; the other's file kept");
        let missing = cat.missing().unwrap();
        assert!(missing.gone.is_empty(), "off the gone list");
        assert_eq!(missing.retired.iter().map(|t| t.track).collect::<Vec<_>>(), [one], "remembered with what it holds");
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.retire_gone(cat_tx, &[one])).unwrap(), 0, "retired already: skipped");
        std::fs::remove_dir_all(&d).ok();
    }

    /// A3: a library out of use is forgotten by nobody's clock: however long it is parked, its rows wait, and it comes back as itself,
    /// the same ids on the same files, with nothing read again.
    #[test]
    fn a_library_parked_however_long_comes_back_as_itself() {
        let (a, b) = (music(), music());
        let cat = walked_and_read(vec![a.clone(), b.clone()]);
        identified(&cat);
        let one = cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)/01 One.mp3").unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone()])).unwrap();
        let parked: Vec<(String, String)> = {
            let db = cat.db();
            let mut st = db.prepare("SELECT key, value FROM meta WHERE key LIKE 'parked:%'").unwrap();
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap()
        };
        assert_eq!(parked.len(), 1, "since when it is parked is kept");
        let years_ago = now() - 10 * 365 * 24 * 3600;
        cat.db().execute("UPDATE meta SET value = ?2 WHERE key = ?1", params![parked[0].0, years_ago.to_string()]).unwrap();
        // Every start and every change of the libraries looks at it again.
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone()])).unwrap();
        let (rows, retired): (i64, i64) = cat.db().query_row("SELECT (SELECT count(*) FROM files WHERE folder < 0), (SELECT count(*) FROM tracks WHERE retired_at IS NOT NULL)", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((rows, retired), (2, 0), "its rows wait, and no track of it retires");
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone(), b.clone()])).unwrap();
        assert_eq!(cat.folders().id_of(&b).map(cratarr_domain::ids::FolderKey::number), Some(1), "its own id");
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)/01 One.mp3"), Some(one), "its own track");
        for d in [&a, &b] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// A2 at the door: a file with no tags to speak of, moved and renamed, keeps its track by its size, time and length. Walked in
    /// two passes, as a `mv` is seen: gone from one place, new at another, with what the disk says of it unchanged.
    #[test]
    fn a_file_moved_and_renamed_with_no_tags_keeps_its_track() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        identified(&cat);
        let one = track_in_first(&cat, "A - B (2020)/01 One.mp3").unwrap();
        std::fs::create_dir_all(d.join("Elsewhere")).unwrap();
        std::fs::rename(d.join("A - B (2020)/01 One.mp3"), d.join("Elsewhere/first take.mp3")).unwrap();
        cat.walk_all();
        read_as_audio(&cat);
        assert_eq!(identified(&cat), (1, 0), "recognised: no id given");
        assert_eq!(track_in_first(&cat, "Elsewhere/first take.mp3"), Some(one));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_folder_that_was_never_anything_but_empty_is_no_problem() {
        let d = std::env::temp_dir().join(format!("cratarr-cat-empty-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let cat = crate::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap();
        assert!(cat.walk_all().is_empty());
        std::fs::remove_dir_all(d).ok();
    }

    /// A folder of ten albums of ten tracks, `A00` first, read and given track ids.
    fn shelf() -> (PathBuf, Catalogue) {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let d = std::env::temp_dir().join(format!("cratarr-shelf-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for album in 0..10 {
            shelve(&d, album);
        }
        let cat = walked_and_read(vec![d.clone()]);
        identified(&cat);
        (d, cat)
    }

    fn shelve(at: &Path, album: usize) {
        std::fs::create_dir_all(at.join(format!("A{album:02}"))).unwrap();
        for track in 0..10 {
            std::fs::write(at.join(format!("A{album:02}/{track:02}.mp3")), b"not really an mp3").unwrap();
        }
    }

    fn elsewhere(d: &Path) -> PathBuf {
        let e = d.with_extension("elsewhere");
        let _ = std::fs::remove_dir_all(&e);
        std::fs::create_dir_all(&e).unwrap();
        std::fs::write(e.join("kept.mp3"), b"another folder").unwrap();
        e
    }

    #[test]
    fn the_album_that_sorts_first_gone_from_a_parked_folder_forgets_nothing_else() {
        let (d, cat) = shelf();
        let other = elsewhere(&d);
        let track = track_in_first(&cat, "A05/03.mp3").unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![other.clone()])).unwrap();
        std::fs::remove_dir_all(d.join("A00")).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![d.clone(), other.clone()])).unwrap();
        assert_eq!(cat.folders().id_of(&d).map(cratarr_domain::ids::FolderKey::number), Some(0), "its own id");
        assert_eq!(track_in_first(&cat, "A05/03.mp3"), Some(track), "the rest of its rows came back with it");
        for d in [d, other] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    #[test]
    fn a_parked_folder_with_most_of_its_files_gone_is_another_folder() {
        let (d, cat) = shelf();
        let other = elsewhere(&d);
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![other.clone()])).unwrap();
        for album in 0..7 {
            std::fs::remove_dir_all(d.join(format!("A{album:02}"))).unwrap();
        }
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![d.clone(), other.clone()])).unwrap();
        assert_ne!(cat.folders().id_of(&d).map(cratarr_domain::ids::FolderKey::number), Some(0));
        for d in [d, other] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    #[test]
    fn a_mount_moved_with_an_album_lost_keeps_the_rest_of_its_rows() {
        let (d, cat) = shelf();
        let track = track_in_first(&cat, "A05/03.mp3").unwrap();
        let moved = d.with_extension("moved");
        let _ = std::fs::remove_dir_all(&moved);
        std::fs::rename(&d, &moved).unwrap();
        std::fs::remove_dir_all(moved.join("A00")).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![moved.clone()])).unwrap();
        assert_eq!(track_in_first(&cat, "A05/03.mp3"), Some(track));
        std::fs::remove_dir_all(moved).ok();
    }

    /// Two libraries made by one template can hold the same album under the same names: what is first in the one is no
    /// proof that the other is the same library.
    #[test]
    fn a_folder_alike_in_its_first_albums_is_not_handed_another_folder_s_rows() {
        let (d, cat) = shelf();
        let alike = d.with_extension("alike");
        let _ = std::fs::remove_dir_all(&alike);
        shelve(&alike, 0);
        shelve(&alike, 1);
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![alike.clone()])).unwrap();
        assert_eq!(track_in_first(&cat, "A00/00.mp3"), None, "those rows stay parked");
        assert_ne!(cat.folders().id_of(&alike).map(cratarr_domain::ids::FolderKey::number), Some(0));
        for d in [d, alike] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    #[test]
    fn a_mount_not_up_when_its_library_is_switched_on_forgets_nothing() {
        let (d, cat) = shelf();
        let other = elsewhere(&d);
        let track = track_in_first(&cat, "A00/00.mp3").unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![other.clone()])).unwrap();
        // A folder there, as a mount point is, and nothing in it.
        let away = d.with_extension("away");
        let _ = std::fs::remove_dir_all(&away);
        std::fs::rename(&d, &away).unwrap();
        std::fs::create_dir_all(d.join(".cratarr-trash")).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![d.clone(), other.clone()])).unwrap();
        assert_eq!(cat.folders().id_of(&d).map(cratarr_domain::ids::FolderKey::number), Some(0));
        assert_eq!(track_in_first(&cat, "A00/00.mp3"), Some(track), "its rows are its own again");
        assert_eq!(cat.walk_all().len(), 1, "said so");
        assert_eq!(track_in_first(&cat, "A00/00.mp3"), Some(track), "and the walk keeps them");
        for d in [d, other, away] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    #[test]
    fn a_folder_out_of_use_is_parked_and_comes_back_with_its_track_ids() {
        let (a, b) = (music(), music());
        let cat = walked_and_read(vec![a.clone(), b.clone()]);
        identified(&cat);
        let one = cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)/01 One.mp3").unwrap();
        let own = cratarr_rules::ids::song(one);
        assert_eq!(cat.track_of_source("cratarr", &own), Some(cratarr_domain::ids::TrackId::from_raw(one)), "Cratarr's own ids need no links");
        assert_eq!(cat.track_of_source("cratarr", "al-x"), None);
        cat.set_meta("full-folders:jf", "as at the last full listing");
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone(), b.clone()])).unwrap();
        assert!(cat.meta("full-folders:jf").is_some(), "the same folders: nothing to list again");
        // Out of use (its source switched off): parked, not counted, not forgotten.
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone()])).unwrap();
        assert_eq!(cat.status().unwrap().files, 2, "only the folder in use counts");
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)/01 One.mp3"), None);
        assert_eq!(cat.track_of_source("cratarr", &own), None, "a parked track does not play");
        // Back, whatever its place in the list asked: under its own folder id, with the same track id, and the servers
        // list again.
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![b.clone(), a.clone()])).unwrap();
        assert_eq!(cat.folders().id_of(&b).map(cratarr_domain::ids::FolderKey::number), Some(1), "its own id for life");
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A - B (2020)/01 One.mp3"), Some(one), "the same id after the break");
        assert_eq!(cat.meta("full-folders:jf"), None, "links checked again after a break");
        assert_eq!(cat.status().unwrap().files, 4);
        // Parked, then other files at that path: forgotten, and back as a new folder with an id never given before.
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone()])).unwrap();
        std::fs::remove_dir_all(&b).unwrap();
        std::fs::create_dir_all(b.join("X")).unwrap();
        std::fs::write(b.join("X/other.mp3"), "x").unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![a.clone(), b.clone()])).unwrap();
        cat.walk_all();
        assert_eq!(cat.folders().id_of(&b).map(cratarr_domain::ids::FolderKey::number), Some(2), "its old id is never given again");
        assert_eq!(cat.track_of(cratarr_domain::ids::FolderKey::of_row(2), "A - B (2020)/01 One.mp3"), None, "those files are gone: their rows with them");
        assert_eq!(cat.status().unwrap().files, 3);
        std::fs::remove_dir_all(&a).ok();
        std::fs::remove_dir_all(&b).ok();
    }
}
