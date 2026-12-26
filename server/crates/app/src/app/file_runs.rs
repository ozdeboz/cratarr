//! One way to change the library's files (decision 0092), the same for every writer:
//!
//! - **A proposal** (`Proposal`): each file's fields before and after, where each new value comes from, by record. The
//!   page shows it as the review sheet (`PlanView`: per record its fields old → new, a field the same in every file once).
//! - **The gate:** a run starts only from an administrator's apply of the ticked records (the routes are theirs).
//! - **Applied one way:** one album at a time under one lock; each file read again first and set aside where it no
//!   longer holds what was planned ("changed since it was planned"); written through `retag::rewrite` (only what
//!   changes, the audio compared byte for byte); a failure set aside with its reason, the rest still written.
//! - **Recorded once:** one journal entry per run (`Journal::record_run`, kept as long as the trash keeps), in before its
//!   first file and kept up as it goes (`RunEntry`: a stop loses nothing, and what a stop cut off is held to what it wrote
//!   before anything writes again, `settle`), its Undo per run or per album, putting back only files that still hold what
//!   the run wrote.
//! - **Told once:** one status for every run (`Status`), and each record's state (`FilesState`), on the live channel.
//!
//! Its writers so far: types, years and Classical into the files (`file_facts`). Health's fixes, Renumber, the tempo,
//! the covers, the length fixes and single-track intake move here in that order (0092).
//!
//! The album actions (Keep, a move between libraries, Replace, Delete) are on the one list too (the owner, 2026-11-02:
//! a move "was hard to see … Health activity had no listing of this"): a Keep, a move and a Replace told as they go
//! (`Tracked`: moving, then adding while the library reads it), then from the journal, each with its own Undo (`m…`).
#[cfg(any(test, feature = "test-utils"))]
use std::path::{Path, PathBuf};
#[cfg(any(test, feature = "test-utils"))]
use std::sync::Arc;

#[cfg(any(test, feature = "test-utils"))]
use anyhow::{Result, bail};

#[cfg(any(test, feature = "test-utils"))]
use cratarr_file_changes::runs_host::RunsHost;
#[cfg(test)]
use cratarr_store::journal::{FileWrite, print};
#[cfg(any(test, feature = "test-utils"))]
use cratarr_store::journal::Journal;

/// Test helpers, for this module's tests and those moved up to the top (`app::incoming_tests_top`).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    // Shared with the tests of the crates above (test-utils): idle where no test calls it.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]
    use super::*;

    /// A run's host with Cratarr's own library not open, as a run's steps were called with none: now on the store's clock,
    /// its writers Incoming's own (`covers`, `length_fixes`). A step alone keeps no run, finds no file and asks no album
    /// action.
    pub struct Bare;

    impl RunsHost for Bare {
        fn journal(&self) -> &Arc<Journal> {
            unreachable!("a step alone keeps no run")
        }

        fn catalogue(&self) -> Arc<cratarr_store::catalogue::Catalogue> {
            unreachable!("a step alone finds no file")
        }

        fn trash_days(&self) -> u32 {
            unreachable!("a step alone keeps no run")
        }

        fn action_named(&self, _: &cratarr_store::journal::Event) -> (&'static str, String) {
            unreachable!("a step alone asks no album action")
        }

        fn undo_action<'a>(&'a self, _: &'a str, _: &'a cratarr_domain::serve::who::Acting) -> cratarr_file_changes::runs_host::Undoing<'a> {
            unreachable!("a step alone asks no album action")
        }

        fn now_secs(&self) -> i64 {
            cratarr_core::app::moment::now_secs()
        }

        fn own_catalogue(&self) -> Option<Arc<cratarr_store::catalogue::Catalogue>> {
            None
        }

        fn notices(&self) -> Option<Arc<dyn cratarr_core::serve::notices::Notices>> {
            None
        }

        fn data_dir(&self) -> Result<PathBuf> {
            bail!("Cratarr's own library is not open")
        }

        fn turns(&self) -> cratarr_base::turn::Turns {
            unreachable!("a step alone is handed its turn")
        }

        fn write_cover(&self, turn: &cratarr_base::turn::Turn, keep: &Path, ready: Box<dyn FnOnce() + '_>) -> Result<()> {
            cratarr_record_writes::app::covers::write_kept(turn, None, keep, ready)
        }

        fn undo_cover(&self, turn: &cratarr_base::turn::Turn, keep: &Path, dir: &Path) -> Result<()> {
            cratarr_record_writes::app::covers::undo_kept(turn, None, None, keep, dir)
        }

        fn write_length(&self, turn: &cratarr_base::turn::Turn, op: &str, path: &Path, ms: Option<i64>, ready: cratarr_file_changes::runs_host::CopyMade<'_>) -> Result<()> {
            cratarr_health::app::length_fixes::write(turn, op, path, ms, ready)
        }

        fn keep_picked(&self, _: &Path, _: (Option<i64>, Option<&str>), _: Box<dyn FnOnce(&str) + '_>) -> Result<()> {
            bail!("Cratarr's own library is not open")
        }

        fn undo_picked(&self, _: &Path, _: Option<&str>) -> Result<()> {
            bail!("Cratarr's own library is not open")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use cratarr_catalogue::tags::fixtures::*;
    use cratarr_file_changes::app::file_runs::apply_whole;
    use cratarr_file_changes::app::file_runs::testing::cut_albums;
    use cratarr_file_changes::app::file_runs::testing::entry;
    use cratarr_file_changes::app::file_runs::testing::proposal;
    use cratarr_file_changes::app::file_runs::reached;
    use cratarr_file_changes::app::file_runs::restore_whole;
    use cratarr_file_changes::app::file_runs::settle;

    /// An MP3 with no info frame, 50 silent frames: what a length's fix writes a new frame into.
    fn bare_mp3(path: &Path) -> Vec<u8> {
        let mut b = b"ID3\x04\x00\x00\x00\x00\x00\x00".to_vec();
        for _ in 0..50 {
            let mut frame = vec![0xFF, 0xFB, 0x90, 0x64];
            frame.resize(417, 0);
            b.extend_from_slice(&frame);
        }
        std::fs::write(path, &b).unwrap();
        b
    }

    fn whole(path: &Path, op: &str) -> FileWrite {
        let w = cratarr_store::journal::Whole { op: op.into(), ms: None, kept: None, planned: print(path).unwrap(), wrote: None };
        FileWrite { album: "al-1".into(), path: path.into(), track: None, before: Vec::new(), after: Vec::new(), from: Vec::new(), undone: false, whole: Some(w) }
    }

    fn names_in(d: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    /// A second name for the file sees what is done to its bytes, and a rename leaves it be: so these two hold the old
    /// file whole for as long as the new one is being made.
    #[test]
    fn a_length_fix_and_its_undo_never_write_into_the_library_s_own_file() {
        let d = dir("whole-beside");
        let (track, keep) = (d.join("track.mp3"), d.join("keep"));
        let before = bare_mp3(&track);
        let seen = d.join("seen");
        std::fs::hard_link(&track, &seen).unwrap();
        let mut f = whole(&track, "length");

        apply_whole(&cratarr_base::turn::Turn::for_tests(), &Bare, &mut f, &keep, 0, (None, None), |_| ()).unwrap();
        let after = std::fs::read(&track).unwrap();
        assert!(after.len() > before.len(), "its info frame went in");
        assert_eq!(std::fs::read(&seen).unwrap(), before, "the old file left whole, not written over");
        let w = f.whole.as_ref().unwrap();
        assert_eq!(std::fs::read(w.kept.as_ref().unwrap()).unwrap(), before);
        assert_eq!(w.wrote.as_deref(), Some(print(&track).unwrap().as_str()));

        std::fs::remove_file(&seen).unwrap();
        std::fs::hard_link(&track, &seen).unwrap();
        assert!(restore_whole(&cratarr_base::turn::Turn::for_tests(), &Bare, &track, w).unwrap());
        assert_eq!(std::fs::read(&track).unwrap(), before);
        assert_eq!(std::fs::read(&seen).unwrap(), after, "an Undo does not write over the file either");
        assert_eq!(names_in(&d), ["keep", "seen", "track.mp3"], "no copy left beside it");
        std::fs::remove_dir_all(&d).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_length_fix_and_its_undo_keep_the_file_s_rights() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("whole-rights");
        let track = d.join("track.mp3");
        bare_mp3(&track);
        std::fs::set_permissions(&track, std::fs::Permissions::from_mode(0o640)).unwrap();
        let mode = || std::fs::metadata(&track).unwrap().permissions().mode() & 0o7777;
        let mut f = whole(&track, "length");
        apply_whole(&cratarr_base::turn::Turn::for_tests(), &Bare, &mut f, &d.join("keep"), 0, (None, None), |_| ()).unwrap();
        assert_eq!(mode(), 0o640);
        assert!(restore_whole(&cratarr_base::turn::Turn::for_tests(), &Bare, &track, f.whole.as_ref().unwrap()).unwrap());
        assert_eq!(mode(), 0o640);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_length_fix_that_fails_leaves_the_file_as_it_was_and_nothing_beside_it() {
        let d = dir("whole-fails");
        let (track, keep) = (d.join("track.mp3"), d.join("keep"));
        std::fs::write(&track, b"no frames here at all").unwrap();
        let mut f = whole(&track, "length");
        apply_whole(&cratarr_base::turn::Turn::for_tests(), &Bare, &mut f, &keep, 0, (None, None), |_| panic!("nothing was made to tell of")).unwrap_err();
        assert_eq!(std::fs::read(&track).unwrap(), b"no frames here at all");
        assert_eq!(names_in(&d), ["keep", "track.mp3"]);
        assert!(names_in(&keep).is_empty(), "its copy kept for nothing goes");
        assert_eq!(f.whole.as_ref().unwrap().kept, None);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_whole_file_is_in_the_entry_before_it_changes_and_not_before_it_is_reached() {
        let d = dir("run-entry-whole");
        let track = d.join("track.mp3");
        let before = bare_mp3(&track);
        let mut f = whole(&track, "length");
        f.album = "a".into();
        let p = proposal(vec![f.clone()]);
        let (j, mut e) = entry(&p);
        let id = e.id.unwrap();
        assert!(j.file_run(id).unwrap().unwrap().0.files.is_empty(), "not reached: nothing of it to undo");
        apply_whole(&cratarr_base::turn::Turn::for_tests(), &Bare, &mut f, &d.join("keep"), 0, (None, None), |noted| {
            e.whole_file(noted);
            assert_eq!(std::fs::read(&track).unwrap(), before, "the entry first, the file after");
        })
        .unwrap();
        assert_eq!(j.file_run(id).unwrap().unwrap().0.files, [f], "saved at once, its kept copy and its print as written named");
        std::fs::remove_dir_all(&d).ok();
    }

    /// A stop inside an album of whole files, as a restart finds it: `album_done` never came, and only the journal is left.
    #[test]
    fn a_stop_inside_an_album_of_whole_files_loses_the_undo_of_none_it_wrote() {
        let d = dir("run-entry-whole-cut");
        let tracks: Vec<PathBuf> = ["one", "two", "three"].map(|n| d.join(format!("{n}.mp3"))).to_vec();
        let originals: Vec<Vec<u8>> = tracks.iter().map(|t| bare_mp3(t)).collect();
        let files: Vec<FileWrite> = tracks.iter().map(|t| FileWrite { album: "a".into(), ..whole(t, "length") }).collect();
        let (j, mut e) = entry(&proposal(files.clone()));
        let id = e.id.unwrap();
        for (n, mut f) in files.into_iter().take(2).enumerate() {
            apply_whole(&cratarr_base::turn::Turn::for_tests(), &Bare, &mut f, &d.join("keep"), n, (None, None), |noted| e.whole_file(noted)).unwrap();
        }

        let (run, ..) = j.file_run(id).unwrap().unwrap();
        assert_eq!(cut_albums(&run), ["a"], "its album not finished with");
        assert_eq!(run.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(), tracks[..2], "the two it wrote, and not the one it did not reach");
        assert!(run.files.iter().all(|f| reached(f).unwrap()), "its page says so");
        for f in &run.files {
            assert!(restore_whole(&cratarr_base::turn::Turn::for_tests(), &Bare, &f.path, f.whole.as_ref().unwrap()).unwrap());
        }
        assert_eq!(tracks.iter().map(|t| std::fs::read(t).unwrap()).collect::<Vec<_>>(), originals, "each as it was");
        std::fs::remove_dir_all(&d).ok();
    }

    /// A stop in the moment between the entry and the rename: it names a file that has not changed.
    #[test]
    fn a_whole_file_stopped_before_it_took_the_file_s_place_is_said_not_written_and_its_undo_passes_it() {
        let d = dir("run-entry-whole-ahead");
        let track = d.join("track.mp3");
        bare_mp3(&track);
        let mut f = whole(&track, "length");
        let w = f.whole.as_mut().unwrap();
        (w.kept, w.wrote) = (Some(d.join("kept")), Some("what it would have been".into()));
        assert!(!reached(&f).unwrap());
        assert!(!restore_whole(&cratarr_base::turn::Turn::for_tests(), &Bare, &track, f.whole.as_ref().unwrap()).unwrap(), "as planned: nothing to put back");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_run_of_whole_files_cut_off_keeps_what_changed_and_a_cover_however_far_it_got() {
        let d = dir("settle-whole");
        let (done, ahead) = (d.join("done.mp3"), d.join("ahead.mp3"));
        bare_mp3(&done);
        bare_mp3(&ahead);
        let mut changed = FileWrite { album: "a".into(), ..whole(&done, "length") };
        let f = FileWrite { album: "a".into(), ..whole(&ahead, "length") };
        let cover = FileWrite { album: "b".into(), ..whole(&done, "cover") };
        let (j, mut e) = entry(&proposal(vec![changed.clone(), f.clone(), cover.clone()]));
        apply_whole(&cratarr_base::turn::Turn::for_tests(), &Bare, &mut changed, &d.join("keep"), 0, (None, None), |noted| e.whole_file(noted)).unwrap();
        e.whole_file(&f);
        e.whole_file(&cover);
        let id = e.id.unwrap();
        j.run_ended(id);

        settle(&j).unwrap();
        let (run, ..) = j.file_run(id).unwrap().unwrap();
        assert_eq!(run.files, [changed, cover], "not the one still as planned");
        std::fs::remove_dir_all(&d).ok();
    }
}
