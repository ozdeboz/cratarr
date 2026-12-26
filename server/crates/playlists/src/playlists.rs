//! The playlists (decisions 0012, 0101): kept in the user data (`crate::userdata::playlists`), each one's `.m3u` copy
//! written out after every change into a folder of its own, never read back. Until 0.15 they were `.m3u` files in
//! Music's playlist folder; those are brought in once (`import`) and left where they are.

use cratarr_domain::ids::{AccountId, PlaylistId, PlaylistKey};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, RwLock};

use cratarr_rules::lines;

use cratarr_store::journal::fingerprint;
use cratarr_domain::m3u;
use cratarr_domain::playlist_ops::Entries;
use cratarr_store::userdata::UserData;
use cratarr_store::catalogue::Catalogue;
use crate::app::playlists_data::playlists::{Named, Playlist, Tracks, Written};
use cratarr_domain::playlists::Lines;
use cratarr_core::playlists::StoreError;
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueFiles, CatalogueLines};
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use crate::app::playlists_data::PlaylistsData;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
// The page's type (PK10): generated, its facts required.
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(export))]
pub struct PlaylistView {
    pub id: String,
    pub name: String,
    pub member: bool,
    /// Tracks that resolve to a file in the library (what players show), i.e. entries minus `dead`.
    pub count: usize,
    /// Entries that point at a file that does not exist.
    pub dead: usize,
    /// Where it is kept in step (decision 0014); filled in by the playlist service.
    pub links: Vec<crate::sync_state::LinkView>,
    /// Other names it is spoken as (decision 0015); filled in by the playlist service.
    pub spoken: Vec<String>,
    /// Whose it is, shared or not, and whether it is the asking account's own to change (decision 0051); filled in by
    /// the playlist service.
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "string"))]
    pub owner: AccountId,
    pub shared: bool,
    pub mine: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Toggled {
    pub added: bool,
}

/// One proposed fix: in `playlist`, replace the line `from` with `to`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
pub struct Repair {
    pub playlist: String,
    pub from: String,
    pub to: String,
}

/// Figures across all playlists, from the playlist files alone.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct PlaylistStats {
    pub playlists: usize,
    /// Entry lines, repeats included.
    pub lines: usize,
    /// Different tracks across all playlists.
    pub distinct_tracks: usize,
    /// Tracks that are in exactly one playlist.
    pub in_one_playlist: usize,
    /// Entries pointing at a missing file, summed over playlists.
    pub missing: usize,
    /// The tracks in the most playlists, most first (at most ten).
    pub most_shared: Vec<(String, usize)>,
}

/// Figures for a set of playlists: (name, entry lines, missing count).
pub fn playlist_stats(playlists: &[(&str, &[String], usize)]) -> PlaylistStats {
    let mut per_track: HashMap<&str, usize> = HashMap::new();
    let mut lines = 0;
    let mut missing = 0;
    for (_, ls, dead) in playlists {
        lines += ls.len();
        missing += dead;
        let distinct: HashSet<&str> = ls.iter().map(String::as_str).collect();
        for t in distinct {
            *per_track.entry(t).or_default() += 1;
        }
    }
    let mut most: Vec<(String, usize)> = per_track.iter().filter(|(_, n)| **n > 1).map(|(t, n)| (t.to_string(), *n)).collect();
    most.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    most.truncate(10);
    PlaylistStats {
        playlists: playlists.len(),
        lines,
        distinct_tracks: per_track.len(),
        in_one_playlist: per_track.values().filter(|n| **n == 1).count(),
        missing,
        most_shared: most,
    }
}

#[derive(Debug, Default, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct Repairs {
    pub safe: Vec<Repair>,
    pub review: Vec<Repair>,
}

/// Whether a playlist line's file is there: in the folder lines are made from, or, for a line that climbs out of it, in the
/// folder it names (`Catalogue::path_of_line`). Blocking.
pub fn line_exists(cat: &Catalogue, line: &str) -> bool {
    if line.starts_with("../") {
        return cat.path_of_line(line).is_some_and(|p| p.is_file());
    }
    cat.folders().first().is_some_and(|(_, first)| entry_exists(first, line))
}

fn led_to(cat: &Catalogue, line: &str, track: &str) -> Option<String> {
    if line_exists(cat, line) && cat.track_of_line(line).is_none_or(|held| held == track) {
        return None;
    }
    let now = cat.row_line(cratarr_domain::ids::TrackId::of_served(track)?)?;
    (now != line).then_some(now)
}

/// True when `entry` (library-relative) names an existing file under `dir`. Absolute paths and `..` never resolve.
pub(crate) fn entry_exists(dir: &Path, entry: &str) -> bool {
    let p = Path::new(entry);
    let safe = !p.is_absolute() && p.components().all(|c| matches!(c, std::path::Component::Normal(_)));
    safe && dir.join(p).is_file()
}

fn dead_count(cat: &Catalogue, lines: &[String]) -> usize {
    lines.iter().filter(|l| !line_exists(cat, l)).count()
}

const AUDIO: [&str; 8] = ["mp3", "flac", "m4a", "ogg", "opus", "wav", "wma", "aac"];

fn is_audio(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, e)| AUDIO.contains(&e.to_lowercase().as_str()))
}

/// `07` or `1-07` at the start of a file name, followed by a space.
fn track_key(name: &str) -> Option<&str> {
    let end = name.find(' ')?;
    let key = &name[..end];
    let ok = !key.is_empty()
        && key.split('-').count() <= 2
        && key.split('-').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    ok.then_some(key)
}

/// Dice similarity of the letter-and-digit bigrams of two titles, 0.0 to 1.0.
pub fn similarity(a: &str, b: &str) -> f64 {
    let grams = |s: &str| -> Vec<(char, char)> {
        let c: Vec<char> = s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
        c.windows(2).map(|w| (w[0], w[1])).collect()
    };
    let (mut ga, gb) = (grams(a), grams(b));
    if ga.is_empty() || gb.is_empty() {
        return 0.0;
    }
    let total = (ga.len() + gb.len()) as f64;
    let mut shared = 0;
    for g in gb {
        if let Some(i) = ga.iter().position(|x| *x == g) {
            ga.swap_remove(i);
            shared += 1;
        }
    }
    2.0 * shared as f64 / total
}

/// Title part of a file name: without the track number and the extension.
fn title_of(name: &str) -> &str {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    track_key(stem).map_or(stem, |k| stem[k.len()..].trim_start())
}

const REVIEW_SIMILARITY: f64 = 0.7;

/// For a dead entry `Folder/File.ext`, look in its folder for a repair: `(true, to)` when the same name exists
/// with another extension (unambiguously), `(false, to)` when exactly one file with the same track number has a
/// similar title. `None` when there is nothing certain enough to offer.
fn find_repair(dir: &Path, entry: &str, listings: &mut HashMap<String, Vec<String>>) -> Option<(bool, String)> {
    let (folder, file) = entry.rsplit_once('/')?;
    let p = Path::new(folder);
    if p.is_absolute() || !p.components().all(|c| matches!(c, std::path::Component::Normal(_))) {
        return None;
    }
    let names = listings.entry(folder.to_string()).or_insert_with(|| {
        std::fs::read_dir(dir.join(p))
            .map(|rd| rd.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| is_audio(n)).collect())
            .unwrap_or_default()
    });
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    let same_stem: Vec<&String> =
        names.iter().filter(|n| n.as_str() != file && n.rsplit_once('.').is_some_and(|(s, _)| s == stem)).collect();
    if same_stem.len() == 1 {
        return Some((true, format!("{folder}/{}", same_stem[0])));
    }
    if !same_stem.is_empty() {
        return None;
    }
    let key = track_key(file)?;
    let wanted = title_of(file);
    let close: Vec<&String> = names
        .iter()
        .filter(|n| n.as_str() != file && track_key(n) == Some(key) && similarity(title_of(n), wanted) >= REVIEW_SIMILARITY)
        .collect();
    (close.len() == 1).then(|| (false, format!("{folder}/{}", close[0])))
}

/// The playlist folder: where the playlists live (decisions 0012, 0014), inside Music. Its name starts with a dot so
/// the media server does not import the files (its copies are made by the sync links). Lines there carry "../" in
/// front of the Music-relative entry.
pub const PLAYLIST_DIR: &str = ".playlists";

fn unprefixed(line: &str, prefix: &str) -> String {
    line.strip_prefix(prefix).unwrap_or(line).to_string()
}

/// A playlist's text (`text_of`) before and after a change: what undoing it needs (decision 0026).
#[derive(Debug, Clone, PartialEq)]
pub struct Edited {
    pub id: String,
    pub before: String,
    pub after: String,
}

/// Whether an account's name can name its playlists' folder: plain, as the directory's names are.
/// It takes the raw name as it comes in (I2's end: where `AccountId::from_raw` belongs), so it stays `&str`.
pub fn account_folder_ok(account: &str) -> bool {
    !account.is_empty() && account.len() <= 64 && !account.starts_with('.') && account.chars().all(|c| c.is_ascii_alphanumeric() || "._-@".contains(c))
}

/// Backup copies kept next to the playlists ("Love.bak.m3u") are not playlists: they are left alone, unlisted.
fn is_backup_copy(name: &str) -> bool {
    name.to_lowercase().ends_with(".bak")
}

/// A playlist's name; it names its `.m3u` copy, so it must never be able to point outside its folder.
fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() < 200 && !name.starts_with('.') && !name.contains(['/', '\\', '\0'])
}

/// A name for a new playlist: usable on the NAS and over SMB from Windows (no reserved characters, no leading dot,
/// no trailing dot or space), and not a path.
fn valid_new_name(name: &str) -> bool {
    valid_name(name)
        && name.len() <= 100
        && name == name.trim()
        && !name.ends_with('.')
        && !is_backup_copy(name)
        && !name.chars().any(|c| c.is_control() || ":*?\"<>|".contains(c))
}

/// The nearest name `valid_new_name` takes, for a playlist named elsewhere (a server's): reserved characters become
/// "-", leading dots and spaces and trailing dots and spaces go, long names are cut. "Playlist" when nothing is left.
pub fn usable_name(wanted: &str) -> String {
    let mut s: String = wanted.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '-' } else { c }).collect();
    s = s.trim_start_matches(['.', ' ']).to_string();
    // Room for a " 99" when the name is taken.
    while s.len() > 96 {
        s.pop();
    }
    s = s.trim_end_matches(['.', ' ']).to_string();
    if is_backup_copy(&s) {
        s.push_str(" playlist");
    }
    if s.is_empty() { "Playlist".into() } else { s }
}

/// `name`, or "name 2", "name 3"…: the first that `taken` says is free. A name that ends in a number counts on from
/// it when the number is small ("Chill 2" taken: "Chill 3"; "Blink 182" taken: "Blink 182 2").
pub fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    let (stem, from) = match name.rsplit_once(' ') {
        Some((stem, n)) if !stem.is_empty() && n.len() <= 2 && n.bytes().all(|b| b.is_ascii_digit()) => (stem, n.parse::<u32>().unwrap_or(1) + 1),
        _ => (name, 2),
    };
    (from.max(2)..).map(|n| format!("{stem} {n}")).find(|n| !taken(n)).unwrap_or_default()
}

/// A playlist's lines as its text: one Music-relative path a line. What its `.m3u` copy holds, and what an undo
/// keeps (decision 0026).
pub fn text_of(lines: &[String]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// One owner's playlists' names and ids (`Store::keys`, `OwnerKeys::root`): what the sync keeps its links by.
pub struct OwnerKeys {
    db: Arc<UserData>,
    owner: AccountId,
}

impl OwnerKeys {
    /// The first administrator's: the playlists the sync keeps in step with the media servers.
    pub fn root(db: Arc<UserData>) -> Arc<dyn crate::sync_state::Keys> {
        Arc::new(OwnerKeys { db, owner: AccountId::from_raw(String::new()) /* I2: store next */ })
    }
}

impl crate::sync_state::Keys for OwnerKeys {
    fn id(&self, name: &str) -> Option<String> {
        self.db.playlist_id(&self.owner, name).ok().flatten().map(|id| id.as_str().to_string())
    }

    fn name(&self, id: &str) -> Option<String> {
        self.db.playlist_kept(&PlaylistId::from_raw(id)).ok().flatten().filter(|p| p.owner == self.owner).map(|p| p.name)
    }
}

pub struct Store {
    db: Arc<UserData>,
    /// The library's files, whose tracks the entries are (decision 0101 point 11).
    cat: Arc<Catalogue>,
    /// Whose playlists (decision 0051): another account's; `None`: the first administrator's.
    account: Option<AccountId>,
    /// The Music folder: entries are relative to it.
    base: PathBuf,
    /// Where the playlists' `.m3u` copies are written after each change (decision 0101), another account's in a folder
    /// of its own there; none: not written.
    out: Option<PathBuf>,
    /// How many of each playlist's entries point at a missing file, by the playlist's id, with the print of the lines
    /// counted: they change with the library, not the playlist (`refresh_dead`).
    dead: RwLock<HashMap<String, (u64, usize)>>,
    write: Mutex<()>,
    /// What its playlists' coming and going is told to (decision 0087).
    hook: Hook,
}

/// Told when a playlist comes (`true`: made, renamed, brought back) or goes (deleted), by its key (its id), and whether
/// others see it (shared): its server's change log (decision 0087). Told after the playlist's write committed (each write
/// is done before), so a write rolled back is never logged; the log's row is a write of its own, after it.
pub type OnNamed = Arc<dyn Fn(&PlaylistKey, bool, bool) + Send + Sync>;

/// What a store tells its playlists' coming and going to (`OnNamed`): required by its constructors, so no store goes
/// untold unseen. Every store the Library makes is given its server's; none only in a test (`none_for_tests`).
#[derive(Clone)]
pub struct Hook(pub Option<OnNamed>);

impl Hook {
    /// Told to `told`.
    pub fn of(told: OnNamed) -> Self {
        Self(Some(told))
    }

    /// Tests: a store whose playlists' coming and going is told nowhere.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn none_for_tests() -> Self {
        Self(None)
    }
}

/// Opens the first administrator's store over a lines folder (`music_opening`), handed to `Stores`: opening brings the
/// folder's `.m3u` files in, which writes across owners, so it is the composition's.
pub type Opening = Arc<dyn Fn(String) -> std::pin::Pin<Box<dyn std::future::Future<Output = Store> + Send>> + Send + Sync>;

/// Who the first administrator is now (their playlists are the top store's), none while unknown.
pub type FirstAccount = Box<dyn Fn() -> Option<String> + Send + Sync>;

/// The playlists' stores (decision 0051): the first administrator's over the lines folder, and each other account's, opened
/// as the Library tells the lines folder's change (`cratarr_core::serve::notices::LinesFolder`; the owner's decision A).
pub struct Stores {
    db: Arc<UserData>,
    cat: Arc<Catalogue>,
    out: Option<PathBuf>,
    hook: Hook,
    opening: Opening,
    first: FirstAccount,
    /// The first administrator's playlists over the lines folder; none without a Music folder.
    top: std::sync::RwLock<Option<Arc<Store>>>,
    /// The other accounts' playlists, by account, as opened (each over the lines folder of its day).
    accounts: std::sync::RwLock<HashMap<String, Arc<Store>>>,
}

impl Stores {
    /// Over `db` and `cat`, copies written to `out`, their coming and going told to `hook`; the first administrator's
    /// opened by `opening`, whose account `first` answers. None open until the lines folder is told.
    pub fn new(db: Arc<UserData>, cat: Arc<Catalogue>, out: Option<PathBuf>, hook: Hook, opening: Opening, first: FirstAccount) -> Self {
        Self { db, cat, out, hook, opening, first, top: Default::default(), accounts: Default::default() }
    }

    /// The Music folder's playlists, if one is set.
    pub fn store_opt(&self) -> Option<Arc<Store>> {
        self.top.read().unwrap_or_else(|p| p.into_inner()).clone()
    }

    pub fn store(&self) -> Result<Arc<Store>, cratarr_core::app::error::ToggleError> {
        self.store_opt().ok_or(cratarr_core::app::error::ToggleError::NoMusicFolder)
    }

    /// One account's playlists (decision 0051): the first administrator's (`None`) are the ones kept before accounts;
    /// another's are its own, their copies in a folder of their own.
    pub fn store_for(&self, account: Option<&str>) -> Result<Arc<Store>, cratarr_core::app::error::ToggleError> {
        let top = self.store()?;
        let Some(account) = account else { return Ok(top) };
        if !account_folder_ok(account) {
            return Err(cratarr_core::app::error::ToggleError::Refused(format!("{account} cannot name a folder for its playlists.")));
        }
        if let Some(s) = self.accounts.read().unwrap_or_else(|p| p.into_inner()).get(account).filter(|s| s.base() == top.base()) {
            return Ok(s.clone());
        }
        let s = Arc::new(Store::open(self.db.clone(), self.cat.clone(), Some(&AccountId::from_raw(account) /* I2: base next */), top.base(), self.out.clone(), self.hook.clone()));
        self.accounts.write().unwrap_or_else(|p| p.into_inner()).insert(account.to_string(), s.clone());
        Ok(s)
    }

    /// Every account's playlists, for Cratarr's own work over all of them (albums that move, dead entries): the first
    /// administrator's, and each other account's that has any.
    pub fn all_stores(&self) -> Vec<Arc<Store>> {
        let Some(top) = self.store_opt() else { return Vec::new() };
        let mut out = vec![top.clone()];
        let first = (self.first)();
        let accounts = self.db.playlist_owners().inspect_err(|e| tracing::warn!("the playlists' owners not read: {e:#}")).unwrap_or_default();
        out.extend(
            accounts
                .iter()
                .filter(|a| !a.as_str().is_empty() /* I2: '' = the first administrator: `top` above */ && Some(a.as_str()) != first.as_deref() /* I2: served next */)
                .filter_map(|a| self.store_for(Some(a.as_str())).ok()),
        );
        out
    }
}

impl cratarr_core::serve::notices::LinesFolder for Stores {
    fn lines_folder_changed<'a>(&'a self, before: Option<&'a str>, after: Option<&'a str>) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            if before.is_some() && before == after {
                return;
            }
            let top = match after {
                Some(dir) => Some(Arc::new((self.opening)(dir.to_string()).await)),
                None => None,
            };
            *self.top.write().unwrap_or_else(|p| p.into_inner()) = top;
        })
    }
}

impl Store {
    /// One account's playlists (`None`: the first administrator's), their entries relative to `base` (Music).
    pub fn open(db: Arc<UserData>, cat: Arc<Catalogue>, account: Option<&AccountId>, base: impl Into<PathBuf>, out: Option<PathBuf>, hook: Hook) -> Self {
        Self {
            db,
            cat,
            account: account.cloned(),
            base: base.into(),
            out,
            dead: RwLock::new(HashMap::new()),
            write: Mutex::new(()),
            hook,
        }
    }

    pub fn base(&self) -> &Path {
        &self.base
    }

    /// Whose playlists these are: another account's, or (`None`) the first administrator's.
    pub fn account(&self) -> Option<&AccountId> {
        self.account.as_ref()
    }

    /// The owner as the database keeps it: '' the first administrator.
    fn owner(&self) -> String {
        self.account.as_ref().map(ToString::to_string).unwrap_or_default() /* I2: '' = the first administrator */
    }

    /// A playlist's key in Cratarr's own records and to every client (the change log, favourites, its spoken names,
    /// what a move of its tracks left): its id (decision 0101), which a rename keeps; the one of that name there now,
    /// else the last set aside. A name no playlist ever had is its own key (nothing is kept for it): `Unmade` (I6).
    pub fn key(&self, name: &str) -> PlaylistKey {
        match self.db.playlist_id(&AccountId::from_raw(self.owner()) /* I2: store next */, name).ok().flatten() {
            Some(id) => PlaylistKey::Id(id),
            None => PlaylistKey::Unmade(name.to_string()),
        }
    }

    /// How this owner's playlists' names and ids lead to each other: what the sync keeps its links by (SCENARIOS-DC1b UG3).
    pub fn keys(&self) -> Arc<dyn crate::sync_state::Keys> {
        Arc::new(OwnerKeys { db: self.db.clone(), owner: AccountId::from_raw(self.owner()) /* I2: store next */ })
    }

    /// The database's answer, its work done off the async threads.
    async fn ask<T: Send + 'static>(&self, f: impl FnOnce(&UserData, &str) -> Result<T> + Send + 'static) -> Result<T> {
        let (db, owner) = (self.db.clone(), self.owner());
        cratarr_core::run::spawn_blocking(move || f(&db, &owner)).await?
    }

    /// Whether there is such a playlist.
    pub fn has(&self, name: &str) -> bool {
        valid_name(name) && self.db.playlist(&AccountId::from_raw(self.owner()) /* I2: store next */, name).ok().flatten().is_some()
    }

    /// Every playlist with its lines, as kept.
    async fn all(&self) -> Result<Vec<(Playlist, Vec<String>)>> {
        self.ask(|db, owner| db.playlists(&AccountId::from_raw(owner) /* I2: store next */)).await
    }

    /// The dead count of each of `lists`, by id: counted again where its lines changed since.
    async fn dead_of(&self, lists: &[(Playlist, Vec<String>)]) -> HashMap<String, usize> {
        let known = self.dead.read().await.clone();
        let stale: Vec<(String, u64, Vec<String>)> = lists
            .iter()
            .map(|(p, lines)| (p.id.clone(), fingerprint(&text_of(lines)), lines.clone()))
            .filter(|(id, print, _)| known.get(id).is_none_or(|(p, _)| p != print))
            .collect();
        let mut out: HashMap<String, usize> = known.iter().map(|(id, (_, n))| (id.clone(), *n)).collect();
        if !stale.is_empty() {
            let cat = self.cat.clone();
            let counted = cratarr_core::run::spawn_blocking(move || {
                stale.into_iter().map(|(id, print, lines)| (id, print, dead_count(&cat, &lines))).collect::<Vec<_>>()
            })
            .await
            .unwrap_or_default();
            let mut cache = self.dead.write().await;
            for (id, print, n) in counted {
                cache.insert(id.clone(), (print, n));
                out.insert(id, n);
            }
        }
        out
    }

    /// Every playlist, name-sorted (case-insensitive), flagged by whether it holds `entry`'s track (TK4: by track, whatever copy
    /// a line names).
    pub async fn view(&self, entry: Option<&str>) -> Result<Vec<PlaylistView>> {
        let lists = self.all().await?;
        let dead = self.dead_of(&lists).await;
        let holding = match entry {
            Some(e) => self.holding(e).await?,
            None => HashSet::new(),
        };
        let mut out: Vec<PlaylistView> = lists
            .into_iter()
            .map(|(p, lines)| {
                let dead = dead.get(&p.id).copied().unwrap_or(0);
                PlaylistView {
                    member: holding.contains(&p.id),
                    count: lines.len().saturating_sub(dead),
                    dead,
                    id: p.id,
                    name: p.name,
                    links: Vec::new(),
                    spoken: Vec::new(),
                    owner: AccountId::from_raw(String::new()) /* I2: store next */,
                    shared: false,
                    mine: true,
                }
            })
            .collect();
        out.sort_by_key(|p| p.name.to_lowercase());
        Ok(out)
    }

    /// The ids of the playlists that hold `entry`'s track, whatever copy their lines name; a line with no track by its text (TK4).
    async fn holding(&self, entry: &str) -> Result<HashSet<String>> {
        let (cat, entry) = (self.cat.clone(), entry.to_string());
        self.ask(move |db, owner| {
            let track = cat.track_of_line(&entry);
            let asked = lines::Line { text: &entry, track: track.as_deref() };
            let mut out = HashSet::new();
            for (p, texts) in db.playlists(&AccountId::from_raw(owner) /* I2: store next */)? {
                let tracks = db.playlist_tracks(&AccountId::from_raw(owner) /* I2: store next */, &p.name)?.unwrap_or_default();
                if lines::holds(&as_lines(&texts, &tracks), &asked) {
                    out.insert(p.id);
                }
            }
            Ok(out)
        })
        .await
    }

    /// A playlist's lines with the tracks they hold (`playlist_item.track`), and the track `entry` names now. Read-only.
    async fn lines_and_track(&self, name: &str, entry: &str) -> Result<(Vec<String>, Vec<Option<String>>, Option<String>), StoreError> {
        if !valid_name(name) {
            return Err(StoreError::Unknown);
        }
        let (owned, cat, entry) = (name.to_string(), self.cat.clone(), entry.to_string());
        let read = self.ask(move |db, owner| {
            let Some((_, texts)) = db.playlist(&AccountId::from_raw(owner) /* I2: store next */, &owned)? else { return Ok(None) };
            let tracks = db.playlist_tracks(&AccountId::from_raw(owner) /* I2: store next */, &owned)?.unwrap_or_default();
            Ok(Some((texts, tracks, cat.track_of_line(&entry))))
        });
        read.await?.ok_or(StoreError::Unknown)
    }

    /// Of `entries`, those whose track the playlist holds no line of yet, each track once (Add's "only the new ones", by track: TK4).
    pub async fn not_held(&self, name: &str, entries: &[String]) -> Result<Vec<String>, StoreError> {
        if !valid_name(name) {
            return Err(StoreError::Unknown);
        }
        let (owned, cat, entries) = (name.to_string(), self.cat.clone(), entries.to_vec());
        let kept = self.ask(move |db, owner| {
            let Some((_, texts)) = db.playlist(&AccountId::from_raw(owner) /* I2: store next */, &owned)? else { return Ok(None) };
            let tracks = db.playlist_tracks(&AccountId::from_raw(owner) /* I2: store next */, &owned)?.unwrap_or_default();
            let asked: Vec<Option<String>> = entries.iter().map(|e| cat.track_of_line(e)).collect();
            let new = lines::not_held(&as_lines(&texts, &tracks), &as_lines(&entries, &asked));
            Ok(Some(new.into_iter().map(|i| entries[i].clone()).collect::<Vec<_>>()))
        });
        kept.await?.ok_or(StoreError::Unknown)
    }

    /// Whether the playlist holds `entry`'s track (TK4).
    pub async fn holds(&self, name: &str, entry: &str) -> Result<bool, StoreError> {
        let (texts, tracks, track) = self.lines_and_track(name, entry).await?;
        Ok(lines::holds(&as_lines(&texts, &tracks), &lines::Line { text: entry, track: track.as_deref() }))
    }

    /// Every playlist's lines and the tracks they hold (`playlist_item.track`, in order), by its id. Read-only.
    pub async fn lines_and_tracks(&self) -> Result<HashMap<String, (Vec<String>, Vec<Option<String>>)>> {
        self.ask(|db, owner| {
            let mut out = HashMap::new();
            for (p, lines) in db.playlists(&AccountId::from_raw(owner) /* I2: store next */)? {
                let tracks = db.playlist_tracks(&AccountId::from_raw(owner) /* I2: store next */, &p.name)?.unwrap_or_default();
                out.insert(p.id, (lines, tracks));
            }
            Ok(out)
        })
        .await
    }

    /// Every playlist's lines (library-relative) and when it last changed (epoch seconds), by its id, in name order.
    pub async fn lines_of_all(&self) -> Result<Vec<(String, i64, Vec<String>)>> {
        let mut all = self.all().await?;
        all.sort_by_key(|(p, _)| p.name.to_lowercase());
        Ok(all.into_iter().map(|(p, lines)| (p.id, p.changed, lines)).collect())
    }

    /// Re-check every playlist's dead entries against the library (files appear and disappear without the
    /// playlist changing), an entry whose file went led first to where its track's file is now (`follow_tracks`).
    /// Meant to run every minute or so in the background.
    pub async fn refresh_dead(&self) {
        self.follow_tracks().await;
        let Ok(lists) = self.all().await else { return };
        let cat = self.cat.clone();
        let counted = cratarr_core::run::spawn_blocking(move || {
            lists.into_iter().map(|(p, lines)| (p.id, fingerprint(&text_of(&lines)), dead_count(&cat, &lines))).collect::<Vec<_>>()
        })
        .await
        .unwrap_or_default();
        let mut cache = self.dead.write().await;
        cache.clear();
        for (id, print, n) in counted {
            cache.insert(id, (print, n));
        }
    }

    /// Entries whose file went, led to where their track's file is now (decision 0101 point 11: an entry is its
    /// track; a file renamed or moved where Cratarr did not move it, a copy of the record playing now), each such
    /// playlist's copy written out again; and entries without a track given the one their line names, once the
    /// catalogue knows its file (written before the catalogue read it, at the import of a library not read yet).
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    async fn follow_tracks(&self) {
        let _one_writer = self.write.lock().await;
        let (db, cat, owner) = (self.db.clone(), self.cat.clone(), self.owner());
        let done = cratarr_core::run::spawn_blocking(move || -> Result<Vec<(String, Vec<String>)>> {
            let given: Vec<(String, String, String)> = db
                .untracked_entries(&AccountId::from_raw(owner.clone()) /* I2: store next */)?
                .into_iter()
                .filter(|(_, _, line)| line_exists(&cat, line))
                .filter_map(|(name, entry, line)| Some((name, entry, cat.track_of_line(&line)?)))
                .collect();
            if !given.is_empty() {
                db.file().write_blocking(|ud_tx| db.give_tracks(ud_tx, &AccountId::from_raw(owner.clone()) /* I2: store next */, &given))?;
            }
            let mut moves = Vec::new();
            for (name, entry, line, track) in db.tracked_entries(&AccountId::from_raw(owner.clone()) /* I2: store next */)? {
                if let Some(now) = led_to(&cat, &line, &track) {
                    moves.push((name, entry, now));
                }
            }
            if moves.is_empty() {
                return Ok(Vec::new());
            }
            db.file().write_blocking(|ud_tx| db.relink_playlists(ud_tx, &AccountId::from_raw(owner.clone()) /* I2: store next */, &moves))
        })
        .await;
        match done {
            Ok(Ok(changed)) => {
                for (name, lines) in changed {
                    self.write_out(&name, Some(&lines)).await;
                }
            }
            Ok(Err(e)) => tracing::warn!("playlists: entries not led to their tracks' files: {e:#}"),
            Err(e) => tracing::warn!("playlists: entries not led to their tracks' files: {e}"),
        }
    }

    /// A playlist's lines in order. Read-only.
    pub async fn entries(&self, name: &str) -> Result<Vec<String>, StoreError> {
        if !valid_name(name) {
            return Err(StoreError::Unknown);
        }
        let owned = name.to_string();
        self.ask(move |db, owner| Ok(db.playlist(&AccountId::from_raw(owner) /* I2: store next */, &owned)?.map(|(_, lines)| lines))).await?.ok_or(StoreError::Unknown)
    }

    /// A playlist's lines as kept and as they play now, in one reading (`Lines`). Read-only.
    pub async fn lines(&self, name: &str) -> Result<Lines, StoreError> {
        if !valid_name(name) {
            return Err(StoreError::Unknown);
        }
        let (owned, cat) = (name.to_string(), self.cat.clone());
        let read = self.ask(move |db, owner| {
            let Some((_, kept)) = db.playlist(&AccountId::from_raw(owner) /* I2: store next */, &owned)? else { return Ok(None) };
            let tracks = db.playlist_tracks(&AccountId::from_raw(owner) /* I2: store next */, &owned)?.unwrap_or_default();
            let tracks = tracks.into_iter().chain(std::iter::repeat(None));
            let now = kept.iter().zip(tracks).map(|(line, track)| track.and_then(|t| led_to(&cat, line, &t)).unwrap_or_else(|| line.clone())).collect();
            Ok(Some(Lines { kept, now }))
        });
        read.await?.ok_or(StoreError::Unknown)
    }

    /// A playlist's lines as they play now: an entry whose file went reads where its track's file is, as the next
    /// `follow_tracks` will write it (decision 0101 point 11). A copy deleted leaves its lines on the other copy with no gap
    /// for that minute to fall into. Read-only.
    pub async fn led_entries(&self, name: &str) -> Result<Vec<String>, StoreError> {
        Ok(self.lines(name).await?.now)
    }

    /// A playlist's entries by their ids (decision 0087), and when each one there came (epoch s; none for one held
    /// before the dates were kept), in order.
    pub async fn entries_with_ids(&self, name: &str) -> Result<(Entries, Vec<Option<i64>>), StoreError> {
        if !valid_name(name) {
            return Err(StoreError::Unknown);
        }
        let owned = name.to_string();
        self.ask(move |db, owner| db.playlist_entries(&AccountId::from_raw(owner) /* I2: store next */, &owned)).await?.ok_or(StoreError::Unknown)
    }

    /// The tracks of a playlist's entries, in order (decision 0101 point 11): what a missing one was.
    pub async fn tracks(&self, name: &str) -> Result<Vec<Option<String>>, StoreError> {
        if !valid_name(name) {
            return Err(StoreError::Unknown);
        }
        let owned = name.to_string();
        self.ask(move |db, owner| db.playlist_tracks(&AccountId::from_raw(owner) /* I2: store next */, &owned)).await?.ok_or(StoreError::Unknown)
    }

    /// A playlist as its text (`text_of`), for its copies and its undo; `None` when there is no such playlist.
    pub async fn text(&self, name: &str) -> Option<String> {
        self.entries(name).await.ok().map(|lines| text_of(&lines))
    }

    /// When a playlist was made and last changed (epoch s), as Subsonic clients see it.
    pub fn dates(&self, name: &str) -> Option<(i64, i64)> {
        self.db.playlist(&AccountId::from_raw(self.owner()) /* I2: store next */, name).ok().flatten().map(|(p, _)| (p.created, p.changed))
    }

    /// The playlist's lines become `lines` while it holds `expected` (`None`: whatever it holds), its copy written out.
    /// The caller holds the write lock. `None`: it no longer held `expected`, and nothing was written.
    async fn put(&self, name: &str, expected: Option<Vec<String>>, lines: Vec<String>) -> Result<Option<Edited>, StoreError> {
        let (owned, l, cat) = (name.to_string(), lines.clone(), self.cat.clone());
        match self.ask(move |db, owner| db.file().write_blocking(|ud_tx| db.write_playlist(ud_tx, &AccountId::from_raw(owner) /* I2: store next */, &owned, expected.as_deref(), &l, &tracks_of(&cat, &l)))).await? {
            Written::Unknown => Err(StoreError::Unknown),
            Written::Stale => Ok(None),
            Written::Done { before } => Ok(Some(self.written(name, before, lines).await)),
        }
    }

    /// A write done: its copy written out where it changed anything; the playlist before and after.
    async fn written(&self, name: &str, before: Vec<String>, after: Vec<String>) -> Edited {
        if before != after {
            self.write_out(name, Some(&after)).await;
        }
        Edited { id: name.to_string(), before: text_of(&before), after: text_of(&after) }
    }

    /// Tells its hook that playlist `name` came (`true`) or went, shared or not, by its key: after the write.
    fn named(&self, name: &str, there: bool, shared: bool) {
        if let Some(told) = &self.hook.0 {
            told(&self.key(name), there, shared);
        }
    }

    /// Whether the playlist a key is of is shared, as it is now or as it went.
    async fn shared(&self, name: &str) -> bool {
        let key = self.key(name);
        self.ask(move |db, _| db.is_playlist_shared(&key)).await.unwrap_or(false)
    }

    /// Make the playlist exactly `entries`, in order. Returns false when it already was.
    /// Tests only: the sync uses `set_entries_if`, which never overwrites an edit it has not seen.
    #[cfg(any(test, feature = "test-utils"))]
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn set_entries(&self, name: &str, entries: &[String]) -> Result<bool, StoreError> {
        let _one_writer = self.write.lock().await;
        let e = self.put(name, None, entries.to_vec()).await?.ok_or(StoreError::Unknown)?;
        Ok(e.before != e.after)
    }

    /// As `set_entries`, but only when the playlist still holds `expected` (else nothing is written and false is
    /// returned): the sync must not overwrite an edit made while it was merging.
    pub async fn set_entries_if(&self, name: &str, expected: &[String], entries: &[String]) -> Result<bool, StoreError> {
        Ok(self.replace_entries_if(name, expected, entries).await?.is_some())
    }

    /// As `set_entries_if`, saying what the playlist was and became (`None`: it no longer held `expected`).
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn replace_entries_if(&self, name: &str, expected: &[String], entries: &[String]) -> Result<Option<Edited>, StoreError> {
        if !valid_name(name) {
            return Err(StoreError::Unknown);
        }
        let _one_writer = self.write.lock().await;
        self.put(name, Some(expected.to_vec()), entries.to_vec()).await
    }

    /// A playlist edited in its view as its editor showed it (LC11): `expected` is what showed with the catalogue folders in `off`
    /// switched off, `entries` that reordered or with some left out; each line that did not show goes back after the line it
    /// followed (`lines::with_hidden`), so no line changes because its library is off. `None`: what shows that way is no longer
    /// `expected` (the playlist's own lines changed meanwhile), and nothing was written.
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn edit_shown(&self, name: &str, expected: &[String], entries: &[String], off: &HashSet<i64>) -> Result<Option<Edited>, StoreError> {
        if !valid_name(name) {
            return Err(StoreError::Unknown);
        }
        let _one_writer = self.write.lock().await;
        let lines = self.entries(name).await?;
        let (owned, cat, off, n) = (name.to_string(), self.cat.clone(), off.clone(), lines.len());
        let shown = self.ask(move |db, owner| Ok(shown_lines(&cat, &db.playlist_tracks(&AccountId::from_raw(owner) /* I2: store next */, &owned)?.unwrap_or_default(), n, &off))).await?;
        if !lines.iter().zip(&shown).filter_map(|(l, s)| s.then_some(l)).eq(expected.iter()) {
            return Ok(None);
        }
        let (texts, edited): (Vec<&str>, Vec<&str>) = (lines.iter().map(String::as_str).collect(), entries.iter().map(String::as_str).collect());
        let all: Vec<String> = lines::with_hidden(&texts, &shown, &edited).into_iter().map(str::to_string).collect();
        self.put(name, Some(lines), all).await
    }

    /// The playlist's entries become `e` (its operations applied, decision 0087), only while it holds `expected`;
    /// the operations' ids kept as `account`'s, a refused one with why (`ops`). `None`: it no longer held `expected`.
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn put_entries_if(
        &self,
        name: &str,
        expected: &[String],
        e: &Entries,
        account: &AccountId,
        ops: &[(String, Option<String>)],
    ) -> Result<Option<Edited>, StoreError> {
        if !valid_name(name) {
            return Err(StoreError::Unknown);
        }
        let _one_writer = self.write.lock().await;
        let (owned, expected, e, account, ops) = (name.to_string(), expected.to_vec(), e.clone(), account.to_string(), ops.to_vec());
        let (after, cat) = (e.lines(), self.cat.clone());
        let tracks = move |lines: &[String]| tracks_of(&cat, lines);
        match self.ask(move |db, owner| db.file().write_blocking(|ud_tx| db.write_playlist_entries(ud_tx, &AccountId::from_raw(owner) /* I2: store next */, &owned, &expected, &e, &AccountId::from_raw(account) /* I2: store next */, &ops, &tracks(&e.lines())))).await? {
            Written::Unknown => Err(StoreError::Unknown),
            Written::Stale => Ok(None),
            Written::Done { before } => Ok(Some(self.written(name, before, after).await)),
        }
    }

    /// Put a playlist back to `text` (an undo, decision 0026), only while it is still what the change left (`left`,
    /// its print); `None` when it changed since.
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn put_back_if(&self, name: &str, left: u64, text: &str) -> Result<Option<Edited>, StoreError> {
        let _one_writer = self.write.lock().await;
        let now = self.entries(name).await?;
        if fingerprint(&text_of(&now)) != left {
            return Ok(None);
        }
        self.put(name, Some(now), m3u::entries(text).collect()).await
    }

    /// Delete a playlist (as `delete`) only while it is still what a change left (`left`); false when it changed since.
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn delete_if(&self, name: &str, left: u64) -> Result<bool, StoreError> {
        let _one_writer = self.write.lock().await;
        if fingerprint(&text_of(&self.entries(name).await?)) != left {
            return Ok(false);
        }
        self.delete_unlocked(name).await?;
        Ok(true)
    }

    /// Make `entry`'s track a member of the playlist (`member`) or not, by track whatever copy a line names (TK4): added as `entry`
    /// at the end where no line holds it; taken out with every line that holds it. Idempotent: asking twice for the same state
    /// changes nothing the second time, so a repeated or retried request is harmless. What it was and became where it changed.
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn set_member(&self, name: &str, entry: &str, member: bool) -> Result<Option<Edited>, StoreError> {
        let _one_writer = self.write.lock().await;
        self.set_member_unlocked(name, entry, Some(member)).await.map(|(_, e)| e)
    }

    /// `set_member`, `None` flipping it; the caller holds the write lock. Whether it holds the track after, and the edit.
    async fn set_member_unlocked(&self, name: &str, entry: &str, member: Option<bool>) -> Result<(bool, Option<Edited>), StoreError> {
        let (texts, tracks, track) = self.lines_and_track(name, entry).await?;
        let (held, asked) = (as_lines(&texts, &tracks), lines::Line { text: entry, track: track.as_deref() });
        let holds = lines::holds(&held, &asked);
        let new: Vec<String> = match (holds, member.unwrap_or(!holds)) {
            (false, true) => texts.iter().cloned().chain([entry.to_string()]).collect(),
            (true, false) => lines::without(&held, &asked).into_iter().map(|i| texts[i].clone()).collect(),
            _ => return Ok((holds, None)),
        };
        let edit = self.put(name, Some(texts), new).await?.ok_or(StoreError::Unknown)?;
        Ok((!holds, Some(edit)))
    }

    /// Add `entry`'s track to the playlist, or take it out if a line holds it already (by track, TK4).
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn toggle(&self, name: &str, entry: &str) -> Result<Toggled, StoreError> {
        let _one_writer = self.write.lock().await;
        let (added, _) = self.set_member_unlocked(name, entry, None).await?;
        Ok(Toggled { added })
    }

    /// Dead entries that can be repaired, across all playlists: `safe` (same file name, other extension: the
    /// library holds the track in another format) and `review` (same track number, similar but different title).
    #[expect(clippy::excessive_nesting, reason = "over the limit when it was set (decision 0117)")]
    pub async fn repairs(&self) -> Result<Repairs> {
        let snapshot: Vec<(String, Vec<String>)> = self.all().await?.into_iter().map(|(p, lines)| (p.name, lines)).collect();
        let dir = self.base.clone();
        let mut found = cratarr_core::run::spawn_blocking(move || {
            let mut listings: HashMap<String, Vec<String>> = HashMap::new();
            let mut out = Repairs::default();
            for (playlist, lines) in snapshot {
                let mut seen = HashSet::new();
                for from in lines.iter().filter(|l| !entry_exists(&dir, l) && seen.insert(l.as_str())) {
                    if let Some((safe, to)) = find_repair(&dir, from, &mut listings) {
                        let r = Repair { playlist: playlist.clone(), from: from.clone(), to };
                        if safe {
                            out.safe.push(r);
                        } else {
                            out.review.push(r);
                        }
                    }
                }
            }
            out
        })
        .await?;
        let key = |r: &Repair| (r.playlist.to_lowercase(), r.from.clone());
        found.safe.sort_by_key(key);
        found.review.sort_by_key(key);
        Ok(found)
    }

    /// Apply repairs. Every requested pair must be one that is currently offered (the client is never trusted
    /// with paths). One write per playlist. Returns the playlists that changed, each as it was and is.
    pub async fn apply_repairs(&self, wanted: &[Repair]) -> Result<Vec<Edited>, StoreError> {
        let offered = self.repairs().await?;
        let is_offered = |w: &Repair| offered.safe.iter().chain(&offered.review).any(|o| o == w);
        if wanted.iter().any(|w| !is_offered(w)) {
            return Err(StoreError::NotOffered);
        }
        self.write_repairs(wanted).await
    }

    /// One dead line pointed at another file (Health's missing tracks found again; the owner, 2026-10-24): applied as a
    /// repair is, though no repair offered it (the caller found it by what the line says). A path is still never
    /// trusted: `from` must be a line of the playlist whose file is gone, `to` a file there is, both inside Music.
    pub async fn relink(&self, r: &Repair) -> Result<Vec<Edited>, StoreError> {
        let lines = self.entries(&r.playlist).await?;
        let dead = lines.iter().any(|l| *l == r.from) && !entry_exists(&self.base, &r.from);
        if !dead || !entry_exists(&self.base, &r.to) {
            return Err(StoreError::NotOffered);
        }
        self.write_repairs(std::slice::from_ref(r)).await
    }

    /// Repairs written: one write per playlist.
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    async fn write_repairs(&self, wanted: &[Repair]) -> Result<Vec<Edited>, StoreError> {
        let mut by_playlist: Vec<(String, Vec<&Repair>)> = Vec::new();
        for w in wanted {
            match by_playlist.iter_mut().find(|(p, _)| *p == w.playlist) {
                Some((_, v)) => v.push(w),
                None => by_playlist.push((w.playlist.clone(), vec![w])),
            }
        }
        let _one_writer = self.write.lock().await;
        let mut changed = Vec::new();
        for (id, repairs) in by_playlist {
            let before = self.entries(&id).await?;
            let mut lines = before.clone();
            for r in repairs {
                // A dead line pointed at a file the playlist already lists would become a repeat nobody asked for:
                // it goes instead (decision 0025, amended 2026-10-16: repeats only when asked for).
                if lines.contains(&r.to) {
                    lines.retain(|l| *l != r.from);
                } else {
                    for l in lines.iter_mut().filter(|l| **l == r.from) {
                        *l = r.to.clone();
                    }
                }
            }
            if lines != before
                && let Some(e) = self.put(&id, Some(before), lines).await?
            {
                changed.push(e);
            }
        }
        Ok(changed)
    }

    /// Give every playlist the entries `edit` returns for it (`None`: leave it as it is). Returns the playlists that
    /// changed.
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn edit_all(&self, edit: impl Fn(&str, &[String]) -> Option<Vec<String>>) -> Result<Vec<String>> {
        let _one_writer = self.write.lock().await;
        let mut changed = Vec::new();
        for (p, lines) in self.all().await? {
            let Some(new) = edit(&p.name, &lines) else { continue };
            if new == lines {
                continue;
            }
            match self.put(&p.name, Some(lines), new).await {
                Ok(Some(_)) => changed.push(p.name),
                // Gone or changed since the listing.
                Ok(None) | Err(StoreError::Unknown) => {}
                Err(e) => tracing::warn!("{}: {e:#}", p.name),
            }
        }
        Ok(changed)
    }

    /// Playlist lines that point into the album folder `folder`, per playlist (playlists without any are left out).
    pub async fn lines_in_folder(&self, folder: &str) -> Result<Vec<(String, usize)>> {
        let prefix = format!("{folder}/");
        let mut out: Vec<(String, usize)> = self
            .all()
            .await?
            .into_iter()
            .filter_map(|(p, lines)| {
                let n = lines.iter().filter(|l| l.starts_with(&prefix)).count();
                (n > 0).then_some((p.name, n))
            })
            .collect();
        out.sort_by_key(|(id, _)| id.to_lowercase());
        Ok(out)
    }

    /// Every playlist's lines and missing-track count, by name (for Insights).
    pub async fn snapshot(&self) -> Result<Vec<(String, Vec<String>, usize)>> {
        let lists = self.all().await?;
        let dead = self.dead_of(&lists).await;
        let mut out: Vec<(String, Vec<String>, usize)> =
            lists.into_iter().map(|(p, lines)| (p.name, lines, dead.get(&p.id).copied().unwrap_or(0))).collect();
        out.sort_by_key(|(id, _, _)| id.to_lowercase());
        Ok(out)
    }

    /// Take the repeats out of one playlist, the first copy of each track staying: the user's "Remove repeats"
    /// (decision 0025, amended 2026-10-16). Of the lines that show with the catalogue folders in `off` switched off: one that does
    /// not show stays as it is (LC11). `None` when it held none.
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn remove_repeats(&self, name: &str, off: &HashSet<i64>) -> Result<Option<Edited>, StoreError> {
        let _one_writer = self.write.lock().await;
        let lines = self.entries(name).await?;
        // By track (TK4): two lines of one track through two copies are repeats; lines with no track by their text.
        let (owned, cat, off, n) = (name.to_string(), self.cat.clone(), off.clone(), lines.len());
        let (tracks, shown) = self
            .ask(move |db, owner| {
                let tracks = db.playlist_tracks(&AccountId::from_raw(owner) /* I2: store next */, &owned)?.unwrap_or_default();
                let shown = shown_lines(&cat, &tracks, n, &off);
                Ok((tracks, shown))
            })
            .await?;
        let kept = lines::first_of_each_shown(&as_lines(&lines, &tracks), &shown);
        if kept.len() == lines.len() {
            return Ok(None);
        }
        let deduped: Vec<String> = kept.into_iter().map(|i| lines[i].clone()).collect();
        self.put(name, Some(lines), deduped).await
    }

    /// Add `entries` at the playlist's end, in order, whether or not it holds them already: the user chose Add again
    /// (decision 0025, amended 2026-10-16). Membership asks use `set_member`, which never makes a repeat.
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn append(&self, name: &str, entries: &[String]) -> Result<Edited, StoreError> {
        let _one_writer = self.write.lock().await;
        let lines = self.entries(name).await?;
        if entries.is_empty() {
            let text = text_of(&lines);
            return Ok(Edited { id: name.to_string(), before: text.clone(), after: text });
        }
        let new: Vec<String> = lines.iter().chain(entries).cloned().collect();
        self.put(name, Some(lines), new).await?.ok_or(StoreError::Unknown)
    }

    /// Create an empty playlist. Never takes the name of another (whatever the case).
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn create(&self, name: &str) -> Result<(), StoreError> {
        if !valid_new_name(name) {
            return Err(StoreError::BadName);
        }
        let _one_writer = self.write.lock().await;
        let n = name.to_string();
        if self.ask(move |db, owner| db.file().write_blocking(|ud_tx| db.create_playlist(ud_tx, &AccountId::from_raw(owner) /* I2: store next */, &n, &[], &Tracks::new()))).await?.is_none() {
            return Err(StoreError::Exists);
        }
        self.write_out(name, Some(&[])).await;
        self.named(name, true, false);
        Ok(())
    }

    /// Rename a playlist: it keeps all else. Never takes the name of another.
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn rename(&self, from: &str, to: &str) -> Result<(), StoreError> {
        if !valid_name(from) {
            return Err(StoreError::Unknown);
        }
        if !valid_new_name(to) {
            return Err(StoreError::BadName);
        }
        let _one_writer = self.write.lock().await;
        let (f, t) = (from.to_string(), to.to_string());
        let lines = match self.ask(move |db, owner| db.file().write_blocking(|ud_tx| db.rename_playlist(ud_tx, &AccountId::from_raw(owner) /* I2: store next */, &f, &t))).await? {
            Named::Unknown => return Err(StoreError::Unknown),
            Named::Taken => return Err(StoreError::Exists),
            Named::Done(lines) => lines,
        };
        self.write_out(from, None).await;
        self.write_out(to, Some(&lines)).await;
        // Its id stays: to everyone who sees it, it changed.
        let shared = self.shared(to).await;
        self.named(to, true, shared);
        Ok(())
    }

    /// Delete a playlist. It is set aside, never erased, so `restore_deleted_id` can bring it back.
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn delete(&self, name: &str) -> Result<(), StoreError> {
        if !valid_name(name) {
            return Err(StoreError::Unknown);
        }
        let _one_writer = self.write.lock().await;
        self.delete_unlocked(name).await
    }

    /// `delete`; the caller holds the write lock.
    async fn delete_unlocked(&self, name: &str) -> Result<(), StoreError> {
        let owned = name.to_string();
        let Some((_, shared)) = self.ask(move |db, owner| db.file().write_blocking(|ud_tx| db.delete_playlist(ud_tx, &AccountId::from_raw(owner) /* I2: store next */, &owned))).await? else { return Err(StoreError::Unknown) };
        self.write_out(name, None).await;
        self.named(name, false, shared);
        Ok(())
    }

    /// Bring back the playlist `id` set aside: an Undo by its id (PK7), never another of its name. Returns its name and its text.
    #[allow(clippy::await_holding_invalid_type, reason = "the playlists' writer: one at a time by design, a write reads what a playlist holds and puts it in one turn")]
    pub async fn restore_deleted_id(&self, id: &PlaylistId) -> Result<(String, String), StoreError> {
        let _one_writer = self.write.lock().await;
        let key = id.clone();
        let (name, lines) = match self.ask(move |db, owner| db.file().write_blocking(|ud_tx| db.restore_playlist_id(ud_tx, &AccountId::from_raw(owner) /* I2: store next */, &key))).await? {
            (_, Named::Unknown) => return Err(StoreError::NothingToUndo),
            (_, Named::Taken) => return Err(StoreError::Exists),
            (name, Named::Done(lines)) => (name, lines),
        };
        self.write_out(&name, Some(&lines)).await;
        let shared = self.shared(&name).await;
        self.named(&name, true, shared);
        Ok((name, text_of(&lines)))
    }

    /// The playlist's `.m3u` copy written out as `lines` (decision 0101: a readable copy beside the database's backup,
    /// never read back), or taken away (`None`). A temporary file renamed into place, so a copy is never half written;
    /// one that cannot be written costs only the copy.
    async fn write_out(&self, name: &str, lines: Option<&[String]>) {
        let Some(out) = &self.out else { return };
        let dir = match &self.account {
            Some(a) => out.join(a.as_str()),
            None => out.clone(),
        };
        let (name, text) = (name.to_string(), lines.map(text_of));
        let done = cratarr_core::run::spawn_blocking(move || -> Result<()> {
            let path = dir.join(format!("{name}.m3u"));
            let Some(text) = text else {
                return match std::fs::remove_file(&path) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
                    _ => Ok(()),
                };
            };
            std::fs::create_dir_all(&dir).with_context(|| format!("making {}", dir.display()))?;
            let tmp = dir.join(format!(".{name}.m3u.cratarr-tmp"));
            std::fs::write(&tmp, text).with_context(|| format!("writing {}", tmp.display()))?;
            std::fs::rename(&tmp, &path).with_context(|| format!("writing {}", path.display()))?;
            Ok(())
        })
        .await;
        match done {
            Ok(Ok(())) => {}
            Ok(Err(e)) => tracing::warn!("a playlist's copy not written: {e:#}"),
            Err(e) => tracing::warn!("a playlist's copy not written: {e}"),
        }
    }
}

/// The playlists' `.m3u` files as 0.15 kept them (decision 0014): in Music's playlist folder (`.playlists`), their lines
/// carrying "../", another account's in a folder of its own there, its lines carrying "../../"; without that folder, in
/// Music itself. Each as (owner, name, lines, when its file last changed in epoch s), backup copies and hidden files
/// left out. Blocking.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
pub fn files_of(music: &Path) -> Result<Vec<(String, String, Vec<String>, i64)>> {
    let folder = music.join(PLAYLIST_DIR);
    let mut out = Vec::new();
    if !folder.is_dir() {
        read_folder(music, &AccountId::from_raw(""), "", &mut out)?;
        return Ok(out);
    }
    read_folder(&folder, &AccountId::from_raw(""), "../", &mut out)?;
    let mut accounts: Vec<(String, PathBuf)> = std::fs::read_dir(&folder)?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
        .filter(|(a, _)| account_folder_ok(a))
        .collect();
    accounts.sort();
    for (account, dir) in accounts {
        read_folder(&dir, &AccountId::from_raw(account.clone()) /* I2: store next */, "../../", &mut out)?;
    }
    Ok(out)
}

/// The playlists of one folder, `owner`'s, their lines with `prefix` taken off (`files_of`).
fn read_folder(dir: &Path, owner: &AccountId, prefix: &str, out: &mut Vec<(String, String, Vec<String>, i64)>) -> Result<()> {
    let mut found: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .with_context(|| format!("cannot read the playlist folder {}", dir.display()))?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
        .filter(|(n, _)| !n.starts_with('.') && n.to_lowercase().ends_with(".m3u"))
        .map(|(n, p)| (n[..n.len() - 4].to_string(), p))
        .filter(|(id, _)| !is_backup_copy(id) && valid_name(id))
        .collect();
    found.sort();
    for (name, path) in found {
        let Ok(bytes) = std::fs::read(&path) else {
            tracing::warn!("cannot read {}; left out", path.display());
            continue;
        };
        let stamp = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs() as i64);
        let lines = m3u::entries(&String::from_utf8_lossy(&bytes)).map(|l| unprefixed(&l, prefix)).collect();
        out.push((owner.to_string(), name, lines, stamp));
    }
    Ok(())
}

/// Lines with the tracks they hold, as the one membership rule reads them (`cratarr_rules::lines`).
fn as_lines<'a>(texts: &'a [String], tracks: &'a [Option<String>]) -> Vec<lines::Line<'a>> {
    texts.iter().enumerate().map(|(i, text)| lines::Line { text, track: tracks.get(i).and_then(|t| t.as_deref()) }).collect()
}

/// Which of a playlist's `n` lines show with the catalogue folders in `off` switched off (LC11, `lines::shown`): each line's track
/// (`playlist_item.track`, in order) by where its copies lie now. Blocking.
pub fn shown_lines(cat: &Catalogue, tracks: &[Option<String>], n: usize, off: &HashSet<i64>) -> Vec<bool> {
    if off.is_empty() {
        return vec![true; n];
    }
    let copies: Vec<Option<Vec<i64>>> = (0..n)
        .map(|i| {
            let track = tracks.get(i)?.as_deref().and_then(cratarr_rules::ids::track_of)?;
            Some(cat.files_of(cratarr_domain::ids::TrackId::from_raw(track)).into_iter().map(|(folder, _)| folder).collect())
        })
        .collect();
    lines::shown(&copies, |f| !off.contains(f))
}

/// How many of a playlist's lines the switch hides (`shown_lines`) whose file is there (LC11): its count, which leaves the dead
/// ones out already, leaves these out too, so it promises what Play gives. Blocking.
pub fn hidden_there(cat: &Catalogue, lines: &[String], tracks: &[Option<String>], off: &HashSet<i64>) -> usize {
    shown_lines(cat, tracks, lines.len(), off).into_iter().zip(lines).filter(|(shows, line)| !shows && line_exists(cat, line)).count()
}

/// The tracks `lines` name now (decision 0101 point 11), each line once. Blocking.
pub fn tracks_of(cat: &Catalogue, lines: &[String]) -> Tracks {
    let mut out = Tracks::new();
    for line in lines {
        if !out.contains_key(line) {
            out.insert(line.clone(), cat.track_of_line(line));
        }
    }
    out
}

/// The playlists Music itself holds, by name (the media server's copies, decision 0014), backup copies left out.
/// Blocking.
pub fn music_playlists(music: &Path) -> Result<Vec<String>> {
    let mut names: Vec<String> = std::fs::read_dir(music)?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter(|n| !n.starts_with('.') && n.to_lowercase().ends_with(".m3u") && !is_backup_copy(&n[..n.len() - 4]))
        .map(|n| n[..n.len() - 4].to_string())
        .collect();
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_count_distinct_tracks_and_repeats_once_per_playlist() {
        let a = vec!["x".to_string(), "y".to_string(), "x".to_string()];
        let b = vec!["x".to_string(), "z".to_string()];
        let s = playlist_stats(&[("A", a.as_slice(), 1), ("B", b.as_slice(), 0)]);
        assert_eq!((s.playlists, s.lines, s.distinct_tracks, s.in_one_playlist, s.missing), (2, 5, 3, 2, 1));
        assert_eq!(s.most_shared, vec![("x".to_string(), 2)], "a repeat within one playlist counts once");
    }

    #[test]
    fn track_keys_and_titles_are_read_from_file_names() {
        assert_eq!(track_key("07 Artist - Song.mp3"), Some("07"));
        assert_eq!(track_key("1-07 Artist - Song.mp3"), Some("1-07"));
        assert_eq!(track_key("Artist - Song.mp3"), None);
        assert_eq!(track_key("1-2-3 x.mp3"), None);
        assert_eq!(title_of("07 Artist - Song.mp3"), "Artist - Song");
    }

    #[test]
    fn similarity_tolerates_garbled_characters_but_not_other_songs() {
        assert!(similarity("Orizzonti Bagnati DellâAdriatico", "Orizzonti bagnati dell’Adriatico") >= REVIEW_SIMILARITY);
        assert!(similarity("Meltphace 6", "Strotha Tynhe") < REVIEW_SIMILARITY);
        assert_eq!(similarity("", "abc"), 0.0);
    }

    #[test]
    fn a_name_from_elsewhere_is_made_usable_and_free() {
        for (wanted, usable) in [
            ("AC/DC: Live?", "AC-DC- Live-"),
            ("  .hidden. ", "hidden"),
            ("", "Playlist"),
            ("...", "Playlist"),
            ("old.bak", "old.bak playlist"),
            ("Chill", "Chill"),
        ] {
            assert_eq!(usable_name(wanted), usable, "{wanted:?}");
            assert!(valid_new_name(&usable_name(wanted)), "{wanted:?}");
        }
        assert!(valid_new_name(&usable_name(&"é".repeat(80))));
        let taken = ["Chill", "Chill 2"];
        assert_eq!(free_name("Chill", |n| taken.contains(&n)), "Chill 3");
        assert_eq!(free_name("Calm", |n| taken.contains(&n)), "Calm");
        assert_eq!(free_name("Chill 2", |n| taken.contains(&n)), "Chill 3");
        assert_eq!(free_name("Blink 182", |n| n == "Blink 182"), "Blink 182 2");
    }
}
