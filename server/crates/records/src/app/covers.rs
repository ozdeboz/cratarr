//! Change cover (0.9.5, the owner: not happy with an album's cover, look up others and choose one): an album's cover
//! candidates (its Discogs master's and some of its releases', the Cover Art Archive's), and the one chosen kept as the record's
//! chosen cover in Cratarr's own store (0.18, the owner, 2026-11-20 21:42: "Cover in the database"; COU.11): a command on the one
//! path (`PickCover`), its Undo the cover shown before; no file written (writing into and beside files is 0.19's). "Before
//! adding"'s cover is kept the same way, as an entry of the sheet's own run (`fetched`, `keep_picked`, `undo_picked`; the owner,
//! 2026-12-16: "Keep it in the store", "One run, one Undo"). What remains of the 0.17 writer (`write_kept`, `undo_kept`) serves
//! the Undo of the cover runs written before 0.19.6. Cratarr's own library only: the albums whose files it holds.

use cratarr_domain::ids::FolderKey;
use cratarr_domain::ids::AccountId;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use cratarr_discography::discography_catalogue::DiscographyCatalogue;
use crate::app::records_catalogue::RecordsCatalogue;

/// The most of an image's bytes taken: a FLAC's picture holds at most 16 MiB, and every track carries it.
pub const MOST_BYTES: usize = 12 * 1024 * 1024;
/// Discogs releases of the master looked at for their own images.
const RELEASES: usize = 6;
/// A look's candidates kept this long, so the page asking again right after gets them at once.
const LOOKED: Duration = Duration::from_secs(10 * 60);
/// The look's steps, as the page shows them ("Discogs · 3 of 7").
const MUSICBRAINZ: &str = "MusicBrainz";
const ARCHIVE: &str = "Cover Art Archive";
const DISCOGS: &str = "Discogs";

/// One cover to choose from.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, rename = "CoverCandidate"))]
pub struct Candidate {
    pub url: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// `discogs` or `coverartarchive`.
    pub from: &'static str,
    /// What it is: "Master", "CD · Germany · 2012", "Front".
    pub what: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, rename = "CoverCurrent"))]
pub struct Current {
    pub url: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, rename = "AlbumCovers"))]
pub struct Covers {
    pub current: Option<Current>,
    pub candidates: Vec<Candidate>,
}

/// A library album's place and names: its folder, its MusicBrainz release, artist and name.
struct Place {
    dir: PathBuf,
    release: Option<String>,
    artist: String,
    name: String,
}

fn place(library: &cratarr_index::serve::library::Library, album: &str) -> Result<Place> {
    let (release, artist, name) = library.album_names(album)?.context("No such album in Cratarr's own library")?;
    let copy = library.row_copy(album)?.context("No such album in Cratarr's own library")?;
    let root = library.roots().into_iter().find(|(f, _)| *f == copy.folder).map(|(_, r)| r).context("Its library is not there")?;
    Ok(Place { dir: Path::new(&root).join(copy.dir), release: release.filter(|r| cratarr_store::userdata::is_mbid(r)), artist, name })
}

/// One copy of a record, as a cover goes to it: its folder, and its files.
pub struct CopyAt {
    pub dir: PathBuf,
    pub tracks: Vec<PathBuf>,
}

/// What a cover goes to: every copy of a record, the copy that plays first, or the copy at (catalogue folder, folder in it)
/// alone. Its files are the library's, not what lies in its folder: `dir` is only what they share, and can be a parent of
/// other records.
pub fn copies(library: &cratarr_index::serve::library::Library, album: &str, at: Option<&(i64, String)>) -> Result<Vec<CopyAt>> {
    let roots = library.roots();
    let row = library.row_copy(album)?;
    let files = library.files_of_record(album)?;
    let mut all = library.copies_of(album)?;
    all.retain(|c| at.is_none_or(|(folder, dir)| c.folder == FolderKey::of_row(*folder) && c.dir == *dir));
    all.sort_by_key(|c| row.as_ref() != Some(c));
    all.into_iter()
        .map(|c| {
            let root = Path::new(&roots.iter().find(|(f, _)| *f == c.folder).context("Its library is not there")?.1).to_path_buf();
            let prefix = format!("{}/", c.dir);
            let tracks = files.iter().filter(|f| f.1 == c.folder.number() && (c.dir.is_empty() || f.2.starts_with(&prefix))).map(|f| root.join(&f.2)).collect();
            Ok(CopyAt { dir: root.join(&c.dir), tracks })
        })
        .collect()
}

/// What a look tells as it goes, and asks: where it is (its step's name, how many done, of how many where known), the
/// covers found so far (0.9.6, the owner: they show as they come), and whether to stop (a cover picked).
struct Watch<'a> {
    progress: &'a (dyn Fn(&str, u64, Option<u64>) + Send + Sync),
    found: &'a (dyn Fn(&Covers) + Send + Sync),
    stop: &'a (dyn Fn() -> bool + Send + Sync),
}

fn looked() -> &'static Mutex<HashMap<String, (Instant, Vec<Candidate>)>> {
    static LOOKED_LIST: OnceLock<Mutex<HashMap<String, (Instant, Vec<Candidate>)>>> = OnceLock::new();
    LOOKED_LIST.get_or_init(Default::default)
}

/// An album's covers to choose from, and its own (Cratarr's own library: `cratarr` albums): a look's just made, else
/// looked for now.
pub async fn candidates(library: &std::sync::Arc<cratarr_index::serve::library::Library>, userdata: &std::sync::Arc<cratarr_store::userdata::UserData>, album: &str, by: cratarr_outside::app::outside::By) -> Result<Covers> {
    look(library, userdata, album, &Watch { progress: &|_, _, _| {}, found: &|_| {}, stop: &|| false }, by).await
}

/// Looks for an album's covers as a task (0.9.6, the owner: Change cover's wait as Discover's, with its progress);
/// the task's result is `Covers`, as `GET …/covers` gives them, and while it runs the covers found so far. Stopped
/// (`DELETE /api/tasks/{id}`), it ends before its next outside call with what it found. A look running for the album is
/// that one. `outside`: the outside services its questions go by, handed down by its caller (OWN-1 S2, 0115).
pub fn start(library: std::sync::Arc<cratarr_index::serve::library::Library>, userdata: std::sync::Arc<cratarr_store::userdata::UserData>, outside: std::sync::Arc<cratarr_outside::app::outside::Outside>, account: &str, album: &str) -> Result<cratarr_runner::Task, String> {
    let kind = format!("covers:{album}");
    if let Some(t) = cratarr_runner::runner().of(account).into_iter().find(|t| t.kind == kind && t.finished.is_none()) {
        return Ok(t);
    }
    let a = album.to_string();
    cratarr_runner::spawn(&kind, account, false, move |h| async move {
        // Its questions are its job's (OS2), asked as they were before the gate: for someone, so the pause never stops one midway.
        let by = cratarr_outside::app::outside::By::job(&outside, h.job());
        let (h1, h2, h3) = (h.clone(), h.clone(), h);
        let progress = move |name: &str, done: u64, total: Option<u64>| h1.step(name, done, total);
        let found = move |c: &Covers| h2.found(c);
        let stop = move || h3.stopped();
        look(&library, &userdata, &a, &Watch { progress: &progress, found: &found, stop: &stop }, by).await
    })
}

/// The look: the album's release group from MusicBrainz, then the Cover Art Archive and Discogs side by side.
async fn look(library: &std::sync::Arc<cratarr_index::serve::library::Library>, userdata: &std::sync::Arc<cratarr_store::userdata::UserData>, album: &str, w: &Watch<'_>, by: cratarr_outside::app::outside::By) -> Result<Covers> {
    let progress = w.progress;
    let (library2, a) = (library.clone(), album.to_string());
    let p = cratarr_core::run::spawn_blocking(move || place(&library2, &a)).await??;
    let current = cratarr_media::serve::art::cover_file(&p.dir).map(|file| {
        let (width, height) = image::image_dimensions(&file).map_or((None, None), |(w, h)| (Some(w), Some(h)));
        Current { url: format!("/api/albums/{}/{album}/cover", cratarr_core::source::cratarr::KIND.id), width, height }
    });
    let kept = looked().lock().unwrap_or_else(|e| e.into_inner()).get(album).filter(|(at, _)| at.elapsed() < LOOKED).map(|(_, c)| c.clone());
    if let Some(candidates) = kept {
        return Ok(Covers { current, candidates });
    }
    progress(MUSICBRAINZ, 0, Some(1));
    let rg = match &p.release {
        Some(r) => crate::app::discogs::release_group_of(userdata, r, by.clone()).await.unwrap_or_default(),
        None => None,
    };
    progress(MUSICBRAINZ, 1, Some(1));
    // What each source found so far, told as one list (the Archive's first, as in the end).
    let lists = Mutex::new([Vec::<Candidate>::new(), Vec::new()]);
    let got = |source: usize, more: Vec<Candidate>| {
        if more.is_empty() {
            return;
        }
        let mut l = lists.lock().unwrap_or_else(|e| e.into_inner());
        l[source].extend(more);
        (w.found)(&Covers { current: current.clone(), candidates: one_list(l[0].iter().chain(&l[1]).cloned()) });
    };
    // Each source's count; the step shown is Discogs' while it runs (the longer), else the Archive's.
    let counts = Mutex::new([(false, 0u64, None::<u64>); 2]);
    let tell = |source: usize, done: bool, n: u64, total: Option<u64>| {
        let mut c = counts.lock().unwrap_or_else(|e| e.into_inner());
        c[source] = (done, n, total);
        let (name, (_, n, total)) = if !c[1].0 { (DISCOGS, c[1]) } else { (ARCHIVE, c[0]) };
        progress(name, n, total);
    };
    let (archive_told, discogs_told) = (|n, t| tell(0, n == t, n, Some(t)), |n, t| tell(1, false, n, t));
    let (archive_got, discogs_got) = (|more| got(0, more), |more| got(1, more));
    tokio::join!(archive(p.release.as_deref(), rg.as_deref(), &archive_told, &archive_got, w.stop, by.clone()), async {
        discogs(&crate::app::discogs::Discogs::with(userdata.clone()), rg.as_deref(), &p.artist, &p.name, &discogs_told, &discogs_got, w.stop, by).await;
        tell(1, true, 0, None);
    });
    let out = {
        let l = lists.lock().unwrap_or_else(|e| e.into_inner());
        one_list(l[0].iter().chain(&l[1]).cloned())
    };
    // Stopped part-way: not kept as the album's whole list.
    if (w.stop)() {
        return Ok(Covers { current, candidates: out });
    }
    let mut kept = looked().lock().unwrap_or_else(|e| e.into_inner());
    kept.retain(|_, (at, _)| at.elapsed() < LOOKED);
    kept.insert(album.to_string(), (Instant::now(), out.clone()));
    Ok(Covers { current, candidates: out })
}

/// Candidates once each, in their order.
fn one_list(all: impl Iterator<Item = Candidate>) -> Vec<Candidate> {
    let mut seen = std::collections::HashSet::new();
    all.filter(|c| seen.insert(c.url.clone())).collect()
}

/// The Cover Art Archive's: the release's and its release group's (`tell`: read, of how many; `got`: each one's, as
/// read; `stop`: asked before each).
async fn archive(
    release: Option<&str>,
    rg: Option<&str>,
    tell: &(dyn Fn(u64, u64) + Sync),
    got: &(dyn Fn(Vec<Candidate>) + Sync),
    stop: &(dyn Fn() -> bool + Send + Sync),
    by: cratarr_outside::app::outside::By,
) {
    let asked: Vec<String> = [release.map(|r| format!("release/{r}")), rg.map(|g| format!("release-group/{g}"))].into_iter().flatten().collect();
    let total = asked.len() as u64;
    tell(0, total);
    for (n, what) in asked.iter().enumerate() {
        if stop() {
            break;
        }
        let mut out = Vec::new();
        // For someone (an album's cover sheet), through the outside sources' gate (OS1).
        if let Ok(r) = cratarr_outside::app::outside::ask(cratarr_outside::app::outside::Source::CoverArtArchive, by.clone(), |c| c.get(format!("https://coverartarchive.org/{what}"))).await
            && r.status().is_success()
            && let Ok(v) = r.json::<serde_json::Value>().await
        {
            for i in v["images"].as_array().into_iter().flatten() {
                // Its 1200 px JPEG where the Archive has one: the original upload can be a PNG of many MB, and every
                // track carries the cover (seen on the sim, 2026-10-26: 8 MB in each track).
                let picked = i["thumbnails"]["1200"].as_str().or(i["thumbnails"]["large"].as_str()).or(i["image"].as_str());
                let Some(url) = picked.map(|u| u.replace("http://", "https://")) else { continue };
                let types: Vec<&str> = i["types"].as_array().into_iter().flatten().filter_map(|t| t.as_str()).collect();
                out.push(Candidate { url, width: None, height: None, from: "coverartarchive", what: if types.is_empty() { "Image".into() } else { types.join(" · ") } });
            }
        }
        got(out);
        tell(n as u64 + 1, total);
    }
}

/// Discogs': the master's, then some of its releases' own (`tell`: read, of how many once known: the master and its
/// releases; `got`: each one's, as read; `stop`: asked before each call, so the calls not made leave Discogs' pace to
/// the next look).
async fn discogs(
    dc: &crate::app::discogs::Discogs,
    rg: Option<&str>,
    artist: &str,
    name: &str,
    tell: &(dyn Fn(u64, Option<u64>) + Sync),
    got: &(dyn Fn(Vec<Candidate>) + Sync),
    stop: &(dyn Fn() -> bool + Send + Sync),
    by: cratarr_outside::app::outside::By,
) {
    tell(0, None);
    if stop() {
        return;
    }
    let Ok(Some(id)) = crate::app::discogs::master_of(dc, rg, artist, name, by.clone()).await else { return };
    if stop() {
        return;
    }
    let mut main = None;
    if let Ok(Some(m)) = crate::app::discogs::master(dc, id, by.clone()).await {
        main = m.main_release;
        got(m.images.into_iter().map(|i| Candidate { url: i.url, width: i.width, height: i.height, from: "discogs", what: "Master".into() }).collect());
    }
    tell(1, None);
    if stop() {
        return;
    }
    let releases = crate::app::discogs::versions(dc, id, main, RELEASES, by.clone()).await.unwrap_or_default();
    let total = Some(1 + releases.len() as u64);
    tell(1, total);
    for (n, (release, what)) in releases.into_iter().enumerate() {
        if stop() {
            return;
        }
        let images = crate::app::discogs::release_images(dc, release, by.clone()).await.unwrap_or_default();
        got(images.into_iter().map(|i| Candidate { url: i.url, width: i.width, height: i.height, from: "discogs", what: what.clone() }).collect());
        tell(2 + n as u64, total);
    }
}

/// The candidates' own hosts: their pictures fetched on the candidates' reach (`fetch`). Change cover takes any other address as an
/// administrator's own (`choose`, `reach::address`).
fn allowed(url: &str) -> bool {
    let Ok(u) = reqwest::Url::parse(url) else { return false };
    let host = u.host_str().unwrap_or_default().to_ascii_lowercase();
    u.scheme() == "https" && ["coverartarchive.org", "archive.org", "i.discogs.com", "img.discogs.com"].iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

/// What Undo needs of one copy, kept before anything changes (written ahead).
#[derive(Debug, Serialize, Deserialize)]
pub struct Kept {
    pub dir: PathBuf,
    /// The copy's tracks: what the picture goes inside.
    pub tracks: Vec<PathBuf>,
    /// The old cover file's name (its bytes beside, as `old-file`), where there was one.
    pub old_file: Option<String>,
    /// The old picture inside the first track (its bytes beside, as `old-inside`), where there was one.
    pub old_inside: Option<String>,
    /// The new cover file's name.
    pub new_file: String,
    /// The new picture's type (its bytes beside, as `new`).
    #[serde(default)]
    pub new_mime: Option<String>,
}

pub fn kept_dir(data_dir: &Option<std::path::PathBuf>, id: &str) -> Result<PathBuf> {
    let data = data_dir.clone().context("Cratarr's data folder is needed")?;
    Ok(Path::new(&data).join("cover-undo").join(id))
}

/// The image at `url` (one of its candidates' hosts), fetched.
async fn fetch(url: &str, by: cratarr_outside::app::outside::By) -> Result<Vec<u8>> {
    if !allowed(url) {
        bail!("That image is not one of the album's covers to choose from");
    }
    let r = cratarr_outside::app::outside::picture(cratarr_outside::app::outside::Image::Cover, by, |c| c.get(url).timeout(Duration::from_secs(60))).await?.error_for_status()?;
    if r.content_length().is_some_and(|n| n as usize > MOST_BYTES) {
        bail!("That image is too large");
    }
    // An image, read in pieces and cut at the cap (O1, Y11): a longer one is refused, never held whole.
    cratarr_core::app::reach::read_image(r, MOST_BYTES).await.context("That image could not be read")
}

/// An administrator's own picture (0.9.6, the owner: Upload cover, for everyone), kept as it was sent (JPEG, PNG or
/// WebP).
fn uploaded(data: &[u8]) -> Result<()> {
    if data.len() > MOST_BYTES {
        bail!("That picture is too large (at most {} MB)", MOST_BYTES / (1024 * 1024));
    }
    if !matches!(cratarr_media::serve::art::sniff(data), "image/png" | "image/webp") && !data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        bail!("Upload a JPEG, PNG or WebP picture");
    }
    Ok(())
}

/// What a run's pick keeps beside its picture (`new`): its record, its source, and the chosen cover it set aside (by source and
/// when, its bytes kept as a candidate), what its Undo puts back.
#[derive(Debug, Serialize, Deserialize)]
struct Picked {
    record: i64,
    source: String,
    before: Option<(String, i64)>,
}

/// "Before adding"'s cover, ticked: the picture at `url` (one of its candidates' hosts) fetched once and kept beside the journal
/// for its run to keep in the store (`keep_picked`): where it is kept, and the picture as the sheet says it ("1200×1200 JPEG").
pub async fn fetched(data_dir: &Option<std::path::PathBuf>, album: &str, url: &str, by: cratarr_outside::app::outside::By) -> Result<(PathBuf, String)> {
    let record = cratarr_domain::ids::served::record_number(album).context("No such album in Cratarr's own library")?;
    let source = if url.contains("discogs.com") { "discogs" } else { "coverartarchive" };
    let data = fetch(url, by).await?;
    let data_dir = data_dir.clone();
    cratarr_core::run::spawn_blocking(move || -> Result<(PathBuf, String)> {
        let (_, ext) = kind_of(&data)?;
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis();
        let keep = kept_dir(&data_dir, &format!("{at}-pick-{record}"))?;
        std::fs::create_dir_all(&keep)?;
        std::fs::write(keep.join("new"), &data)?;
        std::fs::write(keep.join("picked.json"), serde_json::to_vec(&Picked { record, source: source.to_string(), before: None })?)?;
        Ok((keep, said(&data, ext)))
    })
    .await?
}

/// A run's pick (`fetched`) kept as its record's chosen cover, as Change cover keeps one: the cover it sets aside noted beside it
/// first, then `noted` given the pick's print (the run's entry holds all its Undo needs before the store changes), then kept, the
/// run its own (`run`: its id, who wrote it), told as Change cover's is (`records`). Blocking.
pub fn keep_picked(catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>, records: &cratarr_discography::app::discography_db::DiscographyDb, keep: &Path, run: (Option<i64>, Option<&str>), noted: impl FnOnce(&str)) -> Result<()> {
    let mut picked: Picked = serde_json::from_slice(&std::fs::read(keep.join("picked.json")).context("The picture is no longer kept")?)?;
    let bytes = std::fs::read(keep.join("new")).context("The picture is no longer kept")?;
    picked.before = catalogue.kept_cover(picked.record)?.filter(cratarr_discography::discography_catalogue::covers::Cover::chosen).map(|b| (b.source, b.at));
    std::fs::write(keep.join("picked.json"), serde_json::to_vec(&picked)?)?;
    let cover = cratarr_discography::discography_catalogue::covers::Cover {
        mime: cratarr_media::serve::art::sniff(&bytes).to_string(),
        bytes,
        source: picked.source,
        who: run.1.filter(|a| !a.is_empty()).map(AccountId::from_raw),
        at: cratarr_core::app::moment::now_secs(),
        how: cratarr_discography::discography_catalogue::covers::HAND.to_string(),
        run: run.0,
        change: None,
    };
    noted(&cover.print());
    set_cover(catalogue, records, picked.record, Some(cover)).map(|_| ())
}

/// A run's pick undone with its run: the cover shown before back (a candidate set aside, or none), where the store still holds
/// the pick as the run kept it (`wrote`, its print); else "changed since", nothing changed (0092's Undo); told as Change cover's
/// is (`records`). Blocking.
pub fn undo_picked(catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>, records: &cratarr_discography::app::discography_db::DiscographyDb, keep: &Path, wrote: Option<&str>) -> Result<()> {
    let picked: Picked = serde_json::from_slice(&std::fs::read(keep.join("picked.json")).context("Its cover before is no longer kept")?)?;
    let cat = catalogue;
    let now = cat.kept_cover(picked.record)?.filter(cratarr_discography::discography_catalogue::covers::Cover::chosen);
    if wrote.is_none() || now.as_ref().map(cratarr_discography::discography_catalogue::covers::Cover::print).as_deref() != wrote {
        bail!("changed since it was written");
    }
    let back = match &picked.before {
        Some((source, at)) => Some(cat.candidate_cover(picked.record, source, *at)?.context("Its cover before is no longer kept")?),
        None => None,
    };
    set_cover(catalogue, records, picked.record, back).map(|_| ())
}

/// A picture as the sheet says it ("1200×1200 JPEG"), its file's extension given.
pub fn said(data: &[u8], ext: &str) -> String {
    let size = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format().ok().and_then(|r| r.into_dimensions().ok());
    let kind = ext.to_uppercase().replace("JPG", "JPEG");
    size.map_or(kind.clone(), |(w, h)| format!("{w}×{h} {kind}"))
}

/// A picture's type and its cover file's extension; refused where it is no image Cratarr can use (its header read
/// only: nothing is decoded).
pub fn kind_of(data: &[u8]) -> Result<(&'static str, &'static str)> {
    if image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format()?.into_dimensions().is_err() {
        bail!("That is not an image Cratarr can use");
    }
    let mime = cratarr_media::serve::art::sniff(data);
    let ext = match mime {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        _ => bail!("That is not an image Cratarr can use"),
    };
    Ok((mime, ext))
}

/// A file's print (`journal::print`); none where it is not there.
pub fn print_at(path: &Path) -> Result<Option<String>> {
    if !path.try_exists()? {
        return Ok(None);
    }
    cratarr_store::journal::print(path).map(Some)
}

/// Change cover on the one path (SCENARIOS-COUPLING COU.11, FA14; the owner, 2026-11-20 21:42: "Cover in the database"; GF's kind
/// `cover`): the picture kept as the record's chosen cover in Cratarr's store, its bytes, source, who and when, a hand fact;
/// nothing written into or beside a file (GEN.58). Reset (`picture` none) lets the choice go, and the files' picture shows again.
/// Its Undo gives back the cover shown before. An administrators' command, `decide()`'s Change cover right.
pub struct PickCover {
    pub catalogue: std::sync::Arc<cratarr_store::catalogue::Catalogue>,
    pub records: std::sync::Arc<cratarr_discography::app::discography_db::DiscographyDb>,
    pub record: i64,
    /// The picture (its bytes) and its source (`upload`, `address`, `coverartarchive`, `discogs`); none: Reset.
    pub picture: Option<(Vec<u8>, String)>,
}

impl PickCover {
    /// A candidate's picture (`url`, one of its hosts), fetched: what Change cover's choice keeps.
    pub async fn chosen(catalogue: std::sync::Arc<cratarr_store::catalogue::Catalogue>, records: std::sync::Arc<cratarr_discography::app::discography_db::DiscographyDb>, record: i64, url: &str, by: cratarr_outside::app::outside::By) -> Result<Self> {
        let source = if url.contains("discogs.com") { "discogs" } else { "coverartarchive" };
        let bytes = fetch(url, by).await?;
        kind_of(&bytes)?;
        Ok(Self { catalogue, records, record, picture: Some((bytes, source.to_string())) })
    }

    /// An administrator's own address (COU.21): any https image by name, public only (`reach::address`), fetched; kept as from an
    /// address.
    pub async fn addressed(catalogue: std::sync::Arc<cratarr_store::catalogue::Catalogue>, records: std::sync::Arc<cratarr_discography::app::discography_db::DiscographyDb>, record: i64, url: &str) -> Result<Self> {
        let bytes = cratarr_core::app::reach::address::fetched(url, MOST_BYTES).await?;
        kind_of(&bytes)?;
        Ok(Self { catalogue, records, record, picture: Some((bytes, "address".to_string())) })
    }

    /// An administrator's own picture (Upload cover).
    pub fn uploaded(catalogue: std::sync::Arc<cratarr_store::catalogue::Catalogue>, records: std::sync::Arc<cratarr_discography::app::discography_db::DiscographyDb>, record: i64, data: Vec<u8>) -> Result<Self> {
        uploaded(&data)?;
        kind_of(&data)?;
        Ok(Self { catalogue, records, record, picture: Some((data, "upload".to_string())) })
    }
}

/// Change cover's choice as its run (SCENARIOS-COUPLING COU.21; lookups are jobs): the picture at `url` fetched inside the run, never
/// in the handler, then kept on the one path as `PickCover` (COU.11); the path's answer (its stamp, its Undo) the run's result, a
/// refusal its error, in its own words. A candidate's picture comes from the candidates' hosts as before (`allowed`, `fetch`); any
/// other address is an administrator's own (`reach::address`): any https host by name, public only, judged at each connection.
/// Refused at once, no run begun and nothing asked: anyone but an administrator, an address not https or by number. `outside`: as
/// `start`'s.
pub fn choose(
    path: std::sync::Arc<cratarr_base::app::commands::Commands>,
    catalogue: std::sync::Arc<cratarr_store::catalogue::Catalogue>,
    records: std::sync::Arc<cratarr_discography::app::discography_db::DiscographyDb>,
    outside: std::sync::Arc<cratarr_outside::app::outside::Outside>,
    v: cratarr_domain::can::Viewer,
    key: Option<String>,
    record: i64,
    url: &str,
) -> Result<cratarr_runner::Task, String> {
    if let cratarr_domain::can::Decision::Deny(why) = administers(&v) {
        return Err(why.words().to_string());
    }
    let url = url.trim().to_string();
    let candidate = allowed(&url);
    if !candidate {
        cratarr_core::app::reach::address::checked(&url).map_err(|e| e.to_string())?;
    }
    let (kind, account) = (format!("cover:{}", cratarr_domain::ids::served::record(record)), v.account.clone());
    cratarr_runner::spawn(&kind, &account, false, move |h| async move {
        h.step("Fetching the picture", 0, Some(1));
        let by = cratarr_outside::app::outside::By::job(&outside, h.job());
        let pick = if candidate { PickCover::chosen(catalogue, records, record, &url, by).await? } else { PickCover::addressed(catalogue, records, record, &url).await? };
        h.step("Fetching the picture", 1, Some(1));
        path.run(&v, key.as_deref(), &pick).await.map_err(|e| anyhow::anyhow!("{e}"))
    })
}

/// What a cover's Change keeps: the record, the chosen cover before it by its source and when (its bytes stay in the store, set
/// aside as a candidate), and whether it picked one or reset the choice.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct PickData {
    record: i64,
    before: Option<(String, i64)>,
    picked: bool,
}

/// Changing a record's cover: an administrator's, with a sign-in or a full key (`Action::ChangeCover`'s right).
fn administers(v: &cratarr_domain::can::Viewer) -> cratarr_domain::can::Decision {
    use cratarr_domain::can::{Decision, Scope, Why, said};
    if v.scope != Scope::Full {
        Decision::Deny(Why::Right(said::KEY))
    } else if v.role.administers() {
        Decision::Allow
    } else {
        Decision::Deny(Why::Right(said::ADMINISTRATORS))
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T, cratarr_core::app::error::ToggleError> {
    Ok(cratarr_core::run::spawn_blocking(f).await.map_err(|e| anyhow::anyhow!("{e}"))??)
}

/// The record's kept cover now set to `to` (none: let go), the one set aside kept as a candidate; the library built so every
/// surface and the device's covers feed take the new stamp at once. Its stamp now, as the served library shows it: what a cover's
/// Change answers, asked through core's notices on Records' handle (OWN-1 S4, S6).
pub fn set_cover(catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>, records: &cratarr_discography::app::discography_db::DiscographyDb, record: i64, to: Option<cratarr_discography::discography_catalogue::covers::Cover>) -> Result<Option<String>> {
    let cat = catalogue;
    // S11: the new one kept and the one before set aside in one transaction on the catalogue's file, all or nothing.
    cat.file().write_blocking(|tx| {
        let before = match &to {
            Some(c) => cat.keep_cover(tx, record, c)?,
            None => cat.drop_cover(tx, record)?,
        };
        if let Some(b) = before {
            cat.set_aside_cover(tx, record, &b)?;
        }
        Ok(())
    })?;
    let notices = records.notices();
    notices.library_changed(cratarr_core::run::job::ByHand::hand_edit().into())?;
    Ok(notices.cover_stamp(&cratarr_domain::ids::served::record(record)))
}

impl cratarr_base::app::commands::Command for PickCover {
    type Result = Option<String>;

    fn kind(&self) -> cratarr_domain::change::ChangeKind {
        cratarr_domain::change::ChangeKind::Cover
    }

    fn decide(&self, v: &cratarr_domain::can::Viewer) -> cratarr_domain::can::Decision {
        administers(v)
    }

    fn plan<'a>(&'a self, _v: &'a cratarr_domain::can::Viewer) -> cratarr_base::app::commands::Boxed<'a, Result<cratarr_base::app::commands::Plan<Option<String>>, cratarr_core::app::error::ToggleError>> {
        Box::pin(async move {
            let (cat, record) = (self.catalogue.clone(), self.record);
            let before = blocking(move || cat.kept_cover(record)).await?.filter(cratarr_discography::discography_catalogue::covers::Cover::chosen);
            if self.picture.is_none() && before.is_none() {
                return Ok(cratarr_base::app::commands::Plan::Nothing(None));
            }
            let data = PickData { record, before: before.map(|b| (b.source, b.at)), picked: self.picture.is_some() };
            Ok(cratarr_base::app::commands::Plan::Change(cratarr_base::app::commands::Planned {
                object: cratarr_domain::ids::served::record(record),
                name: if self.picture.is_some() { "Cover changed".into() } else { "Cover reset".into() },
                data: serde_json::to_value(data).map_err(|e| anyhow::anyhow!("{e}"))?,
            }))
        })
    }

    fn apply<'a>(
        &'a self,
        v: &'a cratarr_domain::can::Viewer,
        id: cratarr_domain::change::ChangeId,
        _planned: &'a cratarr_base::app::commands::Planned,
    ) -> cratarr_base::app::commands::Boxed<'a, Result<cratarr_base::app::commands::Applied<Option<String>>, cratarr_core::app::error::ToggleError>> {
        Box::pin(async move {
            let at = cratarr_core::app::moment::now_secs();
            let cover = self.picture.as_ref().map(|(bytes, source)| cratarr_discography::discography_catalogue::covers::Cover {
                mime: cratarr_media::serve::art::sniff(bytes).to_string(),
                bytes: bytes.clone(),
                source: source.clone(),
                who: Some(v.account.clone()).filter(|a| !a.is_empty()).map(AccountId::from_raw) /* I2: incoming next */,
                at,
                how: cratarr_discography::discography_catalogue::covers::HAND.to_string(),
                run: None,
                change: Some(id.0),
            });
            let (catalogue, records, record) = (self.catalogue.clone(), self.records.clone(), self.record);
            let print = blocking(move || set_cover(&catalogue, &records, record, cover)).await?;
            Ok(cratarr_base::app::commands::Applied { result: print, rev: None, records: vec![record] })
        })
    }
}

/// Whether the chosen cover now is what a cover's Change `id` left: its own pick, or no choice after its Reset.
fn left_by(d: &PickData, id: i64, now: Option<&cratarr_discography::discography_catalogue::covers::Cover>) -> bool {
    match now {
        Some(n) => d.picked && n.change == Some(id),
        None => !d.picked,
    }
}

/// A cover's Undo: the cover shown before back (a candidate set aside, or none), where the store still holds what the Change left.
pub struct CoverKind {
    pub catalogue: std::sync::Arc<cratarr_store::catalogue::Catalogue>,
    pub records: std::sync::Arc<cratarr_discography::app::discography_db::DiscographyDb>,
}

impl cratarr_base::app::commands::Undoable for CoverKind {
    fn kind(&self) -> cratarr_domain::change::ChangeKind {
        cratarr_domain::change::ChangeKind::Cover
    }

    fn may(&self, v: &cratarr_domain::can::Viewer, _c: &cratarr_domain::change::Change) -> cratarr_domain::can::Decision {
        administers(v)
    }

    fn shows<'a>(&'a self, c: &'a cratarr_domain::change::Change) -> cratarr_base::app::commands::Boxed<'a, Result<cratarr_base::app::commands::Shows, cratarr_core::app::error::ToggleError>> {
        Box::pin(async move {
            let d: PickData = serde_json::from_str(&c.data).map_err(|e| anyhow::anyhow!("{e}"))?;
            let cat = self.catalogue.clone();
            let record = d.record;
            let now = blocking(move || cat.kept_cover(record)).await?.filter(cratarr_discography::discography_catalogue::covers::Cover::chosen);
            Ok(if left_by(&d, c.id.0, now.as_ref()) { cratarr_base::app::commands::Shows::Applied } else { cratarr_base::app::commands::Shows::NotApplied })
        })
    }

    fn undo<'a>(
        &'a self,
        _path: &'a cratarr_base::app::commands::Commands,
        c: &'a cratarr_domain::change::Change,
        _by: &'a cratarr_domain::can::Viewer,
        _parts: Option<&'a [String]>,
    ) -> cratarr_base::app::commands::Boxed<'a, Result<cratarr_base::app::commands::Undone, cratarr_base::app::commands::Failed>> {
        use cratarr_domain::change::Refusal;
        use cratarr_base::app::commands::Failed;
        Box::pin(async move {
            let d: PickData = serde_json::from_str(&c.data).map_err(|e| Failed::Error(anyhow::anyhow!("{e}").into()))?;
            let (catalogue, records, record, before) = (self.catalogue.clone(), self.records.clone(), d.record, d.before.clone());
            let (data, id) = (d.clone(), c.id.0);
            let changed = cratarr_core::run::spawn_blocking(move || -> Result<bool> {
                let cat = &catalogue;
                // A change on top (another pick, a Reset, a Replace's kept cover since) changes nothing (CP5).
                let now = cat.kept_cover(record)?.filter(cratarr_discography::discography_catalogue::covers::Cover::chosen);
                if !left_by(&data, id, now.as_ref()) {
                    return Ok(false);
                }
                let back = match &before {
                    Some((source, at)) => Some(cat.candidate_cover(record, source, *at)?.ok_or_else(|| anyhow::anyhow!("its cover before is no longer kept"))?),
                    None => None,
                };
                set_cover(&catalogue, &records, record, back)?;
                Ok(true)
            })
            .await
            .map_err(|e| Failed::Error(anyhow::anyhow!("{e}").into()))?
            .map_err(|e| Failed::Error(e.into()))?;
            if !changed {
                return Err(Failed::Refused(Refusal::ChangedSince(None)));
            }
            Ok(cratarr_base::app::commands::Undone { rev: None, redo: None, records: vec![record] })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_candidates_hosts_are_fetched() {
        assert!(allowed("https://i.discogs.com/abc/rs:fit/x.jpg"));
        assert!(allowed("https://coverartarchive.org/release/1/front"));
        assert!(allowed("https://ia800.us.archive.org/x.jpg"));
        assert!(!allowed("http://i.discogs.com/x.jpg"), "https only");
        assert!(!allowed("https://evil.example/x.jpg"));
        assert!(!allowed("https://i.discogs.com.evil.example/x.jpg"));
        assert!(!allowed("https://localhost/x.jpg"));
    }

    #[test]
    fn an_upload_is_a_picture_of_a_size_a_flac_can_carry() {
        assert!(uploaded(b"not a picture").unwrap_err().to_string().contains("JPEG, PNG or WebP"));
        assert!(uploaded(&vec![0xFF; MOST_BYTES + 1]).unwrap_err().to_string().contains("too large"));
        assert!(kind_of(&[0xFF, 0xD8, 0xFF, 0x00, 0x01]).unwrap_err().to_string().contains("not an image"), "a JPEG's mark, no picture");
    }
}
