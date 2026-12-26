//! The playlists (decision 0101 point 12): each one a row of its own, its entries rows of theirs. A Music folder's `.m3u`
//! files are brought in once (`import_playlists`), when the folder is first known. The store (`crate::playlists::Store`)
//! writes a `.m3u` copy out after each change and never reads one back.
//!
//! A playlist is known by its id everywhere outside its store (the API, Subsonic, the change log, favourites, its
//! spoken names), so a rename changes nothing there; its store addresses it by its owner and its name, unique per
//! owner whatever the case. The keys 0.15 knew it by (its name, `owner/name` another's) lead to its id
//! (`playlist_moved`). Every write matches the new lines to the entries kept (crate::playlist_ops: by order and
//! content), so an entry keeps its id and when it came, and is logged (decision 0087) in the same transaction. An
//! entry is the record's track (decision 0101 point 11), its line where its file was last seen: one whose file went is
//! kept, missing, with its track, and leads to the track's file again where it is found (`relink_playlists`).
#[cfg(any(test, feature = "test-utils"))]
use cratarr_domain::ids::PlaylistId;

#[cfg(any(test, feature = "test-utils"))]
use anyhow::Result;
#[cfg(any(test, feature = "test-utils"))]
use rusqlite::params;
use super::UserData;

pub const SCHEMA: &str = "
-- A playlist: its own id (`pl-` and 12 hex digits; a rename keeps it), whose (an account's name, '' the first
-- administrator's), its name, shared with everyone (decision 0051), when it was made and last changed (epoch s), and
-- once deleted when (epoch ms): kept so its Undo brings it back, for as long as removed entries are.
CREATE TABLE IF NOT EXISTS playlist (
  id TEXT PRIMARY KEY, owner TEXT NOT NULL, name TEXT NOT NULL, shared INTEGER NOT NULL DEFAULT 0,
  created INTEGER NOT NULL, changed INTEGER NOT NULL, gone INTEGER) WITHOUT ROWID;
CREATE UNIQUE INDEX IF NOT EXISTS playlist_named ON playlist (owner, name) WHERE gone IS NULL;
-- Its entries by their entry ids (crate::playlist_ops): the place (`n`, none once removed), the line (Music-relative:
-- where its file was last seen), its track (the record's track id as served, `tr-N`, decision 0101: whichever copy
-- plays; none while no file of it was ever found), when it came (epoch s; none for one held before the dates were kept), when it was last placed (an add or a move,
-- epoch ms; 0 for a line given its id by Cratarr), and once removed when (`gone`, epoch ms) and the entry before it
-- then (`after`).
CREATE TABLE IF NOT EXISTS playlist_item (
  playlist TEXT NOT NULL, entry TEXT NOT NULL, n INTEGER, line TEXT NOT NULL, track TEXT, added INTEGER,
  placed INTEGER NOT NULL DEFAULT 0, gone INTEGER, after TEXT, PRIMARY KEY (playlist, entry)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS playlist_item_gone ON playlist_item (gone);
-- The keys 0.15 knew a playlist by (its name; `owner/name` another account's; a Subsonic id's name from before a
-- rename), each leading to its id.
CREATE TABLE IF NOT EXISTS playlist_moved (old TEXT PRIMARY KEY, id TEXT NOT NULL) WITHOUT ROWID;
-- When the `.m3u` files were brought in (epoch s), and how many playlists came: once.
CREATE TABLE IF NOT EXISTS playlist_import (one INTEGER PRIMARY KEY CHECK (one = 1), at INTEGER NOT NULL, found INTEGER NOT NULL);
";

/// Its tables made: its owner's start on the user data file (`open_steps`).
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::schema_step!("creating the playlists' tables", SCHEMA);

impl UserData {
    /// A key 0.15 knew a playlist by, leading to `id`, as 0.16's bringing in kept it (a test's 0.17 store; SCENARIOS-DC1b UG3).
    #[cfg(any(test, feature = "test-utils"))]
    pub fn moved_for_tests(&self, old: &str, id: &PlaylistId) -> Result<()> {
        // SE2: the playlists' playlist_moved written here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        self.userdata_file.write_blocking(|tx| Ok(tx.execute("INSERT OR REPLACE INTO playlist_moved (old, id) VALUES (?1, ?2)", params![old, id.as_str()])?))?;
        Ok(())
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {

    pub fn v(x: &[&str]) -> Vec<String> {
        x.iter().map(|s| s.to_string()).collect()
    }
}
