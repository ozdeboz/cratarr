//! Importing what an account did on a media server into Cratarr's own user data (decision 0030, amended 2026-10-15):
//! plays and last played, favourite tracks, albums and artists, ratings, and when albums were added. The source reads
//! them (`Source::track_data`, `favorite_groups`, `albums_added`); this finds them in the library and applies them to
//! one Cratarr account.
//!
//! Safe to run again and again: what each import brought in is kept per item (`userdata::Imported`), and the next one
//! adds only what changed on the server since:
//! - plays: the server's count minus the count imported last time, when more; last played, the later one;
//! - a favourite or a rating: the server's, only when it differs from the one imported last time (otherwise the user may
//!   have changed it in Cratarr since). Nothing imported yet reads as "no favourite, no rating", so a first import
//!   brings favourites and ratings in and takes none away;
//! - added dates: the earlier one.
//!
//! Tracks are found through the catalogue's links (server id to Cratarr track), albums through one of their tracks or
//! their folder, artists by name. What is not in the library is counted and left. One import at a time, in the
//! background, one page after the other with a pause between them, so the server goes on answering everyone else.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use cratarr_catalogue::{catalogue_data::CatalogueData, catalogue_ext::CatalogueFolders, catalogue_ext::CatalogueLinks, catalogue_in_use::CatalogueInUse};
use cratarr_core::{source::AlbumRef, source::Fut, source::Source, source::TrackData};
use cratarr_domain::ids::{AccountId, FolderKey};
use cratarr_index::serve::library::Library;
use cratarr_store::{catalogue::Catalogue, userdata::ImportChange, userdata::Imported, userdata::ImportKey, userdata::Kind, userdata::UserData};

use super::import_base::{Decision, Seen, decide};
use super::import_job::{Counts, Importer, Request, Step};
use crate::app::import::{Matcher, Track};
use crate::app::listening_data::UserDataImports;

/// Taking away more stars at once than this share (percent) of those an import brought in, and more than
/// `UNSTAR_FLOOR`, looks like the server lost track rather than a person unstarring: they are left as they are.
const UNSTAR_SHARE: usize = 10;
const UNSTAR_FLOOR: usize = 20;

/// How an import paces itself.
#[derive(Debug, Clone)]
pub struct Pace {
    /// Between two pages, so everyone else gets their turn at the server.
    pub pause: Duration,
    /// A page that fails is asked again after each of these waits (a server busy scanning), then the import stops.
    pub retries: Vec<Duration>,
}

impl Default for Pace {
    fn default() -> Self {
        Self { pause: Duration::from_secs(2), retries: vec![Duration::from_secs(15), Duration::from_secs(60)] }
    }
}

/// The library's songs and albums by name, for what a source names that the catalogue does not link (decision 0067).
fn matcher(library: &Library) -> Option<Arc<Matcher>> {
    match library.reader_apart().and_then(|reader| Matcher::read(&reader)) {
        Ok(m) => Some(Arc::new(m)),
        Err(e) => {
            tracing::warn!(target: "imports", reason = %format!("{e:#}"), "the library could not be read to match by name");
            None
        }
    }
}

/// A decision counted on what an import did (`Counts`, kept with the job: `import_job`).
trait Counted {
    fn count(&mut self, d: &Decision);
}

impl Counted for Counts {
    fn count(&mut self, d: &Decision) {
        self.plays += u64::from(d.add_plays);
        self.songs += u64::from(d.add_plays > 0);
        match d.star {
            Some((true, _)) => self.starred += 1,
            Some((false, _)) => self.unstarred += 1,
            None => {}
        }
        self.rated += u64::from(d.rating.is_some());
    }
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Albums by where their folders are, to find one by the folder a server names (its own path for it).
pub struct AlbumPlaces {
    /// By the folder's own name: (album id, the folder's path in parts, how many of those parts are the album's in its
    /// catalogue folder).
    by_leaf: HashMap<String, Vec<(String, Vec<String>, usize)>>,
}

fn parts(path: &str) -> Vec<String> {
    path.split(['/', '\\']).filter(|p| !p.is_empty()).map(str::to_string).collect()
}

impl AlbumPlaces {
    /// `places`: (album id, catalogue folder, path in it); `roots`: the catalogue's folders as Cratarr sees them.
    pub fn new(places: Vec<(String, i64, String)>, roots: &cratarr_store::catalogue::InUse) -> Self {
        let mut by_leaf: HashMap<String, Vec<(String, Vec<String>, usize)>> = HashMap::new();
        for (id, folder, dir) in places {
            let own = parts(&dir);
            // An album lying loose in a catalogue folder has no folder of its own to be found by.
            let (Some(leaf), Some(root)) = (own.last().cloned(), roots.get(FolderKey::of_row(folder))) else { continue };
            let mut all = parts(&root.to_string_lossy());
            let n = own.len();
            all.extend(own);
            by_leaf.entry(leaf).or_default().push((id, all, n));
        }
        Self { by_leaf }
    }

    /// The album whose folder `path` is (as a server sees it, under its own root): the one sharing the most trailing
    /// folders with it, at least all of its own; none when two are as near. A disc folder ("CD1") is tried as its album
    /// too.
    pub fn find(&self, path: &str) -> Option<&str> {
        let p = parts(path);
        self.find_parts(&p).or_else(|| p.split_last().and_then(|(_, up)| self.find_parts(up)))
    }

    fn find_parts(&self, p: &[String]) -> Option<&str> {
        let candidates = self.by_leaf.get(p.last()?)?;
        let mut best: Option<(usize, &str)> = None;
        let mut tie = false;
        for (id, all, own) in candidates {
            let shared = all.iter().rev().zip(p.iter().rev()).take_while(|(a, b)| a == b).count();
            if shared < *own {
                continue;
            }
            match best {
                Some((b, _)) if shared < b => {}
                // Two copies of one record are one answer: only another record makes it a tie.
                Some((b, found)) if shared == b => tie |= found != id.as_str(),
                _ => {
                    best = Some((shared, id.as_str()));
                    tie = false;
                }
            }
        }
        if tie { None } else { best.map(|(_, id)| id) }
    }
}

/// An album of the library from a source's naming of it: through its track, else its folder.
fn album_of(catalogue: &Catalogue, library: &Library, source: &str, places: &AlbumPlaces, matcher: Option<&Matcher>, a: &AlbumRef) -> Result<Option<String>> {
    if let Some(track) = a.track.as_deref().and_then(|t| catalogue.track_of_source(source, t))
        && let Some((_, album, _)) = library.play_targets(&track.served())?
    {
        return Ok(Some(album));
    }
    if let Some(album) = a.path.as_deref().and_then(|p| places.find(p)) {
        return Ok(Some(album.to_string()));
    }
    // By its name and artist (decision 0067).
    Ok(a.name.as_deref().zip(matcher).and_then(|(name, m)| m.find_album(name, a.artist.as_deref())).map(str::to_string))
}

fn album_places(catalogue: &Catalogue, library: &Library) -> Result<AlbumPlaces> {
    Ok(AlbumPlaces::new(library.album_places()?, &catalogue.folders()))
}

/// What one run has seen so far, across its pages.
#[derive(Default)]
struct Run {
    /// Cratarr items handled (a track listed twice, played and a favourite, counts once).
    done: HashSet<String>,
    /// Server ids listed, found or not.
    listed: HashSet<String>,
    /// Server ids the library does not have.
    missed: HashSet<String>,
    /// The library by name, for tracks the catalogue does not link.
    matcher: Option<Arc<Matcher>>,
}

/// A page's tracks: found, decided, applied (unless a preview). Blocking.
fn tracks_page(library: &Library, catalogue: &cratarr_store::catalogue::Catalogue, userdata: &cratarr_store::userdata::UserData, req: &Request, items: Vec<TrackData>, run: &mut Run) -> Result<Counts> {
    let key = ImportKey { account: &AccountId::from_raw(req.account.clone()) /* I2: api next */, source: &req.source, server_user: &req.user };
    let w = req.what;
    let mut found = Vec::new();
    for t in items {
        run.listed.insert(t.id.clone());
        // By the catalogue's link to the source's id, else by the names the source gives (decision 0067).
        let by_name = || {
            let (m, x) = (t.meta.as_ref()?, run.matcher.as_deref()?);
            let track = Track { recording: m.recording.as_deref(), artist: &m.artist, title: &m.title, album: m.album.as_deref(), length_secs: m.length_secs };
            x.find(&track).map(str::to_string)
        };
        let Some(song) = catalogue.track_of_source(&req.source, &t.id).map(cratarr_domain::ids::TrackId::served).or_else(by_name) else {
            run.missed.insert(t.id.clone());
            continue;
        };
        if !run.done.insert(song.clone()) {
            continue;
        }
        match library.play_targets(&song)? {
            Some((pid, album, artists)) => found.push((song, pid, album, artists, t)),
            None => {
                run.missed.insert(t.id.clone());
            }
        }
    }
    let songs: Vec<String> = found.iter().map(|f| f.0.clone()).collect();
    let last = userdata.imported(key, Kind::Song, &songs)?;
    let mut counts = Counts::default();
    let mut changes = Vec::new();
    for (song, pid, album, artists, t) in found {
        let seen = Seen {
            plays: w.plays.then_some((t.plays, t.last_played)),
            star: w.favorites.then_some((t.favorite, t.favorite_at)),
            rating: w.ratings.then_some(t.rating),
            server_item: t.id,
        };
        let before = last.get(&song);
        let d = decide(before, &seen);
        if d.is_nothing(before) {
            continue;
        }
        counts.count(&d);
        changes.push(ImportChange {
            kind: Kind::Song,
            item: song,
            pid: Some(pid),
            add_plays: d.add_plays,
            played: d.played,
            album: Some(album),
            artists,
            star: d.star,
            rating: d.rating,
            now: d.now,
        });
    }
    if !req.preview {
        userdata.file().write_blocking(|ud_tx| userdata.apply_import(ud_tx, key, &changes))?;
    }
    Ok(counts)
}

/// Stars an earlier import brought in whose server item the complete listing no longer has (with `listed`, every
/// server id it had): no longer a favourite there, so taken away here too, unless far too many (see `UNSTAR_SHARE`).
/// Returns the counts and a note when they were left. Blocking.
fn unstar_gone(userdata: &UserData, req: &Request, kind: Kind, listed: &HashSet<String>) -> Result<(Counts, Option<String>)> {
    let key = ImportKey { account: &AccountId::from_raw(req.account.clone()) /* I2: api next */, source: &req.source, server_user: &req.user };
    let starred = userdata.imported_starred(key, kind)?;
    let gone: Vec<&(String, Imported)> = starred.iter().filter(|(_, i)| i.server_item.as_ref().is_none_or(|s| !listed.contains(s))).collect();
    let mut counts = Counts::default();
    if gone.is_empty() {
        return Ok((counts, None));
    }
    if gone.len() > UNSTAR_FLOOR.max(starred.len() * UNSTAR_SHARE / 100) {
        return Ok((counts, Some(format!("{} favourites are gone from the server; left as they were.", gone.len()))));
    }
    let changes: Vec<ImportChange> = gone
        .into_iter()
        .map(|(item, last)| {
            let seen = Seen { server_item: last.server_item.clone().unwrap_or_default(), star: Some((false, None)), ..Seen::default() };
            let d = decide(Some(last), &seen);
            counts.count(&d);
            ImportChange { kind, item: item.clone(), star: d.star, now: d.now, ..ImportChange::default() }
        })
        .collect();
    if !req.preview {
        userdata.file().write_blocking(|ud_tx| userdata.apply_import(ud_tx, key, &changes))?;
    }
    Ok((counts, None))
}

/// Favourite albums and artists: found, decided, applied, and the ones no longer favourites taken away. Blocking.
fn groups(library: &Arc<Library>, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, req: &Request, g: cratarr_core::source::FavoriteGroups) -> Result<(Counts, Option<String>)> {
    let key = ImportKey { account: &AccountId::from_raw(req.account.clone()) /* I2: api next */, source: &req.source, server_user: &req.user };
    let places = album_places(catalogue, library)?;
    let names = matcher(library);
    let mut counts = Counts::default();
    let mut notes = Vec::new();
    // (kind, Cratarr id, server id, since when)
    let mut found: Vec<(Kind, String, String, Option<i64>)> = Vec::new();
    let mut listed: HashMap<Kind, HashSet<String>> = HashMap::new();
    for (a, at) in g.albums {
        listed.entry(Kind::Album).or_default().insert(a.id.clone());
        match album_of(catalogue, library, &req.source, &places, names.as_deref(), &a)? {
            Some(album) => found.push((Kind::Album, album, a.id, at)),
            None => counts.skipped += 1,
        }
    }
    for (a, at) in g.artists {
        listed.entry(Kind::Artist).or_default().insert(a.id.clone());
        match cratarr_discography::facts::artist_id(catalogue, &a.name)? {
            Some(id) if library.has_artist(&id)? => found.push((Kind::Artist, id, a.id, at)),
            _ => counts.skipped += 1,
        }
    }
    for kind in [Kind::Album, Kind::Artist] {
        let mine: Vec<&(Kind, String, String, Option<i64>)> = found.iter().filter(|f| f.0 == kind).collect();
        let items: Vec<String> = mine.iter().map(|f| f.1.clone()).collect();
        let last = userdata.imported(key, kind, &items)?;
        let mut done = HashSet::new();
        let mut changes = Vec::new();
        for (_, item, server_item, at) in mine {
            if !done.insert(item.clone()) {
                continue;
            }
            let before = last.get(item);
            let d = decide(before, &Seen { server_item: server_item.clone(), star: Some((true, *at)), ..Seen::default() });
            if d.is_nothing(before) {
                continue;
            }
            counts.count(&d);
            changes.push(ImportChange { kind, item: item.clone(), star: d.star, now: d.now, ..ImportChange::default() });
        }
        if !req.preview {
            userdata.file().write_blocking(|ud_tx| userdata.apply_import(ud_tx, key, &changes))?;
        }
        let (gone, note) = unstar_gone(userdata, req, kind, &listed.remove(&kind).unwrap_or_default())?;
        counts.add(&gone);
        notes.extend(note);
    }
    Ok((counts, (!notes.is_empty()).then(|| notes.join(" "))))
}

/// A page of albums' added dates: found, and set where earlier than the one known (`known` follows along). Blocking.
#[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
fn added_page(
    library: &Arc<Library>, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &cratarr_store::userdata::UserData,
    req: &Request,
    places: &AlbumPlaces,
    names: Option<&Matcher>,
    items: Vec<(AlbumRef, i64)>,
    known: &mut HashMap<String, i64>,
) -> Result<Counts> {
    let mut counts = Counts::default();
    let mut earlier = Vec::new();
    for (a, at) in items {
        let Some(album) = album_of(catalogue, library, &req.source, places, names, &a)? else {
            counts.skipped += 1;
            continue;
        };
        if known.get(&album).is_none_or(|k| at < *k) {
            known.insert(album.clone(), at);
            earlier.push((album, at));
        }
    }
    counts.added = earlier.len() as u64;
    if !req.preview {
        userdata.file().write_blocking(|ud_tx| userdata.set_added_many(ud_tx, &earlier, &req.source))?;
    }
    Ok(counts)
}

/// Runs blocking work with what it needs moved in and back out.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    cratarr_core::run::spawn_blocking(f).await.map_err(|e| anyhow::anyhow!("the import stopped: {e}"))?
}

/// A page from the source, asked again after each of `pace.retries` while it fails.
async fn ask<'a, T>(pace: &Pace, mut page: impl FnMut() -> Fut<'a, T>) -> Result<T> {
    let mut waits = pace.retries.iter();
    loop {
        match page().await {
            Ok(v) => return Ok(v),
            Err(e) => match waits.next() {
                Some(w) => {
                    tracing::warn!(target: "imports", reason = %format!("{e:#}"), again_in_s = w.as_secs(), "import page failed");
                    tokio::time::sleep(*w).await;
                }
                None => return Err(e),
            },
        }
    }
}

fn step(importer: &Importer, name: &'static str, read: usize, total: Option<usize>) {
    importer.update(|j| j.step = Some(Step { name, read, total }));
}

fn counted(importer: &Importer, c: &Counts, note: Option<String>) {
    importer.update(|j| {
        j.counts.add(c);
        if note.is_some() {
            j.note = note;
        }
    });
}

async fn import(index: &Arc<Library>, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, importer: &Importer, source: &dyn Source, req: &Request, pace: &Pace) -> Result<()> {
    let w = req.what;
    let req = Arc::new(req.clone());
    if w.plays || w.favorites || w.ratings {
        step(importer, "tracks", 0, None);
        let library = index.clone();
        let mut run = Run { matcher: blocking(move || Ok(matcher(&library))).await?, ..Run::default() };
        let (mut cursor, mut read, mut total) = (None::<String>, 0, None);
        loop {
            let page = ask(pace, || source.track_data(&req.user, cursor.as_deref())).await?;
            total = page.total.or(total);
            read += page.items.len();
            let (index, catalogue, userdata, r, mut taken) = (index.clone(), catalogue.clone(), userdata.clone(), req.clone(), std::mem::take(&mut run));
            let (counts, back) = blocking(move || Ok((tracks_page(&index, &catalogue, &userdata, &r, page.items, &mut taken)?, taken))).await?;
            run = back;
            counted(importer, &counts, None);
            step(importer, "tracks", total.map_or(read, |t| read.min(t)), total);
            match page.next {
                Some(next) => {
                    cursor = Some(next);
                    tokio::time::sleep(pace.pause).await;
                }
                None => break,
            }
        }
        importer.update(|j| j.counts.skipped += run.missed.len() as u64);
        if w.favorites {
            let (ud, r) = (userdata.clone(), req.clone());
            let (counts, note) = blocking(move || unstar_gone(&ud, &r, Kind::Song, &run.listed)).await?;
            counted(importer, &counts, note);
        }
    }
    if w.favorites {
        step(importer, "groups", 0, None);
        let g = ask(pace, || source.favorite_groups(&req.user)).await?;
        let n = g.albums.len() + g.artists.len();
        let (index, catalogue, userdata, r) = (index.clone(), catalogue.clone(), userdata.clone(), req.clone());
        let (counts, note) = blocking(move || groups(&index, &catalogue, &userdata, &r, g)).await?;
        counted(importer, &counts, note);
        step(importer, "groups", n, Some(n));
    }
    if w.added {
        step(importer, "added", 0, None);
        let index2 = index.clone();
        let catalogue2 = catalogue.clone();
        let userdata2 = userdata.clone();
        let (places, names, mut known) = blocking(move || Ok((Arc::new(album_places(&catalogue2, &index2)?), matcher(&index2), userdata2.added()?))).await?;
        let (mut cursor, mut read, mut total) = (None::<String>, 0, None);
        loop {
            if cursor.is_some() {
                tokio::time::sleep(pace.pause).await;
            }
            let page = ask(pace, || source.albums_added(cursor.as_deref())).await?;
            total = page.total.or(total);
            read += page.items.len();
            let (index, catalogue, userdata, r, p, m) = (index.clone(), catalogue.clone(), userdata.clone(), req.clone(), places.clone(), names.clone());
            let (counts, back) = blocking(move || Ok((added_page(&index, &catalogue, &userdata, &r, &p, m.as_deref(), page.items, &mut known)?, known))).await?;
            known = back;
            counted(importer, &counts, None);
            step(importer, "added", total.map_or(read, |t| read.min(t)), total);
            match page.next {
                Some(next) => cursor = Some(next),
                None => break,
            }
        }
    }
    Ok(())
}

/// One import from start to end, its outcome kept in the job.
pub async fn run(library: Arc<Library>, catalogue: Arc<cratarr_store::catalogue::Catalogue>, userdata: Arc<cratarr_store::userdata::UserData>, importer: Arc<Importer>, source: Arc<dyn Source>, req: Request, pace: Pace) {
    let result = import(&library, &catalogue, &userdata, &importer, &*source, &req, &pace).await;
    if let Err(e) = &result {
        tracing::warn!(target: "imports", source = %req.source, account = %req.account, reason = %format!("{e:#}"), "import failed");
    }
    importer.update(|j| {
        j.finished = Some(now());
        j.step = None;
        j.error = result.err().map(|e| format!("{e:#}"));
        if !j.request.preview {
            tracing::info!(target: "imports", source = %j.request.source, account = %j.request.account, counts = ?j.counts, "import done");
        }
    });
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use std::sync::Mutex;

    use super::*;
    use super::super::import_job::What;
    use cratarr_core::source::{FavoriteGroups, TrackDataPage};

    /// A media server whose data the tests change between imports. Tracks come two to a page.
    #[derive(Default)]
    pub struct Server {
        pub tracks: Vec<TrackData>,
        pub groups: FavoriteGroups,
        pub added: Vec<(AlbumRef, i64)>,
    }

    /// [`Server`] as the import's source.
    pub struct Fake(pub Mutex<Server>);

    impl Source for Fake {
        cratarr_core::says_nothing!(status, options, libraries, sample_paths, now_playing, track, playlists_changed);
        fn imports(&self) -> bool {
            true
        }
        fn track_data<'a>(&'a self, user: &'a str, cursor: Option<&'a str>) -> Fut<'a, TrackDataPage> {
            Box::pin(async move {
                anyhow::ensure!(user == "u1", "not this server's account");
                let all = self.0.lock().unwrap().tracks.clone();
                let start: usize = cursor.map_or(0, |c| c.parse().unwrap());
                let items: Vec<TrackData> = all.iter().skip(start).take(2).cloned().collect();
                let next = (start + 2 < all.len()).then(|| (start + 2).to_string());
                Ok(TrackDataPage { items, next, total: cursor.is_none().then_some(all.len()) })
            })
        }
        fn favorite_groups<'a>(&'a self, _user: &'a str) -> Fut<'a, FavoriteGroups> {
            Box::pin(async move { Ok(self.0.lock().unwrap().groups.clone()) })
        }
        fn albums_added<'a>(&'a self, _cursor: Option<&'a str>) -> Fut<'a, cratarr_core::source::AddedPage> {
            Box::pin(async move {
                let items = self.0.lock().unwrap().added.clone();
                Ok(cratarr_core::source::AddedPage { total: Some(items.len()), items, next: None })
            })
        }
    }

    /// The import of the server's "u1" into the account "me".
    pub fn request(preview: bool) -> Request {
        Request { source: "jf".into(), user: "u1".into(), account: "me".into(), what: What::default(), preview, password: None }
    }

    /// No pause between pages, no retries.
    pub fn quick() -> Pace {
        Pace { pause: Duration::ZERO, retries: Vec::new() }
    }
}

#[cfg(test)]
mod tests {
    use cratarr_domain::ids::AccountId;
    use std::path::PathBuf;
    use std::sync::Mutex;

    use super::*;
    use cratarr_served::serve::Serve;
    use super::testing::{Fake, Server, quick, request};
    use cratarr_store::catalogue::FolderRules;
    use cratarr_catalogue::catalogue_ext::served::ServedRow;
    use cratarr_discography::serve::served_library::FolderRows;
    use cratarr_core::{source::ArtistRef, source::FavoriteGroups};
    use cratarr_store::userdata::Annotation;
    use super::super::import_job::{Job, What};
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueLinks, CatalogueTracks};
    use cratarr_discography::discography_catalogue::CatalogueArtists;
    use cratarr_catalogue::catalogue_data::CatalogueData;
    use crate::app::listening_data::UserDataAnnotations;

    fn seen(plays: Option<(u32, Option<i64>)>, star: Option<bool>, rating: Option<u8>) -> Seen {
        Seen { server_item: "s1".into(), plays, star: star.map(|on| (on, None)), rating }
    }

    #[test]
    fn a_first_import_brings_everything_in_and_takes_nothing_away() {
        let d = decide(None, &seen(Some((12, Some(100))), Some(true), Some(4)));
        assert_eq!((d.add_plays, d.played, d.star, d.rating), (12, Some(100), Some((true, None)), Some(4)));
        assert_eq!(d.now, Imported { server_item: Some("s1".into()), plays: 12, played: Some(100), starred: true, rating: 4 });
        let d = decide(None, &seen(Some((0, None)), Some(false), Some(0)));
        assert_eq!((d.add_plays, d.played, d.star, d.rating), (0, None, None, None), "no favourite and no rating on the server: nothing to take away");
    }

    #[test]
    fn again_only_what_changed_on_the_server_since() {
        let last = decide(None, &seen(Some((12, Some(100))), Some(true), Some(4))).now;
        let same = decide(Some(&last), &seen(Some((12, Some(100))), Some(true), Some(4)));
        assert!(same.is_nothing(Some(&last)), "{same:?}");
        let more = decide(Some(&last), &seen(Some((15, Some(200))), Some(true), Some(4)));
        assert_eq!((more.add_plays, more.played, more.star, more.rating), (3, Some(200), None, None));
        let unstarred = decide(Some(&last), &seen(None, Some(false), Some(2)));
        assert_eq!((unstarred.star, unstarred.rating), (Some((false, None)), Some(2)), "changed there: changed here");
        assert_eq!(unstarred.now.plays, 12, "plays not read: what was imported stays");
        let reset = decide(Some(&last), &seen(Some((2, Some(300))), None, None));
        assert_eq!((reset.add_plays, reset.now.plays), (0, 2), "a reset count adds nothing, and later plays count from it");
        assert_eq!(decide(Some(&reset.now), &seen(Some((5, Some(400))), None, None)).add_plays, 3);
        let moved = decide(Some(&last), &Seen { server_item: "s2".into(), ..seen(Some((12, Some(100))), Some(true), Some(4)) });
        assert!(!moved.is_nothing(Some(&last)) && moved.add_plays == 0, "a new server item for the same song: recorded, nothing added");
    }

    #[test]
    fn albums_are_found_by_the_folders_they_share_with_the_servers_path() {
        let roots: cratarr_store::catalogue::InUse = [(cratarr_domain::ids::FolderKey::of_row(0), PathBuf::from("/media/Music")), (cratarr_domain::ids::FolderKey::of_row(1), PathBuf::from("/media/lidarr-music"))].into_iter().collect();
        let places = AlbumPlaces::new(
            vec![
                ("al-music".into(), 0, "Björk/Homogenic (1997)".into()),
                ("al-incoming".into(), 1, "Björk/Homogenic (1997)".into()),
                ("al-other".into(), 0, "Other/Homogenic (1997)".into()),
                ("al-loose".into(), 0, "".into()),
            ],
            &roots,
        );
        assert_eq!(places.find("/data/media/Music/Björk/Homogenic (1997)"), Some("al-music"));
        assert_eq!(places.find("/data/media/lidarr-music/Björk/Homogenic (1997)"), Some("al-incoming"));
        assert_eq!(places.find("D:\\Music\\Björk\\Homogenic (1997)\\CD1"), Some("al-music"), "a disc folder; the root's own name decides");
        assert_eq!(places.find("/srv/Björk/Homogenic (1997)"), None, "as near to both: neither");
        assert_eq!(places.find("/srv/Homogenic (1997)"), None, "the album's own folders must all match");
        assert_eq!(places.find("/data/media/Music/Nobody/Nothing"), None);
    }

    /// `album_places` gives a row per copy, so a record's two copies are two candidates with one id: as near to both is
    /// still that record, where two records are nothing to go on.
    #[test]
    fn two_copies_of_one_record_do_not_tie() {
        let roots: cratarr_store::catalogue::InUse = [(cratarr_domain::ids::FolderKey::of_row(0), PathBuf::from("/media/Music")), (cratarr_domain::ids::FolderKey::of_row(1), PathBuf::from("/media/lidarr-music"))].into_iter().collect();
        let dir = "Björk/Homogenic (1997)";
        let copies = AlbumPlaces::new(vec![("al-7".into(), 0, dir.into()), ("al-7".into(), 1, dir.into())], &roots);
        assert_eq!(copies.find("/srv/Björk/Homogenic (1997)"), Some("al-7"));
        let records = AlbumPlaces::new(vec![("al-7".into(), 0, dir.into()), ("al-7".into(), 1, dir.into()), ("al-8".into(), 1, dir.into())], &roots);
        assert_eq!(records.find("/srv/Björk/Homogenic (1997)"), None, "a third row of another record ties them");
    }

    fn played(id: &str, plays: u32, at: i64) -> TrackData {
        TrackData { id: id.into(), plays, last_played: Some(at), ..TrackData::default() }
    }

    fn favourite(mut t: TrackData) -> TrackData {
        t.favorite = true;
        t
    }

    /// Three files in two album folders, catalogued, linked to the server's "s1" to "s3", and served as songs.
    fn library() -> (PathBuf, Arc<Serve>, [String; 3]) {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let d = std::env::temp_dir().join(format!("cratarr-import-{}-{n}", std::process::id()));
        let files = ["Björk/Homogenic (1997)/01 Hunter.mp3", "Björk/Homogenic (1997)/02 Jóga.mp3", "The Orb/Adventures (1991)/01 Clouds.mp3"];
        for f in files {
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join(f), f).unwrap();
        }
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap());
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let links: Vec<(String, i64, String)> = files.iter().enumerate().map(|(i, f)| (format!("s{}", i + 1), 0, f.to_string())).collect();
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "jf", "lib", &links, 1)).unwrap();
        let tracks = files.map(|f| cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), f).unwrap());
        let artists = cat.file().write_blocking(|cat_tx| cat.artists_for(cat_tx, &["Björk".to_string(), "The Orb".to_string()].into())).unwrap();
        let serve = Serve::open_on(None, &|_| None, cat).unwrap();
        *serve.library.artists().lock().unwrap() = artists; // as the build hands them over
        let tagged = |i: usize, artist: &str, album: &str, date: &str| ServedRow {
            rel: files[i].into(),
            track: Some(tracks[i]),
            size: 1,
            mtime: 1,
            tags: [("title", "t"), ("artist", artist), ("albumartist", artist), ("album", album), ("date", date), ("tracknumber", &(i + 1).to_string())]
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            ..ServedRow::default()
        };
        let rows = vec![tagged(0, "Björk", "Homogenic", "1997"), tagged(1, "Björk", "Homogenic", "1997"), tagged(2, "The Orb", "Adventures", "1991")];
        cratarr_discography::serve::served_library::refresh(&serve.library, &[FolderRows { folder: cratarr_domain::ids::FolderKey::of_row(0), root: d.display().to_string(), rows }], &FolderRules::default()).unwrap();
        serve.accounts.users.set("me", "pw").unwrap();
        serve.accounts.sessions.set_required(false).unwrap();
        (d, serve, tracks.map(cratarr_rules::ids::song))
    }

    async fn import_once(library: &Arc<cratarr_index::serve::library::Library>, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, importer: &Arc<Importer>, fake: &Arc<Fake>, preview: bool) -> Job {
        importer.begin(request(preview)).unwrap();
        run(library.clone(), catalogue.clone(), userdata.clone(), importer.clone(), fake.clone(), request(preview), quick()).await;
        let job = importer.job().unwrap();
        assert_eq!(job.error, None);
        job
    }

    fn song(userdata: &cratarr_store::userdata::UserData, id: &str) -> Annotation {
        userdata.get(&AccountId::from_raw("me"), Kind::Song, &[id.to_string()]).unwrap().remove(id).unwrap_or_default()
    }

    fn album(library: &cratarr_index::serve::library::Library, userdata: &cratarr_store::userdata::UserData, name: &str) -> (String, Annotation) {
        let id = library.album_places().unwrap().into_iter().find(|(_, _, dir)| dir.contains(name)).unwrap().0;
        let a = userdata.get(&AccountId::from_raw("me"), Kind::Album, &[id.clone()]).unwrap().remove(&id).unwrap_or_default();
        (id, a)
    }

    #[tokio::test]
    async fn an_import_brings_in_plays_favourites_ratings_and_dates_and_again_only_what_changed() {
        let (dir, serve, [hunter, joga, clouds]) = library();
        let importer = Arc::new(Importer::default());
        let mut rated = played("s2", 2, 300);
        rated.rating = 4;
        let homogenic_path = Some("/data/media/Music/Björk/Homogenic (1997)".to_string());
        let fake = Arc::new(Fake(Mutex::new(Server {
            // Played first, then the favourites (a played favourite twice), and one the library does not have.
            tracks: vec![
                favourite(played("s1", 5, 200)),
                rated,
                played("s9", 3, 100),
                favourite(played("s1", 5, 200)),
                favourite(TrackData { id: "s3".into(), ..TrackData::default() }),
            ],
            groups: FavoriteGroups {
                albums: vec![
                    (AlbumRef { id: "a1".into(), track: None, path: homogenic_path.clone(), ..AlbumRef::default() }, Some(50)),
                    (AlbumRef { id: "a2".into(), track: None, path: Some("/data/media/Music/Nobody/Nothing".into()), ..AlbumRef::default() }, None),
                ],
                artists: vec![(ArtistRef { id: "r1".into(), name: "björk".into() }, None)],
            },
            added: vec![
                (AlbumRef { id: "a1".into(), track: None, path: homogenic_path, ..AlbumRef::default() }, 1_000),
                (AlbumRef { id: "a3".into(), track: Some("s3".into()), path: None, ..AlbumRef::default() }, 2_000),
            ],
        })));

        let preview = import_once(&serve.library, &serve.catalogue, &serve.userdata, &importer, &fake, true).await;
        assert_eq!(preview.counts, Counts { plays: 7, songs: 2, starred: 4, unstarred: 0, rated: 1, added: 2, skipped: 2 });
        assert_eq!(song(&serve.userdata, &hunter), Annotation::default(), "a preview changes nothing");
        assert!(serve.userdata.added().unwrap().is_empty());

        let first = import_once(&serve.library, &serve.catalogue, &serve.userdata, &importer, &fake, false).await;
        assert_eq!(first.counts, preview.counts, "the import does what the preview said");
        let h = song(&serve.userdata, &hunter);
        assert_eq!((h.play_count, h.play_date, h.starred_at.is_some()), (5, Some(200), true));
        assert_eq!((song(&serve.userdata, &joga).rating, song(&serve.userdata, &joga).play_count), (4, 2));
        assert!(song(&serve.userdata, &clouds).starred_at.is_some());
        let (homogenic, a) = album(&serve.library, &serve.userdata, "Homogenic");
        assert_eq!((a.play_count, a.play_date, a.starred_at), (7, Some(300), Some(50)), "the songs' plays count on their album");
        let bjork = cratarr_discography::facts::artist_id(serve.catalogue(), "Björk").unwrap().unwrap();
        assert!(serve.userdata.get(&AccountId::from_raw("me"), Kind::Artist, &[bjork.clone()]).unwrap()[&bjork].starred_at.is_some());
        let (adventures, _) = album(&serve.library, &serve.userdata, "Adventures");
        assert_eq!(serve.userdata.added().unwrap(), [(homogenic, 1_000), (adventures, 2_000)].into());

        let again = import_once(&serve.library, &serve.catalogue, &serve.userdata, &importer, &fake, false).await;
        assert_eq!(again.counts, Counts { skipped: 2, ..Counts::default() }, "nothing changed on the server: nothing to do");
        assert_eq!(song(&serve.userdata, &hunter).play_count, 5, "no plays counted twice");

        // On the server: Hunter played three more times, Jóga rated again, Clouds and the album no longer favourites (so
        // no longer listed). In Cratarr: Hunter unstarred, which the server's unchanged favourite leaves alone.
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_starred(ud_tx, &AccountId::from_raw("me"), Kind::Song, &[hunter.clone()], false)).unwrap();
        {
            let mut s = fake.0.lock().unwrap();
            s.tracks = vec![favourite(played("s1", 8, 900)), TrackData { rating: 2, ..played("s2", 2, 300) }];
            s.groups.albums.clear();
        }
        let later = import_once(&serve.library, &serve.catalogue, &serve.userdata, &importer, &fake, false).await;
        assert_eq!(later.counts, Counts { plays: 3, songs: 1, unstarred: 2, rated: 1, ..Counts::default() });
        let h = song(&serve.userdata, &hunter);
        assert_eq!((h.play_count, h.play_date, h.starred_at), (8, Some(900), None));
        assert_eq!(song(&serve.userdata, &joga).rating, 2);
        assert_eq!(song(&serve.userdata, &clouds).starred_at, None, "gone from the server's favourites: gone here");
        let (_, a) = album(&serve.library, &serve.userdata, "Homogenic");
        assert_eq!((a.play_count, a.starred_at), (10, None));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn only_what_is_ticked_and_one_import_at_a_time() {
        let (dir, serve, [hunter, ..]) = library();
        let importer = Arc::new(Importer::default());
        let fake = Arc::new(Fake(Mutex::new(Server { tracks: vec![favourite(played("s1", 5, 200))], ..Server::default() })));
        let mut req = request(false);
        req.what = What { plays: false, favorites: true, ratings: false, added: false };
        importer.begin(req.clone()).unwrap();
        assert_eq!(importer.begin(req.clone()).unwrap_err(), "An import is running.");
        run(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone(), importer.clone(), fake.clone(), req, quick()).await;
        let h = song(&serve.userdata, &hunter);
        assert_eq!((h.play_count, h.starred_at.is_some()), (0, true));
        // Plays later: all of them, as none were imported before.
        let job = import_once(&serve.library, &serve.catalogue, &serve.userdata, &importer, &fake, false).await;
        assert_eq!((job.counts.plays, song(&serve.userdata, &hunter).play_count), (5, 5));
        let mut wrong = request(false);
        wrong.user = "someone".into();
        importer.begin(wrong.clone()).unwrap();
        run(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone(), importer.clone(), fake.clone(), wrong, Pace { pause: Duration::ZERO, retries: vec![Duration::ZERO] }).await;
        assert!(importer.job().unwrap().error.is_some_and(|e| e.contains("not this server's account")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn far_too_many_favourites_gone_at_once_are_left() {
        let (dir, serve, _) = library();
        let req = request(false);
        let key = ImportKey { account: &AccountId::from_raw("me"), source: "jf", server_user: "u1" };
        let star = |i: usize| ImportChange {
            kind: Kind::Song,
            item: format!("tr-{}", 100 + i),
            star: Some((true, None)),
            now: Imported { server_item: Some(format!("x{i}")), starred: true, ..Imported::default() },
            ..ImportChange::default()
        };
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.apply_import(ud_tx, key, &(0..30).map(star).collect::<Vec<_>>())).unwrap();
        let (counts, note) = unstar_gone(&serve.userdata, &req, Kind::Song, &HashSet::new()).unwrap();
        assert_eq!((counts.unstarred, note.as_deref()), (0, Some("30 favourites are gone from the server; left as they were.")));
        let listed: HashSet<String> = (0..12).map(|i| format!("x{i}")).collect();
        let (counts, note) = unstar_gone(&serve.userdata, &req, Kind::Song, &listed).unwrap();
        assert_eq!((counts.unstarred, note), (18, None), "up to 20 at once");
        assert_eq!(serve.userdata.starred(&AccountId::from_raw("me"), Kind::Song).unwrap().len(), 12);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

