use cratarr_core::db::file::CatalogueTx;
use cratarr_domain::ids::FolderKey;
use std::collections::BTreeMap;
use anyhow::Result;
#[cfg(any(test, feature = "test-utils"))]
use rusqlite::params;
use super::super::Catalogue;
use cratarr_core::now;

/// How many of a folder's files `set_folders` looks for at a path, to tell whether those rows are that folder's.
pub const SAMPLE: i64 = 20;

/// How long a gone file waits to be recognised as moved before its track id is retired (decision 0011 §4).
pub const GONE_KEEP_SECS: i64 = 24 * 3600;

/// What a retiring track was, from its file and tags while they are still there (`tracks`' kept columns).
pub const REMEMBER: &str = "was_rel = (SELECT rel FROM files WHERE track = tracks.id LIMIT 1),
  was_ms = (SELECT duration_ms FROM files WHERE track = tracks.id LIMIT 1),
  was_title = (SELECT t.value FROM tags t JOIN files f ON f.folder = t.folder AND f.rel = t.rel WHERE f.track = tracks.id AND t.name = 'title' ORDER BY t.n LIMIT 1),
  was_artist = (SELECT t.value FROM tags t JOIN files f ON f.folder = t.folder AND f.rel = t.rel WHERE f.track = tracks.id AND t.name = 'artist' ORDER BY t.n LIMIT 1),
  was_album = (SELECT t.value FROM tags t JOIN files f ON f.folder = t.folder AND f.rel = t.rel WHERE f.track = tracks.id AND t.name = 'album' ORDER BY t.n LIMIT 1),
  was_recording = (SELECT t.value FROM tags t JOIN files f ON f.folder = t.folder AND f.rel = t.rel WHERE f.track = tracks.id AND t.name = 'musicbrainz_trackid' ORDER BY t.n LIMIT 1),
  was_folder = (SELECT folder FROM files WHERE track = tracks.id LIMIT 1),
  was_gone = (SELECT COALESCE(gone_at, CAST(substr(trashed, 1, instr(trashed, '/') - 1) AS INTEGER)) FROM files WHERE track = tracks.id LIMIT 1)";

/// What one file of an album says of its record ([`vote_of`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Say {
    pub record: Option<i64>,
    /// Its track has no other file, so it goes where its album goes.
    pub free: bool,
    /// Its track is back from retirement, and not yet held against the album it landed in.
    pub back: bool,
}

/// The record more than half of these hold: one held track says nothing of the other seventeen. A track back from
/// retirement was matched by its recording or its name, which says nothing of the album its file landed in. So where none
/// beside it stayed, it takes more than half of the record's own tracks (`size`) to bring the record back.
fn most_of(said: &[Say], size: &dyn Fn(i64) -> usize) -> Option<i64> {
    let mut votes: BTreeMap<i64, (usize, bool)> = BTreeMap::new();
    for s in said {
        if let Some(record) = s.record {
            let vote = votes.entry(record).or_default();
            vote.0 += 1;
            vote.1 |= !s.back;
        }
    }
    let (record, (n, stayed)) = votes.into_iter().max_by_key(|(r, (n, _))| (*n, std::cmp::Reverse(*r)))?;
    (n * 2 > said.len() && (stayed || n * 2 > size(record))).then_some(record)
}

/// The record an album's files say it is, if they do: the one vote, read by `assign_records` and by the library as it
/// builds, so what a list serves an album as is what the catalogue gave it. Failing all of them, the ones free to move: a
/// track shared with a copy elsewhere stays with its record, so without this an album holding such tracks would never
/// settle, a new record born for it at every pass.
pub fn vote_of(said: &[Say], size: &dyn Fn(i64) -> usize) -> Option<i64> {
    let free: Vec<Say> = said.iter().copied().filter(|s| s.free).collect();
    most_of(said, size).or_else(|| most_of(&free, size))
}

/// What a track is or was ([`Catalogue::remembered`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Remembered {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// MusicBrainz recording id.
    pub recording: Option<String>,
    pub duration_ms: Option<i64>,
    /// Retired: what it was when its file was last seen.
    pub retired: bool,
}

/// A file as `identify` reads it, new or gone.
pub struct Identified {
    pub folder: FolderKey,
    pub rel: String,
    pub duration_ms: Option<i64>,
    pub track: Option<i64>,
    pub size: i64,
    pub mtime: i64,
}

impl Catalogue {
    /// Tests elsewhere: when a folder's files came.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn came_for_tests(&self, folder: FolderKey, at: i64) {
        self.db().execute("UPDATE files SET came = ?2 WHERE folder = ?1", [folder.number(), at]).unwrap();
    }

    /// Tests elsewhere: every gone file gone longer than a gone file waits, for `identify` to retire it.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn gone_long_ago_for_tests(&self) {
        self.db().execute("UPDATE files SET gone_at = gone_at - ?1 WHERE gone_at IS NOT NULL", [GONE_KEEP_SECS + 1]).unwrap();
    }

    /// Tests elsewhere: as a stop between the user data's move and its mark leaves it.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn not_followed_for_tests(&self) {
        self.db().execute("UPDATE track_moved SET followed = 0", []).unwrap();
    }
}

impl Catalogue {
    /// What follows its tracks (`cratarr_core::serve::notices::TracksFollowed`), as the top attaches it: Records' (decision 0115 point 4). Attached, it is told at
    /// once, so a write before is caught up. Blocking.
    pub fn attach_follow(&self, tx: &CatalogueTx, follow: std::sync::Arc<dyn cratarr_core::serve::notices::TracksFollowed>) -> Result<()> {
        if self.follow.set(follow.clone()).is_err() {
            return Ok(());
        }
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        Ok(follow.tracks_changed(tx, now())?)
    }

    /// What follows its files to their new keys (core's `FilesFollowed`), as the analyses' open step attaches it: their signals
    /// (OWN-1 S4). Once; a later one is ignored.
    pub fn attach_files_followed(&self, followed: std::sync::Arc<dyn cratarr_core::serve::notices::FilesFollowed>) {
        let _ = self.files_followed.set(followed);
    }

    /// Tracks retired or came back in `tx`, at `now`: what follows them is told, in the same transaction.
    pub fn tracks_changed(&self, tx: &rusqlite::Connection, now: i64) -> rusqlite::Result<()> {
        match self.follow.get() {
            Some(f) => f.tracks_changed(tx, now),
            None => Ok(()),
        }
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    impl Catalogue {
        /// Tests elsewhere: a file on a track, as the take leaves a record's copies.
        pub fn give_track_for_tests(&self, folder: FolderKey, rel: &str, track: i64) {
            self.db().execute("UPDATE files SET track = ?3 WHERE folder = ?1 AND rel = ?2", params![folder.number(), rel, track]).unwrap();
        }

    }
}
