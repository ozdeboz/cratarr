//! What the trait's methods from `store`'s `catalogue::parts::folders` read of their own file, as it held it.
use cratarr_domain::ids::FolderKey;
use cratarr_core::run::Blocking;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use anyhow::Result;
use rusqlite::{Connection, params};
use serde::Serialize;
use cratarr_core::source::Source;
use cratarr_store::catalogue::Catalogue;
use cratarr_store::catalogue::PRESENT;
use cratarr_store::catalogue::PRESENT_F;
use cratarr_store::catalogue::Place;
use cratarr_core::now;
use super::served::{AlbumCopy, served};
use super::identify::files_alike;
use cratarr_store::catalogue::Say;
use cratarr_store::catalogue::vote_of;

/// Tags read per batch; the lock is released between batches.
pub const TAG_BATCH: usize = 100;
/// Tracks asked of a server per page (measured on Jellyfin 10.11: 500 in about 5 s; on 2026-10-14, busy, 500 took
/// more than the 20 s a request may take, so 250).
const PAGE: usize = 250;
/// Between passes when nothing asks for one sooner: a change made by hand in a library's folder is read within this (the owner,
/// 2026-12-07: five minutes is fine). Ten seconds under test (test speed, the owner's), as soulseek's `PACE` is short there.
pub const PASS_EVERY: Duration = Duration::from_secs(if cfg!(any(test, feature = "test-utils")) { 10 } else { RELEASE_PASS_SECS });
/// A release build's [`PASS_EVERY`], in seconds: five minutes.
const RELEASE_PASS_SECS: u64 = 300;
/// A full listing of each server library at least this often, to forget tracks the server dropped.
const FULL_EVERY_SECS: i64 = 24 * 3600;

/// Every table holding a row per file, by folder and path: what a move, a parked folder or a retirement takes along. A table with
/// both goes here or says why not (`every_table_by_folder_and_path_goes_with_its_file`), or it stays at a place its file left.
pub(crate) const FILE_TABLES: [&str; 10] = ["files", "cover_files", "tags", "tags_due", "source_ids", "analysis", "analysis_shape", "analysis_band_wave", "beat_this", "analysis_failed"];

/// A table's rows of one file made again as another file's (C39, `copy_rows`): every column as it is but its place (`folder`,
/// `rel`) and those `set` gives. The columns are the table's own (`PRAGMA table_info`), so a column added later is copied too. How
/// many rows. Blocking.
pub(super) fn copy_row(tx: &Connection, table: &str, from: (i64, &str), to: (i64, &str), set: &[(&str, rusqlite::types::Value)]) -> Result<usize> {
    // SE2 (Q1): each table's rows written as its owner's.
    let _owner = cratarr_core::db::owned::acting_for(table);
    let columns: Vec<String> = tx.prepare(&format!("PRAGMA table_info({table})"))?.query_map([], |r| r.get::<_, String>(1))?.collect::<rusqlite::Result<_>>()?;
    let picked: Vec<String> = columns
        .iter()
        .map(|c| match c.as_str() {
            "folder" => "?1".to_string(),
            "rel" => "?2".to_string(),
            c => set.iter().position(|(name, _)| *name == c).map_or_else(|| format!("\"{c}\""), |i| format!("?{}", i + 5)),
        })
        .collect();
    let named: Vec<String> = columns.iter().map(|c| format!("\"{c}\"")).collect();
    let sql = format!("INSERT INTO {table} ({}) SELECT {} FROM {table} WHERE folder = ?3 AND rel = ?4", named.join(", "), picked.join(", "));
    let mut values: Vec<rusqlite::types::Value> = vec![to.0.into(), to.1.to_string().into(), from.0.into(), from.1.to_string().into()];
    values.extend(set.iter().map(|(_, v)| v.clone()));
    Ok(tx.execute(&sql, rusqlite::params_from_iter(values))?)
}

pub(crate) fn holds_nothing(path: &str) -> bool {
    std::fs::read_dir(path).map_or(true, |mut d| !d.any(|e| e.is_ok_and(|e| !e.file_name().to_string_lossy().starts_with('.'))))
}

// SE2: the meta keys a folder's moves and walks keep are the catalogue's.
use cratarr_store::catalogue::parts::folders::InUse;
use cratarr_store::catalogue::parts::folders::Progress;
use crate::catalogue_in_use::CatalogueInUse;
use crate::catalogue_ext::{CatalogueFolders, CatalogueScan, CatalogueLinks, CatalogueFiles, CatalogueTracks};

/// What the tracks hold, as an album's are counted ([`Held::vote`]).
#[derive(Default)]
pub struct Held {
    /// Each track's record.
    pub record: HashMap<i64, i64>,
    /// How many tracks a record has, retired ones too.
    pub(crate) size: HashMap<i64, usize>,
    /// How many files of each record are here now: what says whether anything but one album holds it.
    pub files: HashMap<i64, usize>,
    /// How many of them lie in albums of each rank (`ranked`).
    pub(crate) in_rank: HashMap<(i64, u8), usize>,
    /// Tracks with more than one file: they stay with their record, whichever album one of them sits in.
    pub shared: std::collections::HashSet<i64>,
    /// Tracks back from retirement, not yet held against their albums.
    pub back: std::collections::HashSet<i64>,
    /// Where each track has a file gone a while, or there and not read, by track so a let-go goes the same way every time.
    pub gone: BTreeMap<i64, Vec<Place>>,
}

impl Held {
    pub fn read(db: &Connection) -> Result<Self> {
        let mut held = Held::default();
        let mut st = db.prepare("SELECT id, record, back IS NOT NULL FROM tracks WHERE record IS NOT NULL OR back IS NOT NULL")?;
        for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?, r.get::<_, bool>(2)?)))? {
            let (track, record, back) = row?;
            if let Some(record) = record {
                held.record.insert(track, record);
                *held.size.entry(record).or_default() += 1;
            }
            if back {
                held.back.insert(track);
            }
        }
        let mut st = db.prepare("SELECT track FROM files WHERE track IS NOT NULL GROUP BY track HAVING count(*) > 1")?;
        held.shared = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        let mut st = db.prepare(&format!("SELECT t.record, count(*) FROM files f JOIN tracks t ON t.id = f.track WHERE t.record IS NOT NULL AND {PRESENT_F} AND {} GROUP BY t.record", served("f.")))?;
        held.files = st.query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as usize)))?.collect::<rusqlite::Result<_>>()?;
        let mut st = db.prepare(&format!("SELECT track, folder, rel FROM files WHERE track IS NOT NULL AND (gone_at IS NOT NULL OR ({PRESENT} AND NOT {}))", served("")))?;
        for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))? {
            let (track, folder, rel) = row?;
            held.gone.entry(track).or_default().push((folder, rel));
        }
        Ok(held)
    }

    /// Whether `album` lacks these tracks only for now: each has a file gone a while from where the album lies, or there and
    /// not read. A mount that blinks must not split a record: a gone file comes back, or goes for good within the day, and one
    /// that could not be read is read again when it changes, however long that takes. By the library, not the folder: a disc
    /// gone whole leaves no file of the album in its folder.
    pub fn lacks_for_now(&self, album: &AlbumCopy, tracks: &[i64]) -> bool {
        let lies = |place: &Place| album.files.iter().any(|(folder, _)| *folder == place.0);
        tracks.iter().all(|t| self.gone.get(t).is_some_and(|places| places.iter().any(lies)))
    }

    /// The record nothing but these tracks' album holds: every file of it here now is one of them, and one beside them
    /// stayed, as a track back from retirement says nothing of where it landed. Seven files added outside Cratarr to three of
    /// a record's are no majority for it, and without this it would go, and what names it with it. Of two such, the one it
    /// holds most of, the lowest on a tie. A file each, as `AlbumCopy::tracks` lists them. Files in albums of a lower rank do
    /// not count: a copy that gives way to this one does not stop it being alone (CR18).
    pub(crate) fn alone(&self, tracks: &[i64], rank: u8) -> Option<i64> {
        let mut held: BTreeMap<i64, (usize, bool)> = BTreeMap::new();
        for track in tracks {
            if let Some(record) = self.record.get(track) {
                let vote = held.entry(*record).or_default();
                vote.0 += 1;
                vote.1 |= !self.back.contains(track);
            }
        }
        let here = |record: i64| {
            let below: usize = (0..rank).filter_map(|r| self.in_rank.get(&(record, r))).sum();
            self.files.get(&record).map(|n| n.saturating_sub(below))
        };
        held.into_iter().filter(|(record, (n, stayed))| *stayed && here(*record) == Some(*n)).max_by_key(|(r, (n, _))| (*n, std::cmp::Reverse(*r))).map(|(r, _)| r)
    }

    /// Where these albums' files lie, by each one's rank.
    pub fn ranked(&mut self, albums: &[AlbumCopy]) {
        for a in albums {
            for record in a.tracks.iter().filter_map(|t| self.record.get(&t.0)) {
                *self.in_rank.entry((*record, a.rank)).or_default() += 1;
            }
        }
    }

    /// The record an album's tracks say it is, if they do ([`vote_of`]). Failing that, the record that has no other album to
    /// be in, as what was added beside it can be more than it had: all but that is the library's vote too, as once this has
    /// settled such an album its tracks are unanimous.
    pub fn vote(&self, album: &AlbumCopy) -> Option<i64> {
        let tracks: Vec<i64> = album.tracks.iter().map(|t| t.0).collect();
        let said: Vec<Say> = tracks.iter().map(|t| Say { record: self.record.get(t).copied(), free: !self.shared.contains(t), back: self.back.contains(t) }).collect();
        vote_of(&said, &|record| self.size.get(&record).copied().unwrap_or(0)).or_else(|| self.alone(&tracks, album.rank))
    }
}

/// What the catalogue knows of and holds no file for, for Health's Missing list: nothing here is forgotten by itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Missing {
    pub parked: Vec<ParkedLibrary>,
    /// Tracks whose every file is gone a while, each by one of them.
    pub gone: Vec<MissingTrack>,
    /// Tracks retired, nothing having taken them, the latest first.
    pub retired: Vec<MissingTrack>,
}

/// A library out of use, its rows kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParkedLibrary {
    pub path: String,
    /// Epoch seconds; none for a library parked before that was kept.
    pub since: Option<i64>,
    pub files: u64,
}

/// A track with no file to play.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MissingTrack {
    pub track: i64,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// Where it last lay, in its library.
    pub rel: Option<String>,
    /// Epoch seconds.
    pub since: i64,
}

/// What is wrong with a file, as the catalogue keeps it: broken (it could not be read), else an issue a read found
/// (`cratarr_catalogue::tags::Issue`, by its code).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "FileProblemKind"))]
#[serde(rename_all = "snake_case")]
pub enum ProblemKind {
    Broken,
    DamagedTag,
    NoTags,
    NoLength,
    BadSeektable,
}

impl ProblemKind {
    /// Every kind, worst first.
    pub const ALL: &[Self] =
        &[ProblemKind::Broken, ProblemKind::DamagedTag, ProblemKind::NoTags, ProblemKind::NoLength, ProblemKind::BadSeektable];

    /// The kind a file's stored issue names; none for a name no kind has.
    pub fn of(stored: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|k| k.as_str() == stored)
    }

    /// Its name, as the catalogue stores it: broken, else the issue's code.
    pub fn as_str(self) -> &'static str {
        use crate::tags::Issue;
        match self {
            ProblemKind::Broken => "broken",
            ProblemKind::DamagedTag => Issue::DamagedTag.code(),
            ProblemKind::NoTags => Issue::NoTags.code(),
            ProblemKind::NoLength => Issue::NoLength.code(),
            ProblemKind::BadSeektable => Issue::BadSeektable.code(),
        }
    }
}

/// A file's stored problem as its kind; a stored name no kind has goes to the log, and the file is not listed.
pub(super) fn problem(folder: String, rel: String, stored: &str, detail: Option<String>) -> Option<Problem> {
    let Some(kind) = ProblemKind::of(stored) else {
        tracing::warn!(target: "catalogue", "{folder}/{rel}: a problem no kind names, {stored:?}: not listed");
        return None;
    };
    Some(Problem { folder, rel, kind, detail })
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "FileProblem"))]
#[cfg_attr(test, ts(export))]
pub struct Problem {
    /// The folder as Cratarr sees it, and the file in it.
    pub folder: String,
    pub rel: String,
    pub kind: ProblemKind,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "CatalogueFolder"))]
#[cfg_attr(test, ts(export))]
pub struct FolderStatus {
    pub path: String,
    pub files: u64,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "CatalogueStatus"))]
#[cfg_attr(test, ts(export))]
pub struct Status {
    pub folders: Vec<FolderStatus>,
    pub files: u64,
    pub tags_pending: u64,
    pub tags_failed: u64,
    /// Files with a known id, per server.
    pub linked: BTreeMap<String, u64>,
    /// Files with a problem, per kind: "broken" (cannot be read), "damaged_tag", "no_tags", "no_length".
    pub issues: BTreeMap<String, u64>,
    pub progress: Progress,
}

/// What room reads of the catalogue (`Catalogue::room_rows`, AL01): each own-music folder's bytes not free of room, and each copy in
/// Incoming of a record asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoomRows {
    /// (catalogue folder, bytes): a folder all of whose files are free is not here.
    pub own: Vec<(i64, u64)>,
    pub copies: Vec<RoomCopy>,
}

/// A copy in Incoming of a record asked for, as room reads it: its record, when its first file came (none: not known), its bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomCopy {
    pub record: i64,
    pub came: Option<i64>,
    pub bytes: u64,
}


/// An album action moving a copy's files, for as long as one of these lives ([`Catalogue::copies_moving`]). A clone goes
/// with the blocking move: a request dropped half way ends the action's future, not its move.
pub struct CopiesMoving(pub Arc<AtomicU64>);

impl Clone for CopiesMoving {
    fn clone(&self) -> Self {
        self.0.fetch_add(1, Ordering::SeqCst);
        Self(self.0.clone())
    }
}

impl Drop for CopiesMoving {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The artists a build's record pass made apart (A2.1, R1), each in the log: an artist of their own, by a MusicBrainz id the one of
/// their name could not hold.
pub fn said_apart(apart: &[String]) {
    for a in apart {
        tracing::info!(target: "library", artist = %a, "an artist made apart: their files' MusicBrainz id is no other artist's of the name");
    }
}

/// A file's playlist line among these folders (see `Catalogue::line_of`).
pub fn line_in(folders: &InUse, folder: FolderKey, rel: &str) -> Option<String> {
    let (first, root) = folders.first()?;
    if folder == first {
        return Some(rel.to_string());
    }
    cratarr_domain::playlists::relative_to(root, &folders.get(folder)?.join(rel))
}

/// Where a server's paths lie in each folder: the prefix to strip, per folder id. Found from the catalogue's own
/// files (the same idea as `placement::find_root`, without touching the disk).
#[derive(Default)]
pub struct Roots(pub Vec<(i64, String)>);

impl Roots {
    pub fn locate(&mut self, cat: &Catalogue, path: &str) -> Option<(i64, String)> {
        let norm = path.replace('\\', "/");
        for (folder, root) in &self.0 {
            if let Some(rel) = norm.strip_prefix(root.as_str()) {
                if cratarr_store::placement::safe_relative(rel) {
                    return Some((*folder, rel.to_string()));
                }
            }
        }
        // Unknown so far: strip leading folders until the rest is a catalogued file.
        let absolute = norm.starts_with('/');
        let segs: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
        for folder in cat.folders().ids() {
            for i in 0..segs.len().saturating_sub(1) {
                let rel = segs[i..].join("/");
                if cratarr_store::placement::safe_relative(&rel) && cat.has_file(folder, &rel) {
                    let root = format!("{}{}/", if absolute { "/" } else { "" }, segs[..i].join("/"));
                    self.0.push((folder.number(), root));
                    return Some((folder.number(), rel));
                }
            }
        }
        None
    }
}

/// One server: link its tracks to files, a page at a time. A full listing when due, else only what changed.
pub async fn link_source(cat: &Arc<Catalogue>, id: &str, source: &Arc<dyn Source>) -> Result<()> {
    if !source.lists_tracks() {
        return Ok(());
    }
    let libraries = source.libraries().await?;
    let started = now();
    // What the last passes left, read at once off the async workers (SCENARIOS-ST1.6); each mark below is written the same way.
    let (last_full, last_pass, full_folders, from) = cat
        .blocking({
            let id = id.to_string();
            move |cat| Ok((cat.meta(&format!("full:{id}")), cat.meta(&format!("pass:{id}")), cat.meta(&format!("full-folders:{id}")), cat.meta(&format!("full-from:{id}"))))
        })
        .await?;
    let last_full: i64 = last_full.and_then(|v| v.parse().ok()).unwrap_or(0);
    let last_pass: i64 = last_pass.and_then(|v| v.parse().ok()).unwrap_or(0);
    // Also when the folders changed since the last full listing: a folder added later (Lidarr's, 2026-10-14) got
    // only the tracks the server changed since, and its older ones stayed unplayable until the next day's listing.
    let folders = cat.folders().paths().map(|f| f.display().to_string()).collect::<Vec<_>>().join("
");
    let full = started - last_full >= FULL_EVERY_SECS || full_folders.as_deref() != Some(&folders);
    let since = (!full).then_some(last_pass);
    // A full listing that failed goes on from its last page the next pass, instead of asking for everything again:
    // (library, next page's start, when that listing began). What it began with stays the mark for what was not seen.
    let progress = format!("full-from:{id}");
    let resume = full
        .then_some(from)
        .flatten()
        .and_then(|v| {
            let mut p = v.split(' ');
            Some((p.next()?.to_string(), p.next()?.parse::<usize>().ok()?, p.next()?.parse::<i64>().ok()?))
        })
        .and_then(|(lib, from, began)| libraries.iter().position(|l| l.id == lib).map(|i| (i, from, began)));
    let began = resume.map_or(started, |r| r.2);
    let mut roots = Roots::default();
    for (i, lib) in libraries.iter().enumerate() {
        let mut start = match resume {
            Some((at, _, _)) if i < at => continue,
            Some((at, from, _)) if i == at => from,
            _ => 0,
        };
        loop {
            let page = source.track_paths(&lib.id, since, start, PAGE).await?;
            let n = page.items.len();
            let cat2 = cat.clone();
            let library = lib.id.clone();
            let source_id = id.to_string();
            let items = page.items;
            // Resolving touches the database; keep it off the async threads.
            let mut moved_roots = std::mem::take(&mut roots);
            moved_roots = cratarr_core::run::spawn_blocking(move || -> Result<Roots> {
                let links: Vec<(String, i64, String)> =
                    items.into_iter().filter_map(|(tid, path)| moved_roots.locate(&cat2, &path).map(|(f, r)| (tid, f, r))).collect();
                cat2.file().write_blocking(|cat_tx| cat2.record_links(cat_tx, &source_id, &library, &links, started))?;
                Ok(moved_roots)
            })
            .await??;
            roots = moved_roots;
            start += n;
            if n < PAGE || start >= page.total {
                break;
            }
            if full {
                cat.blocking({ let (key, value) = (progress.to_string(), format!("{} {start} {began}", lib.id)); move |cat| { cat.set_meta(&key, &value); Ok(()) } }).await?;
            }
        }
        if full {
            let (cat2, sid, lid) = (cat.clone(), id.to_string(), lib.id.clone());
            cratarr_core::run::spawn_blocking(move || cat2.file().write_blocking(|cat_tx| cat2.forget_unseen(cat_tx, &sid, &lid, began))).await??;
            if let Some(next) = libraries.get(i + 1) {
                cat.blocking({ let (key, value) = (progress.to_string(), format!("{} 0 {began}", next.id)); move |cat| { cat.set_meta(&key, &value); Ok(()) } }).await?;
            }
        }
    }
    if full {
        cat.blocking({ let (key, value) = (format!("full:{id}"), began.to_string()); move |cat| { cat.set_meta(&key, &value); Ok(()) } }).await?;
        cat.blocking({ let (key, value) = (format!("full-folders:{id}"), folders.to_string()); move |cat| { cat.set_meta(&key, &value); Ok(()) } }).await?;
        cat.blocking({ let (key, value) = (progress.to_string(), String::new()); move |cat| { cat.set_meta(&key, &value); Ok(()) } }).await?;
    }
    cat.blocking({ let (key, value) = (format!("pass:{id}"), started.to_string()); move |cat| { cat.set_meta(&key, &value); Ok(()) } }).await?;
    Ok(())
}

/// The library's tag reads (SCENARIOS-AN1 AN1.8): the files due their tags read `batch` at a time, each batch an item at `gate`'s pace
/// (the one pace of background reads of the music volume), its bytes counted at the reader, shown in Activity as "Reading tags" while
/// it reads or waits. How many files were read.
pub async fn read_tags_paced(cat: &Arc<Catalogue>, gate: &'static cratarr_core::run::pace::Gate, batch: usize) -> Result<usize> {
    let mut read = 0;
    loop {
        let c = cat.clone();
        let todo = cratarr_core::run::spawn_blocking(move || c.tags_todo(batch)).await??;
        if todo.is_empty() {
            return Ok(read);
        }
        // A tag read decodes nothing: it needs no room, only its turn at the pace.
        let Ok(mut item) = gate.turn_seen("library", "Reading tags", None).await else { return Ok(read) };
        let c = cat.clone();
        let (done, bytes) = cratarr_core::run::spawn_blocking(move || cratarr_media::analysis::reads::counted(|| c.file().write_blocking(|cat_tx| c.read_tags(cat_tx, todo)))).await?;
        item.read(bytes);
        drop(item);
        read += done?.0;
    }
}

/// The background loop: a pass now, then every few minutes or when poked.
/// The pass's problems `now` that the pass before did not have (`before`), in their order.
pub fn problems_anew<'a>(before: &[String], now: &'a [String]) -> Vec<&'a str> {
    now.iter().filter(|line| !before.contains(line)).map(String::as_str).collect()
}

/// The pass's track ids: moved files recognised by their ids (said at info), or the step's problem.
async fn track_ids(cat: &Arc<Catalogue>) -> Option<String> {
    let c = cat.clone();
    match cratarr_core::run::spawn_blocking(move || c.file().write_blocking(|cat_tx| c.identify(cat_tx))).await {
        Ok(Ok((moved, _))) => {
            if moved > 0 {
                tracing::info!("catalogue: recognised {moved} moved file(s)");
            }
            None
        }
        Ok(Err(e)) => Some(format!("track ids: {e:#}")),
        Err(e) => Some(format!("track ids: {e}")),
    }
}

/// The top's step after a pass (`run`'s `after_pass`), blocking: what went wrong, if it did.
async fn after_the_pass<F: Fn(&Catalogue) + Send + Sync + 'static>(cat: &Arc<Catalogue>, after: &Arc<F>) -> Option<String> {
    let (c, after) = (cat.clone(), after.clone());
    cratarr_core::run::spawn_blocking(move || after(&c)).await.err().map(|e| format!("after the pass: {e}"))
}

/// `after_pass` runs once the pass has given out the track ids, blocking: the top's step over what the pass changed (the
/// analyses' sweep of the visuals' signals, AN2.5), as the catalogue may not reach the owners above it (OWN-1, cut 10).
pub async fn run(
    cat: Arc<Catalogue>,
    sources: impl Fn() -> Vec<(String, Arc<dyn Source>)> + Send + 'static,
    after_pass: impl Fn(&Catalogue) + Send + Sync + 'static,
) {
    let after_pass = Arc::new(after_pass);
    // Each round said at info (the owner, 2026-12-07: a placing's 11 minutes could not be split): why it began, then its length,
    // the libraries walked and the files whose tags it read.
    let mut why = "start";
    loop {
        let began = std::time::Instant::now();
        let libraries = cat.folders().iter().count();
        tracing::info!(target: "catalogue", why, libraries, "the folder pass begins");
        let work = cratarr_core::memwatch::work("folder pass");
        // What it does now, told to the pages and to the memory watch.
        let doing = |what: String| {
            work.now(&what);
            cat.set_doing(Some(what));
        };
        let mut problems = Vec::new();
        let mut tags = 0;
        doing("walking the folders".into());
        let c = cat.clone();
        match cratarr_core::run::spawn_blocking(move || c.walk_all()).await {
            Ok(p) => problems.extend(p),
            Err(e) => problems.push(format!("walk: {e}")),
        }
        doing("reading tags".into());
        // At the one pace of background reads of the music volume (SCENARIOS-AN1 AN1.8): 37,204 songs built again never read faster.
        match read_tags_paced(&cat, &cratarr_core::run::pace::BACKGROUND, TAG_BATCH).await {
            Ok(n) => tags = n,
            Err(e) => problems.push(format!("tags: {e:#}")),
        }
        work.now("track ids");
        problems.extend(track_ids(&cat).await);
        work.now("after the pass");
        problems.extend(after_the_pass(&cat, &after_pass).await);
        for (id, source) in sources() {
            doing(format!("linking {id}"));
            if let Err(e) = link_source(&cat, &id, &source).await {
                tracing::warn!("catalogue: linking {id}: {e:#}");
                problems.push(format!("{id}: {e:#}"));
            }
        }
        {
            let mut p = cat.progress().lock().unwrap_or_else(|p| p.into_inner());
            // Each problem said in the log as it begins (every error a user sees is in the log): an unreadable folder, a server
            // that failed; one that stands is not said again each pass, one that came back is.
            for line in problems_anew(&p.problems, &problems) {
                tracing::warn!(target: "catalogue", "{line}");
            }
            p.doing = None;
            p.last_pass = Some(now());
            p.problems = problems;
        }
        cat.passed_field().store(true, Ordering::SeqCst);
        cat.told_field().fetch_add(1, Ordering::SeqCst);
        // The library told at once (the owner, 2026-12-08): what the pass read is listed now, not at the build's next check.
        cat.reread_field().notify_one();
        tracing::info!(target: "catalogue", why, secs = format!("{:.1}", began.elapsed().as_secs_f64()), libraries, files_read = tags, "the folder pass ends");
        drop(work);
        why = tokio::select! {
            _ = tokio::time::sleep(PASS_EVERY) => "timer",
            _ = cat.poke_field().notified() => "woken",
        };
    }
}

/// Under each library's folder; hidden, so media servers, Lidarr and Cratarr's own scan leave it alone.
pub const TRASH_DIR: &str = ".cratarr-trash";

#[cfg(test)]
mod problem_kind_tests {
    use super::ProblemKind;
    use crate::tags::Issue;

    /// A file's problem is one set, worst first, named as the page names it; every issue a read writes is one of them, a
    /// file that could not be read too, and a stored name no kind has is none.
    #[test]
    fn a_files_problem_is_one_set_and_every_issue_a_read_writes_is_in_it() {
        assert_eq!(
            serde_json::to_value(ProblemKind::ALL).unwrap(),
            serde_json::json!(["broken", "damaged_tag", "no_tags", "no_length", "bad_seektable"])
        );
        for issue in Issue::ALL {
            assert!(ProblemKind::of(issue.code()).is_some(), "{issue:?} is a kind");
        }
        assert_eq!(ProblemKind::of("broken"), Some(ProblemKind::Broken));
        assert_eq!(ProblemKind::of("scratched"), None);
    }
}

#[cfg(test)]
mod pass_every_tests {
    /// Test speed (the owner's, decided): under test a change made by hand is read within seconds, as soulseek's `PACE` and
    /// `FOLLOW_EVERY` are short there; a release passes every five minutes, as before.
    #[test]
    fn a_test_build_passes_within_seconds_and_a_release_every_five_minutes() {
        assert!(super::PASS_EVERY <= std::time::Duration::from_secs(10), "under test: {:?}", super::PASS_EVERY);
        assert_eq!(super::RELEASE_PASS_SECS, 300, "a release's pass: five minutes");
    }
}

/// Each folder known (`Catalogue::set_folders`): its id now (negative: parked), its path, its id for life.
pub(super) fn known_in(tx: &Connection) -> Result<Vec<(i64, String, Option<i64>)>> {
    let mut st = tx.prepare("SELECT id, path, home FROM folders")?;
    Ok(st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?)
}

/// A folder's rows under id `from` moved to `to`, in each table that keeps rows by their folder and in the folders' own.
fn rekey_in(tx: &Connection, from: i64, to: i64) -> Result<()> {
    for table in FILE_TABLES {
        // SE2 (Q1): each table's rows written as its owner's.
        let _owner = cratarr_core::db::owned::acting_for(table);
        tx.execute(&format!("UPDATE {table} SET folder = ?2 WHERE folder = ?1"), params![from, to])?;
    }
    tx.execute("UPDATE folders SET id = ?2 WHERE id = ?1", params![from, to])?;
    Ok(())
}

/// `set_folders`' step 1: every folder in use that is no longer wanted steps aside (parked), its id for life kept. The ids they
/// stepped aside to.
pub(super) fn step_aside_in(tx: &Connection, wanted: &[String]) -> Result<Vec<i64>> {
    let mut lowest = known_in(tx)?.iter().map(|(id, _, _)| *id).min().unwrap_or(0).min(0);
    let mut stepped: Vec<i64> = Vec::new();
    for (id, path, _) in known_in(tx)? {
        if id < 0 || wanted.contains(&path) {
            continue;
        }
        lowest -= 1;
        rekey_in(tx, id, lowest)?;
        stepped.push(lowest);
    }
    Ok(stepped)
}

/// `set_folders`' step 2 for one wanted folder not in use: the rows it takes (`taken_back_in`, else `moved_here_in`) under its
/// own id again where it has one that no folder in use holds, else under a new one above `top`; nothing taken, a new folder.
pub(super) fn take_up_in(tx: &Connection, path: &str, wanted: &[String], stepped: &mut Vec<i64>, forget: &mut Vec<i64>, top: &mut i64) -> Result<()> {
    let rows = known_in(tx)?;
    if rows.iter().any(|(id, p, _)| *id >= 0 && p == path) {
        return Ok(());
    }
    let taken = match taken_back_in(tx, path, &rows, forget)? {
        Some(p) => Some(p),
        None => moved_here_in(tx, path, &rows, stepped, wanted)?,
    };
    // Its own id again where it has one that no folder in use holds (a folder parked before ids for life has
    // none); else a new one.
    let home = taken
        .and_then(|p| rows.iter().find(|(id, _, _)| *id == p).and_then(|(_, _, home)| *home))
        .filter(|h| *h >= 0 && !rows.iter().any(|(id, _, _)| id == h));
    let id = home.unwrap_or_else(|| {
        *top += 1;
        *top
    });
    match taken {
        Some(p) => {
            rekey_in(tx, p, id)?;
            tx.execute("UPDATE folders SET path = ?2, home = ?1 WHERE id = ?1", params![id, path])?;
            tx.execute("DELETE FROM meta WHERE key = ?1", [format!("parked:{p}")])?;
            stepped.retain(|s| *s != p);
            tracing::info!("catalogue: {path} is in use again, with its rows");
            // Links may have gone stale while it was away: every server lists its tracks again.
            tx.execute("DELETE FROM meta WHERE key LIKE 'full-folders:%'", [])?;
        }
        None => {
            tx.execute("INSERT INTO folders (id, path, home) VALUES (?1, ?2, ?1)", params![id, path])?;
        }
    }
    Ok(())
}

/// The rows kept under a wanted folder's own path (`take_up_in`), where its files are still there, it holds nothing yet, or
/// they are an id given ahead; else none, and those rows are to be forgotten. Spread, as a folder's first rows are its first
/// album: that album gone must not forget a folder, and that album alike at another path must not hand a folder over.
fn taken_back_in(tx: &Connection, path: &str, rows: &[(i64, String, Option<i64>)], forget: &mut Vec<i64>) -> Result<Option<i64>> {
    let own = rows.iter().find(|(id, p, _)| *id < 0 && p == path).map(|(id, _, _)| *id);
    // A parked row with nothing kept under it is an id given ahead (CU17, R3: a library chosen before its folder placed): it
    // is the folder's at its path.
    let empty = |p: i64| -> Result<bool> { Ok(!tx.prepare("SELECT 1 FROM files WHERE folder = ?1 LIMIT 1")?.exists([p])?) };
    Ok(match own {
        Some(p) if files_alike(tx, p, path)? || holds_nothing(path) || empty(p)? => Some(p),
        Some(p) => {
            forget.push(p);
            None
        }
        None => None,
    })
}

/// The rows of a folder that stepped aside, or was parked with nothing left at its path, whose files are at a wanted path now (a
/// mount that moved; `take_up_in`). The moved mount's case asks no more than half: a mount moved with a few files lost must keep
/// its ids, and two folders alike in more than half of an even sample are one.
fn moved_here_in(tx: &Connection, path: &str, rows: &[(i64, String, Option<i64>)], stepped: &[i64], wanted: &[String]) -> Result<Option<i64>> {
    // A mount is changed first: a start finds its library not there and parks it, and Settings names the new
    // place after. Where the parked folder still holds its files, what is here is a copy of it, a folder of its own.
    let left = rows.iter().filter(|(id, q, _)| *id < 0 && !stepped.contains(id) && holds_nothing(q)).map(|(id, _, _)| *id);
    for p in stepped.iter().copied().chain(left) {
        let unclaimed = rows.iter().any(|(id, q, _)| *id == p && !wanted.contains(q));
        if unclaimed && files_alike(tx, p, path)? {
            return Ok(Some(p));
        }
    }
    Ok(None)
}

/// What a committed write tells outside the catalogue's file: the readers that its rows changed, the folders now in use, the
/// background loop poked, the work counted. A handle sharing the catalogue's own (`Catalogue::telling`), for work a transaction
/// runs once it has committed (S11, `Tx::after_commit`), which must own what it touches.
#[derive(Clone)]
pub struct Telling {
    pub(super) progress: Arc<std::sync::Mutex<Progress>>,
    pub(super) told: Arc<AtomicU64>,
    pub(super) reread: Arc<tokio::sync::Notify>,
    pub(super) folders: Arc<std::sync::RwLock<InUse>>,
    pub(super) poke: Arc<tokio::sync::Notify>,
    pub(super) worked: Arc<AtomicU64>,
    #[cfg(any(test, feature = "test-utils"))]
    pub(super) pokes: Arc<std::sync::atomic::AtomicUsize>,
}

impl Telling {
    /// [`Catalogue::changed_outside_pass`].
    pub(crate) fn changed_outside_pass(&self) {
        self.progress.lock().unwrap_or_else(|p| p.into_inner()).last_pass = Some(now());
        self.told.fetch_add(1, Ordering::SeqCst);
        self.reread.notify_one();
    }

    /// [`Catalogue::poke`].
    pub(crate) fn poke(&self) {
        #[cfg(any(test, feature = "test-utils"))]
        self.pokes.fetch_add(1, Ordering::SeqCst);
        self.poke.notify_one();
    }

    /// The work counted (`Catalogue::work`).
    pub(crate) fn work(&self, n: u64) {
        self.worked.fetch_add(n, Ordering::Relaxed);
    }

    /// The folders in use now, as the write that changed them committed, and the loop poked to walk them.
    pub fn folders_now(&self, in_use: InUse) {
        *self.folders.write().unwrap_or_else(|p| p.into_inner()) = in_use;
        self.poke();
    }
}
