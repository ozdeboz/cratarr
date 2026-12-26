//! The playlists (decisions 0012, 0101): kept in the user data (`crate::userdata::playlists`), each one's `.m3u` copy
//! written out after every change into a folder of its own, never read back. Until 0.15 they were `.m3u` files in
//! Music's playlist folder; those are brought in once (`import`) and left where they are.

#[cfg(test)]
use cratarr_domain::ids::AccountId;
#[cfg(test)]
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};


#[cfg(test)]
use cratarr_store::journal::fingerprint;
use cratarr_store::userdata::UserData;
use cratarr_store::catalogue::Catalogue;
use cratarr_playlists::playlists::Hook;
use cratarr_playlists::playlists::Opening;
use cratarr_playlists::playlists::Store;
use cratarr_playlists::playlists::files_of;
use cratarr_playlists::playlists::text_of;
use cratarr_playlists::playlists::tracks_of;
use cratarr_playlists::app::playlists_data::PlaylistsData;

/// The first administrator's store over a Music folder as Cratarr opens it: its `.m3u` files brought in first (once). Ones
/// that could not be brought in are tried again at the next start: the store opens meanwhile, so the rest of Cratarr does.
pub fn music_opening(db: Arc<UserData>, cat: Arc<Catalogue>, out: Option<PathBuf>, hook: Hook) -> Opening {
    Arc::new(move |music: String| {
        let (db, cat, out, hook) = (db.clone(), cat.clone(), out.clone(), hook.clone());
        Box::pin(async move {
            let (d, c, m, o) = (db.clone(), cat.clone(), music.clone(), out.clone());
            let brought = cratarr_core::run::spawn_blocking(move || import(&d, &c, Path::new(&m), o.as_deref())).await;
            if let Err(e) = brought.map_err(anyhow::Error::from).and_then(|r| r) {
                tracing::error!("the playlists in {music} could not be brought in: {e:#}");
            }
            Store::open(db, cat, None, music, out, hook)
        })
    })
}

/// Tests: the playlists of `dir`'s `.m3u` files, entries relative to it, in a database of their own, their copies
/// written back out there.
#[cfg(any(test, feature = "test-utils"))]
pub fn new(dir: impl Into<PathBuf>) -> Store {
    let dir = dir.into();
    let db = Arc::new(UserData::open(None).expect("an in-memory database"));
    let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![dir.clone()]).expect("an in-memory catalogue"));
    import(&db, &cat, &dir, Some(&dir)).expect("the playlists brought in");
    Store::open(db, cat, None, dir.clone(), Some(dir), Hook::none_for_tests())
}

/// The playlists' `.m3u` files brought into the database (0.16, decision 0101), once: the first time the Music folder
/// is known, each line as the track it names. Each is then written out as its copy into `out`. The files stay where
/// they are, never read again. Blocking.
pub fn import(db: &UserData, cat: &Catalogue, music: &Path, out: Option<&Path>) -> Result<()> {
    // Not there yet (a share not mounted): brought in once it is, never as if it held none.
    if db.playlists_imported()? || !music.is_dir() {
        return Ok(());
    }
    let found = files_of(music)?;
    let lines: Vec<String> = found.iter().flat_map(|(_, _, lines, _)| lines.iter().cloned()).collect();
    let came = db.file().write_blocking(|ud_tx| db.import_playlists(ud_tx, &found, &tracks_of(cat, &lines)))?;
    tracing::info!("{came} playlist(s) brought into the database from {}", music.display());
    let Some(out) = out else { return Ok(()) };
    for owner in db.playlist_owners()? {
        let dir = if owner.as_str().is_empty() /* I2: '' = the first administrator: its copies at the top */ { out.to_path_buf() } else { out.join(owner.as_str()) };
        for (p, lines) in db.playlists(&owner)? {
            std::fs::create_dir_all(&dir).with_context(|| format!("making {}", dir.display()))?;
            std::fs::write(dir.join(format!("{}.m3u", p.name)), text_of(&lines)).with_context(|| format!("writing the copy of {}", p.name))?;
        }
    }
    Ok(())
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use cratarr_playlists::playlists::Store;

    pub struct Dir(pub PathBuf);

    impl Dir {
        pub fn new() -> Self {
            let p = std::env::temp_dir().join(format!("cratarr-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        pub fn write(&self, name: &str, content: impl AsRef<[u8]>) {
            std::fs::write(self.0.join(name), content).unwrap();
        }
        pub fn read(&self, name: &str) -> String {
            std::fs::read_to_string(self.0.join(name)).unwrap()
        }
        /// Create an (empty) library file such as `A/1.mp3`.
        pub fn touch(&self, rel: &str) {
            let p = self.0.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"").unwrap();
        }
        pub fn store(&self) -> Store {
            crate::playlists::new(&self.0)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    pub static N: AtomicUsize = AtomicUsize::new(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::testing::Dir;
    use cratarr_playlists::playlists::Hook;
    use cratarr_domain::ids::PlaylistId;
    use cratarr_domain::playlists::Lines;
    use cratarr_playlists::playlists::PlaylistView;
    use cratarr_playlists::playlists::Repair;
    use cratarr_playlists::playlists::Store;
    use cratarr_core::playlists::StoreError;
    use cratarr_playlists::playlists::Toggled;
    use cratarr_playlists::playlists::line_exists;
    use cratarr_playlists::playlists::music_playlists;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueMoves, CatalogueTracks, CatalogueLines};
    use cratarr_playlists::app::playlists_data::PlaylistsData;

    #[tokio::test]
    async fn view_lists_visible_m3u_files_sorted_with_membership() {
        let d = Dir::new();
        d.touch("A/1.mp3");
        d.touch("B/2.mp3");
        d.write("chill.m3u", "A/1.mp3\nB/2.mp3\n");
        d.write("Analogic.m3u", "B/2.mp3\n");
        d.write("notes.txt", "A/1.mp3\n");
        d.write(".hidden.m3u", "A/1.mp3\n");
        d.write("Love.bak.m3u", "A/1.mp3\n");
        std::fs::create_dir(d.0.join("Some Album (2020)")).unwrap();
        let s = d.store();
        let v = s.view(Some("A/1.mp3")).await.unwrap();
        // Each by its own id (decision 0101), name-sorted.
        assert_eq!(
            v,
            vec![
                PlaylistView { id: s.key("Analogic").as_str().to_string(), name: "Analogic".into(), member: false, count: 1, dead: 0, links: Vec::new(), spoken: Vec::new(), owner: AccountId::from_raw(String::new()) /* I2: store next */, shared: false, mine: true },
                PlaylistView { id: s.key("chill").as_str().to_string(), name: "chill".into(), member: true, count: 2, dead: 0, links: Vec::new(), spoken: Vec::new(), owner: AccountId::from_raw(String::new()) /* I2: store next */, shared: false, mine: true },
            ]
        );
        assert!(v.iter().all(|p| cratarr_domain::userdata::playlists::is_id(&p.id)));
    }

    #[tokio::test]
    async fn entries_without_a_file_are_dead_and_not_counted() {
        let d = Dir::new();
        d.touch("A/1.mp3");
        d.write("a.m3u", "A/1.mp3\nGone/2.mp3\nA/3.flac\n");
        let v = d.store().view(None).await.unwrap();
        assert_eq!((v[0].count, v[0].dead), (1, 2));
    }

    #[tokio::test]
    async fn absolute_and_parent_paths_never_resolve() {
        let d = Dir::new();
        d.touch("A/1.mp3");
        d.write("a.m3u", "../A/1.mp3\n/etc/hostname\nA/../A/1.mp3\nA/1.mp3\n");
        let v = d.store().view(None).await.unwrap();
        assert_eq!((v[0].count, v[0].dead), (1, 3));
    }

    #[tokio::test]
    async fn the_background_check_notices_files_appearing() {
        let d = Dir::new();
        d.write("a.m3u", "A/1.mp3\nB/2.mp3\n");
        let s = d.store();
        assert_eq!(s.view(None).await.unwrap()[0].dead, 2);
        d.touch("A/1.mp3");
        assert_eq!(s.view(None).await.unwrap()[0].dead, 2, "cached until the next background check");
        s.refresh_dead().await;
        let v = s.view(None).await.unwrap();
        assert_eq!((v[0].count, v[0].dead), (1, 1));
    }

    #[tokio::test]
    async fn adding_a_track_recounts_dead_entries() {
        let d = Dir::new();
        d.touch("B/2.mp3");
        d.write("a.m3u", "Gone/1.mp3\n");
        let s = d.store();
        assert_eq!((s.view(None).await.unwrap()[0].count, s.view(None).await.unwrap()[0].dead), (0, 1));
        s.toggle("a", "B/2.mp3").await.unwrap();
        let v = s.view(None).await.unwrap();
        assert_eq!((v[0].count, v[0].dead), (1, 1));
    }

    #[tokio::test]
    async fn no_track_highlights_nothing() {
        let d = Dir::new();
        d.write("a.m3u", "A/1.mp3\n");
        assert!(d.store().view(None).await.unwrap().iter().all(|p| !p.member));
    }

    /// `Dir::store`, its files read as tracks: each line holds the track its file is (TK4: membership is by track).
    fn tracked(d: &Dir, files: &[&str]) -> (Store, Arc<Catalogue>) {
        for f in files {
            d.touch(f);
        }
        let db = Arc::new(UserData::open(None).unwrap());
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.0.clone()]).unwrap());
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        import(&db, &cat, &d.0, Some(&d.0)).unwrap();
        (Store::open(db, cat.clone(), None, d.0.clone(), Some(d.0.clone()), Hook::none_for_tests()), cat)
    }

    #[tokio::test]
    async fn asking_for_the_same_membership_twice_changes_nothing_the_second_time() {
        let d = Dir::new();
        d.write("a.m3u", "A/1.mp3
");
        let (s, cat) = tracked(&d, &["A/1.mp3", "B/2.mp3"]);
        let two = cat.track_of_line("B/2.mp3").expect("its track");
        assert!(s.set_member("a", "B/2.mp3", true).await.unwrap().is_some());
        assert!(s.set_member("a", "B/2.mp3", true).await.unwrap().is_none(), "a retry adds nothing");
        assert_eq!(d.read("a.m3u"), "A/1.mp3
B/2.mp3
");
        assert_eq!(s.tracks("a").await.unwrap()[1].as_deref(), Some(two.as_str()), "held by its track");
        assert!(s.set_member("a", "B/2.mp3", false).await.unwrap().is_some());
        assert!(s.set_member("a", "B/2.mp3", false).await.unwrap().is_none());
        assert_eq!(d.read("a.m3u"), "A/1.mp3
");
        assert!(!s.tracks("a").await.unwrap().contains(&Some(two)));
    }

    #[tokio::test]
    async fn the_files_of_0_15_are_brought_in_once_and_left_where_they_are() {
        let d = Dir::new();
        d.touch("A/1.mp3");
        std::fs::create_dir_all(d.0.join(".playlists/ann")).unwrap();
        d.write(".playlists/Chill.m3u", "#EXTM3U\n../A/1.mp3\n../gone/2.mp3\n");
        d.write(".playlists/Chill.bak.m3u", "../A/1.mp3\n");
        d.write(".playlists/ann/Evening.m3u", "../../A/1.mp3\n");
        d.write("Chill.m3u", "A/1.mp3\n");
        let (db, out) = (Arc::new(UserData::open(None).unwrap()), d.0.join("copies"));
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.0.clone()]).unwrap());
        import(&db, &cat, &d.0, Some(&out)).unwrap();
        let s = Store::open(db.clone(), cat.clone(), None, &d.0, Some(out.clone()), Hook::none_for_tests());
        let v = s.view(Some("A/1.mp3")).await.unwrap();
        assert_eq!(v.iter().map(|p| (p.name.as_str(), p.member, p.count, p.dead)).collect::<Vec<_>>(), [("Chill", true, 1, 1)]);
        assert_eq!(s.entries("Chill").await.unwrap(), ["A/1.mp3", "gone/2.mp3"], "Music-relative, as before");
        let ann = Store::open(db.clone(), cat.clone(), Some(&AccountId::from_raw("ann")), &d.0, Some(out.clone()), Hook::none_for_tests());
        assert_eq!(ann.entries("Evening").await.unwrap(), ["A/1.mp3"], "another account's, from its folder");
        // Written out as copies; the files stay as they were and are never read again.
        assert_eq!(std::fs::read_to_string(out.join("Chill.m3u")).unwrap(), "A/1.mp3\ngone/2.mp3\n");
        assert_eq!(std::fs::read_to_string(out.join("ann/Evening.m3u")).unwrap(), "A/1.mp3\n");
        s.set_member("Chill", "B/3.mp3", true).await.unwrap();
        assert_eq!(std::fs::read_to_string(out.join("Chill.m3u")).unwrap(), "A/1.mp3\ngone/2.mp3\nB/3.mp3\n");
        assert_eq!(d.read(".playlists/Chill.m3u"), "#EXTM3U\n../A/1.mp3\n../gone/2.mp3\n");
        d.write(".playlists/Chill.m3u", "../B/9.mp3\n");
        import(&db, &cat, &d.0, Some(&out)).unwrap();
        let again = Store::open(db, cat, None, &d.0, Some(out), Hook::none_for_tests());
        assert_eq!(again.entries("Chill").await.unwrap(), ["A/1.mp3", "gone/2.mp3", "B/3.mp3"], "brought in once");
        assert_eq!(music_playlists(&d.0).unwrap(), ["Chill"], "Music's own copies, by name");
    }

    #[tokio::test]
    async fn an_entry_written_before_the_catalogue_read_its_file_gets_its_track_in_the_minute_pass() {
        let d = Dir::new();
        d.touch("A/1.mp3");
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.0.clone()]).unwrap());
        let db = Arc::new(UserData::open(None).unwrap());
        let s = Store::open(db.clone(), cat.clone(), None, &d.0, None, Hook::none_for_tests());
        s.create("Mix").await.unwrap();
        s.set_member("Mix", "A/1.mp3", true).await.unwrap();
        assert!(db.tracked_entries(&AccountId::from_raw("")).unwrap().is_empty(), "the catalogue has not read its file yet");
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        s.refresh_dead().await;
        let track = cat.track_of_line("A/1.mp3").expect("the record's track");
        assert_eq!(db.tracked_entries(&AccountId::from_raw("")).unwrap().into_iter().map(|(_, _, l, t)| (l, t)).collect::<Vec<_>>(), [("A/1.mp3".to_string(), track)]);
        assert_eq!(s.entries("Mix").await.unwrap(), ["A/1.mp3"], "its line as it was");
    }

    #[tokio::test]
    async fn each_entry_is_the_track_its_line_names_and_stays_it_when_its_file_goes() {
        let d = Dir::new();
        d.touch("A/1.mp3");
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.0.clone()]).unwrap());
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let track = cat.track_of_line("A/1.mp3").expect("the record's track");
        let db = Arc::new(UserData::open(None).unwrap());
        let s = Store::open(db.clone(), cat, None, &d.0, None, Hook::none_for_tests());
        s.create("Mix").await.unwrap();
        s.set_member("Mix", "A/1.mp3", true).await.unwrap();
        s.set_member("Mix", "Gone/2.mp3", true).await.unwrap();
        let tracked = |db: &UserData| db.tracked_entries(&AccountId::from_raw("")).unwrap().into_iter().map(|(_, _, l, t)| (l, t)).collect::<Vec<_>>();
        assert_eq!(tracked(&db), [("A/1.mp3".to_string(), track.clone())], "a line no file is at is no track's");
        // Its file gone: the entry stays that track's, missing (decision 0101 point 11).
        std::fs::remove_file(d.0.join("A/1.mp3")).unwrap();
        s.set_member("Mix", "C/3.mp3", true).await.unwrap();
        s.refresh_dead().await;
        assert_eq!(tracked(&db), [("A/1.mp3".to_string(), track)]);
        assert_eq!(s.view(None).await.unwrap()[0].dead, 3);
    }

    /// A line in another library plays as any other: read as dead, a list of five that all played said one track and four dead.
    #[tokio::test]
    async fn only_a_line_with_no_file_is_dead() {
        let d = Dir::new();
        d.touch("Music/A/1.mp3");
        d.touch("own/A/2.mp3");
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.0.join("Music"), d.0.join("own")]).unwrap());
        let s = Store::open(Arc::new(UserData::open(None).unwrap()), cat, None, d.0.join("Music"), None, Hook::none_for_tests());
        s.create("Mix").await.unwrap();
        for line in ["A/1.mp3", "../own/A/2.mp3", "../own/A/gone.mp3"] {
            s.set_member("Mix", line, true).await.unwrap();
        }
        let listed = s.view(None).await.unwrap().remove(0);
        assert_eq!((listed.count, listed.dead), (2, 1), "when it is written");
        s.refresh_dead().await;
        let listed = s.view(None).await.unwrap().remove(0);
        assert_eq!((listed.count, listed.dead), (2, 1), "and at the minute's pass");
    }

    #[tokio::test]
    async fn deleting_a_copy_leaves_its_lines_playing() {
        let d = Dir::new();
        d.touch("Music/A/1.mp3");
        d.touch("own/A/1.mp3");
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.0.join("Music"), d.0.join("own")]).unwrap());
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let track = cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/1.mp3").unwrap();
        cat.give_track_for_tests(cratarr_domain::ids::FolderKey::of_row(1), "A/1.mp3", track);
        let s = Store::open(Arc::new(UserData::open(None).unwrap()), cat.clone(), None, d.0.join("Music"), None, Hook::none_for_tests());
        s.create("Mix").await.unwrap();
        s.set_member("Mix", "../own/A/1.mp3", true).await.unwrap();
        s.refresh_dead().await;
        assert_eq!(s.entries("Mix").await.unwrap(), ["../own/A/1.mp3"], "a line on a copy that is there stays on it");
        assert_eq!(s.led_entries("Mix").await.unwrap(), ["../own/A/1.mp3"]);
        // That copy goes. Its line reads the other at once, and plays: nothing waits for the minute's pass.
        std::fs::remove_file(d.0.join("own/A/1.mp3")).unwrap();
        cat.walk_all();
        let led = s.led_entries("Mix").await.unwrap();
        assert_eq!(led, ["A/1.mp3"]);
        let song = cratarr_rules::ids::song(track);
        assert_eq!(cat.line_track_ids(cratarr_core::source::CRATARR, &led).unwrap(), [Some(song)]);
        assert!(line_exists(&cat, &led[0]), "not missing");
        assert_eq!(s.entries("Mix").await.unwrap(), ["../own/A/1.mp3"], "reading writes nothing");
        s.refresh_dead().await;
        assert_eq!(s.entries("Mix").await.unwrap(), ["A/1.mp3"], "the pass writes where it read");
    }

    /// A copy that left its record (Q8) took tracks of its own, so a line on its file no longer holds the entry's track: an
    /// entry is its track, and it goes to the copy that stayed.
    #[tokio::test]
    async fn an_entry_on_a_copy_that_left_its_record_goes_to_its_track() {
        let d = Dir::new();
        d.touch("Music/A/1.mp3");
        d.touch("own/A/1.mp3");
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.0.join("Music"), d.0.join("own")]).unwrap());
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let (track, own) = (cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/1.mp3").unwrap(), cat.track_of(cratarr_domain::ids::FolderKey::of_row(1), "A/1.mp3").unwrap());
        cat.give_track_for_tests(cratarr_domain::ids::FolderKey::of_row(1), "A/1.mp3", track);
        let s = Store::open(Arc::new(UserData::open(None).unwrap()), cat.clone(), None, d.0.join("Music"), None, Hook::none_for_tests());
        s.create("Mix").await.unwrap();
        s.set_member("Mix", "../own/A/1.mp3", true).await.unwrap();
        s.refresh_dead().await;
        assert_eq!(s.entries("Mix").await.unwrap(), ["../own/A/1.mp3"], "a line on a copy holding its track stays on it");
        cat.give_track_for_tests(cratarr_domain::ids::FolderKey::of_row(1), "A/1.mp3", own);
        assert_eq!(s.led_entries("Mix").await.unwrap(), ["A/1.mp3"]);
        s.refresh_dead().await;
        assert_eq!(s.entries("Mix").await.unwrap(), ["A/1.mp3"]);
    }

    /// A Replace whose new file lies at another path (an MP3's place taken by a FLAC): the rows move with the file and keep its
    /// track (`move_files`), and the line on the old path reads the new one at once, beside the line as kept, in one reading for
    /// every client (`lines`). A Subsonic app read the kept lines alone, and was shown none of them until the minute's pass.
    #[tokio::test]
    async fn a_line_whose_file_moved_reads_where_its_track_is_beside_the_line_kept() {
        let d = Dir::new();
        d.touch("Music/A/1.mp3");
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.0.join("Music")]).unwrap());
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let track = cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/1.mp3").unwrap();
        let s = Store::open(Arc::new(UserData::open(None).unwrap()), cat.clone(), None, d.0.join("Music"), None, Hook::none_for_tests());
        s.create("Mix").await.unwrap();
        s.set_member("Mix", "A/1.mp3", true).await.unwrap();
        s.refresh_dead().await;
        std::fs::rename(d.0.join("Music/A/1.mp3"), d.0.join("Music/A/1.flac")).unwrap();
        cat.file().write_blocking(|cat_tx| cat.rekey(cat_tx, 0, "A/1.mp3", 0, "A/1.flac", None)).unwrap();
        let lines = s.lines("Mix").await.unwrap();
        assert_eq!(lines, Lines { kept: vec!["A/1.mp3".to_string()], now: vec!["A/1.flac".to_string()] }, "the line as kept, and where it plays now");
        assert_eq!(cat.line_track_ids(cratarr_core::source::CRATARR, &lines.now).unwrap(), [Some(cratarr_rules::ids::song(track))], "its track");
        assert_eq!(s.led_entries("Mix").await.unwrap(), lines.now, "one reading for every client");
    }

    /// TK4 (T-DC1b-2, T-DC1b-39): membership is by track, whatever copy a line names. Night Ferry's track 3 has a copy in MUSIC and
    /// one in MORE; Drive holds it by its MORE line, track 5 twice, an unresolved line and a missing line (its file gone, its track
    /// remembered); Late none of them. Red first: `member`, `set_member`, `toggle` and `remove_repeats` compare lines.
    #[tokio::test]
    async fn membership_is_by_track_whatever_copy_the_line_names() {
        let d = Dir::new();
        let (three, five, gone) = ("Glass Harbour/Night Ferry/03.flac", "Glass Harbour/Night Ferry/05.flac", "C/9.mp3");
        for f in [format!("Music/{three}"), format!("more/{three}"), format!("Music/{five}"), format!("Music/{gone}")] {
            d.touch(&f);
        }
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.0.join("Music"), d.0.join("more")]).unwrap());
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        // One track, two copies (the take's record copies).
        cat.give_track_for_tests(cratarr_domain::ids::FolderKey::of_row(1), three, cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), three).unwrap());
        let s = Store::open(Arc::new(UserData::open(None).unwrap()), cat.clone(), None, d.0.join("Music"), None, Hook::none_for_tests());
        let (music, more) = (three.to_string(), format!("../more/{three}"));
        let lines = |v: &[&str]| v.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        s.create("Drive").await.unwrap();
        s.create("Late").await.unwrap();
        let drive = lines(&[&more, five, five, "X/never.mp3", gone]);
        assert!(s.set_entries_if("Drive", &[], &drive).await.unwrap());
        std::fs::remove_file(d.0.join("Music").join(gone)).unwrap();
        cat.walk_all();
        // (a) Drive holds track 3 through its MORE line, asked by the MUSIC line; Late doesn't.
        let ticked = |v: Vec<PlaylistView>| v.into_iter().map(|p| (p.name, p.member)).collect::<Vec<_>>();
        assert_eq!(ticked(s.view(Some(&music)).await.unwrap()), [("Drive".to_string(), true), ("Late".to_string(), false)], "(a)");
        // (b) a member already: nothing added; Late gets the line asked, at its end.
        assert!(s.set_member("Drive", &music, true).await.unwrap().is_none(), "(b) no second line for a track it holds");
        assert_eq!(s.entries("Drive").await.unwrap(), drive);
        assert!(s.set_member("Late", &music, true).await.unwrap().is_some());
        assert_eq!(s.entries("Late").await.unwrap(), [music.clone()], "(b)");
        // (c) unticked by the MUSIC line: the MORE line goes, nothing else.
        assert!(s.set_member("Drive", &music, false).await.unwrap().is_some(), "(c)");
        assert_eq!(s.entries("Drive").await.unwrap(), lines(&[five, five, "X/never.mp3", gone]), "(c) the line another copy names goes");
        // (d) both of track 5's lines go in one write; the unresolved and the missing lines stay.
        assert!(s.set_member("Drive", five, false).await.unwrap().is_some());
        assert_eq!(s.entries("Drive").await.unwrap(), lines(&["X/never.mp3", gone]), "(d)");
        // (e) the player's toggle by track: Late holds track 3 by its MUSIC line; toggled by the MORE line, it goes.
        assert_eq!(s.toggle("Late", &more).await.unwrap(), Toggled { added: false }, "(e)");
        assert!(s.entries("Late").await.unwrap().is_empty());
        assert_eq!(s.toggle("Late", &more).await.unwrap(), Toggled { added: true });
        // Remove repeats by track: two lines of one track through two copies are repeats, the first stays; lines with no track by line.
        assert!(s.set_entries_if("Late", &[more.clone()], &lines(&[&more, &music, "X/never.mp3", "X/never.mp3"])).await.unwrap());
        s.remove_repeats("Late", &HashSet::new()).await.unwrap();
        assert_eq!(s.entries("Late").await.unwrap(), lines(&[&more, "X/never.mp3"]), "repeats by track");
    }

    #[tokio::test]
    async fn a_music_folder_not_there_yet_brings_nothing_in_until_it_is() {
        let d = Dir::new();
        let db = Arc::new(UserData::open(None).unwrap());
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.0.clone()]).unwrap());
        import(&db, &cat, &d.0.join("not mounted"), None).unwrap();
        assert!(!db.playlists_imported().unwrap(), "never as if it held none");
        d.write("Chill.m3u", "A/1.mp3\n");
        import(&db, &cat, &d.0, None).unwrap();
        let s = Store::open(db.clone(), cat, None, &d.0, None, Hook::none_for_tests());
        assert_eq!(s.entries("Chill").await.unwrap(), ["A/1.mp3"]);
    }

    #[tokio::test]
    async fn toggle_adds_then_removes_and_the_view_follows() {
        let d = Dir::new();
        d.write("a.m3u", "A/1.mp3\n");
        let (s, cat) = tracked(&d, &["A/1.mp3", "B/2.mp3"]);
        let two = cat.track_of_line("B/2.mp3").expect("its track");
        assert_eq!(s.toggle("a", "B/2.mp3").await.unwrap(), Toggled { added: true });
        assert_eq!(d.read("a.m3u"), "A/1.mp3\nB/2.mp3\n");
        assert!(s.tracks("a").await.unwrap().contains(&Some(two.clone())), "held by its track");
        assert!(s.view(Some("B/2.mp3")).await.unwrap()[0].member);
        assert_eq!(s.toggle("a", "B/2.mp3").await.unwrap(), Toggled { added: false });
        assert_eq!(d.read("a.m3u"), "A/1.mp3\n");
        assert!(!s.tracks("a").await.unwrap().contains(&Some(two)));
        assert!(!s.view(Some("B/2.mp3")).await.unwrap()[0].member);
    }

    #[tokio::test]
    async fn the_count_follows_edits_and_ignores_comments_and_blanks() {
        let d = Dir::new();
        for f in ["A/1.mp3", "B/2.mp3", "C/3.mp3"] {
            d.touch(f);
        }
        d.write("a.m3u", "#EXTM3U\n\nA/1.mp3\nA/1.mp3\n# note\nB/2.mp3\n");
        let s = d.store();
        assert_eq!(s.view(None).await.unwrap()[0].count, 3, "duplicate lines count, comments and blanks do not");
        s.toggle("a", "C/3.mp3").await.unwrap();
        assert_eq!(s.view(None).await.unwrap()[0].count, 4, "a write keeps both copies of A");
        s.toggle("a", "A/1.mp3").await.unwrap();
        assert_eq!(s.view(None).await.unwrap()[0].count, 2, "taking A out takes every copy");
    }

    #[tokio::test]
    async fn no_temporary_file_is_left_behind() {
        let d = Dir::new();
        d.write("a.m3u", "A/1.mp3\n");
        d.store().toggle("a", "B/2.mp3").await.unwrap();
        let names: Vec<String> = std::fs::read_dir(&d.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert!(names.iter().all(|n| !n.contains("cratarr-tmp")), "{names:?}");
    }

    #[tokio::test]
    async fn bad_or_unknown_ids_are_refused() {
        let d = Dir::new();
        d.write("a.m3u", "A/1.mp3\n");
        let s = d.store();
        for id in ["", "../a", "a/b", ".hidden", "nope", "a\\b"] {
            assert!(matches!(s.toggle(id, "X/1.mp3").await, Err(StoreError::Unknown)), "id {id:?}");
        }
        assert_eq!(d.read("a.m3u"), "A/1.mp3\n");
    }

    #[tokio::test]
    async fn a_copy_edited_elsewhere_is_never_read_back() {
        let d = Dir::new();
        d.write("a.m3u", "A/1.mp3\n");
        let s = d.store();
        d.write("a.m3u", "A/1.mp3\nB/2.mp3\n");
        assert!(!s.view(Some("B/2.mp3")).await.unwrap()[0].member);
        s.toggle("a", "C/3.mp3").await.unwrap();
        assert_eq!(d.read("a.m3u"), "A/1.mp3\nC/3.mp3\n", "the playlist as kept, written out again");
    }

    #[tokio::test]
    async fn the_same_name_with_another_extension_is_a_safe_repair() {
        let d = Dir::new();
        d.touch("Alb (2020)/01 A - One.flac");
        d.touch("Alb (2020)/02 A - Two.mp3");
        d.write("p.m3u", "Alb (2020)/01 A - One.mp3\nAlb (2020)/02 A - Two.mp3\n");
        let r = d.store().repairs().await.unwrap();
        assert_eq!(
            r.safe,
            vec![Repair { playlist: "p".into(), from: "Alb (2020)/01 A - One.mp3".into(), to: "Alb (2020)/01 A - One.flac".into() }]
        );
        assert!(r.review.is_empty());
    }

    #[tokio::test]
    async fn a_similar_title_on_the_same_track_number_needs_review() {
        let d = Dir::new();
        d.touch("Alb (2020)/01 A - Orizzonti bagnati dell’Adriatico.mp3");
        d.write("p.m3u", "Alb (2020)/01 A - Orizzonti Bagnati DellâAdriatico.mp3\n");
        let r = d.store().repairs().await.unwrap();
        assert!(r.safe.is_empty());
        assert_eq!(r.review.len(), 1);
        assert_eq!(r.review[0].to, "Alb (2020)/01 A - Orizzonti bagnati dell’Adriatico.mp3");
    }

    #[tokio::test]
    async fn dissimilar_ambiguous_and_absent_files_get_no_offer() {
        let d = Dir::new();
        d.touch("Alb (2020)/05 A - Strotha Tynhe.mp3"); // same number, unrelated title
        d.touch("Two (2020)/01 A - Same.flac"); // two candidates for one stem: ambiguous
        d.touch("Two (2020)/01 A - Same.m4a");
        d.write("p.m3u", "Alb (2020)/05 A - Meltphace 6.mp3\nTwo (2020)/01 A - Same.mp3\nNone (2020)/01 A - Gone.mp3\n");
        let r = d.store().repairs().await.unwrap();
        assert!(r.safe.is_empty() && r.review.is_empty(), "{r:?}");
    }

    #[tokio::test]
    async fn applying_a_repair_rewrites_only_that_line() {
        let d = Dir::new();
        d.touch("Alb (2020)/01 A - One.flac");
        d.touch("Alb (2020)/02 A - Two.mp3");
        d.write("p.m3u", "#c\nAlb (2020)/01 A - One.mp3\r\nAlb (2020)/02 A - Two.mp3\r\n");
        let s = d.store();
        let r = s.repairs().await.unwrap();
        let changed = s.apply_repairs(&r.safe).await.unwrap();
        assert_eq!(changed.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["p"]);
        assert_eq!(changed[0].before, "Alb (2020)/01 A - One.mp3\nAlb (2020)/02 A - Two.mp3\n", "what undo puts back");
        assert_eq!(d.read("p.m3u"), "Alb (2020)/01 A - One.flac\nAlb (2020)/02 A - Two.mp3\n");
        let v = s.view(None).await.unwrap();
        assert_eq!((v[0].count, v[0].dead), (2, 0));
        assert!(s.repairs().await.unwrap().safe.is_empty());
    }

    #[tokio::test]
    async fn a_repair_onto_a_file_the_playlist_already_lists_takes_the_dead_line_out() {
        let d = Dir::new();
        d.touch("Alb (2020)/01 A - One.flac");
        d.write("p.m3u", "Alb (2020)/01 A - One.flac
Alb (2020)/01 A - One.mp3
");
        let s = d.store();
        let r = s.repairs().await.unwrap();
        assert_eq!(r.safe.len(), 1, "{r:?}");
        s.apply_repairs(&r.safe).await.unwrap();
        assert_eq!(d.read("p.m3u"), "Alb (2020)/01 A - One.flac
", "no repeat made by a repair");
    }

    #[tokio::test]
    async fn a_repair_that_is_not_currently_offered_is_refused() {
        let d = Dir::new();
        d.touch("Alb (2020)/01 A - One.flac");
        d.write("p.m3u", "Alb (2020)/01 A - One.mp3\n");
        let bogus = Repair { playlist: "p".into(), from: "Alb (2020)/01 A - One.mp3".into(), to: "../../etc/passwd".into() };
        assert!(d.store().apply_repairs(&[bogus]).await.is_err());
        assert_eq!(d.read("p.m3u"), "Alb (2020)/01 A - One.mp3\n");
    }

    #[tokio::test]
    async fn a_dead_line_is_relinked_to_a_file_found_for_it_and_nothing_else() {
        let d = Dir::new();
        d.touch("Comp (2005)/1-07 Aphex Twin - Tha.mp3");
        d.touch("Alb (2020)/02 A - Here.mp3");
        d.write("p.m3u", "Aphex Twin/SAW (1992)/02 Aphex Twin - Tha.mp3\nAlb (2020)/02 A - Here.mp3\n");
        let s = d.store();
        let to = |from: &str, to: &str| Repair { playlist: "p".into(), from: from.into(), to: to.into() };
        assert!(s.relink(&to("Aphex Twin/SAW (1992)/02 Aphex Twin - Tha.mp3", "../../etc/passwd")).await.is_err(), "a path out of Music");
        assert!(s.relink(&to("Aphex Twin/SAW (1992)/02 Aphex Twin - Tha.mp3", "Comp (2005)/gone.mp3")).await.is_err(), "a file that is not there");
        assert!(s.relink(&to("Alb (2020)/02 A - Here.mp3", "Comp (2005)/1-07 Aphex Twin - Tha.mp3")).await.is_err(), "a line that is not dead");
        assert!(s.relink(&to("Not/in the playlist.mp3", "Comp (2005)/1-07 Aphex Twin - Tha.mp3")).await.is_err(), "a line it does not hold");
        assert_eq!(d.read("p.m3u"), "Aphex Twin/SAW (1992)/02 Aphex Twin - Tha.mp3\nAlb (2020)/02 A - Here.mp3\n", "nothing changed by those");
        let changed = s.relink(&to("Aphex Twin/SAW (1992)/02 Aphex Twin - Tha.mp3", "Comp (2005)/1-07 Aphex Twin - Tha.mp3")).await.unwrap();
        assert_eq!(changed.len(), 1);
        assert_eq!(d.read("p.m3u"), "Comp (2005)/1-07 Aphex Twin - Tha.mp3\nAlb (2020)/02 A - Here.mp3\n");
    }

    #[tokio::test]
    async fn a_file_is_put_back_only_while_it_is_what_the_change_left() {
        let d = Dir::new();
        d.write("p.m3u", "A/1.mp3\n");
        let s = d.store();
        let e = s.replace_entries_if("p", &["A/1.mp3".into()], &[]).await.unwrap().unwrap();
        assert_eq!((e.before.as_str(), e.after.as_str()), ("A/1.mp3\n", ""));
        let back = s.put_back_if("p", fingerprint(&e.after), &e.before).await.unwrap().unwrap();
        assert_eq!(d.read("p.m3u"), "A/1.mp3\n");
        assert_eq!(back.before, "", "what the redo puts back");
        assert_eq!(s.put_back_if("p", fingerprint(""), "").await.unwrap(), None, "it changed since: nothing is written");
        assert_eq!(d.read("p.m3u"), "A/1.mp3\n");
        assert!(matches!(s.put_back_if("nope", 0, "").await, Err(StoreError::Unknown)));
        assert!(!s.delete_if("p", fingerprint("")).await.unwrap(), "changed since");
        let id = PlaylistId::from_raw(s.view(None).await.unwrap()[0].id.clone());
        assert!(s.delete_if("p", fingerprint("A/1.mp3\n")).await.unwrap());
        assert_eq!(s.restore_deleted_id(&id).await.unwrap(), ("p".to_string(), "A/1.mp3\n".to_string()), "kept aside, as a delete");
    }

    #[tokio::test]
    async fn remove_repeats_keeps_the_first_copy_of_one_playlist() {
        let d = Dir::new();
        d.write("a.m3u", "A/1.mp3\nB/2.mp3\nA/1.mp3\nA/1.mp3\n");
        d.write("b.m3u", "A/1.mp3\nA/1.mp3\n");
        let s = d.store();
        let edit = s.remove_repeats("a", &HashSet::new()).await.unwrap().unwrap();
        assert_eq!(d.read("a.m3u"), "A/1.mp3\nB/2.mp3\n");
        assert_eq!(edit.before, "A/1.mp3\nB/2.mp3\nA/1.mp3\nA/1.mp3\n", "as it was, for undo");
        assert_eq!(d.read("b.m3u"), "A/1.mp3\nA/1.mp3\n", "only the playlist asked for");
        assert!(s.remove_repeats("a", &HashSet::new()).await.unwrap().is_none(), "none left");
    }

    #[tokio::test]
    async fn writes_keep_repeats_and_append_adds_again() {
        let d = Dir::new();
        d.write("p.m3u", "A/1.mp3\nB/2.mp3\n");
        let s = d.store();
        let e = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let edit = s.replace_entries_if("p", &e(&["A/1.mp3", "B/2.mp3"]), &e(&["B/2.mp3", "A/1.mp3", "B/2.mp3"])).await.unwrap().unwrap();
        assert_eq!(d.read("p.m3u"), "B/2.mp3\nA/1.mp3\nB/2.mp3\n", "as an app wrote it (decision 0025, amended 2026-10-16)");
        assert_eq!(edit.after, d.read("p.m3u"), "what was written, for undo");
        let back = s.put_back_if("p", fingerprint(&edit.after), "C/3.mp3\nC/3.mp3\n").await.unwrap().unwrap();
        assert_eq!(back.after, "C/3.mp3\nC/3.mp3\n");
        assert!(s.set_member("p", "C/3.mp3", true).await.unwrap().is_none(), "a member asked for is never added twice");
        s.append("p", &e(&["C/3.mp3", "A/1.mp3"])).await.unwrap();
        assert_eq!(d.read("p.m3u"), "C/3.mp3\nC/3.mp3\nC/3.mp3\nA/1.mp3\n", "Add again: at the end, whatever it holds");
    }

    #[tokio::test]
    async fn a_new_playlist_is_created_empty_and_never_takes_anothers_name() {
        let d = Dir::new();
        d.write("old.m3u", "A/1.mp3\n");
        let s = d.store();
        s.create("Late Night").await.unwrap();
        assert_eq!(d.read("Late Night.m3u"), "");
        assert!(s.view(None).await.unwrap().iter().any(|p| p.name == "Late Night"));
        assert!(matches!(s.create("old").await, Err(StoreError::Exists)));
        assert!(matches!(s.create("OLD").await, Err(StoreError::Exists)), "whatever the case");
        assert_eq!(s.entries("old").await.unwrap(), ["A/1.mp3"]);
    }

    #[tokio::test]
    async fn unusable_playlist_names_are_refused() {
        let d = Dir::new();
        let s = d.store();
        for name in ["", " ", "a/b", "a\\b", ".hidden", "ends.", "ends ", " starts", "co:lon", "star*", "q?", "quo\"te", "a<b", "p|pe", "nul\0"] {
            assert!(matches!(s.create(name).await, Err(StoreError::BadName)), "{name:?}");
        }
        assert!(matches!(s.create(&"x".repeat(101)).await, Err(StoreError::BadName)));
        s.create("Ünïcode & spaces (2024)").await.unwrap();
    }

    #[tokio::test]
    async fn renaming_moves_the_file_and_refuses_clashes() {
        let d = Dir::new();
        d.write("a.m3u", "A/1.mp3\n");
        d.write("b.m3u", "B/2.mp3\n");
        let s = d.store();
        s.rename("a", "c").await.unwrap();
        assert_eq!(d.read("c.m3u"), "A/1.mp3\n");
        assert!(!d.0.join("a.m3u").exists());
        assert!(matches!(s.rename("c", "b").await, Err(StoreError::Exists)));
        assert!(matches!(s.rename("c", "bad/name").await, Err(StoreError::BadName)));
        assert!(matches!(s.rename("nope", "z").await, Err(StoreError::Unknown)));
        assert!(matches!(s.rename("../c", "z").await, Err(StoreError::Unknown)));
        let names: Vec<String> = s.view(None).await.unwrap().into_iter().map(|p| p.name).collect();
        assert_eq!(names, vec!["b", "c"]);
    }

    #[tokio::test]
    async fn deleting_keeps_a_recoverable_copy() {
        let d = Dir::new();
        d.write("a.m3u", "A/1.mp3\n");
        let s = d.store();
        let id = PlaylistId::from_raw(s.view(None).await.unwrap()[0].id.clone());
        s.delete("a").await.unwrap();
        assert!(!d.0.join("a.m3u").exists());
        assert!(s.view(None).await.unwrap().is_empty());
        s.restore_deleted_id(&id).await.unwrap();
        assert_eq!(d.read("a.m3u"), "A/1.mp3\n");
        assert!(matches!(s.restore_deleted_id(&id).await, Err(StoreError::NothingToUndo)), "there again");
        s.delete("a").await.unwrap();
        s.create("a").await.unwrap();
        assert!(matches!(s.restore_deleted_id(&id).await, Err(StoreError::Exists)), "another has the name");
        assert!(matches!(s.delete("nope").await, Err(StoreError::Unknown)));
        assert!(matches!(s.restore_deleted_id(&PlaylistId::from_raw("pl-never")).await, Err(StoreError::NothingToUndo)));
    }
}
