//! Playlists (decision 0011): the Music folder's playlist files, edits and repairs, Play, and telling the servers
//! about changes. The crates are over this service (`crates`, SP3-U): it keeps their stores, the favourites heard, and the
//! journal with the Undo of every change, the playlists' and the crates' alike.

use cratarr_base::app::own_library::OwnStores;
use cratarr_domain::ids::{AccountId, PlaylistId, PlaylistKey, PlaylistRef};
use cratarr_core::run::Blocking;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use cratarr_domain::can::subjects::{PlaylistAction, PlaylistFacts, decide_playlist};
use cratarr_domain::can::{Decision, May, Viewer, Why};
use serde::Serialize;

use cratarr_core::app::error::ToggleError;
use cratarr_base::app::library::Library;
use std::collections::{HashMap, HashSet};

use cratarr_index::serve::listener::Listener;
use cratarr_store::{journal::Change, journal::fingerprint, journal::Journal, journal::TextChange};
use crate::{playlists::Edited, playlists::PlaylistView, playlists::Repair, playlists::Repairs, playlists::Store};
use cratarr_core::source::PlaylistChange;
use crate::sync_state::Kind;

mod ops;
pub use ops::{OpsAnswer, PlaylistOps};

/// The most tracks one play sends: Finamp holds at most 100 in its queue (seen 2026-10-12; user: "we go by 100").
pub const PLAY_MAX: usize = 100;

/// A playlist found by a spoken name, as its tracks on a server (decision 0015): the caller plays them itself.
#[derive(Debug, Serialize)]
pub struct ByName {
    /// The playlist it was taken for (its `pl-` id); `None` when nothing fits what was said.
    pub playlist: Option<String>,
    /// Its name as shown (HA1: a voice assistant says it, never the id).
    pub name: Option<String>,
    /// What a voice says for it: its first spoken name, else its name, whatever words matched (HA1, the owner).
    pub spoken: Option<String>,
    /// The server's ids of its tracks, in order or shuffled, at most the limit asked for.
    pub tracks: Vec<String>,
}

/// The playlist a spoken name found: its id, its name, and what a voice says for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub id: String,
    pub name: String,
    /// Its first spoken name, else its name.
    pub spoken: String,
}

impl ByName {
    /// The answer for what was found (none: nothing fits), with its tracks.
    pub fn of(found: Option<Found>, tracks: Vec<String>) -> Self {
        match found {
            Some(f) => Self { playlist: Some(f.id), name: Some(f.name), spoken: Some(f.spoken), tracks },
            None => Self { playlist: None, name: None, spoken: None, tracks },
        }
    }
}

/// A playlist's facts for the Playlists page's table (decision 0042): how long, its top genres, how much of it the
/// owner never played and when they last played any of it, and when its file last changed.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct PlaylistStats {
    pub seconds: u64,
    /// Its three most common genres (its tracks' albums'), most common first.
    pub genres: Vec<String>,
    /// Never played by the owner (Cratarr's own plays); `None` while there is no owner to ask about.
    pub unplayed: Option<usize>,
    /// The latest play of any of its tracks (epoch seconds).
    pub last_played: Option<i64>,
    /// When its file last changed (epoch seconds).
    pub changed: i64,
}

/// A playlist's facts from its lines (library-relative), the Music folder's songs and the owner's plays.
fn playlist_stats(
    lines: &[String],
    songs: &HashMap<String, cratarr_index::serve::library::RelSong>,
    plays: Option<&HashMap<String, (u32, Option<i64>)>>,
    changed: i64,
) -> PlaylistStats {
    let known: Vec<&cratarr_index::serve::library::RelSong> = lines.iter().filter_map(|l| songs.get(l)).collect();
    PlaylistStats {
        seconds: known.iter().filter_map(|s| s.duration_ms).filter(|d| *d > 0).map(|d| d as u64).sum::<u64>() / 1000,
        genres: cratarr_rules::crates::top_words(known.iter().map(|s| s.genres.as_slice()), 3),
        unplayed: plays.map(|p| known.iter().filter(|s| !p.contains_key(&s.song)).count()),
        last_played: plays.and_then(|p| known.iter().filter_map(|s| p.get(&s.song).and_then(|(_, at)| *at)).max()),
        changed,
    }
}

/// The playlists' facts as last worked out, and what they were worked out from (the playlists' files, the library's
/// build, the owner's plays): the table asks again whenever the list changes, and the answer is kept until one of
/// those does.
type StatsKept = std::sync::Mutex<Option<(String, std::collections::BTreeMap<String, PlaylistStats>)>>;

use crate::row::PlaylistRow;
use crate::playlists::line_exists;
use cratarr_index::index_data::IndexData;
use crate::app::playlists_data::PlaylistsData;
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueLinks, CatalogueFiles, CatalogueTracks, CatalogueCrateFacts, CatalogueLines};
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use cratarr_base::app::base_data::BaseData;
use crate::app::playlists_catalogue::PlaylistsCatalogue;

/// Whether `entries` only reorders or leaves out lines of `expected` (each line at most as often as it was there).
fn is_rearrangement(expected: &[String], entries: &[String]) -> bool {
    let mut left: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for e in expected {
        *left.entry(e.as_str()).or_default() += 1;
    }
    entries.iter().all(|e| match left.get_mut(e.as_str()) {
        Some(n) if *n > 0 => {
            *n -= 1;
            true
        }
        _ => false,
    })
}

/// The safe repairs of the playlists `within` (all of them without), matched as the store names playlists: ignoring case.
fn safe_within(safe: Vec<Repair>, within: Option<&[String]>) -> Vec<Repair> {
    match within {
        None => safe,
        Some(w) => safe.into_iter().filter(|r| w.iter().any(|p| p.eq_ignore_ascii_case(&r.playlist))).collect(),
    }
}

/// What an export needs of a file (its names, its format for the estimates) from the catalogue's row of it, and its
/// track's shown title (one rule per shown fact: the copies it makes carry it), else the file's.
/// A file's track's shown title, as the served library holds it; `None` where it has none or cannot be read.
fn shown_title_of(library: Option<&cratarr_index::serve::library::Library>, folder: cratarr_domain::ids::FolderKey, rel: &str) -> Option<String> {
    library?.shown_title_at(folder, rel).ok().flatten()
}

fn export_facts(row: cratarr_catalogue::catalogue_ext::served::FileRow, format: Option<String>, kbps: Option<u32>, shown: Option<String>) -> crate::export::Facts {
    crate::export::Facts {
        artist: row.artist,
        title: shown.or(row.title),
        album: row.album,
        album_artist: row.album_artist,
        format,
        kbps,
        duration_ms: row.duration_ms.filter(|d| *d > 0).map(|d| d as u64),
    }
}

#[cfg(test)]
mod card_tests {
    use super::*;
    use cratarr_index::serve::library::RelSong;

    #[test]
    fn a_playlists_facts_count_its_lines() {
        let song = |id: &str, ms: i64, genres: &[&str]| RelSong {
            song: id.into(),
            album: "al".into(),
            duration_ms: Some(ms),
            created: None,
            genres: genres.iter().map(|g| g.to_string()).collect(),
        };
        let songs: HashMap<String, RelSong> = [
            ("A/1.flac".to_string(), song("tr-1", 200_000, &["Dub", "Reggae"])),
            ("A/2.flac".to_string(), song("tr-2", 100_500, &["dub"])),
            ("B/1.flac".to_string(), song("tr-3", 60_000, &["Jazz"])),
        ]
        .into_iter()
        .collect();
        let plays: HashMap<String, (u32, Option<i64>)> = [("tr-1".to_string(), (3, Some(500))), ("tr-3".to_string(), (1, Some(900)))].into_iter().collect();
        let lines: Vec<String> = ["A/1.flac", "A/2.flac", "B/1.flac", "gone.flac"].iter().map(|s| s.to_string()).collect();
        let s = playlist_stats(&lines, &songs, Some(&plays), 42);
        assert_eq!((s.seconds, s.unplayed, s.last_played, s.changed), (360, Some(1), Some(900), 42));
        assert_eq!(s.genres, vec!["Dub", "Jazz", "Reggae"]);
        let none = playlist_stats(&lines, &songs, None, 42);
        assert_eq!((none.unplayed, none.last_played), (None, None), "no owner: not known");
    }
}

/// The playlist service over an empty Music folder of its own, no servers, the journal and the crates in memory: for the
/// tests here and the crates' (`crates::undo_tests`).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// The playlists' stores as the composition makes them over `lib`, told its lines folder, their changes logged for `users` (none,
    /// in a test with no server: not logged); the first administrator's opened by [`opens_nothing`]: a test's stores lie below the
    /// top, where the real opening (`music_opening`) is wired.
    pub async fn stores_for_tests(lib: &Library, users: Option<Arc<cratarr_accounts::serve::users::Users>>) -> Arc<crate::playlists::Stores> {
        let hook = crate::app::playlists_serve::playlist_hook(lib.playlists_db().clone(), users.clone());
        let opening = opens_nothing(lib.playlists_db().clone(), lib.catalogue(), lib.playlist_copies(), hook.clone());
        let stores = Arc::new(crate::playlists::Stores::new(
            lib.playlists_db().clone(),
            lib.catalogue(),
            lib.playlist_copies(),
            hook,
            opening,
            Box::new(move || users.as_ref().and_then(|u| u.owner())),
        ));
        lib.tell_lines_to(stores.clone()).await;
        stores
    }

    /// A Music folder's opening that brings nothing in: the store over the folder, as `music_opening` opens it once the
    /// folder's `.m3u` files are brought in, which a test here reads none of (as records' HeardNothing hears nothing).
    pub fn opens_nothing(
        db: Arc<cratarr_store::userdata::UserData>,
        cat: Arc<cratarr_store::catalogue::Catalogue>,
        out: Option<PathBuf>,
        hook: crate::playlists::Hook,
    ) -> crate::playlists::Opening {
        Arc::new(move |music: String| {
            let (db, cat, out, hook) = (db.clone(), cat.clone(), out.clone(), hook.clone());
            Box::pin(async move { Store::open(db, cat, None, music, out, hook) })
        })
    }
}

#[cfg(test)]
mod edit_tests {
    use super::{is_rearrangement, safe_within};
    use crate::playlists::Repair;

    #[test]
    fn fixing_all_in_the_repair_tab_touches_only_the_selected_playlists() {
        let r = |p: &str| Repair { playlist: p.into(), from: format!("{p}.mp3"), to: format!("{p}.flac") };
        let all = vec![r("Chill"), r("Jazz"), r("chill")];
        assert_eq!(safe_within(all.clone(), None).len(), 3, "no selection: every safe repair");
        let only = safe_within(all, Some(&["CHILL".into()]));
        assert_eq!(only.iter().map(|x| x.playlist.as_str()).collect::<Vec<_>>(), ["Chill", "chill"]);
        assert!(safe_within(vec![r("Jazz")], Some(&[])).is_empty(), "an empty selection fixes nothing");
    }

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn an_edit_may_only_reorder_or_leave_out_its_own_lines() {
        let was = v(&["a", "b", "b", "c"]);
        assert!(is_rearrangement(&was, &v(&["c", "b", "a", "b"])), "reordered");
        assert!(is_rearrangement(&was, &v(&["b", "c"])), "some left out");
        assert!(is_rearrangement(&was, &[]), "all left out");
        assert!(!is_rearrangement(&was, &v(&["a", "d"])), "a line it did not have");
        assert!(!is_rearrangement(&was, &v(&["a", "a"])), "a line more often than it was there");
    }
}

/// Cratarr's own library (decision 0030) as the playlists and the services on them read it: its stores, and where its questions go.
pub struct OpenLibrary {
    pub stores: OwnStores,
    pub outside: Arc<cratarr_outside::app::outside::Outside>,
}

pub struct PlaylistService {
    pub lib: Arc<Library>,
    /// Keeps the user's own server playlists in step (decision 0012).
    sync: Arc<crate::app::sync::SyncService>,
    /// Where every change is kept for its undo (decision 0026).
    pub journal: Arc<Journal>,
    /// The favourite tracks' lines for the crates (see `favourite_lines`).
    favourites: Arc<FavouritesKept>,
    /// The playlists' table's facts (see `playlist_stats`).
    stats: StatsKept,
    /// Playlists a client emptied, waiting briefly for the call that refills them.
    pub held: crate::serve::playlists::Held,
    /// An account's plays, as Listening keeps them (base's `AccountPlays`, OWN-1 S5): what the playlists' table and rows show of
    /// them, handed over by the top (`hear_plays`). None: no plays shown.
    plays: std::sync::OnceLock<Arc<dyn cratarr_base::app::listening_base::AccountPlays>>,
    /// Cratarr's own library, as `main` hands it; none where a test hands none.
    own: Option<OpenLibrary>,
}

/// Whose favourites the crates heard anew (an account's id; none where Cratarr's own library is not open): known after not being
/// known, or changed. The live channel tells that account's pages the crates changed, so a list read while they were not known is
/// read again (0.19.9's crate page that stayed without its covers).
pub fn subscribe_favourites() -> tokio::sync::broadcast::Receiver<Option<String>> {
    favourites_channel().subscribe()
}

fn favourites_channel() -> &'static tokio::sync::broadcast::Sender<Option<String>> {
    static CHANNEL: std::sync::OnceLock<tokio::sync::broadcast::Sender<Option<String>>> = std::sync::OnceLock::new();
    CHANNEL.get_or_init(|| tokio::sync::broadcast::channel(16).0)
}

/// `account`'s switch as `user_data` keeps it, over `lib`'s folders (`PlaylistService::switch_of`). Blocking, where not kept yet.
fn switch_in(user_data: Option<&Arc<cratarr_store::userdata::UserData>>, lib: &Library, account: Option<&str>) -> (Vec<String>, HashSet<i64>) {
    let keys = match user_data.zip(account) {
        Some((userdata, account)) => userdata.hidden_libraries_kept(&AccountId::from_raw(account) /* I2: playlists next */).to_vec(),
        None => Vec::new(),
    };
    let off = lib.folders_off(&keys).into_iter().collect();
    (keys, off)
}

/// The keys of the playlists their owners share, as `userdata` keeps them (none without it).
fn shared_keys_of(userdata: Option<&Arc<cratarr_store::userdata::UserData>>) -> HashSet<String> {
    let Some(userdata) = userdata else { return HashSet::new() };
    userdata.shared_playlists().inspect_err(|e| tracing::warn!("the shared playlists not read: {e:#}")).unwrap_or_default()
}

/// Cratarr's own library's songs by their playlist lines, in every folder in use: Music's and the Incoming ones' (a
/// crate draws from both; an Incoming song's line climbs out of Music, `Catalogue::line_of`). Blocking.
pub fn songs_by_line(library: &cratarr_index::serve::library::Library, cat: &cratarr_store::catalogue::Catalogue) -> HashMap<String, cratarr_index::serve::library::RelSong> {
    let mut out = HashMap::new();
    for folder in cat.folders().ids() {
        for (rel, song) in library.songs_by_rel(folder).unwrap_or_default() {
            if let Some(line) = cat.line_of(folder, &rel) {
                out.insert(line, song);
            }
        }
    }
    // `songs` holds a track's row copy alone: a playlist line on another copy is the same song.
    for f in cat.crate_facts_for_request().iter().flat_map(|facts| facts.iter()).filter(|f| !f.lines.is_empty()) {
        if let Some(song) = out.get(&f.rel).cloned() {
            out.extend(f.lines.iter().map(|l| (l.clone(), song.clone())));
        }
    }
    out
}


/// The account whose playlists and crates the running request's are (decision 0051): another account's, or `None` for
/// the first administrator's (theirs are the ones from before accounts), as for Cratarr's own work.
pub fn asking_account(accounts: Option<&Arc<cratarr_accounts::serve::accounts::Accounts>>, acting: &cratarr_domain::serve::who::Acting) -> Option<AccountId> {
    let accounts = accounts?;
    let me = acting.account().cloned()?;
    (Some(me.as_str()) != accounts.users.owner().as_deref()).then_some(me)
}

/// What moved to the playlists' ids (decision 0101), added to the migration report's playlists part where anything did.
fn moved_told(db: &cratarr_store::userdata::UserData, field: &str, n: usize) {
    let fields = serde_json::Map::from_iter([(field.to_string(), serde_json::json!(n))]);
    if let Err(e) = db.file().write_blocking(|ud_tx| db.add_to_migration_part(ud_tx, "playlists", &fields)) {
        tracing::warn!("the migration report: {field} not kept: {e:#}");
    }
}

/// The name a crate's change is logged under for the account asking (`crate_teller`'s): its own, the first administrator's theirs.
pub fn crate_logger(accounts: &Arc<cratarr_accounts::serve::accounts::Accounts>, acting: &cratarr_domain::serve::who::Acting) -> AccountId {
    asking_account(Some(accounts), acting).or_else(|| accounts.users.owner().map(AccountId::from_raw)).unwrap_or_else(|| AccountId::from_raw("") /* I2: '' = the first administrator */)
}

/// The account a playlist owner's name stands for (`None`: the first administrator).
pub fn account_of(accounts: Option<&Arc<cratarr_accounts::serve::accounts::Accounts>>, owner: &str) -> Option<String> {
    let first = accounts.and_then(|accounts| accounts.users.owner());
    (Some(owner) != first.as_deref()).then(|| owner.to_string())
}

/// The name shown as the owner of an account's playlists.
fn owner_name(accounts: Option<&Arc<cratarr_accounts::serve::accounts::Accounts>>, account: Option<&str>) -> String {
    account.map(str::to_string).or_else(|| accounts.and_then(|accounts| accounts.users.owner())).unwrap_or_default()
}

/// A playlist as the asking account names it (decision 0051): its own by name, another's shared one as `owner/name`.
pub struct Reached {
    pub store: Arc<Store>,
    /// Its name among its owner's playlists.
    pub name: String,
    /// Whose it is (shown), whether it is shared, and whether it is the asking account's own to change.
    pub owner: String,
    pub shared: bool,
    pub mine: bool,
}

impl Reached {
    /// Its key in Cratarr's own records (`Store::key`).
    pub fn key(&self) -> String {
        self.store.key(&self.name).as_str().to_string()
    }
}

/// How long the favourites heard are answered before they are asked for again (in the background).
const FAVOURITES_KEEP: std::time::Duration = std::time::Duration::from_secs(60);

/// The media server's favourites as the crates last heard them, and the one asking for them now.
#[derive(Default)]
struct FavouritesKept {
    /// By whose favourites they are (`Kept::user`): one account's answer is no other's, and drops no other's.
    last: std::sync::Mutex<HashMap<Option<String>, Kept>>,
    asking: Arc<tokio::sync::Mutex<()>>,
    /// Where what was heard is kept between runs (`favourites.json` in the data folder), so the first Crates after a
    /// start answers at once instead of waiting for the server (a minute or more for thousands of favourites).
    file: Option<std::path::PathBuf>,
    /// The favourites' changes Cratarr made itself, as Crates logs them (base's `FavouriteChanges`, OWN-1 S5), handed over as Crates
    /// is made (`hear_favourite_changes`). None: none made.
    changes: std::sync::OnceLock<Arc<dyn cratarr_base::app::crates_base::FavouriteChanges>>,
}

/// `favourites.json`: the last answer, by server and whose favourites they are.
#[derive(Serialize, serde::Deserialize)]
struct KeptFile {
    source: String,
    #[serde(default)]
    user: Option<String>,
    lines: Vec<String>,
}

#[derive(Clone)]
struct Kept {
    at: std::time::Instant,
    source: String,
    /// Whose favourites (decision 0051): the account that asked.
    user: Option<String>,
    /// The last of Cratarr's own changes (`FavouriteChanges::made`) the answer holds.
    upto: u64,
    /// `None`: the server did not answer.
    lines: Option<Arc<HashSet<String>>>,
}

impl FavouritesKept {
    /// What the last run heard, if kept: due to be asked again at once (in the background).
    fn load(file: Option<std::path::PathBuf>) -> Self {
        let last = file.as_ref().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice::<KeptFile>(&b).ok()).map(|k| {
            let now = std::time::Instant::now();
            Kept { at: now.checked_sub(FAVOURITES_KEEP).unwrap_or(now), source: k.source, user: k.user, upto: 0, lines: Some(Arc::new(k.lines.into_iter().collect())) }
        });
        Self { last: std::sync::Mutex::new(last.map(|k| (k.user.clone(), k)).into_iter().collect()), asking: Arc::default(), file, changes: Default::default() }
    }

    /// Keep an answer for the next run. A failure costs only the wait after the next start.
    async fn save(&self, source: &str, user: Option<String>, lines: &Arc<HashSet<String>>) {
        let Some(file) = self.file.clone() else { return };
        let body = KeptFile { source: source.to_string(), user, lines: lines.iter().cloned().collect() };
        let written = cratarr_core::run::spawn_blocking(move || -> Result<()> {
            let tmp = file.with_extension("json.tmp");
            std::fs::write(&tmp, serde_json::to_vec(&body)?)?;
            std::fs::rename(&tmp, &file)?;
            Ok(())
        });
        if let Ok(Err(e)) = written.await {
            tracing::warn!("keeping the favourites for the next start: {e:#}");
        }
    }

    fn kept(&self, source: &str, acting: &cratarr_domain::serve::who::Acting) -> Option<Kept> {
        let user = acting.account().map(|u| u.as_str().to_string() /* I2: playlists next */);
        self.last.lock().unwrap_or_else(|e| e.into_inner()).get(&user).filter(|k| k.source == source).cloned()
    }

    /// Ask the server (the caller holds `asking`). When it does not answer, what was heard before is kept, for another
    /// minute before asking again.
    async fn ask(&self, c: Arc<cratarr_store::catalogue::Catalogue>, source: &str, from: &Arc<dyn cratarr_core::source::Source>, acting: &cratarr_domain::serve::who::Acting) -> Kept {
        let (upto, user) = (self.changes.get().map_or(0, |c| c.made()), acting.account().cloned());
        let lines = match Self::read_favourites(c, source, from, acting).await {
            Ok(lines) => Some(Arc::new(lines)),
            Err(e) => {
                tracing::warn!("favourites for the crates: {e:#}");
                None
            }
        };
        if let Some(l) = &lines {
            self.save(source, user.as_ref().map(ToString::to_string), l).await;
        }
        self.heard(source, user.as_ref().map(ToString::to_string), upto, lines)
    }

    /// What an ask heard (`lines`: none where the server did not answer) kept as the answer for `user`, and that account told where
    /// its favourites are known anew (`subscribe_favourites`).
    fn heard(&self, source: &str, user: Option<String>, upto: u64, lines: Option<Arc<HashSet<String>>>) -> Kept {
        let now = std::time::Instant::now();
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        let before = last.get(&user).filter(|k| k.source == source && k.lines.is_some()).cloned();
        let anew = lines.as_ref().is_some_and(|l| before.as_ref().and_then(|k| k.lines.as_ref()) != Some(l));
        let kept = match (lines, before) {
            (Some(lines), _) => {
                if let Some(changes) = self.changes.get() {
                    changes.held(user.as_deref().map(AccountId::from_raw) /* I2: playlists next */.as_ref(), source, upto);
                }
                Kept { at: now, source: source.to_string(), user: user.clone(), upto, lines: Some(lines) }
            }
            (None, Some(before)) => Kept { at: now, ..before },
            (None, None) => Kept { at: now, source: source.to_string(), user: user.clone(), upto, lines: None },
        };
        last.insert(user.clone(), kept.clone());
        if anew {
            // None listening is no failure: no page is open.
            favourites_channel().send(user).ok();
        }
        kept
    }

    /// `ask`'s read: the source's favourite tracks, then their lines in the catalogue off the async workers; either failure one
    /// error, so `ask` says it in one warning (each warn! scores the branches it expands to, 0114).
    async fn read_favourites(c: Arc<cratarr_store::catalogue::Catalogue>, source: &str, from: &Arc<dyn cratarr_core::source::Source>, acting: &cratarr_domain::serve::who::Acting) -> Result<HashSet<String>> {
        let ids = from.favorite_tracks(acting).await?;
        let s = source.to_string();
        cratarr_core::run::spawn_blocking(move || c.lines_of(&s, &ids)).await?
    }

    /// The kept lines with the changes their account made through Cratarr since applied.
    async fn with_changes(&self, kept: Kept, c: Arc<cratarr_store::catalogue::Catalogue>) -> Option<HashSet<String>> {
        let lines = kept.lines?;
        let changes = self.changes.get().map(|log| log.since(kept.user.as_deref().map(AccountId::from_raw) /* I2: playlists next */.as_ref(), &kept.source, kept.upto)).unwrap_or_default();
        if changes.is_empty() {
            return Some((*lines).clone());
        }
        let s = kept.source;
        let lines = cratarr_core::run::spawn_blocking(move || {
            let mut lines = (*lines).clone();
            for (track, on) in changes {
                let of = c.lines_of(&s, std::slice::from_ref(&track))?;
                if on {
                    lines.extend(of);
                } else {
                    lines.retain(|l| !of.contains(l));
                }
            }
            anyhow::Ok(lines)
        });
        lines.await.ok()?.ok()
    }
}

/// Track rows with their record's type (GOTO.S1) and its year as the record's page shows it (S6, P4: `album_years`, where the
/// library has the record), one read for them all (GOTO.S6). Blocking.
pub fn with_types(library: &cratarr_index::serve::library::Library, catalogue: &cratarr_store::catalogue::Catalogue, rows: &mut [PlaylistRow]) {
    let mut ids: Vec<String> = rows.iter().filter_map(|r| r.album_id.clone()).collect();
    ids.sort();
    ids.dedup();
    let types = cratarr_discography::facts::record_types(library, catalogue, &ids);
    let years = library.album_years_of(&ids).unwrap_or_default();
    // NAMES.23: each track's artists by their id, as the served library credits them.
    let songs: Vec<String> = rows.iter().filter_map(|r| r.id.clone()).collect();
    let credited: std::collections::HashMap<String, Vec<crate::row::TrackArtist>> = library
        .songs_by_id(&songs)
        .unwrap_or_default()
        .into_iter()
        .map(|s| (s.id.clone(), s.artists.iter().map(|a| crate::row::TrackArtist { id: a.id.clone(), name: a.name.clone() }).collect()))
        .collect();
    for r in rows {
        if let Some((kind, secondary)) = r.album_id.as_ref().and_then(|a| types.get(a)) {
            (r.album_type, r.album_secondary) = (kind.clone(), secondary.clone());
        }
        if let Some(year) = r.album_id.as_ref().and_then(|a| years.get(a)).and_then(|y| y.shown) {
            r.year = i32::try_from(year).ok();
        }
        // OBJ5: one picture field, the record's by the one resolver.
        if let Some(album) = r.album_id.as_deref().filter(|a| a.starts_with(cratarr_rules::ids::ALBUM)) {
            r.picture = Some(cratarr_rules::ids::record_picture(album, None));
        }
        if let Some(artists) = r.id.as_ref().and_then(|id| credited.get(id)).filter(|a| !a.is_empty()) {
            r.artists = artists.clone();
        }
    }
}

impl PlaylistService {
    pub fn new(lib: Arc<Library>, sync: Arc<crate::app::sync::SyncService>, journal: Arc<Journal>, own: Option<OpenLibrary>) -> Self {
        let favourites = Arc::new(FavouritesKept::load(lib.data_dir().map(|d| std::path::PathBuf::from(d).join("favourites.json"))));
        let s = Self { lib, sync, journal, favourites, stats: StatsKept::default(), held: Default::default(), plays: Default::default(), own };
        s.moved_to_ids();
        s
    }

    /// Cratarr's own library whole, where it is open.
    pub fn open_library(&self) -> Option<&OpenLibrary> {
        self.own.as_ref()
    }

    /// Who may sign in, where Cratarr's own library is open.
    fn who(&self) -> Option<&Arc<cratarr_accounts::serve::accounts::Accounts>> {
        self.own.as_ref().map(|own| &own.stores.accounts)
    }

    /// Cratarr's own library as it was last built, as the services built on this one (Play On, Playing, Insights, the crates) read it.
    pub fn library(&self) -> Option<Arc<cratarr_index::serve::library::Library>> {
        self.own.as_ref().map(|own| own.stores.library.clone())
    }
    /// The catalogue, as the services built on this one (Play On, Playing, Insights, the crates) read it.
    pub fn catalogue(&self) -> Option<Arc<cratarr_store::catalogue::Catalogue>> {
        self.own.as_ref().map(|own| own.stores.catalogue.clone())
    }
    /// The user data, as the services built on this one (Play On, Playing, Insights, the crates) read it.
    pub fn userdata(&self) -> Option<Arc<cratarr_store::userdata::UserData>> {
        self.own.as_ref().map(|own| own.stores.userdata.clone())
    }
    /// Who may sign in and who is who, as the services built on this one (Play On, Playing, Insights, the crates) read it.
    pub fn accounts(&self) -> Option<Arc<cratarr_accounts::serve::accounts::Accounts>> {
        self.own.as_ref().map(|own| own.stores.accounts.clone())
    }
    /// The outside services, as the services built on this one (Play On, Playing, Insights, the crates) read it.
    pub fn outside(&self) -> Option<Arc<cratarr_outside::app::outside::Outside>> {
        self.own.as_ref().map(|own| own.outside.clone())
    }

    /// The servers in use, the folders behind their libraries, the catalogue, as the crates read them.
    pub fn lib(&self) -> &Arc<Library> {
        &self.lib
    }

    /// The playlists' stores, as the services built on this one read them (the owner's decision A).
    pub fn stores(&self) -> &Arc<crate::playlists::Stores> {
        self.sync.stores()
    }

    /// The playlists' copies on other servers (decision 0012), as the crates' tests read them.
    pub fn sync(&self) -> &Arc<crate::app::sync::SyncService> {
        &self.sync
    }

    /// The favourites' changes Crates logs, as Crates hands them over once it is made (`CrateService::new`, OWN-1 S5).
    pub fn hear_favourite_changes(&self, changes: Arc<dyn cratarr_base::app::crates_base::FavouriteChanges>) {
        let _ = self.favourites.changes.set(changes);
    }

    /// An account's plays as Listening keeps them, as the top hands them over (`App::new`, OWN-1 S5).
    pub fn hear_plays(&self, plays: Arc<dyn cratarr_base::app::listening_base::AccountPlays>) {
        let _ = self.plays.set(plays);
    }

    /// The journal, as the crates' changes follow a take.
    pub fn journal(&self) -> &Arc<Journal> {
        &self.journal
    }

    /// The account whose playlists and crates the running request's are (`asking_account`).
    pub fn asking_account(&self, acting: &cratarr_domain::serve::who::Acting) -> Option<String> {
        asking_account(self.who(), acting).map(|a| a.to_string())
    }

    /// Every playlist's facts for the Playlists page's table (decision 0042), by id. Worked out again only when a
    /// playlist's file, the library's build or the owner's plays changed since.
    pub async fn playlist_stats(&self, acting: &cratarr_domain::serve::who::Acting) -> Result<std::collections::BTreeMap<String, PlaylistStats>, ToggleError> {
        let lists = self.visible_lines(acting).await?;
        let Some(library) = self.library() else { return Ok(Default::default()) };
        let stamps: String = lists.iter().map(|(id, changed, lines)| format!("{id}:{changed}:{};", lines.len())).collect();
        let (library2, plays_of) = (library.clone(), self.plays.get().cloned());
        // Read here: the blocking task does not carry the request's account.
        let me = acting.account().cloned();
        let of = plays_of.clone();
        let key_and_owner = cratarr_core::run::spawn_blocking(move || {
            let plays = me.as_ref().zip(of.as_ref()).and_then(|(me, of)| of.plays_print(me).ok());
            (format!("{stamps}|{}|{plays:?}", library2.built_at()), me)
        })
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))?;
        let (key, me) = key_and_owner;
        if let Some((k, kept)) = self.stats.lock().unwrap_or_else(|p| p.into_inner()).as_ref()
            && *k == key
        {
            return Ok(kept.clone());
        }
        let cat = self.lib.catalogue();
        let worked = cratarr_core::run::spawn_blocking(move || {
            let songs = songs_by_line(&library, &cat);
            let plays = me.zip(plays_of).and_then(|(me, of)| of.song_plays(&me).ok());
            lists.into_iter().map(|(id, changed, lines)| (id, playlist_stats(&lines, &songs, plays.as_ref(), changed))).collect::<std::collections::BTreeMap<_, _>>()
        })
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))?;
        let answer = worked.clone();
        *self.stats.lock().unwrap_or_else(|p| p.into_inner()) = Some((key, worked));
        Ok(answer)
    }

    /// Keep a change in the journal; its undo token (decision 0026). A journal that cannot be written costs only the
    /// undo: the change itself is done.
    pub fn keep(&self, change: Change, acting: &cratarr_domain::serve::who::Acting) -> Option<String> {
        match self.journal.write_blocking(|tx| self.journal.record_change(tx, cratarr_core::app::library::epoch_now(), &change, asking_account(self.who(), acting).as_ref().map(AccountId::as_str).map(AccountId::from_raw).as_ref() /* I2: playlists next */)) {
            Ok(id) => Some(format!("c{id}")),
            Err(e) => {
                tracing::warn!("journal: cannot keep a change for its undo: {e:#}");
                None
            }
        }
    }

    /// Keep the playlists' files that changed (`None` when none did), each by its id (PK7): its Undo follows it through a rename.
    fn keep_texts(&self, store: &Store, edits: Vec<Edited>, acting: &cratarr_domain::serve::who::Acting) -> Option<String> {
        let changes: Vec<TextChange> = edits
            .into_iter()
            .filter(|e| e.before != e.after)
            .map(|e| TextChange { left: fingerprint(&e.after), playlist: store.key(&e.id).as_str().to_string(), before: e.before })
            .collect();
        (!changes.is_empty()).then(|| self.keep(Change::Texts { changes }, acting)).flatten()
    }

    /// The name of `account`'s own playlist `id` there now (PK7: a change names its playlist by its id); `None` where it is not there.
    fn named_now(&self, store: &Store, id: &PlaylistId) -> Result<Option<String>, ToggleError> {
        let owner = store.account().map_or("", AccountId::as_str) /* I2: '' = the first administrator */;
        Ok(self.lib.playlists_db().playlist_by_id(id)?.filter(|p| p.owner.as_str() == owner).map(|p| p.name))
    }

    /// The playlists' part of the one Undo, which the top runs (`App::undo_change`, OWN-1): a playlist's change put back
    /// (`Change::Texts`, `Created`, `Deleted`, `Renamed`, `Spoken`), after checking that everything it left is still there. Returns
    /// the change that undoes this undo.
    pub async fn reverse_playlists(&self, change: Change, account: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<Change, ToggleError> {
        let changed = || ToggleError::Refused(cratarr_domain::change::said::CHANGED_SINCE.into());
        let store = self.sync.stores().store_for(account)?;
        match change {
            // Each playlist by its id, by its name now (PK7): what was renamed since is still the one the change was made on.
            Change::Texts { changes } => self.reverse_texts(store, changes).await,
            Change::Created { playlists } => self.reverse_created(store, playlists).await,
            // Brought back by its id, never another of its name; shared with users again where it was and its owner still may share
            // (PK7 (b), (f): `decide(SharedWithUsers on)`), else unshared.
            Change::Deleted { playlists, shared } => self.reverse_deleted(store, playlists, shared, acting).await,
            Change::Renamed { from, to, playlist } => {
                let id = playlist.ok_or_else(|| ToggleError::Refused(cratarr_domain::change::said::NO_LONGER.into()))?;
                if self.named_now(&store, &kept_id(&id)?)?.as_deref() != Some(to.as_str()) || store.text(&from).await.is_some() {
                    return Err(changed());
                }
                self.rename_unkept(&store, &to, &from).await?;
                Ok(Change::Renamed { from: to, to: from, playlist: Some(id) })
            }
            Change::Spoken { playlist, before, after } => {
                let there = self.named_now(&store, &kept_id(&playlist)?)?.is_some();
                if self.sync.spoken().remove(&playlist).unwrap_or_default() != after || !there {
                    return Err(changed());
                }
                self.sync.set_spoken(&playlist, &before)?;
                Ok(Change::Spoken { playlist, before: after, after: before })
            }
            // Not a playlist's: nothing of the playlists' to put back.
            _ => Err(changed()),
        }
    }

    /// `reverse_playlists`' for `Change::Texts`: each playlist by its id, by its name now (PK7), all checked before any is put
    /// back. The change that undoes this undo.
    async fn reverse_texts(&self, store: Arc<Store>, changes: Vec<TextChange>) -> Result<Change, ToggleError> {
        let changed = || ToggleError::Refused(cratarr_domain::change::said::CHANGED_SINCE.into());
        let left = |text: Option<String>| text.map(|t| fingerprint(&t));
        let mut named = Vec::new();
        for c in &changes {
            let name = self.named_now(&store, &kept_id(&c.playlist)?)?.ok_or_else(changed)?;
            if left(store.text(&name).await) != Some(c.left) {
                return Err(changed());
            }
            named.push(name);
        }
        let mut redo = Vec::new();
        for (c, name) in changes.into_iter().zip(named) {
            match store.put_back_if(&name, c.left, &c.before).await? {
                Some(e) => redo.push((name, TextChange { left: fingerprint(&e.after), playlist: c.playlist, before: e.before })),
                None => tracing::warn!("undo: {name} changed while it was being put back"),
            }
        }
        self.tell_sources(&store, redo.iter().map(|(name, _)| (name.clone(), PlaylistChange::Edited)).collect());
        Ok(Change::Texts { changes: redo.into_iter().map(|(_, c)| c).collect() })
    }

    /// `reverse_playlists`' for `Change::Created`: each playlist made deleted while it is as it was made (PK7), unshared where
    /// it was shared. The change that undoes this undo.
    async fn reverse_created(&self, store: Arc<Store>, playlists: Vec<(String, u64)>) -> Result<Change, ToggleError> {
        let changed = || ToggleError::Refused(cratarr_domain::change::said::CHANGED_SINCE.into());
        let left = |text: Option<String>| text.map(|t| fingerprint(&t));
        let mut named = Vec::new();
        for (id, l) in &playlists {
            let name = self.named_now(&store, &kept_id(id)?)?.ok_or_else(changed)?;
            if left(store.text(&name).await) != Some(*l) {
                return Err(changed());
            }
            named.push(name);
        }
        let (mut gone, mut shared) = (Vec::new(), Vec::new());
        for ((id, l), name) in playlists.into_iter().zip(named) {
            let key = PlaylistKey::Id(kept_id(&id)?);
            let was_shared = match self.open_library().map(|own| &own.stores.userdata) {
                Some(userdata) => userdata.blocking({ let key = key.clone(); move |ud| ud.is_playlist_shared(&key) }).await.unwrap_or(false),
                None => false,
            };
            if store.delete_if(&name, l).await? {
                self.tell_sources(&store, vec![(name.clone(), PlaylistChange::Deleted)]);
                if was_shared {
                    self.unshare_gone(&key);
                    shared.push(id.clone());
                }
                gone.push(id);
            }
        }
        Ok(Change::Deleted { playlists: gone, shared })
    }

    /// `reverse_playlists`' for `Change::Deleted`: each brought back by its id (PK7 (b), (f)), shared again where it was and its
    /// owner still may share. The change that undoes this undo.
    async fn reverse_deleted(&self, store: Arc<Store>, playlists: Vec<String>, shared: Vec<String>, acting: &cratarr_domain::serve::who::Acting) -> Result<Change, ToggleError> {
        let changed = || ToggleError::Refused(cratarr_domain::change::said::CHANGED_SINCE.into());
        for id in &playlists {
            if self.named_now(&store, &kept_id(id)?)?.is_some() {
                return Err(changed());
            }
        }
        let mut back = Vec::new();
        for id in playlists {
            let (name, text) = store.restore_deleted_id(&kept_id(&id)?).await.map_err(|e| match e {
                cratarr_core::playlists::StoreError::Exists | cratarr_core::playlists::StoreError::NothingToUndo => changed(),
                e => e.into(),
            })?;
            if store.account().is_none() {
                self.sync.restore_links(&name).await?;
            }
            if shared.contains(&id) && self.may(PlaylistAction::SharedWithUsers { on: true }, &PlaylistFacts { mine: true, shared: false, gone: false }, acting).is_ok()
                && let Some(userdata) = self.open_library().map(|own| &own.stores.userdata)
            {
                userdata.blocking({ let key = PlaylistKey::Id(kept_id(&id)?); move |ud| ud.file().write_blocking(|ud_tx| ud.set_playlist_shared(ud_tx, &key, true)) }).await?;
            }
            back.push((id, fingerprint(&text)));
        }
        Ok(Change::Created { playlists: back })
    }

    /// Every playlist, marked where it holds `entry` (the playing track's line), with its links.
    /// The asking account's own, and the ones others share (decision 0051), each by its id (decision 0101).
    pub async fn view(&self, entry: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<PlaylistView>> {
        let Ok(own) = self.sync.stores().store_for(asking_account(self.who(), acting).as_ref().map(AccountId::as_str)) else { return Ok(Vec::new()) };
        // What is shared, the links and the spoken names: the stores' reads, off the async workers (SCENARIOS-S3 (d)).
        let (userdata, sync) = (self.userdata(), self.sync.clone());
        let (shared, mut links, mut spoken) = cratarr_core::run::spawn_blocking(move || {
            cratarr_core::run::noted("playlists view reads");
            (shared_keys_of(userdata.as_ref()), sync.links(), sync.spoken())
        })
        .await?;
        let mut list = own.view(entry).await?;
        let mine = AccountId::from_raw(owner_name(self.who(), own.account().map(AccountId::as_str))) /* I2: playlists next */;
        for p in &mut list {
            // Kept in step with other servers (by its name there): the first administrator's only.
            if own.account().is_none() {
                p.links = links.remove(&p.name).unwrap_or_default();
            }
            p.spoken = spoken.remove(&p.id).unwrap_or_default();
            (p.owner, p.shared, p.mine) = (mine.clone(), shared.contains(&p.id), true);
        }
        for store in self.others(&own) {
            let owner = AccountId::from_raw(owner_name(self.who(), store.account().map(AccountId::as_str))) /* I2: playlists next */;
            for mut p in store.view(entry).await? {
                if shared.contains(&p.id) {
                    (p.owner, p.shared, p.mine) = (owner.clone(), true, false);
                    list.push(p);
                }
            }
        }
        // Each one's count of the lines that show under the asking account's switch (LC11): what its Play then gives.
        // Its read of the account's switch, when not kept yet, off the async workers (SCENARIOS-S3 (e)); the account is the request's,
        // known here.
        let (userdata, lib, asking) = (self.userdata(), self.lib.clone(), acting.account().cloned());
        let (_, off) = cratarr_core::run::spawn_blocking(move || {
            cratarr_core::run::noted("playlists asking switch");
            switch_in(userdata.as_ref(), &lib, asking.as_ref().map(AccountId::as_str))
        })
        .await?;
        if !off.is_empty() {
            let mut held = own.lines_and_tracks().await?;
            for store in self.others(&own) {
                held.extend(store.lines_and_tracks().await?.into_iter().filter(|(id, _)| shared.contains(id)));
            }
            let cat = self.lib.catalogue();
            let hidden: HashMap<String, usize> = cratarr_core::run::spawn_blocking(move || {
                held.into_iter().map(|(id, (lines, tracks))| (id, crate::playlists::hidden_there(&cat, &lines, &tracks, &off))).collect()
            })
            .await?;
            for p in &mut list {
                p.count = p.count.saturating_sub(hidden.get(&p.id).copied().unwrap_or(0));
            }
        }
        list.sort_by_key(|p| p.name.to_lowercase());
        Ok(list)
    }

    /// The other accounts' playlists, beside `own`.
    fn others(&self, own: &Store) -> Vec<Arc<Store>> {
        self.sync.stores().all_stores().into_iter().filter(|s| s.account() != own.account()).collect()
    }

    /// The keys of the playlists their owners share.
    pub fn shared_keys(&self) -> HashSet<String> {
        shared_keys_of(self.open_library().map(|own| &own.stores.userdata))
    }

    /// `id` to read, as the asking account may (decision 0051): a playlist's id (decision 0101), its own or another's
    /// shared one (one not shared is as if there were none); else a name: its own playlist by name, another's as
    /// `owner/name` (by-name asks: Play On's, a Subsonic id from before 0.16).
    pub fn reach(&self, id: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<Reached, ToggleError> {
        let me = asking_account(self.who(), acting);
        let (account, name) = match PlaylistRef::parse(id) {
            PlaylistRef::Id(id) => match self.lib.playlists_db().playlist_by_id(&id)? {
                Some(p) => ((!p.owner.as_str().is_empty() /* I2: '' = the first administrator */).then_some(p.owner), p.name),
                // An id no playlist has now (deleted since a sheet read it, SCENARIOS-DC1b TK11): its gone state, never a playlist of
                // one's own named by the id.
                None => return Err(ToggleError::NotFound(cratarr_domain::can::subjects::said::PLAYLIST_GONE.into())),
            },
            PlaylistRef::Named { owner: Some(owner), name } => (account_of(self.who(), &owner).map(AccountId::from_raw) /* I2: playlists next */, name),
            PlaylistRef::Named { owner: None, name } => (me.clone(), name),
        };
        let store = self.sync.stores().store_for(account.as_ref().map(AccountId::as_str))?;
        let shared = self.shared_keys().contains(store.key(&name).as_str());
        let mine = account == me;
        if !mine && !shared {
            return Err(ToggleError::UnknownPlaylist);
        }
        Ok(Reached { owner: owner_name(self.who(), store.account().map(AccountId::as_str)), store, name, shared, mine })
    }

    /// `id` to change by `a`: as `decide()` has it (RI1, RI2): the asking account's own only (another's shared one is played and
    /// copied), with "Change playlists" (or "Share playlists" to share it).
    fn own(&self, id: &str, a: PlaylistAction, acting: &cratarr_domain::serve::who::Acting) -> Result<(Arc<Store>, String), ToggleError> {
        let r = self.reach(id, acting)?;
        self.may(a, &PlaylistFacts { mine: r.mine, shared: r.shared, gone: false }, acting)?;
        Ok((r.store, r.name))
    }

    /// Who asks (`requests_base::viewer`); with no library of Cratarr's own (a test's service), the one administrator.
    fn viewer(&self, acting: &cratarr_domain::serve::who::Acting) -> Viewer {
        match self.who() {
            Some(accounts) => cratarr_base::app::requests_base::viewer(accounts, acting),
            None => Viewer::new("", true, None, May { request: true, offline: true, playlists: true, share: true }, None),
        }
    }

    /// `decide()` for `a` on a playlist of these facts, by the viewer asking (RI1): a right refused is a 403, a state a 409, a
    /// playlist not theirs to see not there; each refusal said in its words and logged (SCENARIOS-LOG), before anything is read or
    /// written.
    pub fn may(&self, a: PlaylistAction, facts: &PlaylistFacts, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        let v = self.viewer(acting);
        let why = match decide_playlist(&v, a, facts) {
            Decision::Allow | Decision::AskFirst(_) => return Ok(()),
            Decision::Deny(why) => why,
        };
        tracing::info!(target: "rights", account = %v.account, action = ?a, words = why.words(), "a playlist's action refused");
        Err(match why {
            Why::Right(words) => ToggleError::Forbidden(words.into()),
            Why::State(words) => ToggleError::Refused(words.into()),
            Why::Hidden => ToggleError::UnknownPlaylist,
        })
    }

    /// `decide()` for changing `id`'s lines (Edit), before anything else is read: the playing track's tick asks it before it reads
    /// what plays (RI2).
    pub fn may_change(&self, id: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        self.own(id, PlaylistAction::Edit, acting).map(|_| ())
    }

    /// `decide()` for "Change playlists" alone (Make: New playlist, from the queue, Save as playlist; a batch of changes), before
    /// anything is read: refused, nothing of a batch is written (RI2's Never).
    pub fn may_change_playlists(&self, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        self.may(PlaylistAction::Make, &PlaylistFacts { mine: true, ..PlaylistFacts::default() }, acting)
    }

    /// The asking account's playlists and the ones others share, with their lines and when each last changed, by id.
    pub async fn visible_lines(&self, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<(String, i64, Vec<String>)>, ToggleError> {
        let Ok(own) = self.sync.stores().store_for(asking_account(self.who(), acting).as_ref().map(AccountId::as_str)) else { return Ok(Vec::new()) };
        let mut out = own.lines_of_all().await?;
        let shared = self.shared_keys();
        for store in self.others(&own) {
            out.extend(store.lines_of_all().await?.into_iter().filter(|(id, _, _)| shared.contains(id)));
        }
        Ok(out)
    }

    /// The asking account's playlists' folder as the change log keeps it (decision 0087): its name, '' the first
    /// administrator's.
    pub fn own_folder(&self, acting: &cratarr_domain::serve::who::Acting) -> String {
        asking_account(self.who(), acting).map(|a| a.to_string()).unwrap_or_default() /* I2: '' = no account */
    }

    /// An account's tracks excluded everywhere changed under it: logged, as a change of its own is.
    pub fn excluded_tracks_moved(&self, account: Option<&str>) {
        let Some(OpenLibrary { stores: OwnStores { userdata, accounts, .. }, .. }) = self.open_library() else { return };
        if let Some(account) = account.map(str::to_string).or_else(|| accounts.users.owner())
            && let Err(e) = userdata.file().write_blocking(|ud_tx| userdata.excluded_changed(ud_tx, &AccountId::from_raw(account.clone()) /* I2: playlists next */, "tracks"))
        {
            tracing::warn!("the tracks excluded: their change not logged: {e:#}");
        }
    }

    /// The asking account's tracks excluded everywhere changed: logged (decision 0087).
    pub fn excluded_tracks_changed(&self, acting: &cratarr_domain::serve::who::Acting) {
        if let Some(userdata) = self.open_library().map(|own| &own.stores.userdata)
            && let Some(me) = acting.account().cloned()
            && let Err(e) = userdata.file().write_blocking(|ud_tx| userdata.excluded_changed(ud_tx, &me, "tracks"))
        {
            tracing::warn!("the tracks excluded: their change not logged: {e:#}");
        }
    }

    /// Shares one's own playlist with everyone, or stops (decision 0051): they see it, play it and copy it.
    pub fn set_shared(&self, id: &str, on: bool, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        // As `decide()` has it (decision 0051, RI1): "Share playlists" to share it; stopping is always one's own to do.
        let (store, name) = self.own(id, PlaylistAction::SharedWithUsers { on }, acting)?;
        if !store.has(&name) {
            return Err(ToggleError::UnknownPlaylist);
        }
        let OpenLibrary { stores: OwnStores { userdata, accounts, .. }, .. } = self.open_library().ok_or_else(|| ToggleError::Refused("Cratarr's own library is not open.".into()))?;
        let key = store.key(&name);
        // No longer shared: the others are told it is gone (decision 0087).
        if userdata.file().write_blocking(|ud_tx| userdata.set_playlist_shared(ud_tx, &key, on))? && !on {
            crate::app::playlists_serve::playlist_gone_for_others(userdata, &accounts.users, &key);
        }
        Ok(())
    }

    /// `name`, or the first free one after it ("Evening 2") among the asking account's own playlists.
    pub async fn free_own_name(&self, name: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<String, ToggleError> {
        let own = self.sync.stores().store_for(asking_account(self.who(), acting).as_ref().map(AccountId::as_str))?;
        let taken: HashSet<String> = own.view(None).await?.into_iter().map(|p| p.name.to_lowercase()).collect();
        Ok(crate::playlists::free_name(name, |n| taken.contains(&n.to_lowercase())))
    }

    /// A copy of a playlist (another's shared one, or one's own) among one's own, under a free name. Returns its id, its own name
    /// (SCENARIOS-DC1b PK3: what the toast says) and the undo token.
    pub async fn copy(&self, id: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<(String, String, Option<String>), ToggleError> {
        let from = self.reach(id, acting)?;
        // A playlist not there is answered as not there (RI1's "hidden": a 404), never decided as one of one's own.
        if !from.store.has(&from.name) {
            return Err(ToggleError::UnknownPlaylist);
        }
        self.may(PlaylistAction::CopyToMine, &PlaylistFacts { mine: from.mine, shared: from.shared, gone: false }, acting)?;
        let entries = from.store.entries(&from.name).await?;
        let own = self.sync.stores().store_for(asking_account(self.who(), acting).as_ref().map(AccountId::as_str))?;
        let taken: HashSet<String> = own.view(None).await?.into_iter().map(|p| p.name.to_lowercase()).collect();
        let name = crate::playlists::free_name(&from.name, |n| taken.contains(&n.to_lowercase()));
        let undo = self.create_with(&name, &entries, acting).await?;
        Ok((own.key(&name).as_str().to_string(), name, undo))
    }

    /// The names of the asking account's own playlists.
    pub async fn own_names(&self, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<String>, ToggleError> {
        Ok(self.own_store(acting)?.view(None).await?.into_iter().map(|p| p.name).collect())
    }

    /// The id of the asking account's own playlist of that name (decision 0101): what a made, copied or renamed playlist
    /// is answered by.
    pub fn id_of_name(&self, name: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<String, ToggleError> {
        Ok(self.own_store(acting)?.key(name).as_str().to_string())
    }

    /// The id a key 0.15 knew a playlist by leads to (its name, `owner/name` another's, a name it had before a
    /// rename): what a page or a Subsonic client kept of it.
    pub fn moved(&self, old: &str) -> Option<String> {
        self.lib.playlists_db().moved_playlist(old).ok().flatten()
    }

    /// What 0.15 kept by a playlist's key moves to its id (decision 0101), at the start, until none is left (one whose
    /// playlist is not brought in yet waits for it): its spoken names here; its suggestions' crate is Crates', told by the top
    /// (`tell_playlists_moved`).
    fn moved_to_ids(&self) {
        let db = self.lib.playlists_db().clone();
        let mut spoken = 0;
        for (old, names) in self.sync.spoken() {
            if PlaylistId::of_served(&old).is_some() {
                continue;
            }
            let Some(id) = self.moved(&old) else { continue };
            match self.sync.set_spoken(&id, &names).and_then(|_| self.sync.set_spoken(&old, &[])) {
                Ok(()) => spoken += 1,
                Err(e) => tracing::warn!("the spoken names of {old} not moved to its id: {e:#}"),
            }
        }
        if spoken > 0 {
            moved_told(&db, "spoken_names_moved", spoken);
        }
    }

    /// The playlists 0.15 knew by their key, each by its id now (decision 0101), told to what follows them in another owner's data,
    /// once at the start as the top wires it: Crates' suggestions' crates (core's `PlaylistsMoved`, OWN-1 S4). How many followed,
    /// added to the migration report's playlists part.
    pub fn tell_playlists_moved(&self, to: Arc<dyn cratarr_core::serve::notices::PlaylistsMoved>) {
        let db = self.lib.playlists_db().clone();
        let mut moved = Vec::new();
        for (old, id) in db.playlists_moved().unwrap_or_default() {
            // The crate was named by the playlist as its owner knew it: its name.
            let Some(owner) = db.playlist_owner(&PlaylistKey::Id(PlaylistId::from_raw(id.clone()))).ok().flatten() else { continue };
            let name = old.split_once('/').map_or(old.as_str(), |(_, n)| n).to_string();
            moved.push(((!owner.as_str().is_empty()).then(|| owner.as_str().to_string()), name, id));
        }
        if moved.is_empty() {
            return;
        }
        cratarr_core::run::spawn(async move {
            let suggestions = to.playlists_moved(&moved).await;
            if suggestions > 0 {
                moved_told(&db, "suggestion_crates_moved", suggestions);
            }
        });
    }

    /// The playlist meant by what was said (decision 0015), by its name or one it is spoken as; none when nothing fits.
    /// Its tracks are chosen as for any play (app::play::by_name).
    pub async fn spoken(&self, said: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<Option<Found>, ToggleError> {
        let list = self.view(None, acting).await?;
        let named: Vec<crate::voice::Named> = list.iter().map(|p| crate::voice::Named { name: &p.name, spoken: &p.spoken }).collect();
        // By its name, and back to its id: one's own first, before another's of that name.
        let found = crate::voice::find(crate::voice::spoken_name(said), &named);
        Ok(found.and_then(|n| list.iter().find(|p| p.name == n)).map(|p| Found {
            id: p.id.clone(),
            name: p.name.clone(),
            spoken: p.spoken.first().cloned().unwrap_or_else(|| p.name.clone()),
        }))
    }

    /// Set the other names a playlist is spoken as. Blank ones are dropped. Returns the undo token (none when nothing
    /// changed).
    pub async fn set_spoken(&self, id: &str, names: &[String], acting: &cratarr_domain::serve::who::Acting) -> Result<Option<String>, ToggleError> {
        let (store, name) = self.own(id, PlaylistAction::SpokenAs, acting)?;
        if store.entries(&name).await.is_err() {
            return Err(ToggleError::UnknownPlaylist);
        }
        let names: Vec<String> = names.iter().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
        let key = store.key(&name).as_str().to_string();
        let before = self.sync.spoken().remove(&key).unwrap_or_default();
        self.sync.set_spoken(&key, &names)?;
        Ok((before != names).then(|| self.keep(Change::Spoken { playlist: key, before, after: names }, acting)).flatten())
    }

    /// What a playlist can be linked to.
    pub async fn targets(&self) -> Vec<crate::app::sync::TargetChoice> {
        self.sync.choices().await
    }

    /// Link a playlist to a target (decision 0014), or change how it is kept.
    pub async fn link(&self, id: &str, target: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        let kind = Kind::from_key(target).ok_or_else(|| ToggleError::Refused("not a target".into()))?;
        // By its id (SCENARIOS-DC1b PK8): the links keep an administrator's playlist by its name, which a rename carries.
        let (_, name) = self.own(id, PlaylistAction::SyncLinks, acting)?;
        self.sync.link(&name, kind).await
    }

    /// Take a link off: its copy on the target is deleted.
    pub async fn unlink(&self, id: &str, target: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        let kind = Kind::from_key(target).ok_or_else(|| ToggleError::Refused("not a target".into()))?;
        let (_, name) = self.own(id, PlaylistAction::SyncLinks, acting)?;
        self.sync.unlink(&name, &kind).await
    }

    /// Make `entry`'s track a member of the playlist or not (`Some`), or flip it (`None`, older pages), by track (TK4). Only a
    /// real change is passed on, and answers its Undo (TK5, T-DC1b-1): the playlist's lines as they were, journaled as every edit.
    pub async fn set_entry(&self, playlist_id: &str, entry: &str, member: Option<bool>, acting: &cratarr_domain::serve::who::Acting) -> Result<Option<String>, ToggleError> {
        let (store, name) = self.own(playlist_id, PlaylistAction::Edit, acting)?;
        let member = match member {
            Some(m) => m,
            None => !store.holds(&name, entry).await?,
        };
        let Some(edit) = store.set_member(&name, entry, member).await? else { return Ok(None) };
        self.tell_sources(&store, vec![(name, PlaylistChange::Edited)]);
        Ok(self.keep_texts(&store, vec![edit], acting))
    }

    /// A playlist's tracks for the local player (decision 0022): the server they are known on, their ids in file order,
    /// and how many lines it does not know.
    pub async fn track_ids(&self, id: &str, want: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<(String, Vec<String>, usize), ToggleError> {
        let (active, _, ids, unknown) = self.server_ids(id, want, acting).await?;
        Ok((active.cfg.id.clone(), ids, unknown))
    }

    /// A playlist's rows for the playlist view (decision 0023), in file order: each entry with what the catalogue knows
    /// of its file (the tags, the length, the server's id when matched) and whether the file is there. One read of the
    /// catalogue, no request to the server. Returns the server the ids are for. Under the asking account's switch (LC11): the
    /// rows of the lines that show, and the switch they were drawn with (an edit names it, and applies as its editor showed the
    /// lines).
    pub async fn rows(&self, id: &str, want: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<(String, Vec<PlaylistRow>, Vec<String>), ToggleError> {
        let (without, off) = self.asking_switch(acting);
        let (source, rows, shown) = self.rows_under(id, want, &off, acting).await?;
        Ok((source, rows.into_iter().zip(shown).filter_map(|(row, shows)| shows.then_some(row)).collect(), without))
    }

    /// One track's row as a playlist would show it (SCENARIOS-DC1b TK2: its entity's facts), by its song's line; none for a song the
    /// library has no line of.
    pub async fn track_row(&self, song: &str) -> Result<Option<PlaylistRow>, ToggleError> {
        let (cat, s) = (self.lib.catalogue(), song.to_string());
        let line = cratarr_core::run::spawn_blocking(move || crate::serve::playlists::line_of_song(&cat, &s)).await.map_err(|e| anyhow::anyhow!("{e}"))?;
        let Some(line) = line else { return Ok(None) };
        let source = self.rows_source(Some(cratarr_core::source::cratarr::KIND.id));
        Ok(self.rows_as(vec![line.clone()], vec![line], &source).await?.into_iter().next())
    }

    /// A playlist's line, by its own id (the rows' `entry_id`), as its rows show it, whatever the switch (SCENARIOS-DC1b TK8: its
    /// sheet; by its id, as a place among the rows shown differs from one among them all where the switch hides lines), with the
    /// playlist's name, its facts for the asking account, and the line's track: the row's, else the one the playlist keeps for a line
    /// whose file went.
    pub async fn line_row(&self, id: &str, line: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<(String, PlaylistFacts, PlaylistRow, Option<String>), ToggleError> {
        let r = self.reach(id, acting)?;
        let (_, rows, _) = self.rows_under(id, None, &HashSet::new(), acting).await?;
        let (at, mut row) = rows.into_iter().enumerate().find(|(_, row)| row.entry_id.as_deref() == Some(line)).ok_or_else(|| ToggleError::NotFound("That line is gone.".into()))?;
        let kept = r.store.tracks(&r.name).await?.into_iter().nth(at).flatten();
        let song = row.id.clone().or(kept);
        // A line whose file went: its record, as its track remembers it (Go to it from the line's sheet).
        if row.album_id.is_none()
            && let Some(track) = song.as_deref().and_then(|s| s.strip_prefix(cratarr_rules::ids::SONG)).and_then(|n| n.parse::<i64>().ok())
        {
            let cat = self.lib.catalogue();
            row.album_id = cratarr_core::run::spawn_blocking(move || cat.record_of_track(cratarr_domain::ids::TrackId::from_raw(track))).await.ok().flatten().map(cratarr_domain::ids::served::record);
        }
        Ok((r.name, PlaylistFacts { mine: r.mine, shared: r.shared, gone: false }, row, song))
    }

    /// Every row of a playlist (`rows`), and which show with the libraries in `without` switched off: the device's sync (LC11), which
    /// keeps what it holds of the rows that don't.
    pub async fn rows_shown(&self, id: &str, want: Option<&str>, without: &[String], acting: &cratarr_domain::serve::who::Acting) -> Result<(String, Vec<PlaylistRow>, Vec<bool>), ToggleError> {
        let off: HashSet<i64> = self.lib.folders_off(without).into_iter().collect();
        self.rows_under(id, want, &off, acting).await
    }

    /// Every row of a playlist (`rows`), and which show with the catalogue folders in `off` switched off.
    async fn rows_under(&self, id: &str, want: Option<&str>, off: &HashSet<i64>, acting: &cratarr_domain::serve::who::Acting) -> Result<(String, Vec<PlaylistRow>, Vec<bool>), ToggleError> {
        let r = self.reach(id, acting)?;
        let (entries, added) = r.store.entries_with_ids(&r.name).await?;
        let source = self.rows_source(want);
        let led = r.store.led_entries(&r.name).await?;
        let mut rows = self.rows_as(entries.lines(), led, &source).await?;
        // When each entry came (the panel's orders) and its id (decision 0087: what operations name it by), as the
        // playlist keeps them.
        let ids = entries.ids();
        for (i, row) in rows.iter_mut().enumerate() {
            row.added = added.get(i).copied().flatten();
            row.entry_id = ids.get(i).cloned();
        }
        // A missing entry the catalogue has no file of any more, by what its track was (decision 0101 point 11).
        if rows.iter().any(|row| row.missing && row.name.is_none()) {
            let tracks = r.store.tracks(&r.name).await?;
            let wanted: Vec<(usize, i64)> = rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.missing && row.name.is_none())
                .filter_map(|(i, _)| Some((i, tracks.get(i)?.as_deref()?.strip_prefix(cratarr_rules::ids::SONG)?.parse().ok()?)))
                .collect();
            let cat = self.lib.catalogue();
            let found = cratarr_core::run::spawn_blocking(move || wanted.into_iter().filter_map(|(i, t)| Some((i, cat.remembered(t)?))).collect::<Vec<_>>())
                .await
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            for (i, was) in found {
                let row = &mut rows[i];
                (row.name, row.artist, row.album) = (was.title, row.artist.take().or(was.artist), row.album.take().or(was.album));
                row.duration_secs = row.duration_secs.or(was.duration_ms.map(|ms| ms as f64 / 1000.0));
            }
        }
        // The user's plays of each track, as Listening keeps them (base's `AccountPlays`, OWN-1 S5).
        if let Some(plays_of) = self.plays.get().cloned()
            && let Some(me) = acting.account().cloned()
        {
            let rs = rows.iter().map(|r| r.id.clone().unwrap_or_default()).collect::<Vec<_>>();
            let plays = cratarr_core::run::spawn_blocking(move || plays_of.play_stats(&me, &rs).unwrap_or_default())
                .await
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            for row in rows.iter_mut() {
                if let Some((count, last)) = row.id.as_ref().and_then(|t| plays.get(t)) {
                    row.play_count = Some(*count);
                    row.last_played = *last;
                }
            }
        }
        let shown = self.shown(&r.store, &r.name, rows.len(), off).await?;
        Ok((source, rows, shown))
    }

    /// The libraries `account` has switched off (its `hidden_libraries`, as kept), and their catalogue folders: what its lists of a
    /// playlist leave out (LC11). No account: nothing off.
    fn switch_of(&self, account: Option<&str>) -> (Vec<String>, HashSet<i64>) {
        switch_in(self.open_library().map(|own| &own.stores.userdata), &self.lib, account)
    }

    /// The switch of the account asking (`switch_of`).
    fn asking_switch(&self, acting: &cratarr_domain::serve::who::Acting) -> (Vec<String>, HashSet<i64>) {
        self.switch_of(acting.account().map(AccountId::as_str))
    }

    /// Of a playlist's lines (`entries`, in its order: as kept, or as they play now), those that show under the asking account's
    /// switch (LC11): what its list, its Play and its filter take.
    pub async fn shown_of(&self, r: &Reached, entries: Vec<String>, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<String>, ToggleError> {
        let (_, off) = self.asking_switch(acting);
        let shown = self.shown(&r.store, &r.name, entries.len(), &off).await?;
        Ok(entries.into_iter().zip(shown).filter_map(|(e, shows)| shows.then_some(e)).collect())
    }

    /// One playlist's lines and where each plays now (`entries`, `led_entries`), of those that show under the asking account's
    /// switch (`shown_of`).
    pub async fn shown_entries(&self, id: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<(Vec<String>, Vec<String>), ToggleError> {
        let r = self.reach(id, acting)?;
        let (entries, led) = (r.store.entries(&r.name).await?, r.store.led_entries(&r.name).await?);
        Ok((self.shown_of(&r, entries, acting).await?, self.shown_of(&r, led, acting).await?))
    }

    /// Which of a playlist's `n` lines show with the catalogue folders in `off` switched off (LC11, `playlists::shown_lines`).
    async fn shown(&self, store: &Store, name: &str, n: usize, off: &HashSet<i64>) -> Result<Vec<bool>, ToggleError> {
        if off.is_empty() {
            return Ok(vec![true; n]);
        }
        let (tracks, cat, off) = (store.tracks(name).await?, self.lib.catalogue(), off.clone());
        Ok(cratarr_core::run::spawn_blocking(move || crate::playlists::shown_lines(&cat, &tracks, n, &off)).await.map_err(|e| anyhow::anyhow!("{e}"))?)
    }

    /// The server a playlist's rows name their tracks on: `want`, else the first connected.
    pub(super) fn rows_source(&self, want: Option<&str>) -> String {
        let sources = self.lib.connected();
        want.and_then(|w| sources.iter().find(|(a, _)| a.cfg.id == w))
            .or_else(|| sources.first())
            .map(|(a, _)| a.cfg.id.clone())
            .unwrap_or_default()
    }

    /// Rows for these lines (a playlist's, or a page of a crate's), with what the catalogue knows of their files.
    pub async fn rows_of(&self, entries: Vec<String>, source: &str) -> Result<Vec<PlaylistRow>, ToggleError> {
        self.rows_as(entries.clone(), entries, source).await
    }

    /// `rows_of`, each entry read at the line beside it in `at` (`Store::led_entries`): the entry stays what an edit names.
    async fn rows_as(&self, entries: Vec<String>, at: Vec<String>, source: &str) -> Result<Vec<PlaylistRow>, ToggleError> {
        let (c, sid, library) = (self.lib.catalogue(), source.to_string(), self.library());
        let rows = cratarr_core::run::spawn_blocking(move || -> Result<Vec<PlaylistRow>> {
            let facts = c.line_rows(&sid, &at)?;
            // Cratarr's own tracks with their album, as the library has it (the app's downloads are told it, and find
            // their album and its cover by it).
            let (albums, album_tracks): (HashMap<String, String>, HashMap<String, u32>) = match library {
                Some(library) if sid == cratarr_core::source::cratarr::KIND.id => {
                    let ids: Vec<String> = facts.iter().filter_map(|f| f.track_id.clone()).collect();
                    let albums = library.albums_of(&ids)?;
                    // Each album's size, for the Records view's "3 of 10" (the owner, 2026-10-30).
                    let mut of: Vec<String> = albums.values().cloned().collect();
                    of.sort();
                    of.dedup();
                    let sizes = library.albums_by_id(&of)?.into_iter().map(|a| (a.id, a.song_count)).collect();
                    (albums, sizes)
                }
                _ => Default::default(),
            };
            Ok(entries
                .into_iter()
                .zip(at)
                .zip(facts)
                .map(|((entry, at), f)| PlaylistRow {
                    picture: None,
                    artists: Vec::new(),
                    album_type: None,
                    album_secondary: Vec::new(),
                    entry_id: None,
                    album_id: f.track_id.as_ref().and_then(|t| albums.get(t).cloned()),
                    album_tracks: f.track_id.as_ref().and_then(|t| albums.get(t)).and_then(|a| album_tracks.get(a).copied()),
                    missing: !line_exists(&c, &at),
                    file: at.rsplit('/').next().unwrap_or(&at).to_string(),
                    entry,
                    id: f.track_id,
                    name: f.title,
                    artist: f.artist,
                    album: f.album,
                    duration_secs: f.duration_ms.map(|ms| ms as f64 / 1000.0),
                    album_artist: f.album_artist,
                    disc: f.disc,
                    track: f.track,
                    year: f.year,
                    bpm: f.bpm,
                    play_count: None,
                    last_played: None,
                    added: None,
                    has_versions: None,
                    work: None,
                    source: None,
                })
                .collect())
        })
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))??;
        // Each track with its record's type (GOTO.S1).
        let Some((library, catalogue)) = self.open_library().map(|own| (own.stores.library.clone(), own.stores.catalogue.clone())) else { return Ok(rows) };
        let rows = cratarr_core::run::spawn_blocking(move || {
            let mut rows = rows;
            with_types(&library, &catalogue, &mut rows);
            rows
        })
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(rows)
    }

    /// An export's plan (decision 0007): the playlists' lines as files, each file once, with its size, the tags its name
    /// needs and its format for the estimates. Each line's file wherever the catalogue places it: the Music folder's, or
    /// another library's for a line that climbs out of it (an Incoming track), never outside the catalogue's folders.
    /// A line on a copy in a library `who` has off goes by its track to the copy that plays for them. Read from the disk
    /// and the catalogue; no request to the server.
    pub async fn export_plan(&self, names: &[String], who: &Listener, acting: &cratarr_domain::serve::who::Acting) -> Result<crate::export::Plan, ToggleError> {
        self.lib.music().ok_or(ToggleError::NoMusicFolder)?;
        let mut lists = Vec::new();
        // The lines that show for who exports (LC11): a line the switch hides is no file of the export.
        let (_, off) = self.switch_of(who.account.as_ref().map(AccountId::as_str));
        for n in names {
            let r = self.reach(n, acting)?;
            let entries = r.store.entries(&r.name).await?;
            let shown = self.shown(&r.store, &r.name, entries.len(), &off).await?;
            lists.push((r.name.clone(), entries.into_iter().zip(shown).filter_map(|(e, shows)| shows.then_some(e)).collect()));
        }
        let (c, who) = (self.lib.catalogue(), who.clone());
        let plan = cratarr_core::run::spawn_blocking(move || {
            let folders = c.folders();
            let file_of_line = |line: &str| {
                let (folder, rel) = c.place_of_line(line)?;
                if !who.off.contains(&folder) {
                    return Some((folder, rel));
                }
                c.track_of(cratarr_domain::ids::FolderKey::of_row(folder), &rel).and_then(|t| who.among(cratarr_domain::ids::TrackId::from_raw(t), c.files_of(cratarr_domain::ids::TrackId::from_raw(t)))).or(Some((folder, rel)))
            };
            let place = |line: &str| {
                let (folder, rel) = file_of_line(line)?;
                Some((folders.get(cratarr_domain::ids::FolderKey::of_row(folder))?.clone(), rel))
            };
            crate::export::plan(lists, place, |rels| {
                let rows = c.line_rows("", rels)?;
                Ok(rels
                    .iter()
                    .zip(rows)
                    .map(|(rel, row)| {
                        let at = file_of_line(rel);
                        let (format, kbps) = at.as_ref().map(|(f, r)| c.format_of(cratarr_domain::ids::FolderKey::of_row(*f), r)).unwrap_or_default();
                        let shown = at.and_then(|(f, r)| shown_title_of(who.library.as_deref(), cratarr_domain::ids::FolderKey::of_row(f), &r));
                        export_facts(row, format, kbps, shown)
                    })
                    .collect())
            })
        })
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))??;
        Ok(plan)
    }

    /// An export's plan for a list of tracks by their servers' ids (decision 0058: an album, an artist's, a selection,
    /// a queue): each track's file wherever the catalogue has it (the Music folder or another library's), with what it
    /// knows of it. A track it cannot place is left out, named in the report by its server and id; so is a Bandcamp
    /// preview's. Each track's file is where `place` finds it for whoever asks (base's `PlaceOf`, OWN-1 S5), named as `library`
    /// shows it.
    pub async fn export_tracks(
        &self,
        name: &str,
        tracks: Vec<(String, String)>,
        library: Option<Arc<cratarr_index::serve::library::Library>>,
        place: cratarr_base::app::playlists_base::PlaceOf,
    ) -> Result<crate::export::Plan, ToggleError> {
        self.export_places(name, library, move |c: &cratarr_store::catalogue::Catalogue| {
            tracks.iter().map(|(s, id)| (format!("{s} {id}"), export_place(c, &place, s, id))).collect()
        })
        .await
    }

    /// An export's plan for files (folder, rel), each with the label the report names it by when it cannot be placed.
    async fn export_places(
        &self,
        name: &str,
        library: Option<std::sync::Arc<cratarr_index::serve::library::Library>>,
        places: impl FnOnce(&cratarr_store::catalogue::Catalogue) -> Vec<(String, Option<(i64, String)>)> + Send + 'static,
    ) -> Result<crate::export::Plan, ToggleError> {
        let c = self.lib.catalogue();
        let name = name.to_string();
        let plan = cratarr_core::run::spawn_blocking(move || -> anyhow::Result<crate::export::Plan> {
            let folders = c.folders();
            let (labels, places): (Vec<String>, Vec<Option<(i64, String)>>) = places(&c).into_iter().unzip();
            let rows = c.place_rows(&places)?;
            let found = labels
                .into_iter()
                .zip(places)
                .zip(rows)
                .map(|((label, place), row)| {
                    let (folder, rel) = place.ok_or(label)?;
                    let path = folders.get(cratarr_domain::ids::FolderKey::of_row(folder)).ok_or_else(|| rel.clone())?.join(&rel);
                    let (format, kbps) = c.format_of(cratarr_domain::ids::FolderKey::of_row(folder), &rel);
                    let shown = shown_title_of(library.as_deref(), cratarr_domain::ids::FolderKey::of_row(folder), &rel);
                    Ok((path, rel, export_facts(row, format, kbps, shown)))
                })
                .collect();
            Ok(crate::export::plan_files(&name, found))
        })
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))??;
        Ok(plan)
    }

    /// Where an export makes its converted files before sending them: the data folder's `export`, else the system's
    /// temporary folder.
    pub fn export_work(&self) -> std::path::PathBuf {
        match self.lib.data_dir() {
            Some(d) => std::path::Path::new(d).join("export"),
            None => std::env::temp_dir().join("cratarr-export"),
        }
    }

    /// The server (`want`, else the first connected) and its id.
    pub fn source_of(&self, want: Option<&str>) -> Result<(String, Arc<dyn cratarr_core::source::Source>), ToggleError> {
        let sources = self.lib.connected();
        want.and_then(|w| sources.iter().find(|(a, _)| a.cfg.id == w))
            .or_else(|| sources.first())
            .map(|(a, s)| (a.cfg.id.clone(), s.clone()))
            .ok_or_else(|| ToggleError::Refused("No server is connected.".into()))
    }

    /// Tracks' song ids, by their ids on a server. `going`: on their way into a list, so only what is there. Coming back
    /// out, a song id stands by itself: what was left out or excluded can be put back after its file went.
    pub async fn tracks_of(&self, want: Option<&str>, ids: &[String], going: bool) -> Result<HashSet<String>, ToggleError> {
        if ids.is_empty() {
            return Ok(HashSet::new());
        }
        let (sid, _) = self.source_of(want)?;
        let (c, ids) = (self.lib.catalogue(), ids.to_vec());
        let song = move |id: &String| match c.track_of_source(&sid, id) {
            Some(track) => Some(track.served()),
            None => cratarr_rules::ids::track_of(id).filter(|_| !going).map(cratarr_rules::ids::song),
        };
        Ok(cratarr_core::run::spawn_blocking(move || ids.iter().filter_map(song).collect()).await.map_err(|e| anyhow::anyhow!("{e}"))?)
    }

    /// Tracks as rows on a server, in the order given: the lists of what is left out and excluded. A track whose file went
    /// shows what it was and keeps its song id, so it can be put back.
    pub async fn track_rows(&self, songs: Vec<String>, source: &str) -> Result<Vec<PlaylistRow>, ToggleError> {
        let (cat, ids) = (self.lib.catalogue(), songs.clone());
        let (lines, gone) = cratarr_core::run::spawn_blocking(move || {
            let of = |song: &String| crate::serve::playlists::line_of_song(&cat, song);
            let lines: Vec<String> = ids.iter().map(|song| of(song).unwrap_or_else(|| song.clone())).collect();
            let gone: HashMap<String, cratarr_store::catalogue::Remembered> =
                ids.iter().filter(|song| of(song).is_none()).filter_map(|song| Some((song.clone(), cat.remembered(cratarr_rules::ids::track_of(song)?)?))).collect();
            (lines, gone)
        })
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))?;
        let mut rows = self.rows_of(lines, source).await?;
        for (row, song) in rows.iter_mut().zip(songs) {
            if let Some(was) = gone.get(&song) {
                row.name = was.title.clone();
                row.artist = was.artist.clone();
                row.album = was.album.clone();
                row.duration_secs = was.duration_ms.map(|ms| ms as f64 / 1000.0);
                row.id = Some(song);
            }
        }
        Ok(rows)
    }

    /// One's own playlists' names: the membership axis' values.
    pub async fn own_playlist_names(&self, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<String>, ToggleError> {
        Ok(self.own_store(acting)?.snapshot().await?.into_iter().map(|(name, _, _)| name).collect())
    }

    /// The favourite tracks' lines, from the media server. What was heard last is answered at once, with Cratarr's own
    /// changes since applied; when it is a minute old, it is asked for again in the background. Only the first asking
    /// (nothing heard yet from this server) waits. One asks at a time: Jellyfin took a minute for 4,786 favourites
    /// (2026-10-14), and asking again while it works makes it slower. A server that does not answer is asked again a
    /// minute later.
    #[allow(clippy::await_holding_invalid_type, reason = "the tests of a turn: one at a time by design")]
    pub async fn favourite_lines(&self, sid: &str, source: &Arc<dyn cratarr_core::source::Source>, acting: &cratarr_domain::serve::who::Acting) -> Option<HashSet<String>> {
        let f = &self.favourites;
        let kept = match f.kept(sid, acting) {
            Some(k) => {
                if k.at.elapsed() >= FAVOURITES_KEEP
                    && let Ok(turn) = f.asking.clone().try_lock_owned()
                {
                    let (f, c, s, from, acting) = (f.clone(), self.lib.catalogue(), sid.to_string(), source.clone(), acting.clone());
                    // For the account asking: their favourites, handed to the task.
                    cratarr_core::run::spawn(async move {
                        let _turn = turn;
                        f.ask(c, &s, &from, &acting).await;
                    });
                }
                k
            }
            None => {
                let _turn = f.asking.lock().await;
                match f.kept(sid, acting) {
                    Some(k) => k,
                    None => f.ask(self.lib.catalogue(), sid, source, acting).await,
                }
            }
        };
        f.with_changes(kept, self.lib.catalogue()).await
    }

    /// A playlist's tracks as a server's ids, in file order (`want` = the server to use, default the first connected
    /// one), and how many lines it does not know (missing files, or not linked yet).
    async fn server_ids(
        &self,
        id: &str,
        want: Option<&str>,
        acting: &cratarr_domain::serve::who::Acting,
    ) -> Result<(Arc<cratarr_base::app::library::Active>, Arc<dyn cratarr_core::source::Source>, Vec<String>, usize), ToggleError> {
        let r = self.reach(id, acting)?;
        // The lines that show under the asking account's switch (LC11): what Play and Shuffle take, and offline listening.
        let entries = self.shown_of(&r, r.store.led_entries(&r.name).await?, acting).await?;
        let sources = self.lib.connected();
        let (active, source) = want
            .and_then(|w| sources.iter().find(|(a, _)| a.cfg.id == w))
            .or_else(|| sources.first())
            .cloned()
            .ok_or_else(|| ToggleError::CannotPlay("no server is connected".into()))?;
        let (c, sid) = (self.lib.catalogue(), active.cfg.id.clone());
        let found = cratarr_core::run::spawn_blocking(move || c.line_track_ids(&sid, &entries))
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))??;
        let unknown = found.iter().filter(|f| f.is_none()).count();
        Ok((active, source, found.into_iter().flatten().collect(), unknown))
    }

    /// After an edit: the playlist's copies follow (the shared one at once, the others with the next pass). Only the
    /// first administrator's are kept in step with other servers (decision 0051).
    fn tell_sources(&self, store: &Store, changes: Vec<(String, PlaylistChange)>) {
        if store.account().is_none() {
            self.sync.changed(changes.into_iter().map(|(name, _)| name).collect());
        }
    }

    /// The asking account's own playlists.
    pub fn own_store(&self, acting: &cratarr_domain::serve::who::Acting) -> Result<Arc<Store>, ToggleError> {
        self.sync.stores().store_for(asking_account(self.who(), acting).as_ref().map(AccountId::as_str))
    }

    /// 0 when there is no Music folder.
    pub async fn count(&self, acting: &cratarr_domain::serve::who::Acting) -> Result<usize> {
        Ok(self.view(None, acting).await?.len())
    }

    /// One's own playlists' repairs.
    pub async fn repairs(&self, acting: &cratarr_domain::serve::who::Acting) -> Result<Repairs> {
        self.own_store(acting)?.repairs().await
    }

    /// Apply the repairs the client chose (`None` = every safe one, or only those of the playlists `within`). The store
    /// only accepts pairs it currently offers. The sources are then told about each changed playlist. Returns the
    /// changed playlists and the undo token (one for all of them).
    pub async fn apply_repairs(&self, only: Option<Repair>, within: Option<&[String]>, acting: &cratarr_domain::serve::who::Acting) -> Result<(Vec<String>, Option<String>), ToggleError> {
        self.may(PlaylistAction::Repair, &PlaylistFacts { mine: true, ..PlaylistFacts::default() }, acting)?;
        let store = self.own_store(acting)?;
        let wanted = match only {
            Some(one) => vec![one],
            None => safe_within(store.repairs().await?.safe, within),
        };
        let edits = store.apply_repairs(&wanted).await?;
        let changed: Vec<String> = edits.iter().map(|e| e.id.clone()).collect();
        self.tell_sources(&store, changed.iter().map(|n| (n.clone(), PlaylistChange::Edited)).collect());
        Ok((changed, self.keep_texts(&store, edits, acting)))
    }

    /// A missing line pointed at a track found for it (Health's missing tracks; `Store::relink` checks both): the
    /// playlists that changed and the undo token, as a repair's.
    pub async fn relink(&self, one: Repair, acting: &cratarr_domain::serve::who::Acting) -> Result<(Vec<String>, Option<String>), ToggleError> {
        self.may(PlaylistAction::Repair, &PlaylistFacts { mine: true, ..PlaylistFacts::default() }, acting)?;
        let store = self.own_store(acting)?;
        let edits = store.relink(&one).await?;
        let changed: Vec<String> = edits.iter().map(|e| e.id.clone()).collect();
        self.tell_sources(&store, changed.iter().map(|n| (n.clone(), PlaylistChange::Edited)).collect());
        Ok((changed, self.keep_texts(&store, edits, acting)))
    }

    /// Album folders that look like the same release twice, each group compared. Read-only. Track details come
    /// from the first source that knows the folder.
    pub async fn album_duplicates(&self) -> Result<Vec<cratarr_store::albums::AlbumGroup>> {
        use cratarr_store::albums::*;
        use crate::albums::*;
        let Some(music) = self.lib.music().map(PathBuf::from) else { return Ok(Vec::new()) };
        let stores = self.sync.stores().all_stores();
        let dir = music.clone();
        let folders: Vec<String> = cratarr_core::run::spawn_blocking(move || -> Result<Vec<String>> {
            Ok(std::fs::read_dir(&dir)?
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .filter_map(|e| e.file_name().to_str().map(str::to_string))
                .collect())
        })
        .await??;
        let sources = self.lib.connected();
        let mut out = Vec::new();
        for group in candidate_groups(&folders) {
            let mut albums = Vec::new();
            for folder in &group {
                let (m, f) = (music.clone(), folder.clone());
                let (files, cover) = cratarr_core::run::spawn_blocking(move || read_folder(&m, &f)).await??;
                let mut known = Default::default();
                for (a, s) in &sources {
                    match s.album_details(folder).await {
                        Ok(k) if !k.is_empty() => {
                            known = k;
                            break;
                        }
                        Ok(_) => {}
                        Err(e) => tracing::warn!("source {} has no details for {folder:?}: {e:#}", a.cfg.id),
                    }
                }
                // Every account's playlists that hold it, as the page shows them: by name, another account's as
                // `account/name`.
                let mut lines = Vec::new();
                for store in &stores {
                    let shown = |name: String| store.account().map_or_else(|| name.clone(), |a| format!("{a}/{name}"));
                    lines.extend(store.lines_in_folder(folder).await?.into_iter().map(|(name, n)| (shown(name), n)));
                }
                albums.push(build_view(folder, files, cover, &known, lines));
            }
            let comparisons = albums.iter().skip(1).map(|b| compare(&albums[0], b)).collect();
            let suggestion = suggest(&albums);
            out.push(AlbumGroup { albums, comparisons, suggestion });
        }
        Ok(out)
    }

    /// A new playlist is Shared, as playlists were before sync links (decision 0014). Returns the undo token.
    pub async fn create(&self, name: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<Option<String>, ToggleError> {
        self.may(PlaylistAction::Make, &PlaylistFacts { mine: true, ..PlaylistFacts::default() }, acting)?;
        let store = self.own_store(acting)?;
        store.create(name).await?;
        if store.account().is_none() {
            self.sync.new_playlist(name).await?;
        }
        Ok(self.keep(Change::Created { playlists: vec![(store.key(name).as_str().to_string(), fingerprint(""))] }, acting))
    }

    /// A playlist edited in its view (decision 0023): its lines put in a new order or left out, as one write. Only the
    /// lines it has (`expected`, as the view showed them) can be kept; it is refused when the playlist changed since.
    /// Returns the undo token (none when nothing changed). As its editor showed the lines (LC11): `expected` is what showed with
    /// the libraries in `without` switched off, and each line that did not show goes back after the line it followed; a switch
    /// changed since changes nothing, only a change to the playlist's own lines refuses it.
    pub async fn edit(&self, id: &str, expected: &[String], entries: &[String], without: &[String], acting: &cratarr_domain::serve::who::Acting) -> Result<Option<String>, ToggleError> {
        if !is_rearrangement(expected, entries) {
            return Err(ToggleError::Refused("An edit can only reorder or remove the playlist's own lines.".into()));
        }
        let (store, name) = self.own(id, PlaylistAction::Edit, acting)?;
        let off: HashSet<i64> = self.lib.folders_off(without).into_iter().collect();
        let Some(edit) = store.edit_shown(&name, expected, entries, &off).await? else {
            return Err(ToggleError::Refused("The playlist changed meanwhile: look at it again.".into()));
        };
        self.tell_sources(&store, vec![(name, PlaylistChange::Edited)]);
        Ok(self.keep_texts(&store, vec![edit], acting))
    }

    /// Take the repeats out of one playlist, the first copy of each track staying: the user's "Remove repeats"
    /// (decision 0025, amended 2026-10-16). Returns the undo token, none when it held none.
    pub async fn remove_repeats(&self, id: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<Option<String>, ToggleError> {
        let (store, name) = self.own(id, PlaylistAction::Edit, acting)?;
        // Of the lines that show for the asking account (LC11): a line its switch hides is never touched.
        let (_, off) = self.asking_switch(acting);
        let Some(edit) = store.remove_repeats(&name, &off).await? else { return Ok(None) };
        self.tell_sources(&store, vec![(name, PlaylistChange::Edited)]);
        Ok(self.keep_texts(&store, vec![edit], acting))
    }

    /// Add these tracks (ids on `source_id`, in order) at a playlist's end, whether or not it holds them already: the
    /// page asked and the user chose Add again (decision 0025, amended 2026-10-16). With `only_new` (0.9.4: many ticked
    /// tracks into a playlist in one call) those it holds already, and repeats among them, are left out instead. Tracks
    /// outside the library are left out. Returns how many were added and the undo token (none when nothing was).
    pub async fn append_tracks(&self, id: &str, source_id: &str, ids: &[String], only_new: bool, acting: &cratarr_domain::serve::who::Acting) -> Result<(usize, Option<String>), ToggleError> {
        let (store, name) = self.own(id, PlaylistAction::Edit, acting)?;
        // A Bandcamp preview is never in a playlist (decision 0071): it is bought on Bandcamp.
        if source_id == cratarr_outside::bandcamp_ids::SOURCE {
            return Err(ToggleError::Refused(cratarr_outside::bandcamp_ids::NOT_KEPT.into()));
        }
        let gone = || ToggleError::Refused("Those tracks are not on a connected server.".into());
        let (a, s) = self.lib.connected().into_iter().find(|(a, _)| a.cfg.id == source_id).ok_or_else(gone)?;
        let folders = self.lib.catalogue().folders();
        let mut entries = Vec::new();
        for track in ids {
            if !cratarr_media::covers::valid_item_id(track) {
                continue;
            }
            if let Ok(t) = s.track(track).await
                && let Some(e) = a.line(&folders, &t)
            {
                entries.push(e);
            }
        }
        if entries.is_empty() {
            return Err(ToggleError::NotInLibrary);
        }
        if only_new {
            entries = store.not_held(&name, &entries).await?;
            if entries.is_empty() {
                return Ok((0, None));
            }
        }
        let edit = store.append(&name, &entries).await?;
        self.tell_sources(&store, vec![(name, PlaylistChange::Edited)]);
        Ok((entries.len(), self.keep_texts(&store, vec![edit], acting)))
    }

    /// The asking account's playlists and the ones others share, by id, with their lines and missing-track counts
    /// (the OpenSubsonic playlists, decision 0030).
    pub async fn snapshot(&self, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<(String, Vec<String>, usize)>, ToggleError> {
        let Ok(own) = self.own_store(acting) else { return Ok(Vec::new()) };
        let mut out: Vec<(String, Vec<String>, usize)> = own.snapshot().await?.into_iter().map(|(n, l, d)| (own.key(&n).as_str().to_string(), l, d)).collect();
        let shared = self.shared_keys();
        for store in self.others(&own) {
            out.extend(store.snapshot().await?.into_iter().map(|(n, l, d)| (store.key(&n).as_str().to_string(), l, d)).filter(|(id, _, _)| shared.contains(id)));
        }
        Ok(out)
    }

    /// Every account's playlists' lines, for what draws on all of them (Radio's sense of what goes together).
    pub async fn snapshot_all(&self) -> Result<Vec<(String, Vec<String>, usize)>, ToggleError> {
        let mut out = Vec::new();
        for store in self.sync.stores().all_stores() {
            out.extend(store.snapshot().await?.into_iter().map(|(n, l, d)| (store.key(&n).as_str().to_string(), l, d)));
        }
        Ok(out)
    }

    /// One playlist's lines (one's own, or a shared one).
    pub async fn entries(&self, id: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<String>, ToggleError> {
        let r = self.reach(id, acting)?;
        Ok(r.store.entries(&r.name).await?)
    }

    /// One playlist's lines as kept and as they play now, in one reading (`Store::lines`): what a Subsonic app is shown, and
    /// what its edit names.
    pub async fn lines(&self, id: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<cratarr_domain::playlists::Lines, ToggleError> {
        let r = self.reach(id, acting)?;
        Ok(r.store.lines(&r.name).await?)
    }

    /// One playlist's lines as they play now (`Store::led_entries`).
    pub async fn led_entries(&self, id: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<String>, ToggleError> {
        let r = self.reach(id, acting)?;
        Ok(r.store.led_entries(&r.name).await?)
    }

    /// A playlist's lines replaced as one write, as `edit`, but the new list may also hold lines it did not have (an
    /// OpenSubsonic client adding songs, decision 0030). The caller makes the lines from the catalogue, never from what
    /// a client sent. Refused when the playlist changed since `expected`. Repeats are kept as the client wrote them
    /// (decision 0025, amended 2026-10-16). Returns the undo token (none when nothing changed).
    pub async fn set_entries(&self, id: &str, expected: &[String], entries: &[String], acting: &cratarr_domain::serve::who::Acting) -> Result<Option<String>, ToggleError> {
        let (store, name) = self.own(id, PlaylistAction::Edit, acting)?;
        let Some(edit) = store.replace_entries_if(&name, expected, entries).await? else {
            return Err(ToggleError::Refused("The playlist changed meanwhile: look at it again.".into()));
        };
        self.tell_sources(&store, vec![(name, PlaylistChange::Edited)]);
        Ok(self.keep_texts(&store, vec![edit], acting))
    }

    /// The server (`want`, else the first connected) a playlist favourite is kept on, and whether it keeps them by the
    /// playlists' ids (Cratarr's own, decision 0101), not by its copies' names (a media server's).
    fn favourites_source(&self, want: Option<&str>) -> Result<(Arc<dyn cratarr_core::source::Source>, bool), ToggleError> {
        let sources = self.lib.connected();
        want.and_then(|w| sources.iter().find(|(a, _)| a.cfg.id == w))
            .or_else(|| sources.first())
            .map(|(a, s)| (s.clone(), a.cfg.kind == cratarr_core::source::cratarr::KIND.id))
            .ok_or_else(|| ToggleError::Refused("No server is connected.".into()))
    }

    /// Which playlists (by id) are favourites, as Finamp's playlist hearts (decision 0023); a media server's by its
    /// copies' names, one's own of those names.
    pub async fn favorites(&self, want: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<std::collections::BTreeMap<String, bool>, ToggleError> {
        let (s, by_id) = self.favourites_source(want)?;
        let hearts = s.playlist_favorites(acting).await.map_err(|e| ToggleError::CannotPlay(format!("{e:#}")))?;
        if by_id {
            return Ok(hearts);
        }
        let own = self.own_store(acting)?;
        Ok(hearts.into_iter().map(|(name, on)| (own.key(&name).as_str().to_string(), on)).collect())
    }

    /// Makes a playlist (by id) a favourite or not (every copy on the server): one the asking account reaches (`reach`) and that is
    /// there, so an id no playlist has is refused, on Cratarr's own (which keeps it by the id) as on a media server (by its copies'
    /// name).
    pub async fn set_favorite(&self, id: &str, want: Option<&str>, on: bool, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        let (s, by_id) = self.favourites_source(want)?;
        let reached = self.reach(id, acting)?;
        // A name is reached whether a playlist has it or not (an id is looked up): there must be one.
        reached.store.entries(&reached.name).await?;
        let held = if by_id { id.to_string() } else { reached.name };
        s.set_playlist_favorite(&held, on, acting).await.map_err(|e| ToggleError::CannotPlay(format!("{e:#}")))
    }

    /// A new playlist holding these entries, in order (a playlist made from the queue, decision 0019). Returns the
    /// undo token.
    pub async fn create_with(&self, name: &str, entries: &[String], acting: &cratarr_domain::serve::who::Acting) -> Result<Option<String>, ToggleError> {
        self.may(PlaylistAction::Make, &PlaylistFacts { mine: true, ..PlaylistFacts::default() }, acting)?;
        let store = self.own_store(acting)?;
        store.create(name).await?;
        // Filled only while still empty: never over an edit made since it was created.
        let Some(filled) = store.replace_entries_if(name, &[], entries).await? else {
            return Err(ToggleError::Refused("The new playlist changed while it was being filled.".into()));
        };
        if store.account().is_none() {
            self.sync.new_playlist(name).await?;
        }
        Ok(self.keep(Change::Created { playlists: vec![(store.key(name).as_str().to_string(), fingerprint(&filled.after))] }, acting))
    }

    /// Returns the undo token.
    pub async fn rename(&self, from: &str, to: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<Option<String>, ToggleError> {
        let (store, from) = self.own(from, PlaylistAction::Rename, acting)?;
        let id = store.key(&from).as_str().to_string();
        self.rename_unkept(&store, &from, to).await?;
        Ok(self.keep(Change::Renamed { from, to: to.to_string(), playlist: Some(id) }, acting))
    }

    async fn rename_unkept(&self, store: &Store, from: &str, to: &str) -> Result<(), ToggleError> {
        if store.account().is_none() {
            // Through the sync, so the server copies keep following the playlist (decision 0012).
            self.sync.rename(from, to, store.rename(from, to)).await?;
        } else {
            store.rename(from, to).await?;
        }
        self.tell_sources(store, vec![(from.to_string(), PlaylistChange::Deleted), (to.to_string(), PlaylistChange::Created)]);
        // Its id stays, and with it its suggestions' crate (`like:list:<id>`) and what was turned down for it there.
        Ok(())
    }

    /// The store keeps it aside, unshared; its undo brings it back by its id with the links it had, shared with users again where it
    /// was and its owner still may share (PK7, T-DC1b-8). Returns the undo token.
    pub async fn delete(&self, id: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<Option<String>, ToggleError> {
        let (store, name) = self.own(id, PlaylistAction::Delete, acting)?;
        let key = store.key(&name);
        let was_shared = match self.open_library().map(|own| &own.stores.userdata) {
            Some(userdata) => userdata.blocking({ let key = key.clone(); move |ud| ud.is_playlist_shared(&key) }).await.unwrap_or(false),
            None => false,
        };
        store.delete(&name).await?;
        self.unshare_gone(&key);
        self.tell_sources(&store, vec![(name.clone(), PlaylistChange::Deleted)]);
        let key = key.as_str().to_string();
        Ok(self.keep(Change::Deleted { shared: if was_shared { vec![key.clone()] } else { Vec::new() }, playlists: vec![key] }, acting))
    }

    /// A playlist set aside is no longer shared.
    fn unshare_gone(&self, key: &PlaylistKey) {
        if let Some(userdata) = self.userdata()
            && let Err(e) = userdata.file().write_blocking(|ud_tx| userdata.set_playlist_shared(ud_tx, key, false))
        {
            tracing::warn!("{}: no longer shared, but that was not kept: {e:#}", key.as_str());
        }
    }

    /// Re-check which playlist entries point at missing files (the library changes without the playlists): every
    /// account's.
    pub async fn refresh_dead(&self) {
        for store in self.sync.stores().all_stores() {
            store.refresh_dead().await;
        }
    }
}

/// A change's playlist as the journal keeps it (PK7: by its id): refused "That can no longer be undone." where it names it otherwise
/// (0.17's tokens, by name: UG2, T-DC1b-23).
fn kept_id(id: &str) -> Result<PlaylistId, ToggleError> {
    PlaylistId::of_served(id).ok_or_else(|| ToggleError::Refused(cratarr_domain::change::said::NO_LONGER.into()))
}

/// Where an export finds a track by its server's id: the file `place` finds for whoever asks. Never a Bandcamp preview's (decision
/// 0071: played, never downloaded), whatever the catalogue holds: it is left out as missing.
fn export_place(c: &cratarr_store::catalogue::Catalogue, place: &cratarr_base::app::playlists_base::PlaceOf, source: &str, id: &str) -> Option<(i64, String)> {
    if source == cratarr_outside::bandcamp_ids::SOURCE {
        return None;
    }
    place(c, source, id)
}

#[cfg(test)]
mod export_place_tests {
    use super::*;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueLinks, CatalogueTracks};

    #[test]
    fn a_bandcamp_preview_is_never_exported() {
        let root = std::env::temp_dir().join(format!("cratarr-export-place-{}", std::process::id()));
        std::fs::create_dir_all(root.join("A")).unwrap();
        std::fs::write(root.join("A/01.mp3"), "a").unwrap();
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![root.clone()]).unwrap();
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        // Even were a file linked to it.
        let link = [("t1".to_string(), 0, "A/01.mp3".to_string())];
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "jellyfin", "lib", &link, 1)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, cratarr_outside::bandcamp_ids::SOURCE, "lib", &link, 1)).unwrap();
        let who = Listener::default();
        let place: cratarr_base::app::playlists_base::PlaceOf = Arc::new(move |c: &cratarr_store::catalogue::Catalogue, s: &str, i: &str| cratarr_discography::serve::listener::place(&who, c, s, i));
        assert_eq!(export_place(&cat, &place, "jellyfin", "t1"), Some((0, "A/01.mp3".to_string())));
        assert_eq!(export_place(&cat, &place, cratarr_outside::bandcamp_ids::SOURCE, "t1"), None, "left out as missing");
        assert_eq!(export_place(&cat, &place, cratarr_outside::bandcamp_ids::SOURCE, "https://x.bandcamp.com/album/y#1"), None);
        std::fs::remove_dir_all(&root).ok();
    }
}

#[cfg(test)]
mod favourites_tests {
    use super::*;

    /// 0.19.9 (10): a crate list read while the favourites were not known says so (no stats); the account is told once they are
    /// known, and again when they change, never when an ask hears nothing or the same.
    #[test]
    fn an_account_is_told_when_its_favourites_are_known_anew() {
        let mut told = subscribe_favourites();
        let user = Some(format!("fav-told-{}", std::process::id()));
        let mine = |told: &mut tokio::sync::broadcast::Receiver<Option<String>>| {
            std::iter::from_fn(|| told.try_recv().ok()).filter(|u| *u == user).count()
        };
        let f = FavouritesKept::default();
        let lines = |l: &[&str]| Some(Arc::new(l.iter().map(|s| s.to_string()).collect::<HashSet<String>>()));
        f.heard("jellyfin", user.clone(), 0, None);
        assert_eq!(mine(&mut told), 0, "the server did not answer: nothing new");
        f.heard("jellyfin", user.clone(), 0, lines(&["A/1.flac"]));
        assert_eq!(mine(&mut told), 1, "known now");
        f.heard("jellyfin", user.clone(), 0, lines(&["A/1.flac"]));
        assert_eq!(mine(&mut told), 0, "the same heard again");
        f.heard("jellyfin", user.clone(), 0, None);
        assert_eq!(mine(&mut told), 0, "no answer keeps what was heard");
        f.heard("jellyfin", user.clone(), 0, lines(&["A/1.flac", "B/2.mp3"]));
        assert_eq!(mine(&mut told), 1, "changed");
    }

    #[tokio::test]
    async fn the_favourites_heard_are_kept_for_the_next_start_and_asked_again_at_once() {
        let dir = std::env::temp_dir().join(format!("cratarr-fav-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("favourites.json");
        let first = FavouritesKept::load(Some(file.clone()));
        assert!(first.kept("jellyfin", &cratarr_domain::serve::who::Acting::Cratarr).is_none(), "nothing kept yet");
        first.save("jellyfin", None, &Arc::new(["A/1.flac".to_string(), "B/2.mp3".to_string()].into_iter().collect())).await;

        let next = FavouritesKept::load(Some(file));
        let k = next.kept("jellyfin", &cratarr_domain::serve::who::Acting::Cratarr).expect("kept from the last run");
        assert_eq!(k.lines.as_deref().map(|l| l.len()), Some(2));
        assert!(k.at.elapsed() >= FAVOURITES_KEEP, "due to be asked again");
        assert!(next.kept("other", &cratarr_domain::serve::who::Acting::Cratarr).is_none(), "only for the server it came from");
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod library_tests {
            use crate::playlists::line_exists;

    #[test]
    fn an_incoming_line_is_there_when_its_file_is() {
        let root = std::env::temp_dir().join(format!("cratarr-lines-{}", std::process::id()));
        let (m, inc) = (root.join("Music"), root.join("in"));
        std::fs::create_dir_all(m.join("A")).unwrap();
        std::fs::create_dir_all(inc.join("X")).unwrap();
        std::fs::write(m.join("A/1.flac"), "a").unwrap();
        std::fs::write(inc.join("X/1.flac"), "x").unwrap();
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![m.clone(), inc.clone()]).unwrap();
        assert!(line_exists(&cat, "A/1.flac"));
        assert!(line_exists(&cat, "../in/X/1.flac"), "an Incoming track's line");
        assert!(!line_exists(&cat, "../in/X/2.flac"));
        assert!(!line_exists(&cat, "../elsewhere/X/1.flac"), "in no folder of the catalogue");
        std::fs::remove_dir_all(&root).ok();
    }
}

