//! The catalogue (decision 0008): every audio file in the playlist folder and the extra folders, its tags as stored,
//! and each server's id for it, in one SQLite file in the data folder (or in memory without one). Its track ids are the
//! truth everything else names (0101): a lost file is restored from the nightly backup, never made anew in passing (a new
//! one gives out no ids until an administrator starts them afresh; `Library::fresh_track_ids`).
//!
//! Passes run in the background (`run`): walk the folders (size and modification time decide what changed), read
//! the tags of new and changed files a batch at a time, then ask every server for its tracks (paged, then only what
//! changed) and link each to a file. A folder that cannot be read, or that walks to nothing where it had files, keeps its
//! rows and reports it: an unmounted folder must never look like "everything was deleted".

pub mod artist_rows;
pub mod artists;
pub mod covers;
pub mod credits;
pub mod bandcamp_credits;
pub mod bandcamp_pages;
pub mod facts;
mod index_log;
#[cfg(test)]
mod judging_tests;
#[cfg(test)]
mod wm_tests;
pub mod labels;
pub mod lists;
pub mod normalise;
pub mod records;
pub mod library_ids;
pub mod signals;
use std::collections::BTreeMap;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, RwLock};
pub use normalise::FolderRules;

/// A file the catalogue counts: neither gone (no longer where it was, waiting to be recognised elsewhere) nor in the
/// trash.
/// A file that counts: in a folder in use (a parked folder's are negative, see `set_folders`), there, not in the trash.
pub const PRESENT: &str = "folder >= 0 AND gone_at IS NULL AND trashed IS NULL";
/// The same, with the files table named `f` (in a join with `source_ids`, which has a folder too).
pub const PRESENT_F: &str = "f.folder >= 0 AND f.gone_at IS NULL AND f.trashed IS NULL";

/// A file's place in the catalogue: its folder and path there.
pub type Place = (i64, String);

/// A kept list as made, with when: of the maker's own type (`Arc::downcast`).
pub type KeptAt = (std::time::Instant, Arc<dyn std::any::Any + Send + Sync>);

/// A list made of the catalogue and kept between asks (search's missing albums: `cratarr_search`'s `all_missing`): the list, of the
/// maker's own type, when it was made, and its making's marks: one making at a time; whether the last making behind failed. Kept on
/// the catalogue, as its crates' facts are, never once per process (0.18.1).
#[derive(Default)]
pub struct KeptList {
    pub list: Mutex<Option<KeptAt>>,
    pub making: std::sync::atomic::AtomicBool,
    pub failed: std::sync::atomic::AtomicBool,
}

/// SE2: a statement on the catalogue file's `meta` made as the catalogue, the file's owner, from inside another owner's function
/// (the records' and the media's step marks).
pub fn as_catalogue<R>(f: impl FnOnce() -> R) -> R {
    cratarr_core::db::owned::as_owner::<cratarr_core::db::marks::Catalogue, R>(f)
}

/// The facts' watcher's wake (`set_facts_hook`), handed the catalogue whose kept version was read.
type FactsWake = Box<dyn Fn(&Catalogue) + Send + Sync>;

/// Whether a file on disk, by its folder, path, size and time (epoch seconds), is one an unfinished move made or left, not to be read
/// as an arrival (`set_waiting_files`).
pub type WaitingFiles = Arc<dyn Fn(cratarr_domain::ids::FolderKey, &str, u64, i64) -> bool + Send + Sync>;

pub struct Catalogue {
    /// Its own number in this process, given as it opens and never given again (`id`).
    id: u64,
    /// Its writer and its kept readers (SCENARIOS-ST1.1).
    catalogue_file: cratarr_core::db::file::CatalogueFile,
    /// How many readers it opened (`reader`): what a test counts.
    #[cfg(any(test, feature = "test-utils"))]
    readers: std::sync::atomic::AtomicUsize,
    /// How many times its missing albums were made (`missing_everywhere`): what a test counts (0.18.1, the stall of 2026-12-02: one
    /// making at a time).
    #[cfg(any(test, feature = "test-utils"))]
    missing_makings: std::sync::atomic::AtomicUsize,
    /// How many times the background loop was poked for a pass (`poke`): what a test counts (the pass that chained itself,
    /// 2026-12-07).
    #[cfg(any(test, feature = "test-utils"))]
    pokes: Arc<std::sync::atomic::AtomicUsize>,
    /// A test's hold on the next making of its missing albums (`hold_missing_for_tests`): it waits for the sender, or its drop.
    #[cfg(any(test, feature = "test-utils"))]
    missing_hold: Mutex<Option<std::sync::mpsc::Receiver<()>>>,
    /// The folders in use, by their ids for life.
    folders: Arc<RwLock<InUse>>,
    progress: Arc<Mutex<Progress>>,
    /// A whole pass has ended since the start: the libraries' files are read (PL1: a library's layout is no longer pending).
    passed: std::sync::atomic::AtomicBool,
    /// Asks the background loop for a pass now (settings changed, a playlist was edited…).
    poke: Arc<tokio::sync::Notify>,
    /// Told when files were read again outside a pass (`reread`), or a pass ended: the library is built from them at once.
    reread: Arc<tokio::sync::Notify>,
    /// How many times the rows were told changed, at each pass's end and each change outside one (`told`): what the library looks
    /// again by (RF8). A count, as a second is not one: a change told in the second of the library's last look went unseen until the
    /// next pass (run 12's close: RY01's Undo told at its first `set_tracks`, was looked at half done, and the rest was told in that
    /// second).
    told: Arc<AtomicU64>,
    /// How much the passes have done since the server started (files read, folders walked, links made): what shows a
    /// long pass moving (0.9.7: a reader's reread of every file takes hours on the NAS, and Cratarr's own library
    /// looked stopped to the watch on the servers' scans).
    worked: Arc<std::sync::atomic::AtomicU64>,
    /// The crates' facts, as last built, with what they were built from (`build_crate_facts`). Held only to read or swap them, never
    /// while they are built: a reader gets the last complete version at once (SCENARIOS-S3.1).
    facts: Mutex<Option<KeptFacts>>,
    /// One build of the facts at a time (`build_crate_facts`). 0.9.7's lesson: each request read the facts again over every file,
    /// three at a time on each Home, and the sim went past 768 MB. The bound now: one build at a time, so at most the kept version
    /// and the one being built are held, never more.
    facts_building: Mutex<()>,
    /// The writes since the facts were built (`count_facts_writes`).
    facts_writes: Arc<FactsWrites>,
    /// The facts' builds failed in a row, and the last error's first line (SCENARIOS-FB): what holds the next one back. In memory: a
    /// restart tries once at once.
    facts_failure: Mutex<Option<(cratarr_domain::facts_due::Failed, String)>>,
    /// The facts' job's wake (SCENARIOS-S3.1: the crates' watcher, `set_facts_hook`): told at each read of the kept version. None:
    /// nothing builds them (a test sets app's, `testing::watched_at_once`).
    facts_hook: std::sync::OnceLock<FactsWake>,
    /// What lets go of results kept over the facts' version before, each by its name, told once a new version is swapped in
    /// (`on_facts_swapped`; the radio's index, the alike layers).
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    facts_swapped: Mutex<Vec<(&'static str, Box<dyn Fn() + Send + Sync>)>>,
    /// Each folder's tag rules (OQ-GEN-22), as the library last set them (`set_folder_rules`): how the crates' facts split a
    /// file's words fields, by its library's encoding.
    folder_rules: RwLock<FolderRules>,
    /// Each folder's library kind, as the library last set them (`set_folder_kinds`): what the walk's guard holds (R19a).
    kinds: RwLock<BTreeMap<i64, cratarr_domain::settings::LibraryKind>>,
    /// Which files the walk passes over (`set_waiting_files`); none until it is set.
    waiting_files: RwLock<Option<WaitingFiles>>,
    /// Rows written to what the crates' facts are read from (`count_facts_writes`).
    facts_written: Arc<AtomicU64>,
    /// How far above its start the last facts build's memory peaked, in MB (`Steps::grew_mb`): the room the next one waits for.
    facts_need_mb: AtomicU64,
    /// Its track ids lost (0101, the owner 2026-11-04: Cratarr stops and says so): a catalogue made anew while the user
    /// data remembers another. No ids are given out meanwhile (`identify`).
    ids_lost: std::sync::atomic::AtomicBool,
    /// How many album actions are moving a copy's files now (`copies_moving`).
    moving: Arc<AtomicU64>,
    /// One was when the albums `assign_records` is about to be given were read (`reading_albums`).
    read_half_way: std::sync::atomic::AtomicBool,
    /// The visuals' signals in their own file beside it (SCENARIOS-AN2 AN2.5), opened when they first ask: the analyses', as their
    /// open step attaches it (`signals::OPEN`).
    signals: std::sync::OnceLock<Arc<signals::SignalsStore>>,
    /// What follows its files to their new keys, as the analyses' open step attaches it (`attach_files_followed`): their signals.
    files_followed: std::sync::OnceLock<Arc<dyn cratarr_core::serve::notices::FilesFollowed>>,
    /// Where a track's row file is, as its server answers it (`attach_row_of`): what `row_line` takes a line from.
    row_of: std::sync::OnceLock<RowOf>,
    /// The albums' gains reader, as its server attaches it (`attach_gains`): what the served rows read their gains through.
    gains: std::sync::OnceLock<Arc<dyn cratarr_core::gains::AlbumGains>>,
    /// What follows its tracks, as the top attaches it (`attach_follow`): Records'.
    follow: std::sync::OnceLock<Arc<dyn cratarr_core::serve::notices::TracksFollowed>>,
    /// Search's missing albums of it, kept between searches and made one at a time (0.18.1, the stall of 2026-12-02).
    missing_kept: KeptList,
    /// The words store its facts were last built with, of its maker's own type (Records' `words::Stored`): this catalogue's, as its
    /// facts are, never one a process (SRV-2).
    words_kept: Mutex<Option<Arc<dyn std::any::Any + Send + Sync>>>,
}

impl Catalogue {
    /// Its `facts`, read by a handle's method (an accessor the move made).
    pub fn facts(&self) -> &Mutex<Option<KeptFacts>> {
        &self.facts
    }

    /// Its `facts_building`, read by a handle's method (an accessor the move made).
    pub fn facts_building(&self) -> &Mutex<()> {
        &self.facts_building
    }

    /// Its `facts_failure`, read by a handle's method (an accessor the move made).
    pub fn facts_failure(&self) -> &Mutex<Option<(cratarr_domain::facts_due::Failed, String)>> {
        &self.facts_failure
    }

    /// Its `facts_hook`, read by a handle's method (an accessor the move made).
    pub fn facts_hook(&self) -> &std::sync::OnceLock<FactsWake> {
        &self.facts_hook
    }

    /// Its `facts_need_mb`, read by a handle's method (an accessor the move made).
    pub fn facts_need_mb_field(&self) -> &AtomicU64 {
        &self.facts_need_mb
    }

    /// Its `facts_swapped`, read by a handle's method (an accessor the move made).
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    pub fn facts_swapped(&self) -> &Mutex<Vec<(&'static str, Box<dyn Fn() + Send + Sync>)>> {
        &self.facts_swapped
    }

    /// Its `facts_writes`, read by a handle's method (an accessor the move made).
    pub fn facts_writes(&self) -> &Arc<FactsWrites> {
        &self.facts_writes
    }

    /// Its `facts_written`, read by a handle's method (an accessor the move made).
    pub fn facts_written(&self) -> &Arc<AtomicU64> {
        &self.facts_written
    }

    /// Its `files_followed`, read by a handle's method (an accessor the move made).
    pub fn files_followed(&self) -> &std::sync::OnceLock<Arc<dyn cratarr_core::serve::notices::FilesFollowed>> {
        &self.files_followed
    }

    /// Its `folder_rules`, read by a handle's method (an accessor the move made).
    pub fn folder_rules_field(&self) -> &RwLock<FolderRules> {
        &self.folder_rules
    }

    /// Its `folders`, read by a handle's method (an accessor the move made).
    pub fn folders_field(&self) -> &Arc<RwLock<InUse>> {
        &self.folders
    }

    /// Its `gains`, read by a handle's method (an accessor the move made).
    pub fn gains_field(&self) -> &std::sync::OnceLock<Arc<dyn cratarr_core::gains::AlbumGains>> {
        &self.gains
    }

    /// Its `kinds`, read by a handle's method (an accessor the move made).
    pub fn kinds(&self) -> &RwLock<BTreeMap<i64, cratarr_domain::settings::LibraryKind>> {
        &self.kinds
    }

    /// Who says which files wait (CPY-8), as the libraries' kinds are handed in: moving files is above the catalogue.
    pub fn set_waiting_files(&self, waits: WaitingFiles) {
        *self.waiting_files.write().unwrap_or_else(|p| p.into_inner()) = Some(waits);
    }

    /// Whether the walk passes over this file.
    pub fn waits(&self, folder: cratarr_domain::ids::FolderKey, rel: &str, size: u64, mtime: i64) -> bool {
        let waits = self.waiting_files.read().unwrap_or_else(|p| p.into_inner()).clone();
        waits.is_some_and(|waits| waits(folder, rel, size, mtime))
    }

    /// Its `missing_hold`, read by a handle's method (an accessor the move made).
    #[cfg(any(test, feature = "test-utils"))]
    pub fn missing_hold(&self) -> &Mutex<Option<std::sync::mpsc::Receiver<()>>> {
        &self.missing_hold
    }

    /// Its `missing_makings`, read by a handle's method (an accessor the move made).
    #[cfg(any(test, feature = "test-utils"))]
    pub fn missing_makings(&self) -> &std::sync::atomic::AtomicUsize {
        &self.missing_makings
    }

    /// Its `moving`, read by a handle's method (an accessor the move made).
    pub fn moving_field(&self) -> &Arc<AtomicU64> {
        &self.moving
    }

    /// Its `passed`, read by a handle's method (an accessor the move made).
    pub fn passed_field(&self) -> &std::sync::atomic::AtomicBool {
        &self.passed
    }

    /// Its `poke`, read by a handle's method (an accessor the move made).
    pub fn poke_field(&self) -> &Arc<tokio::sync::Notify> {
        &self.poke
    }

    /// Its `pokes`, read by a handle's method (an accessor the move made).
    #[cfg(any(test, feature = "test-utils"))]
    pub fn pokes(&self) -> &Arc<std::sync::atomic::AtomicUsize> {
        &self.pokes
    }

    /// Its `progress`, read by a handle's method (an accessor the move made).
    pub fn progress(&self) -> &Arc<Mutex<Progress>> {
        &self.progress
    }

    /// Its `read_half_way`, read by a handle's method (an accessor the move made).
    pub fn read_half_way(&self) -> &std::sync::atomic::AtomicBool {
        &self.read_half_way
    }

    /// Its `reread`, read by a handle's method (an accessor the move made).
    pub fn reread_field(&self) -> &Arc<tokio::sync::Notify> {
        &self.reread
    }

    /// Its `row_of`, read by a handle's method (an accessor the move made).
    pub fn row_of(&self) -> &std::sync::OnceLock<RowOf> {
        &self.row_of
    }

    /// Its `signals`, read by a handle's method (an accessor the move made).
    pub fn signals(&self) -> &std::sync::OnceLock<Arc<signals::SignalsStore>> {
        &self.signals
    }

    /// Its `told`, read by a handle's method (an accessor the move made).
    pub fn told_field(&self) -> &Arc<AtomicU64> {
        &self.told
    }

    /// Its `worked`, read by a handle's method (an accessor the move made).
    pub fn worked_field(&self) -> &Arc<std::sync::atomic::AtomicU64> {
        &self.worked
    }
}

impl Catalogue {
    /// Its `catalogue_file`, read by a handle's method (an accessor the move made).
    pub fn catalogue_file(&self) -> &cratarr_core::db::file::CatalogueFile {
        &self.catalogue_file
    }
}

/// Where a track's row file is (folder, rel), as the catalogue's server answers it (`Catalogue::attach_row_of`).
type RowOf = Box<dyn Fn(cratarr_domain::ids::TrackId) -> Option<(i64, String)> + Send + Sync>;

/// A catalogue's facts asked of a server gone, or of none (`Catalogue::build_crate_facts`): facts are one server's, never built
/// without it.
pub const CATALOGUE_UNSERVED: &str = "the catalogue has no server attached: its facts are a server's";

#[cfg(any(test, feature = "test-utils"))]
// SE2: the catalogue's clock, its crate's.
use cratarr_core::now;

/// Test helpers, for this module's tests and those moved up to the crates above (SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use std::sync::atomic::Ordering;
    use rusqlite::params;
    use std::path::PathBuf;
    use cratarr_domain::facts::RefTrack;
    use cratarr_rules::holding::Library;
    use super::Catalogue;
    use cratarr_domain::ids::FolderKey;

    /// How long a gone file waits before its track id is retired, for the tests here and the crates' above.
    pub const GONE_KEEP_SECS: i64 = super::parts::identify::GONE_KEEP_SECS;

    pub fn music() -> PathBuf {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let d = std::env::temp_dir().join(format!("cratarr-cat-{}-{n}", std::process::id()));
        std::fs::create_dir_all(d.join("A - B (2020)")).unwrap();
        std::fs::write(d.join("A - B (2020)/01 One.mp3"), b"not really an mp3").unwrap();
        std::fs::write(d.join("A - B (2020)/02 Two.flac"), b"nor a flac").unwrap();
        d
    }

    /// Pretend the tags of every file waiting were read: a length (the test files are not audio).
    pub fn read_as_audio(cat: &Catalogue) {
        cat.db().execute("UPDATE files SET state = 1, duration_ms = 200000 WHERE state = 0", []).unwrap();
    }

    /// Every gone file gone a day longer than a track id waits for it.
    pub fn gone_a_day(cat: &Catalogue) {
        cat.db().execute("UPDATE files SET gone_at = gone_at - ?1 WHERE gone_at IS NOT NULL", [GONE_KEEP_SECS + 1]).unwrap();
    }

    pub fn retired(cat: &Catalogue, track: i64) -> bool {
        cat.db().query_row("SELECT retired_at FROM tracks WHERE id = ?1", [track], |r| r.get::<_, Option<i64>>(0)).unwrap().is_some()
    }

    pub fn catalogue() -> Catalogue {
        Catalogue::open(None).unwrap()
    }

    pub fn judging_record(cat: &Catalogue, title: &str) -> i64 {
        let db = cat.db();
        db.execute("INSERT INTO records (born, title, artist) VALUES (1, ?1, 'Glass Harbour')", [title]).unwrap();
        db.last_insert_rowid()
    }

    /// Salt Lines' S1-Sn, each 200 s + n × 7 s.
    pub fn salt(n: u32) -> Vec<RefTrack> {
        (1..=n).map(|i| t(i, &format!("S{i}"), Some(salt_secs(i)))).collect()
    }

    pub fn salt_secs(i: u32) -> i64 {
        200 + i64::from(i) * 7
    }

    /// A track of a list: its place, its title, its length in seconds where the list gives one.
    pub fn t(position: u32, title: &str, secs: Option<i64>) -> RefTrack {
        RefTrack { side: None, disc: 1, position, title: title.to_string(), length_ms: secs.map(|s| s * 1000), recording: None }
    }

    /// `count` folders of a test's own (`cratarr-{prefix}-{name}-{n}-…`), made afresh.
    pub fn fresh_roots(prefix: &str, name: &str, count: usize) -> Vec<std::path::PathBuf> {
        let roots: Vec<std::path::PathBuf> = (0..count).map(|n| std::env::temp_dir().join(format!("cratarr-{prefix}-{name}-{n}-{}", std::process::id()))).collect();
        for root in &roots {
            std::fs::remove_dir_all(root).ok();
            std::fs::create_dir_all(root).unwrap();
        }
        roots
    }

    /// Two `fresh_roots`, each with a folder "A", the first's holding `files` files of one album.
    pub fn album_roots(prefix: &str, name: &str, files: usize) -> Vec<std::path::PathBuf> {
        let roots = fresh_roots(prefix, name, 2);
        for r in &roots {
            std::fs::create_dir_all(r.join("A")).unwrap();
        }
        for n in 0..files {
            std::fs::write(roots[0].join(format!("A/{n:02}.flac")), format!("file {n}")).unwrap();
        }
        roots
    }

    pub fn gone(roots: &[std::path::PathBuf]) {
        for r in roots {
            std::fs::remove_dir_all(r).ok();
        }
    }

    /// As if the facts were built, and the writes since them made, longer ago than the rule waits (`facts_due::MOST`).
    pub fn facts_grown_old(cat: &Catalogue) {
        let long_ago = now() - cratarr_domain::facts_due::MOST - 1;
        if let Some(k) = cat.facts.lock().unwrap().as_mut() {
            k.kept.at = long_ago;
        }
        if cat.facts_writes.first.load(Ordering::Relaxed) > 0 {
            cat.facts_writes.first.store(long_ago, Ordering::Relaxed);
            cat.facts_writes.last.store(long_ago, Ordering::Relaxed);
        }
    }

    /// `n` tracks with no files.
    pub fn tracks(n: usize) -> Catalogue {
        let cat = Catalogue::open(None).unwrap();
        for _ in 0..n {
            cat.db().execute("INSERT INTO tracks (born) VALUES (1)", []).unwrap();
        }
        cat
    }

    pub fn library(folder: i64) -> Library {
        match folder {
            IN => Library::Incoming { fetcher: cratarr_rules::holding::Fetcher::Lidarr, uploader: None },
            IN2 => Library::Incoming { fetcher: cratarr_rules::holding::Fetcher::Soulseek, uploader: None },
            _ => Library::Main,
        }
    }

    /// A list, in order: (title, length in ms).
    pub fn list(tracks: &[(&str, i64)]) -> Vec<RefTrack> {
        tracks.iter().zip(1..).map(|((title, ms), position)| RefTrack { side: None, disc: 1, position, title: title.to_string(), length_ms: Some(*ms), recording: None }).collect()
    }

    pub fn record(cat: &Catalogue, title: &str, artist: &str) -> i64 {
        let db = cat.db();
        db.execute("INSERT INTO records (born, title, artist) VALUES (1, ?1, ?2)", [title, artist]).unwrap();
        db.last_insert_rowid()
    }

    pub const IN: i64 = 1;

    pub const IN2: i64 = 5;

    /// Mumia's list, T1-T4: 3:10, 4:20, 5:30, 6:40, more than 4 s apart.
    pub const MUMIA: [(&str, i64); 4] = [("T1", 190_000), ("T2", 260_000), ("T3", 330_000), ("T4", 400_000)];

    pub const MUSIC: i64 = 0;

    /// Music (`A/01.mp3`) and an Incoming beside it (`lidarr-music`, `X/New/01.flac`) in a test's own folder: it, and the two.
    pub fn music_and_incoming() -> (PathBuf, PathBuf, PathBuf) {
        let root = music();
        let (m, inc) = (root.join("Music"), root.join("lidarr-music"));
        std::fs::create_dir_all(m.join("A")).unwrap();
        std::fs::create_dir_all(inc.join("X/New")).unwrap();
        std::fs::write(m.join("A/01.mp3"), "a").unwrap();
        std::fs::write(inc.join("X/New/01.flac"), "x").unwrap();
        (root, m, inc)
    }

    impl Catalogue {
        /// Tests elsewhere: treat every file waiting for its tags as read (test files are not audio).
        pub fn pretend_read_for_tests(&self) {
            self.db().execute("UPDATE files SET state = 1, duration_ms = 200000 WHERE state = 0", []).unwrap();
        }

        /// Tests elsewhere: a file's tags as a read would leave them.
        pub fn tag_for_tests(&self, folder: FolderKey, rel: &str, tags: &[(&str, &str)]) {
            let db = self.db();
            db.execute("DELETE FROM tags WHERE folder = ?1 AND rel = ?2", params![folder.number(), rel]).unwrap();
            for (n, (name, value)) in tags.iter().enumerate() {
                db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (?1, ?2, ?3, ?4, ?4, ?5)", params![folder.number(), rel, n as i64, name, value]).unwrap();
            }
        }

        /// Tests elsewhere: a copy of the record in catalogue folder `folder`, a file there behind each of its tracks (`copy-<record>/…`).
        pub fn copy_for_tests(&self, record: i64, folder: FolderKey) {
            self.db()
                .execute("INSERT INTO files (folder, rel, size, mtime, track) SELECT ?2, 'copy-' || ?1 || '/' || id || '.flac', 1, 1, id FROM tracks WHERE record = ?1", params![record, folder.number()])
                .unwrap();
        }

        /// Tests elsewhere: the catalogue's connection, to set what no call sets (a record's release date).
        pub fn db_for_tests(&self) -> cratarr_core::db::Writing<'_> {
            self.catalogue_file.writer_for_tests()
        }

        /// Tests elsewhere: one statement on the catalogue, as a test sets a shape no action makes (a file rewritten in place).
        pub fn execute_for_tests(&self, sql: &str) {
            self.db().execute_batch(sql).unwrap();
        }

        /// Tests elsewhere: a file of `track` in catalogue folder `folder` at `rel`, read (its header's length `ms`), tagged `tags`.
        pub fn file_for_tests(&self, folder: FolderKey, rel: &str, track: i64, ms: i64, tags: &[(&str, &str)]) {
            self.db().execute("INSERT INTO files (folder, rel, size, mtime, track, duration_ms, state) VALUES (?1, ?2, 1, 1, ?3, ?4, 1)", params![folder.number(), rel, track, ms]).unwrap();
            self.tag_for_tests(folder, rel, tags);
        }

        /// Tests elsewhere: a record of this title with `tracks` tracks on it (none: a record not had), no file behind them. Its id.
        pub fn record_for_tests(&self, title: &str, tracks: usize) -> i64 {
            let db = self.db();
            db.execute("INSERT INTO records (born, title, artist) VALUES (1, ?1, 'Glass Harbour')", [title]).unwrap();
            let record = db.last_insert_rowid();
            for n in 1..=tracks as i64 {
                db.execute("INSERT INTO tracks (born, record, disc, number) VALUES (1, ?1, 1, ?2)", params![record, n]).unwrap();
            }
            record
        }

        /// Tests elsewhere: a track of `record` at place `number` on disc 1, its id.
        pub fn track_for_tests(&self, record: i64, number: u32) -> i64 {
            let db = self.db();
            db.execute("INSERT INTO tracks (born, record, disc, number) VALUES (1, ?1, 1, ?2)", params![record, number]).unwrap();
            db.last_insert_rowid()
        }
    }
}

pub mod parts;
pub use self::parts::identify::{Say, vote_of, Remembered};

/// The catalogue file's open steps, each its owner's (decision 0115 point 3): the top lists them in order and hands them to
/// `Catalogue::open_as_is_with`.
pub mod open_steps {
    /// Work on the catalogue once it is open, as the top lists it (OWN-1 catalogue row 8): what needs the catalogue's own parts.
    pub struct Opened {
        pub name: &'static str,
        pub run: fn(&super::Catalogue) -> anyhow::Result<()>,
    }

    /// One of the catalogue's open steps as the top lists them: an owner's start on the file, or work on the catalogue once it is
    /// open. Every start on the file runs first, in order; then the work once it is open, in order.
    pub enum OpenStep {
        File(cratarr_core::db::step::Step),
        Opened(Opened),
    }

    impl OpenStep {
        /// What it starts, as an open's failure says it.
        pub fn name(&self) -> &'static str {
            match self {
                Self::File(step) => step.name,
                Self::Opened(step) => step.name,
            }
        }
    }

    impl From<cratarr_core::db::step::Step> for OpenStep {
        fn from(step: cratarr_core::db::step::Step) -> Self {
            Self::File(step)
        }
    }

    impl From<Opened> for OpenStep {
        fn from(step: Opened) -> Self {
            Self::Opened(step)
        }
    }

    pub use super::artist_rows::OPEN as ARTIST_ROWS;
    pub use super::artists::{NUMBERS as ARTIST_NUMBERS, OPEN as ARTISTS};
    pub use super::bandcamp_credits::OPEN as BANDCAMP_CREDITS;
    pub use super::bandcamp_pages::OPEN as BANDCAMP_PAGES;
    pub use super::covers::OPEN as COVERS;
    pub use super::credits::OPEN as CREDITS;
    pub use super::facts::OPEN as FACTS;
    pub use super::labels::OPEN as LABELS;
    pub use super::parts::opening::{ANALYSIS_SHAPES, CATALOGUE, FACTS_COUNTED, METERS, READER};
    pub use super::records::OPEN as RECORDS;
    pub use super::signals::OPEN as SIGNALS;

    /// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
    #[cfg(any(test, feature = "test-utils"))]
    pub mod testing {
        use super::*;

        /// The other owners' starts on the file, each in the place the top lists it ([`steps`]); store's own tests open with
        /// none of them.
        #[derive(Default)]
        pub struct Others {
            /// The library's change log (catalogue's): after the analyses' shapes, before the facts.
            pub library_log: Option<cratarr_core::db::step::Step>,
            /// The records' change log (discography's): after the covers.
            pub records_log: Option<cratarr_core::db::step::Step>,
            /// The changed files' marks (catalogue's): last of the file's starts.
            pub file_marks: Option<cratarr_core::db::step::Step>,
        }

        /// Store's open steps in the order the top lists them, with `others` in their places.
        pub fn steps(others: Others) -> Vec<OpenStep> {
            let file = [CATALOGUE, RECORDS, ARTISTS, ARTIST_ROWS, LABELS, ARTIST_NUMBERS, METERS, ANALYSIS_SHAPES].into_iter()
                .chain(others.library_log)
                .chain([FACTS, BANDCAMP_PAGES, BANDCAMP_CREDITS, CREDITS, COVERS])
                .chain(others.records_log)
                .chain(others.file_marks);
            file.map(OpenStep::from).chain([FACTS_COUNTED.into(), SIGNALS.into(), READER.into()]).collect()
        }
    }

}
pub use self::parts::folders::{Progress, InUse};
use self::parts::record_glue::{KeptFacts, FactsWrites};
#[cfg(test)]
use self::parts::analyses::{BLOCKS_FORMAT, blocks_bytes, blocks_from};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_catalogue_keeps_its_generation_and_a_new_one_gets_its_own() {
        let d = std::env::temp_dir().join(format!("cratarr-generation-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("catalogue.sqlite");
        let first = Catalogue::open(Some(&file)).unwrap().generation();
        assert!(!first.is_empty());
        assert_eq!(Catalogue::open(Some(&file)).unwrap().generation(), first);
        std::fs::remove_dir_all(&d).unwrap();
        std::fs::create_dir_all(&d).unwrap();
        assert_ne!(Catalogue::open(Some(&file)).unwrap().generation(), first);
        std::fs::remove_dir_all(&d).ok();
    }

    /// Decision 0101: a catalogue's track ids are its own for life, its generation saying which. One whose readers fail at its
    /// open (a page locked past their wait, a WAL being recovered) is the same catalogue, never taken for one made afresh: a new
    /// generation would be every id it gave lost.
    #[test]
    fn a_read_refused_at_the_open_keeps_the_generation() {
        let d = std::env::temp_dir().join(format!("cratarr-generation-read-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("catalogue.sqlite");
        let first = Catalogue::open_as_is(Some(&file)).unwrap().generation();
        cratarr_core::db::store::refuse_reads_for_tests(true);
        let again = Catalogue::open_as_is(Some(&file));
        cratarr_core::db::store::refuse_reads_for_tests(false);
        assert_eq!(again.unwrap().generation(), first, "the same catalogue, its readers refused at the open");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn blocks_keep_their_format_byte_and_older_json_still_reads() {
        use rusqlite::types::ValueRef;
        let blocks = cratarr_domain::analysis::Loudness(vec![(0, 1), (700, 70_000), (u16::MAX, u32::MAX)]);
        let bytes = blocks_bytes(&blocks);
        assert_eq!((bytes[0], bytes.len()), (BLOCKS_FORMAT, 1 + 3 * 6));
        assert_eq!(blocks_from(ValueRef::Blob(&bytes)).0, blocks.0);
        assert_eq!(blocks_from(ValueRef::Text(b"[[500,40]]")).0, vec![(500, 40)]);
        assert!(blocks_from(ValueRef::Blob(&[9, 1, 2, 3, 4, 5, 6])).0.is_empty(), "an unknown format reads as none");
        assert!(blocks_from(ValueRef::Null).0.is_empty());
    }

    /// m1: the library votes with `vote_of`, so where shared tracks hold no majority both go by the free ones. An album of
    /// `Held`'s reading and a group of rows say the same.
    #[test]
    fn the_one_vote_goes_by_the_free_tracks_where_shared_ones_hold_no_majority() {
        let said = |record: i64, free: bool| Say { record: Some(record), free, back: false };
        assert_eq!(vote_of(&[said(1, false), said(1, false), said(2, true), said(2, true)], &|_| 0), Some(2), "t1, t2 shared on the lower, t3, t4 free");
        assert_eq!(vote_of(&[said(1, false), said(1, false), said(1, true), said(2, true)], &|_| 0), Some(1), "a majority of all comes first");
        assert_eq!(vote_of(&[said(1, false), said(2, false)], &|_| 0), None, "nothing free to go by");
        assert_eq!(vote_of(&[Say { record: Some(1), free: true, back: true }], &|_| 3), None, "one back from retirement stands alone: not enough of its record");
        assert_eq!(vote_of(&[Say { record: Some(1), free: true, back: true }], &|_| 0), Some(1));
    }

    /// CR3: `records` starts at 1 in a new file, so without this `al-12` in a favourite, a tag or a crate quietly names
    /// another album, where a track's id names a missing one.
    #[test]
    fn a_fresh_start_numbers_records_above_every_old_album_id() {
        let cat = Catalogue::open(None).unwrap();
        cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, 3_000_000)).unwrap();
        let born = |cat: &Catalogue| {
            cat.db().execute("INSERT INTO records (born, title) VALUES (1, 'New')", []).unwrap();
            cat.db().last_insert_rowid()
        };
        assert_eq!(born(&cat), 3_000_001);
        assert_eq!(cat.top_id().unwrap(), 3_000_001, "what the user data remembers next");
        cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, 5)).unwrap();
        assert_eq!(born(&cat), 3_000_002, "a floor never lowers");
        let fresh = Catalogue::open(None).unwrap();
        assert_eq!(born(&fresh), 1, "as any new catalogue");
        assert_eq!(fresh.top_id().unwrap(), 1, "a record counts though no track was given");
    }
}

#[cfg(any(test, feature = "test-utils"))]
impl Catalogue {
    /// The facts as if built long before `at` and the writes since them all made at `at` (epoch s): a test on its own clock
    /// (PRF-2) sets what the rule reads at its clock's moments, not the system's.
    pub fn facts_written_at_for_tests(&self, at: i64) {
        if let Some(k) = self.facts.lock().unwrap().as_mut() {
            k.kept.at = at - cratarr_domain::facts_due::MOST - 1;
        }
        self.facts_writes.first.store(at, std::sync::atomic::Ordering::Relaxed);
        self.facts_writes.last.store(at, std::sync::atomic::Ordering::Relaxed);
    }
}
