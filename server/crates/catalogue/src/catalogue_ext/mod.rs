//! Catalogue's methods on the catalogue, as an extension trait the move made.

pub mod adding;
pub mod folders;
pub mod identify;
pub mod record_glue;
pub mod records;
pub mod served;
use cratarr_domain::ids::FolderKey;

use anyhow::Result;
use rusqlite::{OptionalExtension, params};

use cratarr_store::catalogue::{Catalogue, PRESENT_F};
use cratarr_core::db::file::CatalogueTx;
use crate::changed_files::Changed;
use crate::index_log::floor_in;
use crate::index_log::rev_in;
use rusqlite::Connection;
use std::collections::BTreeMap;
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use cratarr_store::catalogue::normalise::FolderRules;
use cratarr_store::files::FAILED;
use cratarr_store::files::PENDING;
use cratarr_store::catalogue::PRESENT;
use cratarr_store::files::READ;
use cratarr_core::now;
use crate::tags;
use crate::walk;
use crate::catalogue_ext::served::FREE_OF_ROOM;
use crate::catalogue_ext::served::HELD_BY_ORIGINAL;
use crate::catalogue_ext::served::SHARED_WITH;
use cratarr_store::catalogue::parts::identify::REMEMBER;
use crate::files::taken_by;
use crate::folders::FOLDER_WAS;
use crate::folders::HELD;
use crate::folders::THROUGH;
use cratarr_store::catalogue::parts::folders::InUse;
use crate::catalogue_in_use::CatalogueInUse;
use std::collections::HashMap;
use crate::catalogue::identity;
use cratarr_store::catalogue::parts::identify::GONE_KEEP_SECS;
use cratarr_store::catalogue::parts::identify::Identified;
use cratarr_store::catalogue::Remembered;
use std::sync::Arc;
use crate::catalogue_folder_rules::CatalogueFolderRules;

/// A file's artist tags out of the library's sight (`artist_tags_set_aside`): its folder, then each tag's name and value in order.
pub type TagsAside = (i64, Vec<(String, String)>);

/// What catalogue asks of the catalogue.
pub trait CatalogueExt {
    /// `f` on a connection of its own, beside a writer in the middle of something long; in memory, the catalogue's own. Blocking.
    fn beside<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T>;
}

/// What changed, and telling it.
pub trait CatalogueChanges {
    /// What changed of the files since the marks were last cleared (S4.14), on a reader. Blocking.
    fn changed_files(&self) -> Result<Changed>;

    /// Every file right in these folders marked, as a trigger marks them (the sizing harness's build where it changed, S4.19);
    /// how many. Blocking.
    fn mark_changed_in(&self, tx: &CatalogueTx, dirs: &[(cratarr_domain::ids::FolderKey, String)]) -> Result<usize>;

    /// The `seq` the marks go up to now (none marked: 0): what a read made after it reflects. Blocking.
    fn changed_upto(&self) -> Result<i64>;

    /// The marks up to `upto` cleared, once what they marked is built (a file marked again since keeps its later mark). Blocking.
    fn clear_changed(&self, tx: &CatalogueTx, upto: i64) -> Result<()>;

    /// Where the library's change log stands. Blocking.
    fn index_rev(&self) -> Result<i64>;

    /// The lowest rev a device can go on from. Blocking.
    fn index_floor(&self) -> Result<i64>;

    /// Rows Cratarr changed itself, outside a pass (files read again, a record's files moved, other track ids given):
    /// the library is told to build at once, not at its next check (a record moved and moved back by Undo was listed
    /// where it no longer was for up to a minute, 2026-11-01). Told once a whole change is done (a record's files moved
    /// one by one: after the last), so the library never shows half of one.
    fn changed_outside_pass(&self);

    /// [`Catalogue::changed_outside_pass`] once `tx` has committed (S11): what a write function handed its caller's
    /// transaction asks, so the readers are told only of rows they can read, after whatever else that transaction joins.
    fn told_after_commit(&self, tx: &CatalogueTx);

    /// What a write tells outside the file once it has committed, as a handle its after-commit work owns (S11,
    /// `Tx::after_commit`): the same readers, folders, loop and counts as this catalogue's.
    fn telling(&self) -> folders::Telling;

    /// How many times the rows were told changed (a pass ended, or `changed_outside_pass`): a look that read a lower count has not
    /// seen the change since (RF8).
    /// How many rows were written to what the crates' facts are read from since the start (`count_facts_writes`): a stamp of the
    /// files' facts, which a reader keeping an answer about them keys it by (SCENARIOS-DC1b IS2: Insights).
    fn facts_stamp(&self) -> u64;
}

/// The folders in use: their ids, paths and tag rules.
pub trait CatalogueFolders {
    /// Every folder the catalogue knows, in use or parked, by its path: its id for life (CU17: what a library of Cratarr's own is named
    /// by). A folder parked before ids for life, with none, is left out.
    fn ids_by_path(&self) -> Result<std::collections::BTreeMap<String, i64>>;

    /// The id for life of a folder whose own place shows nothing and whose files are at `path` (a mount moved outside Cratarr,
    /// LI15 (a)): a library added at `path` is that folder again. `taken`: the ids libraries hold already. Blocking.
    fn moved_here(&self, path: &str, taken: &[i64]) -> Result<Option<i64>>;

    /// Where a file a run wrote at `path`, `at` (epoch seconds), lies now (CU17, LI5's Undo across a Change folder; AMENDMENTS
    /// 2026-11-21 23:32 and 23:50): under the folder whose path held it then (its path at that moment, from `FOLDER_WAS`: the first it
    /// left after `at`, else the one it has), at that folder's path now; an exchange of two paths names each its own. Blocking.
    fn path_now(&self, path: &Path, at: i64) -> Result<served::FileNow>;

    fn folders(&self) -> InUse;

    /// Each folder's tag rules (OQ-GEN-22), as last set: the crates' facts split each file's words fields by its own.
    fn folder_rules(&self) -> FolderRules;

    /// Each folder's tag rules from now on (the library sets them at a start and the served library at each check, so a
    /// library's rules saved in Settings reach the crates' facts at their next read).
    fn set_folder_rules(&self, rules: FolderRules);

    /// How many tracks each folder in use holds (decision 0044: a folder's row), with its path.
    fn tracks_per_folder(&self) -> Result<Vec<(PathBuf, u64)>>;

    /// Use these folders, each by its id for life (0101 point 1, the owner 2026-11-04): a folder in use keeps its id, one
    /// that comes back takes its own id again, and a new one takes an id never given before (`InUse`). A folder whose
    /// path changed keeps its id and rows when the same files are there under the new path (a mount moved, say `/music`
    /// to `/media/Music`), and nothing is read again: named in the same breath, or after a start found it not there and parked
    /// it.
    ///
    /// A folder that is no longer in use is parked, not forgotten: its rows (files, tags, links to the servers' ids)
    /// move to a negative id and keep their track ids, and nothing counts them while parked. Back in use, with its files
    /// where they were, it picks them up again under its own id: the same track ids, only changed files read again. A
    /// source switched off and on (2026-10-15) cost Incoming its links and its track ids before this. A parked folder is
    /// forgotten only when other files are found at its path, never for its age: what it holds is listeners', and how long a
    /// drive stays in a drawer says nothing of whether it comes back. "The same files" is more than half
    /// of a sample spread over the folder: one album gone while it was away forgets nothing (rows go one by one, once the
    /// walk misses them), and nothing at all there is no other files, but a mount not up (`holds_nothing`).
    fn set_folders(&self, tx: &CatalogueTx, folders: Vec<PathBuf>) -> Result<()>;

    /// A folder whose files are not where it was, nor anywhere wanted (`set_folders`): its tracks retired where no other folder
    /// has them, its rows and its id gone. In the caller's transaction.
    fn forget_folder(&self, tx: &CatalogueTx, p: i64, now_s: i64) -> Result<()>;

    /// Each of `paths` an id for life (CU17, R3/R4): a folder's own where it has a row (in use, or parked with its `home`); else a
    /// parked row of its own whose `home` is an id never given before (above `folder_top`, raised with it), so a library chosen whose
    /// folder never placed, or whose mount is down, is named by an id from now on, and its files come under it when they appear. One
    /// transaction; a path given again takes the same id.
    fn give_ids(&self, tx: &CatalogueTx, paths: &[String]) -> Result<()>;

    /// Where a file is in the catalogue's terms: its folder's id and its path there; None outside them.
    fn place_of_path(&self, path: &Path) -> Option<(i64, String)>;
}

/// The pass over the disk: walking and reading tags.
pub trait CatalogueScan {
    /// Ask for a pass now.
    /// When the last background pass finished, epoch seconds.
    #[cfg(any(test, feature = "test-utils"))]
    fn last_pass(&self) -> Option<i64>;

    /// What the background pass is doing now, if anything (see `Progress::doing`).
    fn doing(&self) -> Option<String>;

    fn work(&self, n: u64);

    fn poke(&self);

    fn set_doing(&self, doing: Option<String>);

    /// Walk every folder and record what is new, changed or gone. Returns problems (unreadable folders, and those that read
    /// as empty where they had files). Blocking.
    fn walk_all(&self) -> Vec<String>;

    /// A walk's files recorded (new, changed, back, gone), unless the walk's guard holds it (CU17, LS6; R19a): a walk that misses
    /// more than a tenth of the folder's files at once and at least 10 (`cratarr_catalogue::folders::held_back`), of a main library's or own music's
    /// folder, or of any folder at its first walk after a person's Change folder (`GUARD`); and an empty walk of any folder that had
    /// files, as a mount that is down reads as nothing. Held, nothing of it is recorded (no row gone, none new, no link let go) and
    /// `held:<id>` says how many it missed, since its first; a walk that goes through clears both. What it missed, if held. What
    /// Keep and Delete leave behind them (gone and trashed rows) counts for nothing. Blocking.
    fn record_walk(&self, tx: &CatalogueTx, folder: FolderKey, found: &[walk::Found], unread: &[String]) -> Result<Option<u64>>;

    /// Whether `folder` reads empty now, as `record_walk` would hold its walk for it: its share is not up. One that cannot be read counts
    /// so. A walk let through (`let_walk_through`) leaves it none to miss. Blocking.
    fn reads_empty(&self, folder: FolderKey) -> Result<bool>;

    /// The folder's cover files as the walk found them, written only where they differ from what was kept (a pass that
    /// finds them as they were changes nothing). Blocking.
    fn record_covers(&self, tx: &CatalogueTx, folder: FolderKey, found: &[walk::Found]) -> Result<()>;

    /// Read the tags of up to `n` files waiting for it, then of those due a better reader's read (T-CRED-26). Returns how many
    /// were handled. Blocking.
    fn read_tags_batch(&self, n: usize) -> Result<usize>;

    /// Up to `n` files waiting for their tags to be read, then those due a better reader's read. Blocking.
    fn tags_todo(&self, n: usize) -> Result<Vec<(i64, String)>>;

    /// Files Cratarr wrote itself (0.9.7: Renumber, a cover set or uploaded or undone, a tempo; the owner, 2026-10-26),
    /// read again now rather than at the next pass: each one's new size and time noted, its analysis and beats carried
    /// over (their audio is as it was), its tags read; then the library is told to build at once. Files the catalogue
    /// does not know are left to the pass. How many were read. Blocking.
    fn reread(&self, paths: &[PathBuf]) -> Result<usize>;

    /// The tags of these files read, and kept: how many were handled, and of them how many read otherwise than kept. A file whose
    /// named tags read as they are kept keeps its rows (T-CRED-26: it owes no change-log row), and is due no re-read now. Blocking.
    fn read_tags(&self, tx: &CatalogueTx, todo: Vec<(i64, String)>) -> Result<(usize, usize)>;

    /// They are gone, on a held library (SCENARIOS-LS LS03; the owner: the next scan goes through once): `folder`'s next walk is
    /// recorded whatever it misses, once. False for a folder the guard doesn't hold. Blocking.
    fn let_walk_through(&self, tx: &CatalogueTx, folder: FolderKey) -> Result<bool>;

    fn status(&self) -> Result<folders::Status>;
}

/// What the files' tags say.
pub trait CatalogueTags {
    /// Every present file's values of these named tags: (folder, path, name, value). Blocking.
    fn tag_values(&self, names: &[&str]) -> Result<Vec<(i64, String, String, String)>>;

    /// The artist tags of each file a live track keeps out of sight (RF16, the review of run 13, SA1): in a trash, in a parked
    /// library, or gone a while, each file's `artist`, `artists`, `albumartist` and `albumartists` values in their order. What retention
    /// keeps an artist by beside the library's credits, which leave those files out, so an Undo or a library brought back finds its
    /// guests as themselves. Each with its folder, whose library's tag rules read it (OQ-GEN-22). On a reader where there is
    /// one. Blocking.
    fn artist_tags_set_aside(&self) -> Result<Vec<TagsAside>>;

    /// A copy's audio files (catalogue folder `folder`, under `dir`; all of it where `dir` is empty), present, each with its track
    /// and its numbers as its tags give them (S.1, T5). On a reader where there is one. Blocking.
    fn numbers_under(&self, folder: FolderKey, dir: &str) -> Result<Vec<(Option<i64>, identity::FileNumbers)>>;

    /// The audio files of one album folder (`dir`, relative to `folder`) with all their named tags, in path order:
    /// what Keep names the files from (decision 0013). Read-only; blocking.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn album_tags(&self, folder: FolderKey, dir: &str) -> Result<Vec<(String, Vec<(String, String)>)>>;

    /// One copy's audio files as Replace pairs them (RF2): each present file under `dir` of catalogue folder `folder`, in path order,
    /// with its named tags (`album_tags`) and its length where read (`album_lengths`). On a reader, never the writer's lock: the
    /// Library and Health ask it of copies waiting while a build runs. Blocking.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn copy_read(&self, folder: FolderKey, dir: &str) -> Result<Vec<(String, Vec<(String, String)>, Option<u64>)>>;

    /// Every present file's values of the tags named in `names`, by (folder, path): what the files hold of what Cratarr
    /// writes into them (decision 0092, `app::file_facts`). Read-only; blocking.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn named_values(&self, names: &[&str]) -> Result<HashMap<(i64, String), HashMap<String, Vec<String>>>>;

    /// Every audio file of `folder` with its tags named in `names`, in path order: what a library's naming template is
    /// judged from (decision 0013). Read-only; blocking.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn folder_tags(&self, folder: FolderKey, names: &[&str]) -> Result<Vec<(String, Vec<(String, String)>)>>;

    /// A file's genres (an album's, a track's sheet, the analysis' tempo rules): each genre tag split by the one split, by its
    /// folder's library encoding, each once as first met, as the crates' facts read them (0.18.4: one TCON "A;B;C" was read
    /// as one genre). Blocking.
    fn genres_of_file(&self, folder: FolderKey, rel: &str) -> Vec<String>;
}

/// Another server's items and the files they are.
pub trait CatalogueLinks {
    /// Link a server's tracks to files. `stamp` marks them as seen in this pass. Blocking.
    fn record_links(&self, tx: &CatalogueTx, source: &str, library: &str, links: &[(String, i64, String)], stamp: i64) -> Result<()>;

    /// After a full listing: forget this library's links not seen in it. Blocking.
    fn forget_unseen(&self, tx: &CatalogueTx, source: &str, library: &str, stamp: i64) -> Result<usize>;

    /// The track a server's item id stands for (decision 0012), when the item is linked to a file the catalogue
    /// counts. Cratarr's own source (decision 0032) needs no links: its ids are the track ids. Blocking.
    ///
    /// Its answer is a track, never a bare number (I3):
    ///
    /// ```compile_fail
    /// # use cratarr_catalogue::catalogue_ext::CatalogueLinks;
    /// fn asked(cat: &cratarr_store::catalogue::Catalogue) -> Option<i64> {
    ///     cat.track_of_source("cratarr", "tr-3")
    /// }
    /// ```
    ///
    /// ```no_run
    /// # use cratarr_catalogue::catalogue_ext::CatalogueLinks;
    /// fn asked(cat: &cratarr_store::catalogue::Catalogue) -> Option<cratarr_domain::ids::TrackId> {
    ///     cat.track_of_source("cratarr", "tr-3")
    /// }
    /// ```
    fn track_of_source(&self, source: &str, item: &str) -> Option<cratarr_domain::ids::TrackId>;

    /// The file a server's item names (decision 0012): for another server its link says one file, whichever copy that is;
    /// Cratarr's own ids name a track, so any present file. Blocking.
    fn place_of_source(&self, source: &str, item: &str) -> Option<(i64, String)>;

    /// A track's item id on a server (decision 0012), when it is linked. Blocking.
    fn source_id_of(&self, source: &str, track: cratarr_domain::ids::TrackId) -> Option<String>;
}

/// One file: whether it is there, its size, length and format.
pub trait CatalogueFiles {
    /// A present file's size and mtime (what an analysis is checked against). Blocking.
    fn file_stamp(&self, folder: FolderKey, rel: &str) -> Option<(u64, i64)>;

    /// Whether a file is in the catalogue (used to find where a server's paths lie). Blocking.
    fn has_file(&self, folder: FolderKey, rel: &str) -> bool;

    #[cfg(any(test, feature = "test-utils"))]
    fn files_newest_first(&self) -> Result<Vec<(i64, String, Option<i64>)>>;

    /// A file's format ("FLAC", "MP3", …) and bit rate (kb/s) as read, when known: an export's estimates (decision
    /// 0058). Blocking.
    fn format_of(&self, folder: FolderKey, rel: &str) -> (Option<String>, Option<u32>);

    /// Whether the catalogue has a row for this path, present or gone (a row Cratarr moves must not land on one).
    /// Blocking.
    fn has_row(&self, folder: FolderKey, rel: &str) -> bool;

    /// Every present file of a track, by folder and path: a file in each copy of it. Blocking.
    fn files_of(&self, track: cratarr_domain::ids::TrackId) -> Vec<(i64, String)>;

    /// A file's length as read from it (milliseconds), when known.
    /// How long a file's sound is as the analysis decoded it whole (ms), where it has (0.9.14, Health's fixes).
    fn heard_ms(&self, folder: FolderKey, rel: &str) -> Option<i64>;

    /// Files whose sound, as the analysis decoded it whole, ends more than `slack_ms` before the length they give
    /// (0.9.14, Health), or the one at `only` (its folder and path) where its does: worst first, with their folder, path, given length
    /// and heard length (ms).
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn shorter_than_heard(&self, slack_ms: i64, only: Option<(i64, &str)>) -> Result<Vec<(i64, String, PathBuf, i64, i64)>>;

    fn duration_of(&self, folder: FolderKey, rel: &str) -> Option<u64>;

    /// Where a track's file is, or was last seen while it is away (gone, not yet retired). Blocking.
    fn file_of_any(&self, track: cratarr_domain::ids::TrackId) -> Option<(i64, String)>;
}

/// Files with a problem, and tracks with no file.
pub trait CatalogueProblems {
    /// Files with a problem, worst first ("broken", then damaged tags, …), at most `each` of every kind: a kind past
    /// the others' files still has its own (2026-11-02: one cap over all kinds left the last kind on Home with none,
    /// and its Health panel said it was no longer a problem). Blocking.
    /// The files with one kind of problem, by folder and line. Blocking.
    fn with_issue(&self, kind: &str) -> Result<Vec<(i64, String)>>;

    fn problems(&self, each: usize) -> Result<Vec<folders::Problem>>;

    /// The problems of these files of a folder (0.14, a record's own Health): those that have one, in their order.
    fn problems_in(&self, folder: FolderKey, rels: &[String]) -> Result<Vec<folders::Problem>>;

    /// What the catalogue knows of and has no file for: libraries out of use, tracks with nothing but files gone a while, and
    /// tracks retired that nothing took. Blocking.
    fn missing(&self) -> Result<folders::Missing>;

    /// Gone, or All gone, on Health's Missing music (SCENARIOS-LS LS02; the owner: retire now): each of `tracks` whose files are
    /// all gone retires at once, as its day passing would retire it, what it was kept and its gone rows let go; its plays, hearts
    /// and ratings stay on its id, and a file of it found again takes the id back (0101). Skipped: one with a file, one retired or
    /// taken already, one with a row in a parked library. Answers how many retired. Blocking.
    fn retire_gone(&self, tx: &CatalogueTx, tracks: &[i64]) -> Result<usize>;
}

/// Files Cratarr itself moves, copies or replaces, and the room they take.
pub trait CatalogueMoves {
    /// The files Cratarr placed in catalogue folder `folder`, while as placed (T-COU-17): what says nothing of its copy's picture
    /// (T-COU-15, T-COU-22). Blocking.
    fn placed_as_placed(&self, folder: FolderKey) -> Result<std::collections::HashSet<String>>;

    /// Tests elsewhere: a file rewritten in place, as a tag write's row update leaves it (`carry_over`, C39): its new size and time,
    /// and a copy that shared its original's blocks shares them no more.
    #[cfg(any(test, feature = "test-utils"))]
    fn rewrite_for_tests(&self, folder: FolderKey, rel: &str, size: u64, mtime: i64);

    /// Whether an album action is moving a copy's files now.
    fn copies_are_moving(&self) -> bool;

    /// The catalogue's copy of files Cratarr copied (C39, Copy to): each copy's rows made from its original's (`files`, `tags`,
    /// `analysis`, `analysis_shape`, `analysis_band_wave`, `beat_this`; no `source_ids`, which name the original's place at another server), so the walk
    /// finds it known, read and analysed, on the same tracks: one album, two copies. A copy shares its original's blocks
    /// (`files.shared`) as `moves::copy` said; it came now. Rows a walk made there first give way, as `rekey`'s do. Each copy as
    /// (its original, the copy, shared); all in one transaction. How many were copied. Blocking.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn copy_rows(&self, tx: &CatalogueTx, copies: &[((i64, String), (i64, String), bool)]) -> Result<usize>;

    /// The copies outside catalogue folder `main` sharing their blocks with an original kept in one of the folders `kept` (C41,
    /// the backup's list; T2b): present, and `SHARED_WITH` it. A copy whose original left, or was replaced or rewritten since
    /// (T2), is its own, and is not listed. `main` none of the folders (-1): every copy the backup's rule covers, Music's too. In
    /// folder and path order. Blocking.
    fn shared_copies(&self, main: i64, kept: &[i64]) -> Result<Vec<(i64, String)>>;

    /// Of the files `rels` in catalogue folder `folder` (copies), those that are their album's only copy of their bytes (RF5): a
    /// track's file whose bytes no original in one of the folders `kept` holds any more (`HELD_BY_ORIGINAL`: deleted, emptied from
    /// its trash, rewritten, replaced, moved out of the kept libraries, or its library out of use). A file with no row or no track
    /// (a cover) is none. In `rels`' order. Blocking.
    fn only_copies(&self, folder: FolderKey, rels: &[String], kept: &[i64]) -> Result<Vec<String>>;

    /// Room's rows (AL01, R.0), every account's at once (AL01.11): one statement, on a reader of its own where there is one (never
    /// the writer's lock), naming no `analysis_shape`. The bytes of the present files in each own-music folder of `own` that are
    /// not free of room (`FREE_OF_ROOM`, with the main libraries `main`), by folder; and each copy of the records `asked` in the
    /// Incoming folders `incoming` (a record's present files in one folder of one library), with when its first file came and its
    /// bytes. Blocking.
    fn room_rows(&self, own: &[i64], main: &[i64], incoming: &[i64], asked: &[i64]) -> Result<folders::RoomRows>;

    /// The bytes in the trashes of these catalogue folders (AL03.3): every file Cratarr moved into one, not emptied yet. One statement,
    /// on a reader where there is one. Blocking.
    fn trash_bytes(&self, folders: &[FolderKey]) -> Result<u64>;

    /// Rows Cratarr moved into a trash (Replace: the old files into Music's trash; before 2026-10-16, Incoming's):
    /// they follow, marked trashed with the trash token, so they retire when the trash is emptied. Blocking.
    fn move_into_trash(&self, from: (i64, &str), to: (i64, &str), token: &str) -> Result<usize>;

    /// The rows under `from` (a file, or a folder and everything in it) now live under `to`. `trashed` is set on them.
    /// A walk can have seen the files at `to` first (they moved before this was called) and made rows of its own
    /// there, with new track ids: those go, and the moved rows, with their track ids, take their place.
    fn rekey(&self, tx: &CatalogueTx, from_folder: i64, from: &str, to_folder: i64, to: &str, trashed: Option<&str>) -> Result<usize>;

    /// Give files these track ids, all or none (Replace: a new file takes over an old one's id and the old file lets go
    /// of it; Undo gives them back). `None` lets go. Absolute values, so safe to repeat. An Undo from before a take names
    /// what the take retired: it lands on the record's track, or it would split the record again (CR4). Blocking.
    fn set_tracks(&self, tx: &CatalogueTx, files: &[((i64, String), Option<i64>)]) -> Result<()>;

    /// The file arriving at `path` (not walked yet: a better copy Cratarr is putting in its old one's place, or its Undo)
    /// takes `track` when it is identified, rather than a rule's match or a new id (0101 point 11: a better copy hands
    /// its id over as Replace does); `replaced`, the file that held it there, lets go once gone. Both callers place within
    /// one folder. Forgotten after a day unclaimed. Blocking.
    fn hand_over(&self, tx: &CatalogueTx, path: &Path, replaced: &Path, track: i64) -> Result<()>;

    /// A file's analysis and beats carried over to its new size and time (its audio as it was), and the file noted as
    /// changed, its tags to read again; a copy that shared its original's blocks shares them no more (C39: a tag write makes a
    /// file of its own). Blocking.
    fn carry_over(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, before: (u64, i64), after: (u64, i64)) -> Result<()>;
}

/// A track's id for life: given, followed, remembered.
pub trait CatalogueTracks {
    /// The records whose present files lie under `dir` in catalogue folder `folder` (a copy there, T-COU-14). Blocking.
    fn records_under(&self, folder: FolderKey, dir: &str) -> Result<Vec<i64>>;

    /// Give every identified file a track id: a new file that is a gone one moved (by the rules of
    /// `identity::match_moves`) takes its id, else one that is a retired track takes that id back (0101); any other gets a
    /// new one. Files whose tags are not read yet wait. Gone
    /// files nobody claimed within `GONE_KEEP_SECS`, and trashed files whose trash was emptied, retire their ids.
    /// Returns (moves recognised, new ids). Blocking.
    fn identify(&self, tx: &CatalogueTx) -> Result<(usize, usize)>;

    /// Every track not retired, its files listed or parked with their library. Blocking.
    fn tracks_alive(&self) -> Result<Vec<i64>>;

    /// Whether any track is not retired (W2): a library that credits nobody while there is one read no rows. Blocking.
    fn holds_live_tracks(&self) -> Result<bool>;

    /// The tracks taken whose user data has not followed yet: (what went, what took it). Blocking.
    fn tracks_to_follow(&self) -> Result<Vec<(i64, i64)>>;

    /// What `tracks_to_follow` gave has been followed. One taken again meanwhile has another row now, and waits. Blocking.
    fn tracks_followed(&self, tx: &CatalogueTx, moved: &[(i64, i64)]) -> Result<()>;

    /// Every track taken, and what took it: what other stores' ids go by. Blocking.
    fn moved_tracks(&self) -> Result<HashMap<i64, i64>>;

    fn remembered(&self, track: i64) -> Option<Remembered>;

    /// The track id of a file, once it has one. Blocking.
    fn track_of(&self, folder: FolderKey, rel: &str) -> Option<i64>;

    /// A file's stable track id as served (`tr-N`, 0101): the record's track, whichever copy the file is (amended
    /// 2026-11-04), by the library it is in (its root as set) and its path there. None: no file there with a track yet,
    /// or no such library in use. Blocking.
    fn track_by_path(&self, folder: &str, rel: &str) -> Option<String>;

    /// What a track is or was (0101 point 11: a missing entry shows it): its title, artist, album, MusicBrainz recording
    /// and length, from its file while it has one (here, or gone a while), else as kept when it retired. None: no such
    /// track. Blocking.
    fn record_of_track(&self, track: cratarr_domain::ids::TrackId) -> Option<i64>;

    /// What a few folders' albums can settle alone: a track with no record takes the one its album's tracks say. Nothing
    /// is born and nothing moves, as both need every album there is: a new folder held against a few would be a record
    /// of its own for life. The next record pass does the rest. The tracks given a record. Blocking.
    fn join_records(&self, tx: &CatalogueTx, albums: &[served::AlbumCopy]) -> Result<usize>;

    /// The song an id stands for now: one a take retired names the track that took it, and a queue or an app's list can hold
    /// it long after (`listener::song` plays it). Any other id is as given. Blocking.
    fn song_now(&self, id: &str) -> String;

    /// When a track was first seen, epoch seconds: when it came into the library.
    fn born_of(&self, track: cratarr_domain::ids::TrackId) -> Option<i64>;

    /// When a subject was forgotten (RT01): its tombstone, by which a link to it answers "no longer known". None: never
    /// forgotten. On a reader. Blocking.
    fn forgotten_at(&self, subject: &str) -> Result<Option<i64>>;
}

/// The crates' facts: the version kept and when it is built.
pub trait CatalogueCrateFacts {
    /// Tests elsewhere: how long the facts kept took (seconds, `Kept::took`): what spaces the next build; none kept, none.
    #[cfg(any(test, feature = "test-utils"))]
    fn facts_took_for_tests(&self) -> Option<i64>;

    /// The facts as a request reads them (SCENARIOS-S3.1, H2): the last complete version at once, its rebuild begun behind where
    /// due; none kept, `FactsPreparing`, never a wait for the job (ruling 5: the job may wait for the whole-library turn that
    /// request holds). Blocking.
    fn crate_facts_for_request(&self) -> Result<Arc<Vec<cratarr_rules::crates::Facts>>>;

    /// A build failed at `now`, tried with `stamps`, for `error`: one more in the run, kept with the error's first line (FB2).
    fn facts_failed(&self, stamps: Option<cratarr_domain::facts_due::Stamps>, error: &str, now: i64) -> cratarr_domain::facts_due::Failed;

    /// A build succeeded: the run of failures over (FB4).
    fn facts_succeeded(&self);

    /// The facts failing to build `FAILING` times in a row or more, as Health says it (FB4); none otherwise.
    fn facts_failing(&self) -> Option<cratarr_domain::facts_due::Failing>;

    /// The crates' facts: the files present in every folder in use (decision 0024: a crate draws from every library
    /// switched on), newest first, each as its playlist line (`line_of`) with its folder and what the crates' axes
    /// test: genres, year, BPM, AudioMuse's. The last complete version, at once, never built here; the watcher woken,
    /// which rebuilds them behind where they are due. None: none built yet (a request answers that they are being
    /// prepared). SCENARIOS-S3.1.
    fn crate_facts_kept(&self) -> Option<Arc<Vec<cratarr_rules::crates::Facts>>>;

    /// The one similarity's core over these facts, where they are the version kept (a2: built with them); none for another version's.
    fn crate_core_of(&self, facts: &Arc<Vec<cratarr_rules::crates::Facts>>) -> Option<Arc<cratarr_rules::crates::AlikeCore>>;

    /// The room the next facts build waits for (the owner 2026-11-29, "one big build at a time"): how far the last one's memory
    /// went above its start; none built yet, none.
    fn facts_need_mb(&self) -> u64;

    /// Whether a version of the facts is built: what health says (`facts`), from what is kept, no store read.
    fn facts_ready(&self) -> bool;

    /// The watcher's wake (the crates' facts job, SCENARIOS-S3.1), set once at the start, told at each read of the kept version with
    /// the catalogue read. With none set, nothing builds the facts.
    fn set_facts_hook(&self, wake: Box<dyn Fn(&Catalogue) + Send + Sync>);

    /// `let_go` told each time a new version of the facts is swapped in, after the version before is dropped: what keeps results
    /// over a version lets go of the one gone, so no cache holds a version's parts after it (its sounds, its layers). One per
    /// `name`: told again under a name it holds, it is kept once.
    fn on_facts_swapped(&self, name: &'static str, let_go: Box<dyn Fn() + Send + Sync>);

    /// Each `on_facts_swapped` told, outside the facts' lock (one may read the facts kept).
    fn tell_facts_swapped(&self);

    /// Whether a watcher builds the facts (its hook set): with none, nothing does.
    fn facts_watched(&self) -> bool;

    /// Its library's first check ended (`Serve::refresh`): the facts looked at now, so their first build follows at once.
    fn library_checked(&self);

    fn wake_facts(&self);
}

/// A playlist's lines and the files they name.
pub trait CatalogueLines {
    /// The server's id of the file each playlist line names (`place_of_line`), in order. Blocking.
    fn line_track_ids(&self, source: &str, lines: &[String]) -> Result<Vec<Option<String>>>;

    /// The playlist lines of the files these server track ids are, in any folder in use (`line_of`); ids not known are
    /// left out. Cratarr's own id is a track: its one line, as the crates know it (`row_line`). Blocking.
    fn lines_of(&self, source: &str, ids: &[String]) -> Result<std::collections::HashSet<String>>;

    /// A file's playlist line (`place_of_line` the other way round): its path relative to the Music folder (folder 0);
    /// one in another folder climbs out of it ("../lidarr-music/X/01.flac", an Incoming track). `None` for a folder
    /// not in use, or one there is no way to from the Music folder.
    fn line_of(&self, folder: FolderKey, rel: &str) -> Option<String>;

    /// A track's playlist line as the crates' facts have it (`read_crate_facts`): its row copy's. A line written now goes by
    /// this, as the lowest folder can be someone's own music or a copy waiting in Incoming. Blocking.
    fn row_line(&self, track: cratarr_domain::ids::TrackId) -> Option<String>;

    /// The file a playlist line names, on the disk (`place_of_line`): Music's, or another folder's for a line that
    /// climbs out of it.
    fn path_of_line(&self, line: &str) -> Option<PathBuf>;

    /// Where a playlist line points: (folder, rel). Lines are relative to the Music folder (the first in use,
    /// `InUse::first`); a line for a file in another folder climbs out of it ("../lidarr-music/X/01.flac", an Incoming
    /// track). None for a line that lands in no folder of the catalogue.
    fn place_of_line(&self, line: &str) -> Option<(i64, String)>;

    /// A crate's lines, each with its track as the crates' facts have it, as they are to be read now: a line whose file is there,
    /// itself; else its track followed to the track that took it (`track_moved`) and to where that lies (`row_line`), so a file
    /// moved since the facts were built never shows as a row with no track (SCENARIOS-S3.1's version, the move followed at once);
    /// with nothing to follow, itself. Blocking.
    fn lines_now(&self, lines: &[(String, Option<i64>)]) -> Result<Vec<String>>;

    /// The stable track id a playlist line names, as served: where the line points ([`Self::place_of_line`]), then that
    /// file's track. Blocking.
    fn track_of_line(&self, line: &str) -> Option<String>;
}

/// The rows the served library and lists are built from.
pub trait CatalogueServedRows {
    /// The albums' gains reader attached; none on a catalogue no server has (a test's own): its rows hold no album's gains.
    fn gains(&self) -> Option<&dyn cratarr_core::gains::AlbumGains>;

    /// What the catalogue knows of each of these files of a folder, in order. Blocking.
    #[cfg(any(test, feature = "test-utils"))]
    fn file_rows(&self, source: &str, folder: FolderKey, rels: &[String]) -> Result<Vec<served::FileRow>>;

    fn rows_at(&self, source: &str, places: &[Option<(i64, String)>]) -> Result<Vec<served::FileRow>>;

    /// One row per album directory in `folder`: track count, formats, lowest bitrate, length, and the album tags
    /// Incoming needs to recognise an album that is already in the library. Read-only; blocking.
    fn album_facts(&self, folder: FolderKey) -> Result<Vec<served::AlbumFact>>;

    /// Every file in `folder` with the facts Insights counts: format, bitrate, length, size and the tags named in
    /// `TrackRow::TAGS` (raw values, not split). Read-only; blocking.
    fn track_rows(&self, folder: FolderKey) -> Result<Vec<served::TrackRow>>;

    /// Every present file of `folder` with what the OpenSubsonic library is built from (decision 0030): its Cratarr track
    /// id and when that was first seen, the file's facts, and the tags named in `ServedRow::TAGS` in the file's order.
    /// Read-only; blocking.
    fn served_rows(&self, folder: FolderKey) -> Result<Vec<served::ServedRow>>;

    /// The served rows of the files right in `dir` of `folder` (0.9.8: the library builds just those again).
    fn served_rows_in(&self, folder: FolderKey, dir: &str) -> Result<Vec<served::ServedRow>>;

    /// Each folder's cover files as a print (`cover_prints`).
    fn cover_prints(&self) -> Result<HashMap<(FolderKey, String), served::CoverDir>>;

    /// A cheap summary of the served files (count, sizes, times, track ids): when it changes, `served_rows` would too.
    fn served_fingerprint(&self) -> Result<String>;

    /// The albums' gain and peak in a folder, by album directory (an album is a folder of files, as the served library
    /// counts it), from their tracks' analyses (`analysis::AlbumGain` over their loudness blocks): only where every
    /// track of the directory has one, so a half-analysed album has none yet. Blocking. (The served library reads them
    /// through its own connection; this one is the tests', by the reader they attached.)
    #[cfg(any(test, feature = "test-utils"))]
    fn album_gains(&self, folder: FolderKey) -> Result<HashMap<String, (f32, f32)>>;
}

impl CatalogueExt for Catalogue {
    fn beside<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        f(&*self.reader()?)
    }
}

impl CatalogueChanges for Catalogue {
    fn changed_files(&self) -> Result<Changed> {
        crate::changed_files::changed(&*self.reader()?)
    }

    fn mark_changed_in(&self, tx: &CatalogueTx, dirs: &[(cratarr_domain::ids::FolderKey, String)]) -> Result<usize> {
        let dirs: Vec<(i64, String)> = dirs.iter().map(|(folder, dir)| (folder.number(), dir.clone())).collect();
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        crate::changed_files::mark_in(tx, &dirs)
    }

    fn changed_upto(&self) -> Result<i64> {
        crate::changed_files::upto(&*self.reader()?)
    }

    fn clear_changed(&self, tx: &CatalogueTx, upto: i64) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        crate::changed_files::clear(tx, upto)
    }

    fn index_rev(&self) -> Result<i64> {
        self.beside(rev_in)
    }

    fn index_floor(&self) -> Result<i64> {
        self.beside(floor_in)
    }

    fn changed_outside_pass(&self) {
        self.telling().changed_outside_pass();
    }

    fn told_after_commit(&self, tx: &CatalogueTx) {
        let tell = self.telling();
        tx.after_commit(move || tell.changed_outside_pass());
    }

    fn telling(&self) -> folders::Telling {
        folders::Telling {
            progress: self.progress().clone(),
            told: self.told_field().clone(),
            reread: self.reread_field().clone(),
            folders: self.folders_field().clone(),
            poke: self.poke_field().clone(),
            worked: self.worked_field().clone(),
            #[cfg(any(test, feature = "test-utils"))]
            pokes: self.pokes().clone(),
        }
    }

    fn facts_stamp(&self) -> u64 {
        self.facts_written().load(Ordering::Relaxed)
    }
}

impl CatalogueFolders for Catalogue {
    fn ids_by_path(&self) -> Result<std::collections::BTreeMap<String, i64>> {
        let db = self.reader()?;
        let mut st = db.prepare("SELECT path, coalesce(home, CASE WHEN id >= 0 THEN id END) FROM folders")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?)))?;
        let mut out = std::collections::BTreeMap::new();
        for row in rows {
            if let (path, Some(id)) = row? {
                out.insert(path.trim_end_matches('/').to_string(), id);
            }
        }
        Ok(out)
    }

    fn moved_here(&self, path: &str, taken: &[i64]) -> Result<Option<i64>> {
        let db = self.reader()?;
        let rows: Vec<(i64, String, Option<i64>)> =
            db.prepare("SELECT id, path, home FROM folders")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        let path = path.trim_end_matches('/');
        for (id, at, home) in &rows {
            let Some(h) = home.or((*id >= 0).then_some(*id)) else { continue };
            let in_use_elsewhere = *id < 0 && rows.iter().any(|(i, _, _)| *i == h);
            if taken.contains(&h) || in_use_elsewhere || at.trim_end_matches('/') == path || !folders::holds_nothing(at) {
                continue;
            }
            if identify::files_alike(&db, *id, path)? {
                return Ok(Some(h));
            }
        }
        Ok(None)
    }

    fn path_now(&self, path: &Path, at: i64) -> Result<served::FileNow> {
        // SE2: the catalogue's folders and meta here, made as the catalogue.
        let _catalogue = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        let db = self.reader()?;
        let rows: Vec<(i64, String, Option<i64>)> =
            db.prepare("SELECT id, path, home FROM folders")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        // (how deep its path then, in use, where it is now): the deepest folder holding it, one in use before one parked.
        let mut best: Option<(usize, bool, PathBuf)> = None;
        for (id, now_at, home) in &rows {
            let was: Vec<(String, i64)> = db
                .query_row("SELECT value FROM meta WHERE key = ?1", [format!("{FOLDER_WAS}{}", home.unwrap_or(*id))], |r| r.get::<_, String>(0))
                .optional()?
                .and_then(|v| serde_json::from_str(&v).ok())
                .unwrap_or_default();
            let then = was.iter().find(|(_, until)| *until > at).map_or(now_at.as_str(), |(p, _)| p.as_str());
            let Ok(rel) = path.strip_prefix(then.trim_end_matches('/')) else { continue };
            let depth = Path::new(then).components().count();
            if best.as_ref().is_none_or(|(d, used, _)| depth > *d || (depth == *d && *id >= 0 && !used)) {
                best = Some((depth, *id >= 0, Path::new(now_at).join(rel)));
            }
        }
        Ok(match best {
            Some((_, true, now)) => served::FileNow::At(now),
            Some((_, false, _)) => served::FileNow::Away,
            None => served::FileNow::Unheld,
        })
    }

    fn folders(&self) -> InUse {
        self.folders_field().read().unwrap_or_else(|p| p.into_inner()).clone()
    }

    fn folder_rules(&self) -> FolderRules {
        self.folder_rules_field().read().unwrap_or_else(|p| p.into_inner()).clone()
    }

    fn set_folder_rules(&self, rules: FolderRules) {
        *self.folder_rules_field().write().unwrap_or_else(|p| p.into_inner()) = rules;
    }

    fn tracks_per_folder(&self) -> Result<Vec<(PathBuf, u64)>> {
        let counts: std::collections::HashMap<i64, u64> = {
            let db = self.reader()?;
            let mut q = db.prepare(&format!("SELECT folder, count(*) FROM files WHERE {PRESENT} GROUP BY folder"))?;
            q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)? as u64)))?.collect::<rusqlite::Result<_>>()?
        };
        Ok(self.folders().iter().map(|(id, p)| (p.clone(), counts.get(&id.number()).copied().unwrap_or(0))).collect())
    }

    fn set_folders(&self, tx: &CatalogueTx, folders: Vec<PathBuf>) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        let mut wanted: Vec<String> = Vec::new();
        for p in &folders {
            let p = p.to_string_lossy().into_owned();
            if !wanted.contains(&p) {
                wanted.push(p);
            }
        }
        let now_s = now();
        // The highest id ever given: a new folder's is above it, so no id names two folders over time.
        let given: Option<i64> = tx.query_row("SELECT value FROM meta WHERE key = ?1", [crate::folders::FOLDER_TOP], |r| r.get::<_, String>(0)).optional()?.and_then(|v| v.parse().ok());
        let mut top = folders::known_in(tx)?.iter().flat_map(|(id, _, home)| [Some(*id), *home]).flatten().chain(given).max().unwrap_or(-1);
        // 1. Every folder in use that is no longer wanted steps aside (parked), its id for life kept.
        let mut stepped = folders::step_aside_in(tx, &wanted)?;
        // 2. Each wanted folder not in use takes the rows kept under its path (parked a while, or only just stepped
        //    aside), when its files are still there; else the rows of a folder that stepped aside, or was parked with nothing
        //    left at its path, and whose files are here now (a mount that moved). Either comes back under its own id; anything
        //    else is new, with a new id.
        let mut forget: Vec<i64> = Vec::new();
        for path in &wanted {
            folders::take_up_in(tx, path, &wanted, &mut stepped, &mut forget, &mut top)?;
        }
        // 3. What stepped aside and was not taken is parked, from now on, and stays so: the mark says since when.
        for (p, path, _) in folders::known_in(tx)?.into_iter().filter(|(id, _, _)| stepped.contains(id)) {
            tx.execute("INSERT OR IGNORE INTO meta (key, value) VALUES (?1, ?2)", params![format!("parked:{p}"), now_s.to_string()])?;
            tracing::info!("catalogue: {path} is out of use; its rows are kept");
        }
        for p in forget {
            self.forget_folder(tx, p, now_s)?;
        }
        tx.execute("INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)", params![crate::folders::FOLDER_TOP, top.to_string()])?;
        let in_use: InUse = folders::known_in(tx)?.into_iter().filter(|(id, _, _)| *id >= 0).map(|(id, path, _)| (FolderKey::of_row(id), PathBuf::from(path))).collect();
        // The folders in use as this commits, never before: a walk meanwhile reads the rows they name.
        let tell = self.telling();
        tx.after_commit(move || tell.folders_now(in_use));
        Ok(())
    }

    fn forget_folder(&self, tx: &CatalogueTx, p: i64, now_s: i64) -> Result<()> {
        tx.execute(
            &format!(
                "UPDATE tracks SET retired_at = ?2, {REMEMBER} WHERE id IN (SELECT track FROM files WHERE folder = ?1 AND track IS NOT NULL)
                     AND NOT EXISTS (SELECT 1 FROM files o WHERE o.track = tracks.id AND o.folder != ?1)"
            ),
            params![p, now_s],
        )?;
        for table in folders::FILE_TABLES {
            // SE2 (Q1): each table's rows written as its owner's.
            let _owner = cratarr_core::db::owned::acting_for(table);
            tx.execute(&format!("DELETE FROM {table} WHERE folder = ?1"), [p])?;
        }
        tx.execute("DELETE FROM folders WHERE id = ?1", [p])?;
        tx.execute("DELETE FROM meta WHERE key = ?1", [format!("parked:{p}")])?;
        // Its records follow the tracks it retired.
        self.tracks_changed(tx, now_s)?;
        // Its links to the servers' tracks went with it: every server lists all its tracks again on the next pass.
        tx.execute("DELETE FROM meta WHERE key LIKE 'full-folders:%'", [])?;
        Ok(())
    }

    fn give_ids(&self, tx: &CatalogueTx, paths: &[String]) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        crate::folders::ids_given(tx, paths)
    }

    fn place_of_path(&self, path: &Path) -> Option<(i64, String)> {
        self.folders().iter().find_map(|(i, f)| {
            let rel = path.strip_prefix(f).ok()?.to_string_lossy().replace('\\', "/");
            (!rel.is_empty()).then_some((i.number(), rel))
        })
    }
}

impl CatalogueScan for Catalogue {
    #[cfg(any(test, feature = "test-utils"))]
    fn last_pass(&self) -> Option<i64> {
        self.progress().lock().unwrap_or_else(|p| p.into_inner()).last_pass
    }

    fn doing(&self) -> Option<String> {
        self.progress().lock().unwrap_or_else(|p| p.into_inner()).doing.clone()
    }

    fn work(&self, n: u64) {
        self.telling().work(n);
    }

    fn poke(&self) {
        self.telling().poke();
    }

    fn set_doing(&self, doing: Option<String>) {
        self.work(1);
        self.progress().lock().unwrap_or_else(|p| p.into_inner()).doing = doing;
    }

    fn walk_all(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for (id, folder) in self.folders().iter() {
            match walk::walk_with_covers(folder) {
                Ok((found, covers, unread)) => {
                    self.work(1);
                    // What an unfinished move made or left (CPY-8) counts as unread: no arrival where it has no row, and a row as it was.
                    let (waiting, found): (Vec<_>, Vec<_>) = found.into_iter().partition(|f| self.waits(id, &f.rel, f.size, f.mtime));
                    let passed: Vec<String> = unread.iter().cloned().chain(waiting.into_iter().map(|f| f.rel)).collect();
                    match self.catalogue_file().write_blocking(|cat_tx| self.record_walk(cat_tx, id, &found, &passed)) {
                        // Held (LS6): nothing of it recorded, its covers neither. A bind mount whose source is not up, an NFS share
                        // gone, reads as an empty folder; so does a library someone really emptied: its files stay listed.
                        Ok(Some(_)) if found.is_empty() => problems.push(format!("{} reads empty: is it mounted? Its files stay listed", folder.display())),
                        Ok(Some(missing)) => problems.push(format!("{}: {missing} files not found at once; nothing was changed", folder.display())),
                        Ok(None) => {
                            if let Err(e) = self.catalogue_file().write_blocking(|cat_tx| self.record_covers(cat_tx, id, &covers)) {
                                problems.push(format!("{}: {e:#}", folder.display()));
                            }
                        }
                        Err(e) => problems.push(format!("{}: {e:#}", folder.display())),
                    }
                    if !unread.is_empty() {
                        let named: Vec<&str> = unread.iter().take(3).map(|u| if u.is_empty() { "." } else { u.as_str() }).collect();
                        problems.push(format!(
                            "{}: {} places could not be read ({}{}); what lies there is kept as it was",
                            folder.display(),
                            unread.len(),
                            named.join(", "),
                            if unread.len() > 3 { ", ..." } else { "" }
                        ));
                    }
                }
                // Not readable: keep what we knew, say so.
                Err(e) => problems.push(format!("{} cannot be read: {e}", folder.display())),
            }
        }
        problems
    }

    fn record_walk(&self, tx: &CatalogueTx, folder: FolderKey, found: &[walk::Found], unread: &[String]) -> Result<Option<u64>> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        // A folder of no word is guarded: a kind not handed in yet holds rather than loses.
        let guarded = self.kinds().read().unwrap_or_else(|p| p.into_inner()).get(&folder.number()) != Some(&cratarr_domain::settings::LibraryKind::Incoming);
        // SE1 by type: its transaction a `write_blocking`; what each branch says follows its commit, as before.
        let (held, had, was_held) = crate::folders::walk_recorded(tx, cratarr_domain::ids::FolderId::from_raw(folder.number()), found, unread, guarded)?;
        match held {
            Some(missing) if !was_held => {
                tracing::warn!("catalogue: folder {}'s walk held: {missing} of its {had} files not found at once; nothing recorded", folder.number())
            }
            None if was_held => tracing::info!("catalogue: folder {}'s walk goes through again: its hold is cleared", folder.number()),
            _ => {}
        }
        Ok(held)
    }

    fn reads_empty(&self, folder: FolderKey) -> Result<bool> {
        let folders = self.folders();
        let Some(root) = folders.get(folder) else { return Ok(false) };
        let had = self.reader()?.prepare_cached(&format!("SELECT 1 FROM files WHERE folder = ?1 AND {PRESENT}"))?.exists([folder.number()])?;
        Ok(walk::holds_any(root).map_or(true, |any| crate::folders::reads_empty(any, had)))
    }

    fn record_covers(&self, tx: &CatalogueTx, folder: FolderKey, found: &[walk::Found]) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        if let std::ops::ControlFlow::Break(early) = crate::files::covers_found(tx, cratarr_domain::ids::FolderId::from_raw(folder.number()), found)? {
            return Ok(early);
        }
        Ok(())
    }

    fn read_tags_batch(&self, n: usize) -> Result<usize> {
        let todo = self.tags_todo(n)?;
        Ok(self.catalogue_file().write_blocking(|cat_tx| self.read_tags(cat_tx, todo))?.0)
    }

    fn tags_todo(&self, n: usize) -> Result<Vec<(i64, String)>> {
        Ok({
            let db = self.reader()?;
            let mut st = db.prepare(&format!("SELECT folder, rel FROM files WHERE state = ?1 AND {PRESENT} LIMIT ?2"))?;
            let mut todo: Vec<(i64, String)> = st.query_map(params![PENDING, n as i64], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            if todo.len() < n {
                let mut due = db.prepare(&format!(
                    "SELECT d.folder, d.rel FROM tags_due d JOIN files f ON f.folder = d.folder AND f.rel = d.rel WHERE f.state = {READ} AND {PRESENT_F} LIMIT ?1"
                ))?;
                todo.extend(due.query_map([(n - todo.len()) as i64], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?);
            }
            todo
        })
    }

    fn reread(&self, paths: &[PathBuf]) -> Result<usize> {
        let folders = self.folders();
        let mut todo = Vec::new();
        for path in paths {
            let Some((folder, rel)) = folders.iter().find_map(|(id, root)| {
                let rel = path.strip_prefix(root).ok()?;
                let rel: Vec<&str> = rel.components().filter_map(|c| c.as_os_str().to_str()).collect();
                (!rel.is_empty()).then(|| (id, rel.join("/")))
            }) else {
                continue;
            };
            let Ok(meta) = std::fs::metadata(path) else { continue };
            let after = (meta.len(), meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64));
            let before: Option<(i64, i64)> = self.catalogue_file().read_blocking("reread", |c| Ok(c
                .query_row("SELECT size, mtime FROM files WHERE folder = ?1 AND rel = ?2", params![folder.number(), rel], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?))?;
            let Some(before) = before else { continue };
            if (before.0 as u64, before.1) != after {
                self.catalogue_file().write_blocking(|cat_tx| self.carry_over(cat_tx, folder, &rel, (before.0 as u64, before.1), after))?;
                // COU.3 (c) (T-COU-17): Cratarr's own write (a Health repair) never ends a placed file's silence: as placed it was,
                // as placed it stays, its new size and time noted; its tags as first read still decide (a changed tag speaks).
                self.catalogue_file().owned::<cratarr_core::db::marks::Catalogue>().write_blocking(|tx| crate::placements::rewritten(tx, cratarr_domain::ids::FolderId::from_raw(folder.number()), &rel, before, after))?;
            }
            todo.push((folder.number(), rel));
        }
        let (read, _) = self.catalogue_file().write_blocking(|cat_tx| self.read_tags(cat_tx, todo))?;
        if read > 0 {
            self.changed_outside_pass();
        }
        Ok(read)
    }

    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn read_tags(&self, tx: &CatalogueTx, todo: Vec<(i64, String)>) -> Result<(usize, usize)> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        let folders = self.folders();
        // Read outside the lock: this is the slow part.
        let results: Vec<(i64, String, Result<(tags::FileTags, Option<(tags::Issue, String)>)>)> = todo
            .into_iter()
            .map(|(folder, rel)| {
                let r = match folders.get(FolderKey::of_row(folder)) {
                    Some(root) => tags::read(&root.join(&rel)),
                    None => Err(anyhow::anyhow!("unknown folder")),
                };
                (folder, rel, r)
            })
            .collect();
        let changed = crate::files::tags_read(tx, &results)?;
        self.work(results.len() as u64);
        Ok((results.len(), changed))
    }

    fn let_walk_through(&self, tx: &CatalogueTx, folder: FolderKey) -> Result<bool> {
        // SE2: the catalogue's folders and meta here, made as the catalogue.
        let _catalogue = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        if !tx.prepare_cached("SELECT 1 FROM meta WHERE key = ?1")?.exists([format!("{HELD}{}", folder.number())])? {
            return Ok(false);
        }
        tx.execute("INSERT OR REPLACE INTO meta (key, value) VALUES (?1, '1')", [format!("{THROUGH}{}", folder.number())])?;
        Ok(true)
    }

    fn status(&self) -> Result<folders::Status> {
        let db = self.reader()?;
        let count = |sql: &str, p: &[&dyn rusqlite::ToSql]| -> Result<u64> { Ok(db.query_row(sql, p, |r| r.get::<_, i64>(0))? as u64) };
        let folders = self
            .folders()
            .iter()
            .map(|(i, p)| {
                Ok(folders::FolderStatus {
                    path: p.display().to_string(),
                    files: count(&format!("SELECT COUNT(*) FROM files WHERE folder = ?1 AND {PRESENT}"), &[&i.number()])?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let mut linked = BTreeMap::new();
        {
            let mut st = db.prepare("SELECT source, COUNT(*) FROM source_ids GROUP BY source")?;
            for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
                let (s, n) = row?;
                linked.insert(s, n as u64);
            }
        }
        let mut issues = BTreeMap::new();
        {
            let mut st = db.prepare(&format!("SELECT issue, COUNT(*) FROM files WHERE issue IS NOT NULL AND {PRESENT} GROUP BY issue"))?;
            for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
                let (k, n) = row?;
                issues.insert(k, n as u64);
            }
        }
        Ok(folders::Status {
            issues,
            folders,
            files: count(&format!("SELECT COUNT(*) FROM files WHERE {PRESENT}"), &[])?,
            // The files waiting and those due a better reader's read (T-CRED-26): "Reading tags: n of N".
            tags_pending: count(&format!("SELECT COUNT(*) FROM files WHERE state = ?1 AND {PRESENT}"), &[&PENDING])?
                + count(&format!("SELECT COUNT(*) FROM tags_due d JOIN files f ON f.folder = d.folder AND f.rel = d.rel WHERE {PRESENT_F}"), &[])?,
            tags_failed: count(&format!("SELECT COUNT(*) FROM files WHERE state = ?1 AND {PRESENT}"), &[&FAILED])?,
            linked,
            progress: self.progress().lock().unwrap_or_else(|p| p.into_inner()).clone(),
        })
    }
}

impl CatalogueTags for Catalogue {
    fn tag_values(&self, names: &[&str]) -> Result<Vec<(i64, String, String, String)>> {
        let db = self.reader()?;
        let list = names.iter().map(|n| format!("'{}'", n.replace('\'', ""))).collect::<Vec<_>>().join(", ");
        let mut st = db.prepare(&format!(
            "SELECT t.folder, t.rel, t.name, t.value FROM tags t JOIN files f ON f.folder = t.folder AND f.rel = t.rel WHERE {PRESENT_F} AND t.name IN ({list})"
        ))?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn artist_tags_set_aside(&self) -> Result<Vec<TagsAside>> {
        let read = |db: &Connection| -> Result<Vec<TagsAside>> {
            let mut st = db.prepare(
                "SELECT t.folder, t.rel, t.name, t.value FROM files f JOIN tracks k ON k.id = f.track AND k.retired_at IS NULL
                 JOIN tags t ON t.folder = f.folder AND t.rel = f.rel
                 WHERE NOT (f.folder >= 0 AND f.gone_at IS NULL AND f.trashed IS NULL) AND t.name IN ('artist', 'artists', 'albumartist', 'albumartists')
                 ORDER BY t.folder, t.rel, t.n",
            )?;
            let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?;
            let mut out: Vec<TagsAside> = Vec::new();
            let mut at: Option<(i64, String)> = None;
            for row in rows {
                let (folder, rel, name, value) = row?;
                if at.as_ref() != Some(&(folder, rel.clone())) {
                    out.push((folder, Vec::new()));
                    at = Some((folder, rel));
                }
                if let Some((_, file)) = out.last_mut() {
                    file.push((name, value));
                }
            }
            Ok(out)
        };
        read(&*self.reader()?)
    }

    fn numbers_under(&self, folder: FolderKey, dir: &str) -> Result<Vec<(Option<i64>, identity::FileNumbers)>> {
        let prefix = if dir.is_empty() { String::new() } else { format!("{}/", dir.trim_end_matches('/')) };
        let read = |db: &Connection| -> Result<Vec<(Option<i64>, identity::FileNumbers)>> {
            let tag = |name: &str| format!("(SELECT t.value FROM tags t WHERE t.folder = f.folder AND t.rel = f.rel AND t.name = '{name}' ORDER BY t.n LIMIT 1)");
            let sql = format!(
                "SELECT f.track, {}, {}, {} FROM files f WHERE {PRESENT_F} AND f.folder = ?1 AND f.track IS NOT NULL AND substr(f.rel, 1, ?2) = ?3 ORDER BY f.rel",
                tag("tracknumber"),
                tag("totaltracks"),
                tag("discnumber")
            );
            let mut st = db.prepare_cached(&sql)?;
            let rows = st.query_map(params![folder.number(), prefix.chars().count() as i64, prefix], |r| {
                let (n, t, d): (Option<String>, Option<String>, Option<String>) = (r.get(1)?, r.get(2)?, r.get(3)?);
                Ok((r.get(0)?, identity::FileNumbers::of(n.as_deref(), t.as_deref(), d.as_deref())))
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        read(&*self.reader()?)
    }

    fn album_tags(&self, folder: FolderKey, dir: &str) -> Result<Vec<(String, Vec<(String, String)>)>> {
        served::album_tags_in(&*self.reader()?, folder, dir)
    }

    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn copy_read(&self, folder: FolderKey, dir: &str) -> Result<Vec<(String, Vec<(String, String)>, Option<u64>)>> {
        let read = |db: &Connection| -> Result<Vec<(String, Vec<(String, String)>, Option<u64>)>> {
            let lengths = served::album_lengths_in(db, folder, dir)?;
            Ok(served::album_tags_in(db, folder, dir)?.into_iter().map(|(rel, tags)| {
                let ms = lengths.get(&rel).copied();
                (rel, tags, ms)
            }).collect())
        };
        read(&*self.reader()?)
    }

    fn named_values(&self, names: &[&str]) -> Result<HashMap<(i64, String), HashMap<String, Vec<String>>>> {
        let db = self.reader()?;
        let list = names.iter().map(|n| format!("'{}'", n.replace('\'', "''"))).collect::<Vec<_>>().join(", ");
        let mut st = db.prepare(&format!(
            "SELECT t.folder, t.rel, t.name, t.value FROM tags t JOIN files f ON f.folder = t.folder AND f.rel = t.rel
             WHERE {PRESENT_F} AND t.name IN ({list}) ORDER BY t.folder, t.rel, t.n"
        ))?;
        let mut out: HashMap<(i64, String), HashMap<String, Vec<String>>> = HashMap::new();
        for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))? {
            let (folder, rel, name, value) = row?;
            out.entry((folder, rel)).or_default().entry(name).or_default().push(value);
        }
        Ok(out)
    }

    fn folder_tags(&self, folder: FolderKey, names: &[&str]) -> Result<Vec<(String, Vec<(String, String)>)>> {
        let db = self.reader()?;
        let mut out: Vec<(String, Vec<(String, String)>)> = Vec::new();
        let mut index = std::collections::HashMap::new();
        let mut st = db.prepare(&format!("SELECT rel FROM files WHERE folder = ?1 AND {PRESENT} ORDER BY rel"))?;
        for rel in st.query_map(params![folder.number()], |r| r.get::<_, String>(0))? {
            let rel = rel?;
            index.insert(rel.clone(), out.len());
            out.push((rel, Vec::new()));
        }
        let mut st = db.prepare("SELECT rel, name, value FROM tags WHERE folder = ?1 AND name IS NOT NULL ORDER BY rel, n")?;
        let rows = st.query_map(params![folder.number()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
        for row in rows {
            let (rel, name, value) = row?;
            if names.iter().any(|n| n.eq_ignore_ascii_case(&name))
                && let Some(&i) = index.get(&rel)
            {
                out[i].1.push((name, value));
            }
        }
        Ok(out)
    }

    fn genres_of_file(&self, folder: FolderKey, rel: &str) -> Vec<String> {
        let raw: Vec<String> = self.catalogue_file().read_or_default("genres_of_file", |db| {
            let Ok(mut st) = db.prepare_cached("SELECT value FROM tags WHERE folder = ?1 AND rel = ?2 AND name = 'genre' ORDER BY n") else {
                return Vec::new();
            };
            st.query_map(params![folder.number(), rel], |r| r.get::<_, String>(0)).map(|rows| rows.flatten().collect()).unwrap_or_default()
        });
        let rules = self.folder_rules_field().read().unwrap_or_else(|p| p.into_inner());
        rules.encoding(folder).words_of(raw.iter().map(String::as_str))
    }
}

impl CatalogueLinks for Catalogue {
    fn record_links(&self, tx: &CatalogueTx, source: &str, library: &str, links: &[(String, i64, String)], stamp: i64) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        crate::files::links_seen(tx, source, library, links, stamp)?;
        self.work(links.len() as u64);
        Ok(())
    }

    fn forget_unseen(&self, tx: &CatalogueTx, source: &str, library: &str, stamp: i64) -> Result<usize> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        crate::files::links_unseen(tx, source, library, stamp)
    }

    fn track_of_source(&self, source: &str, item: &str) -> Option<cratarr_domain::ids::TrackId> {
        // On a reader (S4.5): none on any failure, as ever.
        served::track_of_source(&*self.plain_reader()?, source, item).map(cratarr_domain::ids::TrackId::from_raw)
    }

    fn place_of_source(&self, source: &str, item: &str) -> Option<(i64, String)> {
        // A failed read is said here, once a call (it would show as "no file"): what was asked, and why.
        self.catalogue_file().read_blocking("place_of_source", |c| Ok(served::place_of_source_in(c, source, item)?)).unwrap_or_else(|e| {
            tracing::warn!(target: "library", source, item, "a source's item not placed, its file not read: {e}");
            None
        })
    }

    fn source_id_of(&self, source: &str, track: cratarr_domain::ids::TrackId) -> Option<String> {
        let track = track.number();
        self.catalogue_file().read_or_default("source_id_of", |db| db
            .query_row(
                &format!(
                    "SELECT s.track_id FROM files f JOIN source_ids s ON s.folder = f.folder AND s.rel = f.rel
                     WHERE f.track = ?2 AND s.source = ?1 AND {} LIMIT 1",
                    PRESENT_F
                ),
                params![source, track],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten())
    }
}

impl CatalogueFiles for Catalogue {
    fn file_stamp(&self, folder: FolderKey, rel: &str) -> Option<(u64, i64)> {
        self.catalogue_file().read_or_default("file_stamp", |db| db
            .prepare_cached(&format!("SELECT size, mtime FROM files WHERE folder = ?1 AND rel = ?2 AND {PRESENT}"))
            .ok()?
            .query_row(params![folder.number(), rel], |r| Ok((r.get::<_, i64>(0)?.max(0) as u64, r.get::<_, i64>(1)?)))
            .optional()
            .ok()
            .flatten())
    }

    fn has_file(&self, folder: FolderKey, rel: &str) -> bool {
        self.catalogue_file().read_or_default("has_file", |db| db
            .query_row(&format!("SELECT 1 FROM files WHERE folder = ?1 AND rel = ?2 AND {PRESENT}"), params![folder.number(), rel], |_| Ok(()))
            .optional()
            .ok()
            .flatten()
            .is_some())
    }

    /// The files present in every folder in use, newest first (when the catalogue first saw the track; a moved file
    /// keeps its time), each with its folder and that time: what the crates are worked out on (decision 0024).
    /// Blocking.
    // The tests' own: nothing else uses it (no warning in the server's build).
    #[cfg(any(test, feature = "test-utils"))]
    fn files_newest_first(&self) -> Result<Vec<(i64, String, Option<i64>)>> {
        let db = self.reader()?;
        let mut st = db.prepare(&format!(
            "SELECT folder, rel, tracks.born FROM files LEFT JOIN tracks ON tracks.id = files.track WHERE {PRESENT}
             ORDER BY tracks.born DESC, folder, rel"
        ))?;
        let files = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<i64>>(2)?)))?;
        Ok(files.collect::<rusqlite::Result<_>>()?)
    }

    fn format_of(&self, folder: FolderKey, rel: &str) -> (Option<String>, Option<u32>) {
        self.catalogue_file().read_or_default("format_of", |db| db
            .query_row(&format!("SELECT format, bitrate FROM files WHERE folder = ?1 AND rel = ?2 AND {PRESENT}"), params![folder.number(), rel], |r| {
                Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<i64>>(1)?))
            })
            .optional()
            .ok()
            .flatten()
            .map(|(f, k)| (f, k.filter(|k| *k > 0).map(|k| k as u32)))
            .unwrap_or((None, None)))
    }

    fn has_row(&self, folder: FolderKey, rel: &str) -> bool {
        self.catalogue_file().read_or_default("has_row", |db| db.prepare_cached("SELECT 1 FROM files WHERE folder = ?1 AND rel = ?2").and_then(|mut st| st.exists(params![folder.number(), rel])).unwrap_or(false))
    }

    fn files_of(&self, track: cratarr_domain::ids::TrackId) -> Vec<(i64, String)> {
        let track = track.number();
        // On a reader (S4.5); one that cannot open says so and answers none, as a failed ask here always has.
        self.plain_reader().map(|r| served::files_of(&r, track)).unwrap_or_default()
    }

    fn heard_ms(&self, folder: FolderKey, rel: &str) -> Option<i64> {
        self.catalogue_file().read_or_default("heard_ms", |db| db
            .query_row(
                "SELECT CAST(a.duration_secs * 1000 AS INTEGER) FROM analysis a JOIN files f ON f.folder = a.folder AND f.rel = a.rel AND f.size = a.size
                 WHERE a.folder = ?1 AND a.rel = ?2",
                params![folder.number(), rel],
                |r| r.get::<_, i64>(0),
            )
            .optional()
            .ok()
            .flatten()
            .filter(|ms| *ms > 0))
    }

    fn shorter_than_heard(&self, slack_ms: i64, only: Option<(i64, &str)>) -> Result<Vec<(i64, String, PathBuf, i64, i64)>> {
        let folders = self.folders();
        let (one, mut asked): (&str, Vec<&dyn rusqlite::ToSql>) = (if only.is_some() { " AND f.folder = ?2 AND f.rel = ?3" } else { "" }, vec![&slack_ms]);
        if let Some((folder, rel)) = &only {
            asked.extend([folder as &dyn rusqlite::ToSql, rel]);
        }
        let db = self.reader()?;
        let mut st = db.prepare_cached(&format!(
            "SELECT f.folder, f.rel, f.duration_ms, CAST(a.duration_secs * 1000 AS INTEGER) AS heard FROM analysis a
             JOIN files f ON f.folder = a.folder AND f.rel = a.rel AND f.size = a.size
             WHERE {PRESENT_F} AND f.duration_ms > 0 AND a.duration_secs > 0 AND f.duration_ms - heard > ?1{one}
             ORDER BY f.duration_ms - heard DESC"
        ))?;
        let rows = st.query_map(&asked[..], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)))?;
        let mut out = Vec::new();
        for row in rows {
            let (folder, rel, given, heard) = row?;
            if let Some(dir) = folders.get(FolderKey::of_row(folder)) {
                out.push((folder, rel.clone(), dir.join(&rel), given, heard));
            }
        }
        Ok(out)
    }

    fn duration_of(&self, folder: FolderKey, rel: &str) -> Option<u64> {
        self.catalogue_file().read_blocking("duration_of", |c| Ok(served::duration_of_in(c, folder, rel)?)).unwrap_or_else(|e| {
            tracing::warn!(target: "library", folder = folder.number(), rel, "a file's length not read: {e}");
            None
        })
    }

    fn file_of_any(&self, track: cratarr_domain::ids::TrackId) -> Option<(i64, String)> {
        let track = track.number();
        self.catalogue_file().read_or_default("file_of_any", |db| db
            .query_row("SELECT folder, rel FROM files WHERE track = ?1 ORDER BY gone_at IS NOT NULL, folder, rel LIMIT 1", [track], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .ok()
            .flatten())
    }
}

impl CatalogueProblems for Catalogue {
    fn with_issue(&self, kind: &str) -> Result<Vec<(i64, String)>> {
        let db = self.reader()?;
        let mut st = db.prepare(&format!("SELECT folder, rel FROM files WHERE issue = ?1 AND {PRESENT} ORDER BY rel"))?;
        let rows = st.query_map([kind], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn problems(&self, each: usize) -> Result<Vec<folders::Problem>> {
        let folders = self.folders();
        let db = self.reader()?;
        let mut st = db.prepare(&format!(
            "SELECT folder, rel, issue, issue_detail FROM (
                 SELECT folder, rel, issue, issue_detail, ROW_NUMBER() OVER (PARTITION BY issue ORDER BY rel) AS n
                 FROM files WHERE issue IS NOT NULL AND {PRESENT})
             WHERE n <= ?1
             ORDER BY CASE issue WHEN 'broken' THEN 0 WHEN 'damaged_tag' THEN 1 WHEN 'no_length' THEN 2 ELSE 3 END, rel"
        ))?;
        let rows = st.query_map([each as i64], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?))
        })?;
        let mut out = Vec::new();
        for r in rows {
            let (folder, rel, kind, detail) = r?;
            out.extend(folders::problem(folders.get(FolderKey::of_row(folder)).map(|p| p.display().to_string()).unwrap_or_default(), rel, &kind, detail));
        }
        Ok(out)
    }

    fn problems_in(&self, folder: FolderKey, rels: &[String]) -> Result<Vec<folders::Problem>> {
        let path = self.folders().get(folder).map(|p| p.display().to_string()).unwrap_or_default();
        let db = self.reader()?;
        let mut st = db.prepare_cached(&format!("SELECT issue, issue_detail FROM files WHERE folder = ?1 AND rel = ?2 AND issue IS NOT NULL AND {PRESENT}"))?;
        let mut out = Vec::new();
        for rel in rels {
            if let Some((kind, detail)) = st.query_row(params![folder.number(), rel], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))).optional()? {
                out.extend(folders::problem(path.clone(), rel.clone(), &kind, detail));
            }
        }
        Ok(out)
    }

    fn missing(&self) -> Result<folders::Missing> {
        // SE2: the catalogue's folders and meta here, made as the catalogue.
        let _catalogue = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT id, path, (SELECT count(*) FROM files f WHERE f.folder = folders.id) FROM folders WHERE id < 0 ORDER BY path")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let mut since = db.prepare_cached("SELECT value FROM meta WHERE key = ?1")?;
        let mut parked = Vec::with_capacity(rows.len());
        for (id, path, files) in rows {
            let at: Option<String> = since.query_row([format!("parked:{id}")], |r| r.get(0)).optional()?;
            parked.push(folders::ParkedLibrary { path, since: at.and_then(|v| v.parse().ok()), files: files as u64 });
        }
        let tag = |name: &str| format!("(SELECT value FROM tags t WHERE t.folder = f.folder AND t.rel = f.rel AND t.name = '{name}' ORDER BY t.n LIMIT 1)");
        let mut st = db.prepare(&format!(
            "SELECT f.track, {}, {}, {}, f.rel, max(f.gone_at) FROM files f WHERE f.gone_at IS NOT NULL AND f.track IS NOT NULL AND f.folder >= 0
               AND NOT EXISTS (SELECT 1 FROM files o WHERE o.track = f.track AND o.gone_at IS NULL)
             GROUP BY f.track ORDER BY max(f.gone_at) DESC, f.track",
            tag("title"),
            tag("artist"),
            tag("album")
        ))?;
        let row = |r: &rusqlite::Row| -> rusqlite::Result<folders::MissingTrack> { Ok(folders::MissingTrack { track: r.get(0)?, title: r.get(1)?, artist: r.get(2)?, album: r.get(3)?, rel: r.get(4)?, since: r.get(5)? }) };
        let gone = st.query_map([], row)?.collect::<rusqlite::Result<_>>()?;
        let mut st = db.prepare("SELECT id, was_title, was_artist, was_album, was_rel, retired_at FROM tracks WHERE retired_at IS NOT NULL AND id NOT IN (SELECT old FROM track_moved) ORDER BY retired_at DESC, id")?;
        let retired = st.query_map([], row)?.collect::<rusqlite::Result<_>>()?;
        Ok(folders::Missing { parked, gone, retired })
    }

    fn retire_gone(&self, tx: &CatalogueTx, tracks: &[i64]) -> Result<usize> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        if tracks.is_empty() {
            return Ok(0);
        }
        let now = now();
        // SE1 by type: one `write_blocking`, as identify's retire step, which this does now for a person rather than a day.
        let mut retired = 0;
        for &track in tracks {
            let live: bool = tx.query_row("SELECT retired_at IS NULL FROM tracks WHERE id = ?1", [track], |r| r.get(0)).optional()?.unwrap_or(false);
            let rows: Vec<(i64, String, bool)> = {
                let mut st = tx.prepare_cached("SELECT folder, rel, gone_at IS NOT NULL FROM files WHERE track = ?1")?;
                st.query_map([track], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?
            };
            // Only what the gone list holds: every row gone, none parked, not taken by another.
            let gone_here = !rows.is_empty() && rows.iter().all(|(folder, _, gone)| *gone && *folder >= 0);
            if !live || !gone_here || taken_by(tx, track)? != track {
                continue;
            }
            // What it was, read while its rows are there (`REMEMBER`), then its rows let go: identify's retire step.
            tx.execute(&format!("UPDATE tracks SET retired_at = ?2, {REMEMBER} WHERE id = ?1"), params![track, now])?;
            for (folder, rel, _) in &rows {
                for table in folders::FILE_TABLES {
                    // SE2 (Q1): each table's rows written as its owner's.
                    let _owner = cratarr_core::db::owned::acting_for(table);
                    tx.execute(&format!("DELETE FROM {table} WHERE folder = ?1 AND rel = ?2"), params![folder, rel])?;
                }
            }
            retired += 1;
        }
        self.tracks_changed(tx, now)?;
        if retired > 0 {
            self.told_after_commit(tx);
        }
        Ok(retired)
    }
}

impl CatalogueMoves for Catalogue {
    fn placed_as_placed(&self, folder: FolderKey) -> Result<std::collections::HashSet<String>> {
        let db = self.reader()?;
        let rows: Vec<String> = db
            .prepare_cached(&format!(
                "SELECT p.path FROM placements p JOIN files f ON f.folder = p.folder AND f.rel = p.path
                 WHERE p.folder = ?1 AND p.number IS NOT NULL AND (p.size IS NULL OR p.size = f.size) AND (p.mtime IS NULL OR p.mtime = f.mtime)
                   AND {}",
                crate::catalogue::provenance::SAME_TAGS.replace("placements.", "p.")
            ))?
            .query_map([folder.number()], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows.into_iter().collect())
    }

    #[cfg(any(test, feature = "test-utils"))]
    fn rewrite_for_tests(&self, folder: FolderKey, rel: &str, size: u64, mtime: i64) {
        let (was, at): (i64, i64) = self.db().query_row("SELECT size, mtime FROM files WHERE folder = ?1 AND rel = ?2", params![folder.number(), rel], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        self.catalogue_file().write_blocking(|cat_tx| self.carry_over(cat_tx, folder, rel, (was as u64, at), (size, mtime))).unwrap();
    }

    fn copies_are_moving(&self) -> bool {
        self.moving_field().load(Ordering::SeqCst) > 0
    }

    fn copy_rows(&self, tx: &CatalogueTx, copies: &[((i64, String), (i64, String), bool)]) -> Result<usize> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        use rusqlite::types::Value;
        let now = now();
        let mut done = 0;
        for ((from_folder, from), (to_folder, to), shared) in copies {
            if (from_folder, from) == (to_folder, to) {
                continue;
            }
            for table in folders::FILE_TABLES {
                // SE2 (Q1): each table's rows written as its owner's.
                let _owner = cratarr_core::db::owned::acting_for(table);
                tx.execute(&format!("DELETE FROM {table} WHERE folder = ?1 AND rel = ?2"), params![to_folder, to])?;
            }
            let set = [("trashed", Value::Null), ("gone_at", Value::Null), ("shared", Value::Integer(i64::from(*shared))), ("came", Value::Integer(now))];
            if folders::copy_row(tx, "files", (*from_folder, from), (*to_folder, to), &set)? == 0 {
                continue;
            }
            for table in ["tags", "analysis", "analysis_shape", "analysis_band_wave", "beat_this"] {
                folders::copy_row(tx, table, (*from_folder, from), (*to_folder, to), &[])?;
            }
            done += 1;
        }
        // What follows the files to their new keys (the visuals' signals) told after the commit, as the analyses attached it (OWN-1 S4).
        if let Some(followed) = self.files_followed().get().cloned() {
            let pairs: Vec<((i64, String), (i64, String))> = copies.iter().map(|(f, t, _)| (f.clone(), t.clone())).collect();
            tx.after_commit(move || followed.files_copied(&pairs));
        }
        if done > 0 {
            self.told_after_commit(tx);
        }
        Ok(done)
    }

    fn shared_copies(&self, main: i64, kept: &[i64]) -> Result<Vec<(i64, String)>> {
        let kept = serde_json::to_string(kept)?;
        let db = self.reader()?;
        let mut st = db.prepare_cached(&format!("SELECT f.folder, f.rel FROM files f WHERE {PRESENT_F} AND f.folder <> :main AND {SHARED_WITH} ORDER BY f.folder, f.rel"))?;
        let rows = st.query_map(rusqlite::named_params! { ":main": main, ":kept": kept }, |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn only_copies(&self, folder: FolderKey, rels: &[String], kept: &[i64]) -> Result<Vec<String>> {
        let kept = serde_json::to_string(kept)?;
        let db = self.reader()?;
        let mut st = db.prepare_cached(&format!("SELECT 1 FROM files f WHERE f.folder = :folder AND f.rel = :rel AND f.track IS NOT NULL AND NOT {HELD_BY_ORIGINAL}"))?;
        let mut only = Vec::new();
        for rel in rels {
            if st.exists(rusqlite::named_params! { ":folder": folder.number(), ":rel": rel, ":kept": kept })? {
                only.push(rel.clone());
            }
        }
        Ok(only)
    }

    fn room_rows(&self, own: &[i64], main: &[i64], incoming: &[i64], asked: &[i64]) -> Result<folders::RoomRows> {
        let sql = format!(
            "SELECT f.folder, NULL, NULL, sum(f.size) FROM files f
               WHERE f.folder IN (SELECT value FROM json_each(:own)) AND {PRESENT_F} AND NOT ({FREE_OF_ROOM}) GROUP BY f.folder
             UNION ALL
             SELECT f.folder, t.record, min(f.came), sum(f.size) FROM files f JOIN tracks t ON t.id = f.track
               WHERE f.folder IN (SELECT value FROM json_each(:incoming)) AND {PRESENT_F} AND t.record IN (SELECT value FROM json_each(:asked))
               GROUP BY f.folder, t.record, rtrim(f.rel, replace(f.rel, '/', ''))"
        );
        let json = |ids: &[i64]| serde_json::to_string(ids);
        let (own, main, incoming, asked) = (json(own)?, json(main)?, json(incoming)?, json(asked)?);
        let read = |db: &Connection| -> Result<folders::RoomRows> {
            let mut st = db.prepare(&sql)?;
            let params = rusqlite::named_params! { ":own": own, ":main": main, ":incoming": incoming, ":asked": asked };
            let rows = st.query_map(params, |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, i64>(3)?)))?;
            let mut out = folders::RoomRows::default();
            for row in rows {
                let (folder, record, came, bytes) = row?;
                let bytes = bytes.max(0) as u64;
                match record {
                    None => out.own.push((folder, bytes)),
                    Some(record) => out.copies.push(folders::RoomCopy { record, came, bytes }),
                }
            }
            Ok(out)
        };
        read(&*self.reader()?)
    }

    fn trash_bytes(&self, folders: &[FolderKey]) -> Result<u64> {
        let ids = serde_json::to_string(folders)?;
        let read = |db: &Connection| -> Result<u64> {
            let sql = "SELECT ifnull(sum(size), 0) FROM files WHERE trashed IS NOT NULL AND folder IN (SELECT value FROM json_each(?1))";
            let bytes: i64 = db.query_row(sql, [&ids], |r| r.get(0))?;
            Ok(bytes.max(0) as u64)
        };
        read(&*self.reader()?)
    }

    fn move_into_trash(&self, from: (i64, &str), to: (i64, &str), token: &str) -> Result<usize> {
        self.catalogue_file().write_blocking(|cat_tx| self.rekey(cat_tx, from.0, from.1, to.0, to.1, Some(token)))
    }

    fn rekey(&self, tx: &CatalogueTx, from_folder: i64, from: &str, to_folder: i64, to: &str, trashed: Option<&str>) -> Result<usize> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        let (from, to) = (from.trim_end_matches('/'), to.trim_end_matches('/'));
        let rels: Vec<String> = {
            let mut st = tx.prepare("SELECT rel FROM files WHERE folder = ?1 AND (rel = ?2 OR substr(rel, 1, ?3) = ?4)")?;
            let prefix = format!("{from}/");
            st.query_map(params![from_folder, from, prefix.chars().count() as i64, prefix], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        let mut followed: Vec<((i64, String), (i64, String))> = Vec::with_capacity(rels.len());
        for rel in &rels {
            let new_rel = format!("{to}{}", &rel[from.len()..]);
            followed.push(((from_folder, rel.clone()), (to_folder, new_rel.clone())));
            if (to_folder, new_rel.as_str()) != (from_folder, rel.as_str()) {
                for table in folders::FILE_TABLES {
                    // SE2 (Q1): each table's rows written as its owner's.
                    let _owner = cratarr_core::db::owned::acting_for(table);
                    tx.execute(&format!("DELETE FROM {table} WHERE folder = ?1 AND rel = ?2"), params![to_folder, new_rel])?;
                }
            }
            tx.execute("DELETE FROM source_ids WHERE folder = ?1 AND rel = ?2", params![from_folder, rel])?;
            tx.execute(
                "UPDATE files SET folder = ?3, rel = ?4, trashed = ?5, gone_at = NULL WHERE folder = ?1 AND rel = ?2",
                params![from_folder, rel, to_folder, new_rel, trashed],
            )?;
            for table in ["tags", "analysis", "analysis_shape", "analysis_band_wave", "beat_this"] {
                // SE2 (Q1): each table's rows written as its owner's.
                let _owner = cratarr_core::db::owned::acting_for(table);
                tx.execute(&format!("UPDATE {table} SET folder = ?3, rel = ?4 WHERE folder = ?1 AND rel = ?2"), params![from_folder, rel, to_folder, new_rel])?;
            }
        }
        // Their signals by the new keys, in their own file, after the catalogue's commit (Q-AN2-2: a miss costs one recompute), told
        // through what the analyses attached (OWN-1 S4).
        if let Some(files) = self.files_followed().get().cloned() {
            tx.after_commit(move || files.files_moved(&followed));
        }
        Ok(rels.len())
    }

    fn set_tracks(&self, tx: &CatalogueTx, files: &[((i64, String), Option<i64>)]) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        crate::files::tracks_set(tx, files)?;
        if !files.is_empty() {
            self.told_after_commit(tx);
        }
        Ok(())
    }

    fn hand_over(&self, tx: &CatalogueTx, path: &Path, replaced: &Path, track: i64) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        let Some((folder, rel)) = self.place_of_path(path) else {
            anyhow::bail!("{} is in no library", path.display());
        };
        let replaces = self.place_of_path(replaced).filter(|(f, _)| *f == folder).map(|(_, r)| r);
        crate::files::handed_over(tx, cratarr_domain::ids::FolderId::from_raw(folder), &rel, track, replaces.as_deref())?;
        Ok(())
    }

    // --- A file's analysis (decision 0035) ---
    //
    // Kept per file as it was when analysed (its size and mtime): a file changed since, or analysed by an older
    // `analysis::VERSION`, waits to be analysed again (`unanalysed`). It follows its file through moves, a parked
    // folder and the trash, as the tags do.

    fn carry_over(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, before: (u64, i64), after: (u64, i64)) -> Result<()> {
        // SE1: the file's analyses and its row carried over together, in one transaction.
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        for table in ["analysis", "beat_this"] {
            // SE2 (Q1): each table's rows written as its owner's.
            let _owner = cratarr_core::db::owned::acting_for(table);
            tx.execute(
                &format!("UPDATE {table} SET size = ?3, mtime = ?4 WHERE folder = ?1 AND rel = ?2 AND size = ?5 AND mtime = ?6"),
                params![folder.number(), rel, after.0 as i64, after.1, before.0 as i64, before.1],
            )?;
        }
        tx.execute("UPDATE files SET size = ?3, mtime = ?4, state = 0, shared = 0 WHERE folder = ?1 AND rel = ?2", params![folder.number(), rel, after.0 as i64, after.1])?;
        Ok(())
    }
}

impl CatalogueTracks for Catalogue {
    fn records_under(&self, folder: FolderKey, dir: &str) -> Result<Vec<i64>> {
        let prefix = format!("{}/", dir.trim_end_matches('/'));
        let db = self.reader()?;
        let mut st = db.prepare_cached(&format!(
            "SELECT DISTINCT t.record FROM files f JOIN tracks t ON t.id = f.track
              WHERE f.folder = ?1 AND substr(f.rel, 1, ?2) = ?3 AND t.record IS NOT NULL AND t.retired_at IS NULL AND {PRESENT_F} ORDER BY t.record"
        ))?;
        let rows = st.query_map(params![folder.number(), prefix.chars().count() as i64, prefix], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // ----- Track identity (decision 0011 §4) -----

    #[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
    fn identify(&self, tx: &CatalogueTx) -> Result<(usize, usize)> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        // Its ids lost: nothing given out, nothing retired, until it is restored or started afresh (0101).
        if self.ids_lost() {
            return Ok((0, 0));
        }
        let now = now();
        let folders = self.folders();
        let facts = |sql: &str| -> Result<Vec<Identified>> {
            let mut st = tx.prepare(sql)?;
            let rows = st.query_map([], |r| Ok(Identified { folder: FolderKey::of_row(r.get(0)?), rel: r.get(1)?, duration_ms: r.get(2)?, track: r.get(3)?, size: r.get(4)?, mtime: r.get(5)? }))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        let mut new = facts(&format!(
            "SELECT folder, rel, duration_ms, track, size, mtime FROM files WHERE track IS NULL AND state != {PENDING} AND {PRESENT}"
        ))?;
        let mut moved = 0;
        let mut claimed: std::collections::HashSet<(i64, String)> = std::collections::HashSet::new();
        // Files Cratarr handed a track to: theirs before any rule.
        moved += identify::handed_over_in(tx, &mut new, &mut claimed, now)?;
        let gone = facts("SELECT folder, rel, duration_ms, track, size, mtime FROM files WHERE gone_at IS NOT NULL AND track IS NOT NULL")?;
        let mut taken: std::collections::HashSet<usize> = std::collections::HashSet::new();
        if !new.is_empty() {
            let mut tag = tx.prepare_cached(
                "SELECT name, value FROM tags WHERE folder = ?1 AND rel = ?2 AND name IN ('musicbrainz_trackid', 'title', 'artist') ORDER BY n",
            )?;
            let mut file_facts = |file: &Identified| -> Result<identity::FileFacts> {
                let mut f = identity::FileFacts {
                    folder: file.folder,
                    track: file.track,
                    name: identity::name_of(&file.rel),
                    duration_ms: file.duration_ms,
                    size: Some(file.size),
                    mtime: Some(file.mtime),
                    ..Default::default()
                };
                for row in tag.query_map(params![file.folder.number(), file.rel], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
                    let (name, value) = row?;
                    let slot = match name.as_str() {
                        "musicbrainz_trackid" => &mut f.recording,
                        "title" => &mut f.title,
                        _ => &mut f.artist,
                    };
                    if slot.is_none() && !value.trim().is_empty() {
                        *slot = Some(identity::fold(&value));
                    }
                }
                Ok(f)
            };
            let new_facts = new.iter().map(&mut file_facts).collect::<Result<Vec<_>>>()?;
            let gone_facts = gone.iter().map(&mut file_facts).collect::<Result<Vec<_>>>()?;
            drop(tag);
            for (n, g) in identity::match_moves_by_folder(&new_facts, &gone_facts) {
                let (Identified { folder: nf, rel: nr, .. }, Identified { folder: gf, rel: gr, track, .. }) = (&new[n], &gone[g]);
                tx.execute("UPDATE files SET track = ?3 WHERE folder = ?1 AND rel = ?2", params![nf.number(), nr, track])?;
                identify::carry_came(tx, (nf.number(), nr), (gf.number(), gr))?;
                // The same sound under another name: what was worked out of it goes along, and is read while the file is as it was then.
                for table in ["analysis", "analysis_shape", "analysis_band_wave", "beat_this"] {
                    // SE2 (Q1): each table's rows written as its owner's.
                    let _owner = cratarr_core::db::owned::acting_for(table);
                    tx.execute(&format!("UPDATE OR IGNORE {table} SET folder = ?3, rel = ?4 WHERE folder = ?1 AND rel = ?2"), params![gf.number(), gr, nf.number(), nr])?;
                }
                for table in folders::FILE_TABLES {
                    // SE2 (Q1): each table's rows written as its owner's.
                    let _owner = cratarr_core::db::owned::acting_for(table);
                    tx.execute(&format!("DELETE FROM {table} WHERE folder = ?1 AND rel = ?2"), params![gf.number(), gr])?;
                }
                claimed.insert((nf.number(), nr.clone()));
                taken.insert(g);
                moved += 1;
            }
            // A retired track comes back as itself (0101 point 11: a missing entry relinks by itself): a file moved
            // outside Cratarr after the gone files' day, or fetched again, by the same rules, among the retired tracks
            // that share something with a new file (there may be thousands).
            let free: Vec<usize> = (0..new.len()).filter(|&n| !claimed.contains(&(new[n].folder.number(), new[n].rel.clone()))).collect();
            if !free.is_empty() {
                let free_facts: Vec<identity::FileFacts> = free.iter().map(|&n| new_facts[n].clone()).collect();
                let retired = identify::retired_like(tx, &free_facts)?;
                let retired_facts: Vec<identity::FileFacts> = retired.iter().map(|(_, f)| f.clone()).collect();
                for (i, r) in identity::match_moves(&free_facts, &retired_facts) {
                    let Identified { folder, rel, .. } = &new[free[i]];
                    // Its old row went as it retired: when the track was born is what is left of when it came.
                    tx.execute(
                        "UPDATE files SET track = ?3, came = (SELECT born FROM tracks WHERE id = ?3) WHERE folder = ?1 AND rel = ?2",
                        params![folder.number(), rel, retired[r].0],
                    )?;
                    tx.execute("UPDATE tracks SET retired_at = NULL, back = 1 WHERE id = ?1", [retired[r].0])?;
                    claimed.insert((folder.number(), rel.clone()));
                    moved += 1;
                }
            }
        }
        let mut fresh = 0;
        {
            let mut born = tx.prepare_cached("INSERT INTO tracks (born) VALUES (?1)")?;
            let mut give = tx.prepare_cached("UPDATE files SET track = ?3 WHERE folder = ?1 AND rel = ?2")?;
            for file in new.iter().filter(|f| !claimed.contains(&(f.folder.number(), f.rel.clone()))) {
                born.execute([now])?;
                give.execute(params![file.folder.number(), file.rel, tx.last_insert_rowid()])?;
                fresh += 1;
            }
        }
        // Retire: gone too long, or trashed and the trash emptied.
        let mut retire: Vec<(i64, String)> = gone
            .iter()
            .enumerate()
            .filter(|(i, _)| !taken.contains(i))
            .map(|(_, f)| (f.folder.number(), f.rel.clone()))
            .collect();
        {
            let mut st = tx.prepare("SELECT folder, rel FROM files WHERE gone_at IS NOT NULL AND gone_at >= ?1")?;
            let recent: std::collections::HashSet<(i64, String)> =
                st.query_map([now - GONE_KEEP_SECS], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            retire.retain(|k| !recent.contains(k));
            let mut st = tx.prepare("SELECT DISTINCT folder, trashed FROM files WHERE trashed IS NOT NULL")?;
            let trashed: Vec<(i64, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            for (folder, token) in trashed {
                let still = folders.get(FolderKey::of_row(folder)).is_some_and(|f| f.join(folders::TRASH_DIR).join(&token).exists());
                if !still {
                    let mut st = tx.prepare("SELECT rel FROM files WHERE folder = ?1 AND trashed = ?2")?;
                    let rels: Vec<String> = st.query_map(params![folder, token], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
                    retire.extend(rels.into_iter().map(|r| (folder, r)));
                }
            }
        }
        // A track lives while any copy holds a file of it, gone a while or in a trash included: the last one retires it.
        for (folder, rel) in &retire {
            tx.execute(
                &format!(
                    "UPDATE tracks SET retired_at = ?3, {REMEMBER} WHERE id = (SELECT track FROM files WHERE folder = ?1 AND rel = ?2)
                         AND NOT EXISTS (SELECT 1 FROM files o WHERE o.track = tracks.id AND (o.folder != ?1 OR o.rel != ?2))"
                ),
                params![folder, rel, now],
            )?;
            for table in folders::FILE_TABLES {
                // SE2 (Q1): each table's rows written as its owner's.
                let _owner = cratarr_core::db::owned::acting_for(table);
                tx.execute(&format!("DELETE FROM {table} WHERE folder = ?1 AND rel = ?2"), params![folder, rel])?;
            }
        }
        // A track no file row holds retires too (SCENARIOS-S4 S4.14's orphans): its last row went without retiring it (a folder
        // forgotten before 2026-10-15's parking), and no row's going ever will. A row gone a while or parked still holds it.
        tx.execute("UPDATE tracks SET retired_at = ?1 WHERE retired_at IS NULL AND NOT EXISTS (SELECT 1 FROM files f WHERE f.track = tracks.id)", [now])?;
        // Its records follow the tracks this pass retired (the same-answers run of 0.19: not only where `assign_records` runs).
        self.tracks_changed(tx, now)?;
        let (moved, fresh) = (moved, fresh);
        // The visuals' signals of the files gone are the analyses' to sweep, after the pass (AN2.5, cut 10): they sit above.
        Ok((moved, fresh))
    }

    fn tracks_alive(&self) -> Result<Vec<i64>> {
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT id FROM tracks WHERE retired_at IS NULL")?;
        let rows = st.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn holds_live_tracks(&self) -> Result<bool> {
        Ok(self.reader()?.prepare_cached("SELECT 1 FROM tracks WHERE retired_at IS NULL LIMIT 1")?.exists([])?)
    }

    fn tracks_to_follow(&self) -> Result<Vec<(i64, i64)>> {
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT old, id FROM track_moved WHERE followed = 0")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn tracks_followed(&self, tx: &CatalogueTx, moved: &[(i64, i64)]) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        crate::files::tracks_followed(tx, moved)
    }

    fn moved_tracks(&self) -> Result<HashMap<i64, i64>> {
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT old, id FROM track_moved")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn remembered(&self, track: i64) -> Option<Remembered> {
        self.catalogue_file().read_or_default("remembered", |db| {
            let file: Option<(i64, String, Option<i64>)> = db
                .query_row(
                    "SELECT folder, rel, duration_ms FROM files WHERE track = ?1 ORDER BY gone_at IS NOT NULL LIMIT 1",
                    [track],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .ok()
                .flatten();
            if let Some((folder, rel, duration_ms)) = file {
                let tag = |name: &str| {
                    db.query_row(
                        "SELECT value FROM tags WHERE folder = ?1 AND rel = ?2 AND name = ?3 ORDER BY n LIMIT 1",
                        params![folder, rel, name],
                        |r| r.get::<_, String>(0),
                    )
                    .optional()
                    .ok()
                    .flatten()
                };
                return Some(Remembered {
                    title: tag("title"),
                    artist: tag("artist"),
                    album: tag("album"),
                    recording: tag("musicbrainz_trackid"),
                    duration_ms,
                    retired: false,
                });
            }
            db.query_row(
                "SELECT was_title, was_artist, was_album, was_recording, was_ms, retired_at IS NOT NULL FROM tracks WHERE id = ?1",
                [track],
                |r| Ok(Remembered { title: r.get(0)?, artist: r.get(1)?, album: r.get(2)?, recording: r.get(3)?, duration_ms: r.get(4)?, retired: r.get(5)? }),
            )
            .optional()
            .ok()
            .flatten()
        })
    }

    fn track_of(&self, folder: FolderKey, rel: &str) -> Option<i64> {
        // On a reader (S4.5); one that cannot open, or a read that fails, says so and answers none, as a failed ask here always
        // has: a playlist line read as missing then shows why in the log.
        self.plain_reader()?
            .query_row(&format!("SELECT track FROM files WHERE folder = ?1 AND rel = ?2 AND {PRESENT}"), params![folder.number(), rel], |r| r.get(0))
            .optional()
            .inspect_err(|e| tracing::warn!(target: "store", "the catalogue's track of a file: {e:#}"))
            .ok()
            .flatten()
            .flatten()
    }

    fn track_by_path(&self, folder: &str, rel: &str) -> Option<String> {
        let at = self.folders().id_of(std::path::Path::new(folder))?;
        self.track_of(at, rel).map(cratarr_rules::ids::song)
    }

    fn record_of_track(&self, track: cratarr_domain::ids::TrackId) -> Option<i64> {
        let track = track.number();
        self.catalogue_file().read_or_default("record_of_track", |db| db.query_row("SELECT record FROM tracks WHERE id = ?1", [track], |r| r.get::<_, Option<i64>>(0)).optional().ok().flatten().flatten())
    }

    fn join_records(&self, tx: &CatalogueTx, albums: &[served::AlbumCopy]) -> Result<usize> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        let held = folders::Held::read(tx)?;
        let mut given = 0;
        {
            let mut join = tx.prepare_cached("UPDATE tracks SET record = ?2, disc = ?3, number = ?4 WHERE id = ?1 AND record IS NULL")?;
            for (a, record) in albums.iter().filter_map(|a| Some((a, held.vote(a)?))) {
                for (track, disc, number) in &a.tracks {
                    given += join.execute(params![track, record, disc, number])?;
                }
            }
        }
        Ok(given)
    }

    fn song_now(&self, id: &str) -> String {
        self.track_of_source(cratarr_core::source::CRATARR, id).map_or_else(|| id.to_string(), cratarr_domain::ids::TrackId::served)
    }

    fn born_of(&self, track: cratarr_domain::ids::TrackId) -> Option<i64> {
        let track = track.number();
        self.catalogue_file().read_or_default("born_of", |db| db.query_row("SELECT born FROM tracks WHERE id = ?1", [track], |r| r.get(0)).optional().ok().flatten())
    }

    fn forgotten_at(&self, subject: &str) -> Result<Option<i64>> {
        let read = |db: &Connection| -> Result<Option<i64>> {
            Ok(db.prepare_cached("SELECT at FROM forgotten WHERE subject = ?1")?.query_row([subject], |r| r.get(0)).optional()?)
        };
        read(&*self.reader()?)
    }
}

impl CatalogueCrateFacts for Catalogue {
    #[cfg(any(test, feature = "test-utils"))]
    fn facts_took_for_tests(&self) -> Option<i64> {
        self.facts().lock().unwrap().as_ref().map(|k| k.kept.took)
    }

    fn crate_facts_for_request(&self) -> Result<Arc<Vec<cratarr_rules::crates::Facts>>> {
        if let Some(facts) = self.crate_facts_kept() {
            return Ok(facts);
        }
        self.wake_facts();
        Err(record_glue::FactsPreparing.into())
    }

    fn facts_failed(&self, stamps: Option<cratarr_domain::facts_due::Stamps>, error: &str, now: i64) -> cratarr_domain::facts_due::Failed {
        let mut kept = self.facts_failure().lock().unwrap_or_else(|p| p.into_inner());
        let failed = cratarr_domain::facts_due::failed_again(kept.as_ref().map(|(f, _)| f), stamps, now);
        *kept = Some((failed, error.lines().next().unwrap_or_default().to_string()));
        failed
    }

    fn facts_succeeded(&self) {
        *self.facts_failure().lock().unwrap_or_else(|p| p.into_inner()) = None;
    }

    fn facts_failing(&self) -> Option<cratarr_domain::facts_due::Failing> {
        let kept = self.facts_failure().lock().unwrap_or_else(|p| p.into_inner());
        kept.as_ref()
            .filter(|(f, _)| f.failures >= cratarr_domain::facts_due::FAILING)
            .map(|(f, error)| cratarr_domain::facts_due::Failing { failures: f.failures, since: f.first, error: error.clone() })
    }

    fn crate_facts_kept(&self) -> Option<Arc<Vec<cratarr_rules::crates::Facts>>> {
        // Whether they are due reads the stamps of four owners: the watcher's question, at the top, never the read's (OWN-1 catalogue
        // cut of the kept read from `facts_due`). Woken before the read: a watcher that builds at once (the tests') has them in for it.
        self.wake_facts();
        self.facts().lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|k| k.facts.clone())
    }

    fn crate_core_of(&self, facts: &Arc<Vec<cratarr_rules::crates::Facts>>) -> Option<Arc<cratarr_rules::crates::AlikeCore>> {
        let kept = self.facts().lock().unwrap_or_else(|p| p.into_inner());
        kept.as_ref().filter(|k| Arc::ptr_eq(&k.facts, facts)).map(|k| k.core.clone())
    }

    fn facts_need_mb(&self) -> u64 {
        self.facts_need_mb_field().load(Ordering::Relaxed)
    }

    fn facts_ready(&self) -> bool {
        self.facts().lock().unwrap_or_else(|p| p.into_inner()).is_some()
    }

    fn set_facts_hook(&self, wake: Box<dyn Fn(&Catalogue) + Send + Sync>) {
        let _ = self.facts_hook().set(wake);
    }

    fn on_facts_swapped(&self, name: &'static str, let_go: Box<dyn Fn() + Send + Sync>) {
        let mut told = self.facts_swapped().lock().unwrap_or_else(|p| p.into_inner());
        if !told.iter().any(|(n, _)| *n == name) {
            told.push((name, let_go));
        }
    }

    fn tell_facts_swapped(&self) {
        let told = self.facts_swapped().lock().unwrap_or_else(|p| p.into_inner());
        for (_, let_go) in told.iter() {
            let_go();
        }
    }

    fn facts_watched(&self) -> bool {
        self.facts_hook().get().is_some()
    }

    fn library_checked(&self) {
        self.wake_facts();
    }

    fn wake_facts(&self) {
        if let Some(wake) = self.facts_hook().get() {
            wake(self);
        }
    }
}

impl CatalogueLines for Catalogue {
    fn line_track_ids(&self, source: &str, lines: &[String]) -> Result<Vec<Option<String>>> {
        let db = self.reader()?;
        lines
            .iter()
            .map(|l| match self.place_of_line(l) {
                Some((folder, rel)) => served::item_at(&db, source, FolderKey::of_row(folder), &rel),
                None => Ok(None),
            })
            .collect()
    }

    fn lines_of(&self, source: &str, ids: &[String]) -> Result<std::collections::HashSet<String>> {
        if source == cratarr_core::source::CRATARR {
            return Ok(ids.iter().filter_map(|id| self.row_line(self.track_of_source(source, id)?)).collect());
        }
        let folders = self.folders();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT folder, rel FROM source_ids WHERE source = ?1 AND track_id = ?2 AND folder >= 0")?;
        let mut out = std::collections::HashSet::new();
        for id in ids {
            for place in st.query_map(params![source, id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
                let (folder, rel) = place?;
                out.extend(folders::line_in(&folders, FolderKey::of_row(folder), &rel));
            }
        }
        Ok(out)
    }

    fn line_of(&self, folder: FolderKey, rel: &str) -> Option<String> {
        folders::line_in(&self.folders(), folder, rel)
    }

    fn row_line(&self, track: cratarr_domain::ids::TrackId) -> Option<String> {
        let files = self.files_of(track);
        let row_of = self.row_of().get();
        // No lookup attached (a test's catalogue): the line by its folders. Never in production, where the server attaches its
        // lookup to its catalogue: said once if it is.
        #[cfg(not(any(test, feature = "test-utils")))]
        if row_of.is_none() && files.len() > 1 {
            static SAID: std::sync::Once = std::sync::Once::new();
            SAID.call_once(|| tracing::warn!(target: "library", "a track's line read by its folders: its catalogue has no row lookup attached"));
        }
        let row = row_of.filter(|_| files.len() > 1).and_then(|row_of| row_of(track));
        served::row_line_of(&self.folders(), &files, row.as_ref())
    }

    fn path_of_line(&self, line: &str) -> Option<PathBuf> {
        let (folder, rel) = self.place_of_line(line)?;
        Some(self.folders().get(FolderKey::of_row(folder))?.join(rel))
    }

    fn place_of_line(&self, line: &str) -> Option<(i64, String)> {
        let folders = self.folders();
        let (first, root) = folders.first()?;
        if !line.starts_with("../") {
            return Some((first.number(), line.to_string()));
        }
        let mut target = root.clone();
        for part in line.split('/') {
            match part {
                ".." => {
                    if !target.pop() {
                        return None;
                    }
                }
                "" | "." => {}
                p => target.push(p),
            }
        }
        folders.iter().filter(|(id, _)| *id != first).find_map(|(id, f)| {
            let rel = target.strip_prefix(f).ok()?.to_string_lossy().replace('\\', "/");
            (!rel.is_empty()).then_some((id.number(), rel))
        })
    }

    fn lines_now(&self, lines: &[(String, Option<i64>)]) -> Result<Vec<String>> {
        // Which lines to follow, and to which track, on one reader; `row_line` reads on its own, after it (a catalogue in memory
        // reads on its writer).
        let follow: Vec<Option<i64>> = {
            let db = self.reader()?;
            let mut present = db.prepare_cached(&format!("SELECT 1 FROM files WHERE folder = ?1 AND rel = ?2 AND {PRESENT}"))?;
            lines
                .iter()
                .map(|(line, track)| {
                    let here = match self.place_of_line(line) {
                        Some((folder, rel)) => present.exists(params![folder, rel])?,
                        None => false,
                    };
                    Ok(match (here, track) {
                        (false, Some(track)) => Some(taken_by(&db, *track)?),
                        _ => None,
                    })
                })
                .collect::<Result<_>>()?
        };
        Ok(lines.iter().zip(follow).map(|((line, _), now)| now.and_then(|track| self.row_line(cratarr_domain::ids::TrackId::from_raw(track))).unwrap_or_else(|| line.clone())).collect())
    }

    fn track_of_line(&self, line: &str) -> Option<String> {
        let (folder, rel) = self.place_of_line(line)?;
        self.track_of(FolderKey::of_row(folder), &rel).map(cratarr_rules::ids::song)
    }
}

impl CatalogueServedRows for Catalogue {
    fn gains(&self) -> Option<&dyn cratarr_core::gains::AlbumGains> {
        self.gains_field().get().map(|g| g.as_ref())
    }

    #[cfg(any(test, feature = "test-utils"))]
    fn file_rows(&self, source: &str, folder: FolderKey, rels: &[String]) -> Result<Vec<served::FileRow>> {
        let places: Vec<Option<(i64, String)>> = rels.iter().map(|r| Some((folder.number(), r.clone()))).collect();
        self.rows_at(source, &places)
    }

    fn rows_at(&self, source: &str, places: &[Option<(i64, String)>]) -> Result<Vec<served::FileRow>> {
        let db = self.reader()?;
        let mut file = db.prepare_cached(&format!("SELECT duration_ms FROM files WHERE folder = ?1 AND rel = ?2 AND {PRESENT}"))?;
        let mut tags = db.prepare_cached(
            "SELECT name, value FROM tags WHERE folder = ?1 AND rel = ?2
             AND name IN ('title', 'artist', 'album', 'albumartist', 'tracknumber', 'discnumber', 'originaldate', 'date', 'bpm') ORDER BY n",
        )?;
        let mut analysed = db.prepare_cached(
            "SELECT a.bpm, a.duration_secs, a.complete FROM analysis a JOIN files f ON f.folder = a.folder AND f.rel = a.rel
             WHERE a.folder = ?1 AND a.rel = ?2 AND a.size = f.size AND a.mtime = f.mtime",
        )?;
        // "3", "3/12": the number before a slash.
        let number = |v: &str| v.split('/').next().and_then(|n| n.trim().parse::<u32>().ok());
        // "1994", "1994-05-01": the year as the pure core reads a date (`hygiene::year`), a placeholder none.
        let year = |v: &str| cratarr_rules::hygiene::year(v).and_then(|y| i32::try_from(y).ok());
        places
            .iter()
            .map(|place| {
                let Some((folder, rel)) = place else { return Ok(served::FileRow::default()) };
                let mut row = served::FileRow { duration_ms: file.query_row(params![folder, rel], |r| r.get::<_, Option<i64>>(0)).optional()?.flatten(), ..served::FileRow::default() };
                let found = tags.query_map(params![folder, rel], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
                let (mut original, mut date, mut bpm) = (None, None, None);
                for t in found {
                    let (name, value) = t?;
                    // The first value of each (a tag can hold several), a fact through the one tag rule (WM.2).
                    match name.as_str() {
                        "title" => drop(served::fact_value(&name, &value).map(|v| row.title.get_or_insert(v))),
                        "artist" => drop(served::fact_value(&name, &value).map(|v| row.artist.get_or_insert(v))),
                        "album" => drop(served::fact_value(&name, &value).map(|v| row.album.get_or_insert(v))),
                        "albumartist" => drop(served::fact_value(&name, &value).map(|v| row.album_artist.get_or_insert(v))),
                        "tracknumber" => row.track = row.track.or_else(|| number(&value)),
                        "discnumber" => row.disc = row.disc.or_else(|| number(&value)),
                        "originaldate" => original = original.or_else(|| year(&value)),
                        "bpm" => bpm = bpm.or_else(|| cratarr_rules::crates::bpm_of(&value)),
                        _ => date = date.or_else(|| year(&value)),
                    }
                }
                row.year = original.or(date);
                let (analysed_bpm, measured, complete) = analysed
                    .query_row(params![folder, rel], |r| Ok((r.get::<_, Option<f64>>(0)?, r.get::<_, Option<f64>>(1)?, r.get::<_, Option<bool>>(2)?)))
                    .optional()?
                    .unwrap_or((None, None, None));
                // As the served library reads them (243a89db): nothing from a decode that stopped early, and a whole
                // decode's length where the file's header said otherwise by more than 1.5 s.
                let trusted = complete != Some(false);
                row.bpm = bpm.or(analysed_bpm.filter(|_| trusted)).map(f64::round).filter(|b| *b > 0.0).map(|b| b as u32);
                if complete == Some(true)
                    && let Some(secs) = measured.filter(|s| *s > 0.0)
                {
                    let ms = (secs * 1000.0).round() as i64;
                    if row.duration_ms.is_none_or(|d| (d - ms).abs() > 1_500) {
                        row.duration_ms = Some(ms);
                    }
                }
                row.track_id = served::item_at(&db, source, FolderKey::of_row(*folder), rel)?;
                Ok(row)
            })
            .collect()
    }

    fn album_facts(&self, folder: FolderKey) -> Result<Vec<served::AlbumFact>> {
        let db = self.reader()?;
        let dir_of = |rel: &str| rel.rsplit_once('/').map_or(String::new(), |(d, _)| d.to_string());
        let mut by_dir: BTreeMap<String, served::AlbumFact> = BTreeMap::new();
        let mut st = db.prepare(&format!("SELECT rel, format, bitrate, duration_ms FROM files WHERE folder = ?1 AND {PRESENT}"))?;
        let rows = st.query_map(params![folder.number()], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, Option<i64>>(3)?))
        })?;
        for row in rows {
            let (rel, format, kbps, ms) = row?;
            let dir = dir_of(&rel);
            let e = by_dir.entry(dir.clone()).or_insert_with(|| served::AlbumFact { dir, ..served::AlbumFact::default() });
            // Summed while every file's length is known; one unknown leaves the whole unknown.
            let sum = if e.tracks == 0 { Some(0) } else { e.duration_ms };
            e.duration_ms = sum.zip(ms.filter(|m| *m > 0)).map(|(d, m)| d + m as u64);
            e.tracks += 1;
            if let Some(f) = format {
                e.formats.insert(f.to_uppercase());
            }
            if let Some(k) = kbps.filter(|k| *k > 0).map(|k| k as u32) {
                e.min_kbps = Some(e.min_kbps.map_or(k, |m| m.min(k)));
            }
        }
        let mut st = db.prepare(
            "SELECT rel, name, value FROM tags WHERE folder = ?1 AND name IN ('album', 'albumartist', 'artist', 'musicbrainz_releasegroupid') ORDER BY rel, n",
        )?;
        let rows = st.query_map(params![folder.number()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
        for row in rows {
            let (rel, name, value) = row?;
            let Some(e) = by_dir.get_mut(&dir_of(&rel)) else { continue };
            let slot = match name.as_str() {
                "album" => &mut e.album,
                "albumartist" => &mut e.album_artist,
                "artist" => &mut e.artist,
                _ => &mut e.release_group,
            };
            let value = if name == "musicbrainz_releasegroupid" { Some(value) } else { served::fact_value(&name, &value) };
            if let Some(value) = value.filter(|v| !v.trim().is_empty())
                && slot.is_none()
            {
                *slot = Some(value);
            }
        }
        Ok(by_dir.into_values().collect())
    }

    fn track_rows(&self, folder: FolderKey) -> Result<Vec<served::TrackRow>> {
        let db = self.reader()?;
        let mut rows: Vec<served::TrackRow> = Vec::new();
        let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        let mut st = db.prepare(&format!("SELECT rel, format, bitrate, duration_ms, size FROM files WHERE folder = ?1 AND {PRESENT}"))?;
        let files = st.query_map(params![folder.number()], |r| {
            Ok(served::TrackRow {
                folder,
                rel: r.get(0)?,
                format: r.get::<_, Option<String>>(1)?.map(|f| f.to_uppercase()),
                kbps: r.get::<_, Option<i64>>(2)?.filter(|k| *k > 0).map(|k| k as u32),
                duration_ms: r.get::<_, Option<i64>>(3)?.filter(|d| *d > 0).map(|d| d as u64),
                size: r.get::<_, i64>(4)?.max(0) as u64,
                tags: Vec::new(),
            })
        })?;
        for f in files {
            let f = f?;
            index.insert(f.rel.clone(), rows.len());
            rows.push(f);
        }
        let names = served::TrackRow::TAGS.map(|n| format!("'{n}'")).join(", ");
        let mut st = db.prepare(&format!("SELECT rel, name, value FROM tags WHERE folder = ?1 AND name IN ({names}) ORDER BY rel, n"))?;
        let tags = st.query_map(params![folder.number()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
        for t in tags {
            let (rel, name, value) = t?;
            if let Some(&i) = index.get(&rel) {
                rows[i].tags.push((name, value));
            }
        }
        Ok(rows)
    }

    fn served_rows(&self, folder: FolderKey) -> Result<Vec<served::ServedRow>> {
        served::served_rows(&*self.reader()?, folder, self.gains())
    }

    fn served_rows_in(&self, folder: FolderKey, dir: &str) -> Result<Vec<served::ServedRow>> {
        served::served_rows_in(&*self.reader()?, folder, Some(dir), self.gains())
    }

    fn cover_prints(&self) -> Result<HashMap<(FolderKey, String), served::CoverDir>> {
        served::cover_prints(&*self.reader()?)
    }

    fn served_fingerprint(&self) -> Result<String> {
        served::served_fingerprint(&*self.reader()?)
    }

    #[cfg(any(test, feature = "test-utils"))]
    fn album_gains(&self, folder: FolderKey) -> Result<HashMap<String, (f32, f32)>> {
        self.gains().expect("the albums' gains reader, attached").album_gains(&*self.reader()?, folder, None)
    }
}

#[cfg(test)]
mod tests;
