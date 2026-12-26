//! `renumber`'s file name and its reading of a Discogs release, in base: a track's file name as the sheets show it, which
//! the words' writer names too, and a Discogs release's media and lengths, as records' references and Discogs read them.
//! And a record's tracks as the library has them, read as the requests' and the intake card's readers read them, and titles
//! compared as Renumber compares them. `renumber` re-exports them. And Renumber's choice of release and its discs, with a release
//! group's releases from MusicBrainz, which Health's incomplete look reads too (OWN-1 S2: Records' look names nothing of Renumber's).

use cratarr_domain::identity::same_title;
use cratarr_domain::ids::FolderKey;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::Value;
use cratarr_catalogue::catalogue_ext::CatalogueTags;

pub fn file_name(rel: &str) -> String {
    Path::new(rel).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| rel.to_string())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "RenumberRelease"))]
pub struct ReleaseFacts {
    pub title: String,
    pub format: String,
    pub country: Option<String>,
    pub year: Option<u32>,
}

/// A release's medium: its tracks' titles and lengths (s), in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Medium {
    pub format: String,
    pub tracks: Vec<(String, Option<u32>)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    /// MusicBrainz's id (none for a Discogs release).
    pub id: String,
    pub facts: ReleaseFacts,
    pub media: Vec<Medium>,
}

/// "4:05" as seconds.
pub fn duration(s: &str) -> Option<u32> {
    let mut secs = 0u32;
    for part in s.trim().split(':') {
        secs = secs * 60 + part.trim().parse::<u32>().ok()?;
    }
    (secs > 0).then_some(secs)
}

/// A Discogs tracklist position's medium: "2-5" disc 2, "B3" side B, "3" the one.
pub fn medium_of(position: &str) -> String {
    let p = position.trim();
    if let Some((d, _)) = p.split_once(['-', '.']) {
        return d.to_string();
    }
    p.chars().take_while(|c| c.is_ascii_alphabetic()).collect()
}

pub fn discogs_release(v: &Value) -> Release {
    let format = v["formats"].as_array().and_then(|f| f.first()).and_then(|f| f["name"].as_str()).unwrap_or_default().to_string();
    let mut media: Vec<(String, Medium)> = Vec::new();
    for t in v["tracklist"].as_array().into_iter().flatten().filter(|t| t["type_"].as_str().is_none_or(|k| k == "track")) {
        let key = medium_of(t["position"].as_str().unwrap_or_default());
        let track = (t["title"].as_str().unwrap_or_default().to_string(), t["duration"].as_str().and_then(duration));
        match media.last_mut() {
            Some((k, m)) if *k == key => m.tracks.push(track),
            _ => media.push((key, Medium { format: format.clone(), tracks: vec![track] })),
        }
    }
    Release {
        id: String::new(),
        facts: ReleaseFacts {
            title: v["title"].as_str().unwrap_or_default().to_string(),
            format,
            country: v["country"].as_str().map(str::to_string),
            year: v["year"].as_u64().filter(|y| *y > 0).map(|y| y as u32),
        },
        media: media.into_iter().map(|(_, m)| m).collect(),
    }
}

/// One of the album's tracks as the library has it.
#[derive(Debug, Clone)]
pub struct Track {
    pub id: String,
    pub path: PathBuf,
    /// Its catalogue folder and its path in it.
    pub place: (i64, String),
    pub file: String,
    pub title: String,
    pub secs: u32,
    pub disc: Option<u32>,
    pub track: Option<u32>,
}

/// A record's tracks to read in Cratarr's own library: one file a track, the one that plays. What writes goes by `files_in`.
pub fn tracks_of_in(library: &cratarr_index::serve::library::Library, album: &str) -> Result<(Vec<Track>, Option<String>, String, String)> {
    let (mbid, artist, name) = library.album_names(album)?.context("No such album in Cratarr's own library")?;
    let tracks = row_tracks(library, album)?;
    Ok((tracks, mbid.filter(|m| cratarr_store::userdata::is_mbid(m)), artist, name))
}

/// `tracks_of`'s reading of the `songs` rows.
fn row_tracks(lib: &cratarr_index::serve::library::Library, album: &str) -> Result<Vec<Track>> {
    let roots = lib.roots();
    lib.album_tracks(album)?
        .into_iter()
        .map(|(id, folder, rel, title, ms, disc, track)| {
            let root = roots.iter().find(|(f, _)| *f == FolderKey::of_row(folder)).map(|(_, r)| r).context("Its library is not there")?;
            Ok(Track { id, file: file_name(&rel), path: Path::new(root).join(&rel), place: (folder, rel), title, secs: (ms / 1000) as u32, disc, track })
        })
        .collect()
}

/// What a writer writes to: every file of a record, or of its copy at (catalogue folder, folder in it) alone. A track's files
/// come together, in the album's order, the one that plays first, and read as that track. A file on no track of the row copy
/// (a copy with tracks of its own, until they are taken) comes last, as its own tags say.
pub fn files_in(library: &std::sync::Arc<cratarr_index::serve::library::Library>, catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>, album: &str, at: Option<&(i64, String)>) -> Result<Vec<Track>> {
    let (lib, cat) = (library, catalogue);
    if let Some((folder, dir)) = at {
        return copy_tracks(lib, cat, album, FolderKey::of_row(*folder), dir);
    }
    let rows = row_tracks(lib, album)?;
    let roots = lib.roots();
    let mut read: std::collections::HashMap<(i64, String), Tagged> = std::collections::HashMap::new();
    let mut out = rows.clone();
    for (id, folder, rel, ms) in lib.files_of_record(album)? {
        if rows.iter().any(|t| t.place.0 == folder && t.place.1 == rel) {
            continue;
        }
        let root = roots.iter().find(|(f, _)| *f == FolderKey::of_row(folder)).map(|(_, r)| r).context("Its library is not there")?;
        out.push(match rows.iter().find(|t| t.id == id) {
            Some(t) => Track { file: file_name(&rel), path: Path::new(root).join(&rel), place: (folder, rel), secs: (ms / 1000) as u32, ..t.clone() },
            None => {
                let dir = cratarr_domain::dir_of(&rel).to_string();
                if !read.contains_key(&(folder, dir.clone())) {
                    read.insert((folder, dir.clone()), tagged(cat, FolderKey::of_row(folder), &dir)?);
                }
                by_its_tags(root, id, FolderKey::of_row(folder), rel, ms, &read[&(folder, dir)])
            }
        });
    }
    out.sort_by_key(|t| rows.iter().position(|r| r.id == t.id).unwrap_or(rows.len()));
    Ok(out)
}

/// The tracks of a record's copy at (catalogue folder, folder in it), in its order, or of the record with none named. A copy
/// that does not play has no rows in `songs`: its files and what their tags say are all there is of it.
pub fn tracks_in(library: &std::sync::Arc<cratarr_index::serve::library::Library>, catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>, album: &str, at: Option<&(i64, String)>) -> Result<(Vec<Track>, Option<String>, String, String)> {
    let Some((folder, dir)) = at else { return tracks_of_in(library, album) };
    let (mbid, artist, name) = library.album_names(album)?.context("No such album in Cratarr's own library")?;
    let tracks = copy_tracks(library, catalogue, album, FolderKey::of_row(*folder), dir)?;
    Ok((tracks, mbid.filter(|m| cratarr_store::userdata::is_mbid(m)), artist, name))
}

type Tagged = std::collections::HashMap<String, cratarr_domain::naming::Tags>;

/// What the catalogue read from a folder's files, by path.
fn tagged(cat: &cratarr_store::catalogue::Catalogue, folder: FolderKey, dir: &str) -> Result<Tagged> {
    Ok(cat.album_tags(folder, dir)?.into_iter().map(|(rel, t)| (rel, cratarr_domain::naming::Tags(t))).collect())
}

/// A file as its own tags say it: a file with no row in `songs` has nothing else.
fn by_its_tags(root: &str, id: String, folder: FolderKey, rel: String, ms: u64, tags: &Tagged) -> Track {
    let of = tags.get(&rel);
    let number = |name: &str| of.and_then(|t| t.first(name)).and_then(cratarr_index::serve::library::leading_number);
    let file = file_name(&rel);
    Track {
        id,
        path: Path::new(root).join(&rel),
        title: of.and_then(|t| t.first("title")).map_or_else(|| file.clone(), str::to_string),
        secs: (ms / 1000) as u32,
        disc: number("discnumber"),
        track: number("tracknumber"),
        file,
        place: (folder.number(), rel),
    }
}

/// `tracks_in`'s reading of a copy's files.
pub fn copy_tracks(lib: &cratarr_index::serve::library::Library, cat: &cratarr_store::catalogue::Catalogue, album: &str, folder: FolderKey, dir: &str) -> Result<Vec<Track>> {
    let root = lib.roots().into_iter().find(|(f, _)| *f == folder).map(|(_, r)| r).context("Its library is not there")?;
    let tags = tagged(cat, folder, dir)?;
    let mut tracks: Vec<Track> = lib.copy_songs(album, folder, dir)?.into_iter().map(|(id, rel, ms)| by_its_tags(&root, id, folder, rel, ms, &tags)).collect();
    tracks.sort_by(|a, b| (a.disc.unwrap_or(1), a.track, &a.place.1).cmp(&(b.disc.unwrap_or(1), b.track, &b.place.1)));
    Ok(tracks)
}

// ---- Renumber's choice of release

/// A track matches a release's when their lengths are this close (s).
const LENGTH_SLACK: i64 = 5;
/// A digital release's medium this long or longer is CD-sized (s).
const CD_SIZED_SECS: u32 = 40 * 60;

/// What a release's format is, as far as Renumber cares: its preference and its discs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Digital,
    Cd,
    /// Vinyl, cassette: sides and discs put one after another.
    Record,
    Other,
}

pub fn kind_of(format: &str) -> Kind {
    let f = format.to_ascii_lowercase();
    // MusicBrainz's "Digital Media"; Discogs' "File" ("File, FLAC, Album" in a master's versions).
    if f.contains("digital") || f.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == "file") {
        Kind::Digital
    } else if f.contains("cd") {
        Kind::Cd
    } else if f.contains("vinyl") || f.contains("cassette") || f.contains("lp") || f.contains("acetate") {
        Kind::Record
    } else {
        Kind::Other
    }
}

impl Release {
    /// Its kind: by its first medium's format (a release of mixed media is rare).
    pub fn kind(&self) -> Kind {
        self.media.first().map_or(Kind::Other, |m| kind_of(&m.format))
    }
}

/// Where each of the album's tracks is on the release (medium, position, both from 0), when every one is there: by title,
/// the closest length first.
fn place_on(tracks: &[Track], r: &Release) -> Option<Vec<(usize, usize)>> {
    let mut used = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(tracks.len());
    for t in tracks {
        let best = r
            .media
            .iter()
            .enumerate()
            .flat_map(|(m, med)| med.tracks.iter().enumerate().map(move |(p, x)| (m, p, x)))
            .filter(|(m, p, (title, secs))| {
                !used.contains(&(*m, *p))
                    && same_title(&t.title, title)
                    && secs.is_none_or(|s| t.secs == 0 || (i64::from(s) - i64::from(t.secs)).abs() <= LENGTH_SLACK)
            })
            .min_by_key(|(_, _, (_, secs))| secs.map_or(i64::MAX, |s| (i64::from(s) - i64::from(t.secs)).abs()))?;
        used.insert((best.0, best.1));
        out.push((best.0, best.1));
    }
    Some(out)
}

/// Whether a release's media are kept as discs (and why), given the group's other releases (a CD of as many media).
pub fn keeps_discs(r: &Release, group: &[Release]) -> (bool, String) {
    match r.kind() {
        Kind::Cd => (true, "CD".into()),
        Kind::Record => (false, if r.media.iter().any(|m| m.format.to_ascii_lowercase().contains("cassette")) { "Cassette".into() } else { "Vinyl".into() }),
        Kind::Digital | Kind::Other if r.media.len() > 1 => {
            let as_cd = group.iter().any(|g| g.kind() == Kind::Cd && g.media.len() == r.media.len());
            let long = r.media.iter().all(|m| m.tracks.iter().map(|(_, s)| s.unwrap_or(0)).sum::<u32>() >= CD_SIZED_SECS);
            let name = if r.kind() == Kind::Digital { "Digital" } else { "Release" };
            if as_cd || long { (true, format!("{name}, CD-sized")) } else { (false, name.to_string()) }
        }
        Kind::Digital => (true, "Digital".into()),
        Kind::Other => (true, "Release".into()),
    }
}

/// The release to number by: of those every track is on, the preferred kind first (digital, CD, record), then the one
/// closest in size to the album.
pub fn choose<'a>(tracks: &[Track], releases: &'a [Release]) -> Option<(&'a Release, Vec<(usize, usize)>)> {
    releases
        .iter()
        .filter_map(|r| place_on(tracks, r).map(|p| (r, p)))
        .min_by_key(|(r, _)| (r.kind(), r.media.iter().map(|m| m.tracks.len()).sum::<usize>().abs_diff(tracks.len())))
}

/// The discs Renumber would number the album's tracks on from these releases (0.13, Health's Disc numbers): its own
/// choice of release, and the discs only where it keeps them (a double LP stays one disc); none where no release holds
/// every track.
pub fn discs_from(tracks: &[Track], releases: &[Release]) -> Option<u32> {
    let (r, places) = choose(tracks, releases)?;
    if !keeps_discs(r, releases).0 {
        return Some(1);
    }
    Some(places.iter().map(|(m, _)| *m).collect::<std::collections::HashSet<_>>().len() as u32)
}


fn mb_release(v: &Value) -> Release {
    let media = v["media"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| Medium {
            format: m["format"].as_str().unwrap_or_default().to_string(),
            tracks: m["tracks"].as_array().into_iter().flatten().map(|t| (t["title"].as_str().unwrap_or_default().to_string(), t["length"].as_u64().map(|ms| (ms / 1000) as u32))).collect(),
        })
        .collect::<Vec<_>>();
    let format = media.first().map(|m| m.format.clone()).unwrap_or_default();
    Release {
        id: v["id"].as_str().unwrap_or_default().to_string(),
        facts: ReleaseFacts {
            title: v["title"].as_str().unwrap_or_default().to_string(),
            format: if media.len() > 1 { format!("{}× {format}", media.len()) } else { format },
            country: v["country"].as_str().map(str::to_string),
            year: v["date"].as_str().and_then(|d| d.get(..4)).and_then(|y| y.parse().ok()),
        },
        media,
    }
}


/// A release group's releases with their tracks (one call, at most 100 releases): Renumber's, and Health's incomplete look.
pub async fn group_releases(rg: &str, by: cratarr_outside::app::outside::By) -> Result<Vec<Release>> {
    let v: Value = cratarr_outside::app::musicbrainz::get(format!("https://musicbrainz.org/ws/2/release?release-group={rg}&inc=media+recordings&limit=100&fmt=json"), by)
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(v["releases"].as_array().into_iter().flatten().map(mb_release).collect())
}
