//! The served library's build: the catalogue's files made into the library devices browse, whole or what changed, as an extension
//! trait on the library. Here, as it reads both the catalogue and the records, and nothing lower does.

#[cfg(test)]
#[path = "library_ja_tests.rs"]
mod ja_tests;
#[cfg(test)]
#[path = "library_mtc_tests.rs"]
mod mtc_tests;
#[cfg(test)]
#[path = "library_wm_tests.rs"]
mod wm_tests;
use cratarr_domain::ids::{AlbumGroup, FolderKey};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

use cratarr_index::serve::copies::Copy;
use cratarr_domain::settings::LibraryKind as Kind;
use cratarr_index::serve::copies::copy_for;
use cratarr_index::serve::copies::in_order;
use cratarr_index::serve::copies::keeping;
use cratarr_domain::ids::served as ids;
use cratarr_store::catalogue::normalise::FolderRules;
use cratarr_store::catalogue::Say;
use cratarr_catalogue::catalogue_ext::served::ServedRow;
use cratarr_store::catalogue::vote_of;
// SE2: the library's tables are the served's, made in its library crate.
use cratarr_index::schema::LAYOUT;
// The trigram tables by name: read by the tests and their helpers alone.
#[cfg(any(test, feature = "test-utils"))]
use cratarr_index::schema::TRIGRAMS;

/// What a build's own write did to the catalogue's print (`served_fingerprint`): the print just before it and just after, both read
/// in the write's own transaction, so no other write lies between them (one writer: `Store::write_blocking`). The library notes the
/// print it was asked with and exactly these moves (`settle_and_build`), so its own writes owe it no build and another's still do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnWrite {
    pub before: String,
    pub after: String,
}

/// The print a build notes: the one it was asked with (`asked`, `Library::change`'s), each part its own writes moved (`own`, each read
/// in its write's transaction) taken as that write left it, where the asked print held that part as the write found it. A part another
/// write moved meanwhile stays as asked, so the next check still owes a build for it (never hidden); a write of the build's own on a
/// part another moved too costs one build more, never one less. The catalogue's print reads as the library's parts from `files` on.
fn with_own_writes(asked: &str, own: &[OwnWrite]) -> String {
    let as_print = |served: &str| -> String {
        let (files, analyses) = served.split_once(" analysis ").unwrap_or((served, ""));
        format!(" files {files} | analysis {analyses}")
    };
    let mut parts: Vec<(&'static str, String)> = print_parts(asked).into_iter().map(|(name, text)| (name, text.to_string())).collect();
    for w in own {
        let (before, after) = (as_print(&w.before), as_print(&w.after));
        let (before, after) = (print_parts(&before), print_parts(&after));
        let part = |of: &[(&'static str, &str)], name: &str| of.iter().find(|p| p.0 == name).map(|p| p.1.to_string());
        for (name, text) in parts.iter_mut() {
            let name: &str = name;
            if name == PRINT_PARTS[0].1 {
                continue;
            }
            let (was, now) = (part(&before, name), part(&after, name));
            if was != now && was.as_deref() == Some(text.as_str()) && let Some(now) = now {
                *text = now;
            }
        }
    }
    parts.into_iter().map(|(_, text)| text).collect()
}

/// One folder of the catalogue as the library reads it: its id there and its files.
pub struct FolderRows {
    pub folder: FolderKey,
    /// The folder as Cratarr sees it; a song's `path` is this and its place in it.
    pub root: String,
    pub rows: Vec<ServedRow>,
}

/// The build's one turn (OWN-1 S7): the top takes it before it settles the records and holds it until the build after them is done,
/// so no other build reads or settles in between. Only `Library::turn` makes one; the build's halves are its own, and its finish
/// ends it.
pub struct BuildTurn<'a> {
    lib: &'a Library,
    /// Named to the memory watch with the half it is at, a build whole or only where it changed.
    work: cratarr_core::memwatch::Work,
    _one: std::sync::MutexGuard<'a, ()>,
}

/// How the top settles a build's albums before the build goes on (OWN-1 S7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settle {
    /// A record unsettled or a stray to split: every album given its record (`Catalogue::assign_records_own`).
    Assign,
    /// Every record settled: what the albums' files name and credit kept, so a retag shows (R4, `Catalogue::keep_files_names_own`).
    Keep,
}

/// What the top's settling did (OWN-1 S7): its write's move of the catalogue's print, and, where records were given (their files
/// marked anew), how far the marks go after them: the build then reads its rows again and clears those marks too (S4.14).
pub struct Settled {
    pub own: OwnWrite,
    pub upto: Option<i64>,
}

/// What a build read before the records are settled (OWN-1 S7): the albums the top settles, how, and what the build goes on from.
/// Only a turn's `prepare` makes one.
pub struct BuildPlan {
    rules: FolderRules,
    marks: cratarr_catalogue::changed_files::Changed,
    copies: Vec<cratarr_catalogue::catalogue_ext::served::AlbumCopy>,
    settle: Settle,
    read: BuildRead,
}

impl BuildPlan {
    /// How the top settles these albums.
    pub fn settle(&self) -> Settle {
        self.settle
    }

    /// The albums the top settles, ranked by their libraries' kinds.
    pub fn copies(&self) -> &[cratarr_catalogue::catalogue_ext::served::AlbumCopy] {
        &self.copies
    }
}

/// What a build read: the folders the marks reach (S4.14), or every row.
pub enum BuildRead {
    Marked { dirs: BTreeSet<(FolderKey, String)>, rows: BTreeMap<(FolderKey, String), Vec<ServedRow>>, folders: Vec<FolderRows>, roots: Vec<(FolderKey, String)> },
    Whole { folders: Vec<FolderRows> },
}

/// What a build of files Cratarr wrote read before the top joins their new tracks to their albums' records (OWN-1 S7). Only a
/// turn's `prepare_update` makes one.
pub struct UpdatePlan {
    rules: FolderRules,
    dirs: BTreeSet<(FolderKey, String)>,
    roots: Vec<(FolderKey, String)>,
    join: Option<Vec<cratarr_catalogue::catalogue_ext::served::AlbumCopy>>,
}

impl UpdatePlan {
    /// The albums whose new tracks the top joins to their records, by vote alone; none where every track has one.
    pub fn to_join(&self) -> Option<&[cratarr_catalogue::catalogue_ext::served::AlbumCopy]> {
        self.join.as_deref()
    }
}

impl BuildTurn<'_> {
    /// The build's first half: what it is built from read, and the albums the top settles (`Library::prepare`).
    pub fn prepare(&self, cat: &cratarr_store::catalogue::Catalogue, rules: &FolderRules, marks: cratarr_catalogue::changed_files::Changed) -> Result<BuildPlan> {
        self.work.now("reading");
        let plan = self.lib.prepare(cat, rules, marks);
        self.work.now("settling the records");
        plan
    }

    /// The build's second half, once the top settled `plan`'s albums (`Library::finish`); the turn ends with it.
    pub fn finish(self, cat: &cratarr_store::catalogue::Catalogue, plan: BuildPlan, settled: Settled, print: &str) -> Result<(bool, usize)> {
        self.work.now("writing");
        self.lib.finish(cat, plan, settled, print)
    }

    /// The first half of building the files Cratarr wrote again (`Library::prepare_update`); none where nothing is to be built.
    pub fn prepare_update(&self, cat: &cratarr_store::catalogue::Catalogue, rules: &FolderRules, paths: &[std::path::PathBuf]) -> Result<Option<UpdatePlan>> {
        self.work.now("reading the files written");
        self.lib.prepare_update(cat, rules, paths)
    }

    /// Its second half, once the top joined their new tracks (`Library::finish_update`); the turn ends with it.
    pub fn finish_update(self, cat: &cratarr_store::catalogue::Catalogue, plan: UpdatePlan) -> Result<usize> {
        self.work.now("writing the files written");
        self.lib.finish_update(cat, plan)
    }
}

/// Every folder's rows, a reader for each read, never kept across the build: it gives the catalogue's records and names (its writer)
/// in between, and a store with no readers of its own (in memory) reads on that writer.
fn read_every(cat: &cratarr_store::catalogue::Catalogue) -> Result<Vec<FolderRows>> {
    cat.folders()
        .iter()
        .map(|(folder, root)| {
            let rows = cratarr_catalogue::catalogue_ext::served::served_rows(&*cat.reader()?, folder, cat.gains())?;
            Ok(FolderRows { folder, root: root.display().to_string(), rows })
        })
        .collect::<Result<Vec<_>>>()
}

/// A number at the start of a tag ("3/12" is 3).
/// A song's ReplayGain (decision 0035): from its analysis once it has one (every track levelled the same way), else
/// from the file's own tags (`REPLAYGAIN_*`; Opus's `R128_*`, which count from -23 LUFS in 1/256 dB, so 5 dB more for
/// ReplayGain's -18). The album's from its tracks' analyses once all have one, else the same way from the tags.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Gains {
    pub track_gain: Option<f64>,
    pub track_peak: Option<f64>,
    pub album_gain: Option<f64>,
    pub album_peak: Option<f64>,
}

/// "-6.53 dB", "+1.2 dB", "0.988": the number at the start.
fn decibels(v: &str) -> Option<f64> {
    let t = v.trim();
    let end = t.find(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '+' | '.'))).unwrap_or(t.len());
    t[..end].parse::<f64>().ok().filter(|x| x.is_finite())
}

fn r128(v: &str) -> Option<f64> {
    v.trim().parse::<i32>().ok().map(|q| f64::from(q) / 256.0 + 5.0)
}

pub(super) fn gains(r: &ServedRow) -> Gains {
    let tag_track = || r.first("replaygain_track_gain").and_then(decibels).or_else(|| r.first("r128_track_gain").and_then(r128));
    let tag_album = || r.first("replaygain_album_gain").and_then(decibels).or_else(|| r.first("r128_album_gain").and_then(r128));
    let peak = |name: &str| r.first(name).and_then(decibels).filter(|p| *p > 0.0);
    let (track_gain, track_peak) = match &r.analysis {
        Some(a) => (Some(f64::from(a.track_gain_db)), Some(f64::from(a.track_peak))),
        None => (tag_track(), peak("replaygain_track_peak")),
    };
    let (album_gain, album_peak) = match r.analysis.as_ref().and_then(|a| a.album) {
        Some((g, p)) => (Some(f64::from(g)), Some(f64::from(p))),
        None => (tag_album(), peak("replaygain_album_peak")),
    };
    Gains { track_gain, track_peak, album_gain, album_peak }
}

/// A song's tempo (decision 0035): the file's own BPM tag, else its analysis' when that is sure enough.
pub(super) fn bpm_of(r: &ServedRow) -> Option<u32> {
    r.first("bpm")
        .and_then(leading_number)
        .or_else(|| r.analysis.as_ref().and_then(|a| a.bpm).map(|b| b.round()).filter(|b| *b > 0.0).map(|b| b as u32))
}

/// The record's track count a song's tags say (0.14): TRACKNUMBER's "05/06", else its total (Vorbis TRACKTOTAL or
/// TOTALTRACKS; lofty splits ID3v2's TRCK and MP4's trkn into the number and the total).
fn total_of(r: &ServedRow) -> Option<u32> {
    r.first("tracknumber").and_then(|v| v.split_once('/')).and_then(|(_, t)| leading_number(t)).or_else(|| r.first("totaltracks").and_then(leading_number))
}

/// What a song shows and is grouped by.
struct Song<'a> {
    row: &'a ServedRow,
    folder: FolderKey,
    title: String,
    artist_credit: Option<String>,
    album: String,
    /// Whether a file of its folder's album names it (its ALBUM a value after the one tag rule, WM.3): one that names none says
    /// nothing of its record's title (WM.5 (b)).
    album_named: bool,
    /// Its ALBUM was a site's stamp alone (WM.16): no vote in its folder's album.
    stamped: bool,
    /// It names no album or no artist, and no MusicBrainz album id (MTC-8): gathered by its folder, and no vote in its folder's
    /// album where other files name one.
    silent: bool,
    /// Whether it speaks for its record (T-COU-1, T-COU-17): a file Cratarr placed, while as placed, has no vote in its folder's
    /// album and is no source of its record's facts or picture (COU.1, COU.3, T-COU-15).
    speaks: bool,
    album_artist: String,
    album_artists: Vec<String>,
    /// Its credit as its files give it (NAMES.20's inputs): its ARTIST line, names and ids, and its album artist where it names one
    /// (none where no ALBUMARTIST: COU.10), each as its library's rules split it.
    files_credit: cratarr_domain::credited::FilesCredit,
    album_credit: Option<cratarr_domain::credited::FilesCredit>,
    /// The track's credited artists, worked out (F54's `credit_parts` over its ordered list: a placeholder part never an artist),
    /// each with the id its file pairs it with: its served artists, by name and id.
    credited: Vec<cratarr_domain::credits::Entry>,
    /// The album artist as the raw tags give it, settled with the folder's album as `album_artist` is: what the tag hash and the
    /// persistent ids read, so no group or id moves by the tag rule (T-WM-2).
    raw_album_artist: String,
    /// The record its album is (`songs_of`) and that record's id: what most of its group's tracks hold, so a stray shows
    /// with the album its file lies in.
    record: i64,
    album_id: String,
    /// What gathers one folder's files of an album: the hash of its tags, the folder in front, its id until 0.16.
    group: AlbumGroup,
    /// The same as it is (or would be) in Music, folder 0: what the first start finds what was kept by it through (N5).
    album_base: AlbumGroup,
    genres: Vec<String>,
}

/// A fact field's first value through the one tag rule (WM.1, WM.2): a site's stamp is none, one beside a value is cut.
pub(crate) fn fact(row: &ServedRow, name: &str) -> Option<String> {
    let field = cratarr_rules::hygiene::Field::of(name)?;
    row.all(name).find_map(|v| cratarr_rules::hygiene::value(field, v).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()))
}

/// An artist field's shown value: its values through the one tag rule (`fact`'s), then the spelling it shows of them (issue #4,
/// SF4, `names::shown_spelling`). What gathers and ids read stays the raw first value (T-WM-2).
fn shown_fact(row: &ServedRow, name: &str) -> Option<String> {
    let field = cratarr_rules::hygiene::Field::of(name)?;
    let values: Vec<String> =
        row.all(name).filter_map(|v| cratarr_rules::hygiene::value(field, v).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())).collect();
    cratarr_rules::names::shown_spelling(&values.iter().map(String::as_str).collect::<Vec<_>>())
}

fn song<'a>(row: &'a ServedRow, folder: FolderKey, rules: &FolderRules) -> Song<'a> {
    use cratarr_rules::hygiene::{Field, value};
    // OBJ5: a track's title by the one rule (its name, else its file's), as every surface names it; a stamp is no name (WM.2).
    let title = cratarr_rules::names::track_title(row.first("title"), &row.rel);
    // A list's values as the library splits them, each through the one tag rule: a list whose values are all stamps is a list
    // the file doesn't have (WM.3), and the next field speaks.
    let raw = |list: &str, text: &str| {
        let from = if row.all(list).next().is_some() { list } else { text };
        rules.values(folder, from, &row.all(from).map(str::to_string).collect::<Vec<_>>())
    };
    let cleaned = |name: &str| -> Vec<String> {
        let Some(field) = Field::of(name) else { return Vec::new() };
        let values = rules.values(folder, name, &row.all(name).map(str::to_string).collect::<Vec<_>>());
        values.iter().filter_map(|v| value(field, v)).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect()
    };
    let list = |list: &str, text: &str| {
        let values = cleaned(list);
        if values.is_empty() { cleaned(text) } else { values }
    };
    // SCENARIOS-JA: the ARTISTS as every reader takes them: a join of the others no source backs, out (its ids one for one).
    let artist_ids: Vec<String> =
        row.all("musicbrainz_artistid").flat_map(|v| v.split([';', '/', ','])).map(|v| v.trim().to_lowercase()).filter(|v| !v.is_empty()).collect();
    let artists = rules.artists_listed(list("artists", "artist"), &artist_ids, &fact(row, "artist").unwrap_or_default());
    // OBJ5, NAMES.23: the credit by the one formatter over the artists the file names (`credit_text`), never its ARTIST text raw
    // ("Commodo / Alfa Mist" is two artists' credit, "Commodo & Alfa Mist").
    // CRED.27: as an ordered list, each artist with the phrase the line prints after it ("Rowan Fell feat. Oda Brenn"), a separator
    // never; the title's guest featured after them (CRED.24 (p2)); F54's placeholder featuring no one.
    let line = fact(row, "artist").unwrap_or_default();
    let keep = rules.encoding(folder).artist_keep.clone();
    let artist_credit = cratarr_domain::credits::credit_line(&line, &artists, Some(title.as_str()), &keep);
    // The album artist as the file credits it, else the song's artist.
    // Issue #4 (SF4): its plain spelling where the field gives one name two ways, a lone sort form turned round.
    let album_artist = shown_fact(row, "albumartist").or_else(|| artist_credit.clone()).unwrap_or_else(|| UNKNOWN_ARTIST.into());
    // CRED.24 (p21): the album artists joined by a bare "/", apart where their ids or their line say a list.
    let album_ids: Vec<String> =
        row.all("musicbrainz_albumartistid").flat_map(|v| v.split([';', '/', ','])).map(|v| v.trim().to_lowercase()).filter(|v| !v.is_empty()).collect();
    let mut album_artists = cratarr_domain::list_values::listed_apart(&list("albumartists", "albumartist"), &album_ids, &fact(row, "albumartist").unwrap_or_default());
    // NAMES.20's inputs: the file's credit and its album artist as it names them, and the track's credited artists by F54's rule.
    let ids_of = |field: &str| -> Vec<String> {
        row.all(field).flat_map(|v| v.split([';', '/', ','])).map(|v| v.trim().to_lowercase()).filter(|v| !v.is_empty()).collect()
    };
    let files_credit = cratarr_domain::credited::FilesCredit { line: line.clone(), names: artists.clone(), ids: ids_of("musicbrainz_artistid"), title: Some(title.clone()) };
    let album_credit = fact(row, "albumartist")
        .or_else(|| (!album_artists.is_empty()).then(|| cratarr_rules::names::credit_text(&album_artists.iter().map(|n| (n.as_str(), None)).collect::<Vec<_>>())))
        .map(|line| cratarr_domain::credited::FilesCredit { line, names: album_artists.clone(), ids: album_artist_ids(row), title: None });
    let credited = cratarr_domain::credited::worked(&files_credit, &keep, &[], None).0;
    if album_artists.is_empty() {
        album_artists = if artists.is_empty() { vec![album_artist.clone()] } else { artists.clone() };
    }
    let named_album = fact(row, "album");
    // Its ALBUM as the file holds it, raw: a stamp alone there has no vote (WM.16).
    let raw_album = row.first("album").is_some_and(|a| !a.trim().is_empty());
    let stamped = named_album.is_none() && raw_album;
    let album_named = named_album.is_some();
    let album = named_album.unwrap_or_else(|| "[Unknown Album]".into());
    // What gathers a folder's files and what persistent ids read stay the raw tags' (T-WM-2): no group or id moves by the rule.
    let raw_artists = raw("artists", "artist");
    let raw_named: Vec<&str> = raw_artists.iter().map(String::as_str).collect();
    let raw_named: Vec<(&str, Option<&str>)> = raw_named.iter().map(|n| (*n, None)).collect();
    let raw_credit = Some(cratarr_rules::names::credit_text(&raw_named)).filter(|c| !c.is_empty()).or_else(|| row.first("artist").map(str::to_string));
    let raw_album_artist = row.first("albumartist").map(str::to_string).or(raw_credit).unwrap_or_else(|| UNKNOWN_ARTIST.into());
    // A copy Cratarr placed is gathered by its placing folder, never by its tags (COU.17, T-COU-16); a file it placed into a copy, as
    // placed, by its folder, never by its tags: its folder's album takes it (`one_album_per_folder`), and alone it is its own (COU.1,
    // COU.2).
    // MTC-8: a file naming no album or no artist, and no MusicBrainz album id, says nothing that could gather it with another
    // folder's: its folder gathers it (a disc folder's parent), never what its tags leave out.
    let names_release = row.first("musicbrainz_albumid").is_some_and(|v| !v.trim().is_empty());
    let names_artist = !artists.is_empty() || fact(row, "albumartist").is_some() || !artist_ids.is_empty() || !album_artist_ids(row).is_empty();
    let silent = !names_release && (!album_named || !names_artist);
    let group = match (&row.placed, row.told) {
        (Some(dir), _) => AlbumGroup::from_raw(format!("placed:{}:{dir}", folder.number())),
        (None, Some(_)) => AlbumGroup::from_raw(format!("placed:{}:{}", folder.number(), cratarr_domain::dir_of(&row.rel))),
        (None, None) if silent => AlbumGroup::from_raw(format!("folder:{}:{}", folder.number(), cratarr_domain::track_place::record_folder(&row.rel))),
        (None, None) => ids::album(|t| row.first(t), &raw_album_artist, folder),
    };
    let album_base = ids::album(|t| row.first(t), &raw_album_artist, cratarr_domain::ids::FolderKey::of_row(0));
    let genres = rules.values(folder, "genre", &row.all("genre").map(str::to_string).collect::<Vec<_>>());
    Song {
        row,
        folder,
        title,
        artist_credit,
        album,
        album_named,
        stamped,
        silent,
        speaks: row.told.is_none(),
        album_artist,
        album_artists,
        files_credit,
        album_credit,
        credited,
        raw_album_artist,
        record: 0,
        album_id: String::new(),
        group,
        album_base,
        genres,
    }
}

/// What these files say, cheaply: when it differs from what the library was built from, it is built again (tests;
/// the server checks the catalogue itself, `change` and `settle_and_build`).
#[cfg(any(test, feature = "test-utils"))]
pub fn fingerprint(folders: &[FolderRows]) -> String {
    let mut h = md5::Md5::default();
    use md5::Digest;
    for f in folders {
        h.update(f.folder.number().to_le_bytes());
        for r in &f.rows {
            h.update(r.rel.as_bytes());
            h.update(r.track.unwrap_or(0).to_le_bytes());
            h.update(r.mtime.to_le_bytes());
            h.update(r.size.to_le_bytes());
        }
    }
    format!("{:x}", h.finalize())
}

/// What served asks of the library.
pub trait ServedLibrary {
    /// Every name these rows credit that no id settles has its id, a new one given by the catalogue (a track's own artist the files
    /// name with nothing else: a guest's). What is kept is good for life, so the catalogue is asked only for a name not among it, and
    /// a restart, which keeps nothing, asks once. A name its MusicBrainz id or its record's credit settles is no name to give an id
    /// by (MATCH.3: no artist is made of a spelling the files pair with another's id, "Manitoba" beside Caribou's).
    fn credit<'r>(&self, cat: &cratarr_store::catalogue::Catalogue, rows: impl Iterator<Item = (FolderKey, &'r ServedRow)>, rules: &FolderRules) -> Result<()>;

    /// Until the words store hands genres other than the library's (FINDINGS-SF). A hand-over while none waits is not lost.
    fn genres_handed(&self) -> tokio::sync::futures::Notified<'_>;

    /// What changed since the library was built (a cheap check: the catalogue's counts and sums), and the print to
    /// build it with. Blocking.
    fn change(&self, cat: &cratarr_store::catalogue::Catalogue, rules: &FolderRules) -> Result<(Change, String)>;

    /// The build's one turn (OWN-1 S7): see `BuildTurn`. Blocking while another build holds it.
    fn turn(&self) -> BuildTurn<'_>;

    /// The first half of bringing the library up to the catalogue (0.9.8; OWN-1 S7): what it is built from read, and the albums the
    /// top settles before the second half (`finish`). From the catalogue's marks (`marks`, the top's, read first) where they can be
    /// trusted (S4.14), else every row. Blocking, the build's turn held.
    fn prepare(&self, cat: &cratarr_store::catalogue::Catalogue, rules: &FolderRules, marks: cratarr_catalogue::changed_files::Changed) -> Result<BuildPlan>;

    /// The second half (0.9.8; OWN-1 S7), once the top settled `plan`'s albums (`settled`), `print` (from `change`) noted as what it
    /// was built from, with the settling's own write. From the marks, the folders they reach; else only the albums of the files that
    /// changed (`update_rows`), unless what it is built from besides its files changed (`context`: the rules, the folders, a new
    /// catalogue), or that fails; then the whole of it. Whether it was built whole, and how many folders were built again. Blocking,
    /// the build's turn held.
    fn finish(&self, cat: &cratarr_store::catalogue::Catalogue, plan: BuildPlan, settled: Settled, print: &str) -> Result<(bool, usize)>;

    /// The search hits the rule confirms or lets go of (SCENARIOS-RV AC1-AC11): every one at the first build since it opened (0.19.9's
    /// first start judges what was kept before), then the records of this build's copies (AC3's Keep, AC9's retag). A failure is
    /// logged and tried again at the next build; the build goes on.
    fn confirm_hits(&self, cat: &cratarr_store::catalogue::Catalogue, tracks: &[i64]);

    /// NAMES.25: the records now served under other artist ids than `before`'s, owed to the change log.
    fn owe_moved(&self, cat: &cratarr_store::catalogue::Catalogue, before: &BTreeMap<i64, BTreeSet<String>>) -> Result<()>;

    /// S4.14: the library built from the catalogue's marks up to `upto` (noted, so the next build may trust them), and those
    /// marks cleared: a file marked since keeps its later mark.
    fn marks_built(&self, cat: &cratarr_store::catalogue::Catalogue, upto: i64) -> Result<()>;

    /// Whether the library was built from the catalogue's marks before (S4.14): built before they began (the first build after
    /// the upgrade, a library built afresh) it was not, and what changed in between is found by comparing every row.
    fn built_from_marks(&self) -> bool;

    /// S4.14: the library built again where the catalogue's marks say its files changed, reading those folders' rows alone, not
    /// the library's every row; why not where the marks cannot be trusted, and the build goes on as before (built whole, or what
    /// changed found by comparing every row): the context changed, the library not built from the marks before, a record
    /// unsettled or a stray to split (`assign_records` reads every copy), or a third of the folders or more marked. Followed
    /// first to their albums' whole reach (a record over CD1 and CD2 read whole before its copies are judged); the albums whose
    /// facts, covers or credited artists changed added as `update_rows` adds them (`finish_marked`). Its first half: the folders read,
    /// and the albums whose files' names the top keeps before the second (OWN-1 S7). Blocking, the build's turn held.
    fn prepare_marked(
        &self,
        cat: &cratarr_store::catalogue::Catalogue,
        rules: &FolderRules,
        marks: &cratarr_catalogue::changed_files::Changed,
        context: &str,
        roots: &[(FolderKey, String)],
    ) -> Result<std::result::Result<(Vec<cratarr_catalogue::catalogue_ext::served::AlbumCopy>, BuildRead), &'static str>>;

    /// The marked build's second half (S4.14; OWN-1 S7), once the top kept what its albums' files name: the folders the marks reach
    /// built again, with those whose albums' facts, covers or credited artists changed. How many. Blocking, the build's turn held.
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    fn finish_marked(
        &self,
        cat: &cratarr_store::catalogue::Catalogue,
        rules: &FolderRules,
        dirs: BTreeSet<(FolderKey, String)>,
        rows: &BTreeMap<(FolderKey, String), Vec<ServedRow>>,
        folders: Vec<FolderRows>,
        roots: &[(FolderKey, String)],
        tracks: &[i64],
    ) -> Result<usize>;

    /// The folders of the albums whose kept facts or cover files changed, or that credit an artist gone, moved to another
    /// MusicBrainz id or with other aliases (`update_rows`' own reasons besides their rows), from the library's own tables. Blocking.
    fn dirs_whose_facts_changed(&self, covers: &Covers) -> Result<BTreeSet<(FolderKey, String)>>;

    /// The kept facts albums are built with besides their files, as they are now.
    fn facts(&self) -> Facts;

    /// Builds the whole library from these files; `covers`, each folder's cover files (`catalogue::cover_prints`).
    fn build_with(&self, folders: &[FolderRows], rules: &FolderRules, covers: &Covers) -> Result<()>;

    /// Builds again only the albums of the files that changed since they were built (0.9.8, the owner: a fix, a cover,
    /// a Renumber showed only after a whole build, half a minute on the NAS): each file keeps the print of the row it
    /// was built from, each album its kept facts' and cover files'; the folders where any differs, or a file came or
    /// went, are built again, with every folder their albums reach. The number of folders built again. Blocking.
    fn update_rows(&self, folders: &[FolderRows], rules: &FolderRules, covers: &Covers) -> Result<usize>;

    /// Builds again the albums of the folders `dirs` holds (of library folders), and of every folder those albums and their
    /// tracks reach, from their files now (`rows_of`). An album goes whole, as which copy plays can change with any of them.
    /// A track's other files are followed too, whichever album they lie in: a track has one row in `songs`, so a record left
    /// out would keep that row and the write would break `songs.id`, and what is built must be what a whole build gives.
    /// The number of folders built again. Blocking.
    fn rebuild_dirs(
        &self,
        dirs: BTreeSet<(FolderKey, String)>,
        rows_of: &mut dyn FnMut(FolderKey, &str) -> Result<Vec<ServedRow>>,
        roots: &HashMap<FolderKey, &str>,
        rules: &FolderRules,
        covers: &Covers,
    ) -> Result<usize>;

    /// Each file as built: (folder, rel) → its folder, album and the print of its row.
    fn built_files(&self) -> Result<HashMap<(FolderKey, String), BuiltFile>>;

    /// Each album as built, one row a record: what its print was made from, and the copy that plays by the rule that chose it.
    fn built_albums(&self) -> Result<Vec<BuiltAlbum>>;

    /// The first half of building again just the albums of files Cratarr wrote itself (0.9.8: a fix, a cover, a Renumber, a tempo, a
    /// track added; OWN-1 S7): their folders read from the catalogue alone, so they show at once, and the albums whose new tracks the
    /// top joins to their records before the second half (`finish_update`). None where the library is not built from the catalogue as
    /// it is now in all else (its next check builds it), or the files lie in no folder. Blocking, the build's turn held.
    fn prepare_update(&self, cat: &cratarr_store::catalogue::Catalogue, rules: &FolderRules, paths: &[std::path::PathBuf]) -> Result<Option<UpdatePlan>>;

    /// The second half (0.9.8; OWN-1 S7), once the top joined their new tracks: their folders built again. How many. Blocking, the
    /// build's turn held.
    fn finish_update(&self, cat: &cratarr_store::catalogue::Catalogue, plan: UpdatePlan) -> Result<usize>;

    /// Every album lacking something the library requires (the owner, 2026-10-24): its cover, year, genre, album
    /// artist, a track number, a source (`sourced`: the albums whose record holds a reference, `Catalogue::sourced_records`;
    /// issue #3), or its files' MusicBrainz release (its match offered, no word).
    fn lacking(&self, sourced: &std::collections::HashSet<String>) -> Result<Vec<Lacks>>;

    /// One album's lacks (0.9.8: a fix applied looks at its own album, not the whole library); none where it lacks
    /// nothing, or is not there.
    fn lacks_of(&self, album: &str, sourced: &std::collections::HashSet<String>) -> Result<Option<Lacks>>;
}

impl ServedLibrary for Library {
    fn credit<'r>(&self, cat: &cratarr_store::catalogue::Catalogue, rows: impl Iterator<Item = (FolderKey, &'r ServedRow)>, rules: &FolderRules) -> Result<()> {
        // NAMES.25: the records' credits and the MusicBrainz ids' holders, read at every build path alike, so each serves one id.
        let credits = cat.served_credits().context("reading the records' credits")?;
        let names = credited_artists(rows, rules, &credits);
        *self.credits().lock().unwrap_or_else(|p| p.into_inner()) = credits;
        let known = |artists: &HashMap<String, i64>| names.iter().all(|n| artists.contains_key(&cratarr_domain::identity::artist_key(n)));
        if !known(&self.artists().lock().unwrap_or_else(|p| p.into_inner())) {
            // Merged into what is kept (S4.14: a build where it changed credits a part of the rows, never replacing it from them).
            let given = cat.file().write_blocking(|cat_tx| cat.artists_for(cat_tx, &names)).context("giving the artists their ids")?;
            self.artists().lock().unwrap_or_else(|p| p.into_inner()).extend(given);
        }
        Ok(())
    }

    fn genres_handed(&self) -> tokio::sync::futures::Notified<'_> {
        self.genres_handed_field().notified()
    }

    fn change(&self, cat: &cratarr_store::catalogue::Catalogue, rules: &FolderRules) -> Result<(Change, String)> {
        let served = cratarr_catalogue::catalogue_ext::served::served_fingerprint(&*cat.reader()?)?;
        // The analyses' part is the fingerprint's tail (`… analysis <count>/<sum of when>`).
        let (files, analyses) = served.split_once(" analysis ").unwrap_or((served.as_str(), ""));
        // The folders by their paths, not how many: a library renamed changes no file, and what was built lists it by the path it had.
        let songs = format!(
            "catalogue {} {:?} {} kinds {:?} rules {:x} files {}",
            cat.generation(),
            cat.folders(),
            format!("{} originals {}", self.added_print(), self.originals_print()),
            self.kinds(),
            {
                use md5::Digest;
                md5::Md5::digest(serde_json::to_string(rules)?.as_bytes())
            },
            files
        );
        Ok(change_between(self.built_from().as_deref(), &songs, analyses))
    }

    fn turn(&self) -> BuildTurn<'_> {
        // Named once it has its turn: one waiting for it holds no memory.
        let one = self.building().lock().unwrap_or_else(|p| p.into_inner());
        BuildTurn { lib: self, work: cratarr_core::memwatch::work("library build"), _one: one }
    }

    fn prepare(&self, cat: &cratarr_store::catalogue::Catalogue, rules: &FolderRules, marks: cratarr_catalogue::changed_files::Changed) -> Result<BuildPlan> {
        // SCENARIOS-JA's backings, read once for the build: every reader of a file's ARTISTS below takes them with the rules.
        let rules = rules.clone().with_backed(cat.join_backing().context("reading what backs a joined artist")?);
        let roots_now: Vec<(FolderKey, String)> = cat.folders().iter().map(|(folder, root)| (folder, root.display().to_string())).collect();
        let context_now = context(&cat.generation(), &roots_now, &self.kinds(), &rules)?;
        // S4.14: a build from the marks that fails is marks not trusted, every row compared as `update_rows` failing builds whole: a
        // failure that would come again at every build (albums reaching further than it follows) never stops the library. `finish`
        // does the same for its second half.
        let declined = match self.prepare_marked(cat, &rules, &marks, &context_now, &roots_now) {
            Ok(Ok((copies, read))) => return Ok(BuildPlan { rules, marks, copies, settle: Settle::Keep, read }),
            Ok(Err(why)) => why,
            Err(e) => marks_failed(&e),
        };
        *self.declined().lock().unwrap_or_else(|p| p.into_inner()) = Some(declined);
        tracing::info!(target: "library", marked = marks.files.len(), why = declined, "built by comparing every row, not from the marks");
        cat.reading_albums();
        let folders = read_every(cat)?;
        // New tracks get their records first, and strays their albums': what the library lists is what a record is.
        let mut copies = album_copies(&folders, &rules);
        let kinds = self.kinds();
        copies.iter_mut().for_each(|a| a.rank = keeping(kind_in(&kinds, a.folder).0));
        // A row with no record is not served, so a build going on without them would take those albums off the lists, and note itself
        // as up to date: a record unsettled or a stray to split has every album given its record first.
        let settle = if cat.records_unsettled() || copies.iter().any(|a| a.split) { Settle::Assign } else { Settle::Keep };
        Ok(BuildPlan { rules, marks, copies, settle, read: BuildRead::Whole { folders } })
    }

    fn finish(&self, cat: &cratarr_store::catalogue::Catalogue, plan: BuildPlan, settled: Settled, print: &str) -> Result<(bool, usize)> {
        let BuildPlan { rules, marks, copies, read, .. } = plan;
        // The copies' tracks, whose search hits are judged once they hold their records (`confirm_hits`), in either build.
        let tracks: Vec<i64> = copies.iter().flat_map(|a| a.tracks.iter().map(|t| t.0)).collect();
        drop(copies);
        let rules = &rules;
        // The settling's write to the catalogue, as it moved the print: noted with the print asked, never another's.
        let own = [settled.own];
        let mut folders = match read {
            BuildRead::Marked { dirs, rows, folders, roots } => match self.finish_marked(cat, rules, dirs, &rows, folders, &roots, &tracks) {
                Ok(dirs) => {
                    *self.declined().lock().unwrap_or_else(|p| p.into_inner()) = None;
                    self.set_built_from(&with_own_writes(print, &own))?;
                    self.marks_built(cat, marks.upto)?;
                    self.marked().fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    return Ok((false, dirs));
                }
                // S4.14: as in `prepare`, its failure is marks not trusted: every row read and compared below, the albums the top
                // kept as they are (none unsettled, or the marks would not have been trusted).
                Err(e) => {
                    *self.declined().lock().unwrap_or_else(|p| p.into_inner()) = Some(marks_failed(&e));
                    read_every(cat)?
                }
            },
            BuildRead::Whole { folders } => folders,
        };
        // The marks this build clears: those its rows were read after.
        let mut upto = marks.upto;
        // A row says its record, and `row_src` prints it: built from rows read before, a track given one by the settling would build
        // without it, and build again at the next pass. Read again after it, the marks it made are built too.
        if let Some(after) = settled.upto {
            upto = after;
            // The first read let go before the second: side by side they are two of every row.
            folders.clear();
            folders = read_every(cat)?;
        }
        // As for records: a new name has its id before anything written names it.
        self.credit(cat, folders.iter().flat_map(|f| f.rows.iter().map(move |r| (f.folder, r))), rules)?;
        self.confirm_hits(cat, &tracks);
        let covers = cratarr_catalogue::catalogue_ext::served::cover_prints(&*cat.reader()?)?;
        let roots: Vec<(FolderKey, String)> = folders.iter().map(|f| (f.folder, f.root.clone())).collect();
        let context = context(&cat.generation(), &roots, &self.kinds(), rules)?;
        // NAMES.25: the records this build serves under other artist ids are owed to the change log, so a synced device learns of
        // each once (no reset). Only records served before: a library built afresh owes nothing.
        let served_before = self.served_artists_by_record()?;
        let (whole, dirs) = if self.built_context().as_deref() != Some(context.as_str()) {
            self.build_with(&folders, rules, &covers)?;
            (true, 0)
        } else {
            match self.update_rows(&folders, rules, &covers) {
                Ok(n) => (false, n),
                Err(e) => {
                    tracing::warn!(target: "library", reason = %format!("{e:#}"), "the changed albums could not be built alone: built whole");
                    self.build_with(&folders, rules, &covers)?;
                    (true, 0)
                }
            }
        };
        self.set_built_context(&context)?;
        self.set_built_from(&with_own_writes(print, &own))?;
        self.owe_moved(cat, &served_before)?;
        self.marks_built(cat, upto)?;
        Ok((whole, dirs))
    }

    fn confirm_hits(&self, cat: &cratarr_store::catalogue::Catalogue, tracks: &[i64]) {
        use std::sync::atomic::Ordering;
        let every = !self.hits_judged().swap(true, Ordering::SeqCst);
        let over = if every { crate::discography_catalogue::holding::ConfirmOver::Every } else { crate::discography_catalogue::holding::ConfirmOver::Tracks(tracks) };
        if let Err(e) = cat.confirm_paired(over, &self.kinds()) {
            if every {
                self.hits_judged().store(false, Ordering::SeqCst);
            }
            tracing::warn!(target: "library", reason = %format!("{e:#}"), "the search hits could not be judged");
        }
    }

    fn owe_moved(&self, cat: &cratarr_store::catalogue::Catalogue, before: &BTreeMap<i64, BTreeSet<String>>) -> Result<()> {
        let changed: Vec<i64> =
            self.served_artists_by_record()?.into_iter().filter(|(record, now)| before.get(record).is_some_and(|was| was != now)).map(|(record, _)| record).collect();
        if !changed.is_empty() {
            cat.file().write_blocking(|cat_tx| cat.owe_records(cat_tx, &changed)).context("owing the records served under other artist ids")?;
        }
        Ok(())
    }

    fn marks_built(&self, cat: &cratarr_store::catalogue::Catalogue, upto: i64) -> Result<()> {
        self.library_file().owned::<cratarr_core::db::marks::Served>().write_blocking(|tx| Ok(tx.execute("INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)", params![BUILT_MARKS, upto.to_string()])?))?;
        cat.file().write_blocking(|cat_tx| cat.clear_changed(cat_tx, upto)).context("clearing what changed of the files, built")
    }

    fn built_from_marks(&self) -> bool {
        self.plain_reader().and_then(|db| db.query_row("SELECT 1 FROM meta WHERE key = ?1", [BUILT_MARKS], |_| Ok(())).optional().ok().flatten()).is_some()
    }

    fn prepare_marked(
        &self,
        cat: &cratarr_store::catalogue::Catalogue,
        rules: &FolderRules,
        marks: &cratarr_catalogue::changed_files::Changed,
        context: &str,
        roots: &[(FolderKey, String)],
    ) -> Result<std::result::Result<(Vec<cratarr_catalogue::catalogue_ext::served::AlbumCopy>, BuildRead), &'static str>> {
        if !self.built_from_marks() {
            return Ok(Err("not built from the marks before"));
        }
        if self.built_context().as_deref() != Some(context) {
            return Ok(Err("what it is built from besides its files changed"));
        }
        if cat.records_unsettled_held() {
            return Ok(Err("a record its files hold is unsettled"));
        }
        let root_of: HashMap<FolderKey, &str> = roots.iter().map(|(folder, root)| (*folder, root.as_str())).collect();
        let mut dirs: BTreeSet<(FolderKey, String)> =
            marks.files.iter().filter(|(folder, _)| root_of.contains_key(&FolderKey::of_row(*folder))).map(|(folder, rel)| (FolderKey::of_row(*folder), cratarr_domain::dir_of(rel).to_string())).collect();
        let built_dirs: i64 = self.reader()?.query_row("SELECT count(*) FROM (SELECT DISTINCT folder, dir FROM copy_files)", [], |r| r.get(0))?;
        if (dirs.len() as i64).saturating_mul(3) > built_dirs {
            return Ok(Err("a third of the folders or more marked"));
        }
        // Their albums' whole reach, each folder's rows read once.
        let mut rows: BTreeMap<(FolderKey, String), Vec<ServedRow>> = BTreeMap::new();
        for _ in 0..8 {
            for (folder, dir) in dirs.iter().filter(|d| !rows.contains_key(*d)).cloned().collect::<Vec<_>>() {
                let read = cat.served_rows_in(folder, &dir)?;
                rows.insert((folder, dir), read);
            }
            let refs: Vec<(FolderKey, &ServedRow)> = rows.iter().flat_map(|((folder, _), rs)| rs.iter().map(move |r| (*folder, r))).collect();
            let mut albums: BTreeSet<String> = album_ids(&refs, rules);
            albums.extend(self.built_albums_in(&dirs)?);
            let tracks: BTreeSet<String> = refs.iter().filter_map(|(_, r)| r.track).map(cratarr_rules::ids::song).collect();
            let reach: BTreeSet<(FolderKey, String)> = self.dirs_of(&albums, &tracks)?.into_iter().filter(|(folder, _)| root_of.contains_key(folder)).collect();
            if reach.is_subset(&dirs) {
                break;
            }
            dirs.extend(reach);
        }
        // As the whole build judges them, these copies alone: a stray to split is the whole build's (`assign_records`).
        let folders: Vec<FolderRows> = roots
            .iter()
            .map(|(folder, root)| FolderRows {
                folder: *folder,
                root: root.clone(),
                rows: rows.iter().filter(|((f, _), _)| f == folder).flat_map(|(_, rs)| rs.iter().cloned()).collect(),
            })
            .filter(|f| !f.rows.is_empty())
            .collect();
        let mut copies = album_copies(&folders, rules);
        if copies.iter().any(|a| a.split) {
            return Ok(Err("a stray to split"));
        }
        let kinds = self.kinds();
        copies.iter_mut().for_each(|a| a.rank = keeping(kind_in(&kinds, a.folder).0));
        Ok(Ok((copies, BuildRead::Marked { dirs, rows, folders, roots: roots.to_vec() })))
    }

    fn finish_marked(
        &self,
        cat: &cratarr_store::catalogue::Catalogue,
        rules: &FolderRules,
        mut dirs: BTreeSet<(FolderKey, String)>,
        rows: &BTreeMap<(FolderKey, String), Vec<ServedRow>>,
        folders: Vec<FolderRows>,
        roots: &[(FolderKey, String)],
        tracks: &[i64],
    ) -> Result<usize> {
        let root_of: HashMap<FolderKey, &str> = roots.iter().map(|(folder, root)| (*folder, root.as_str())).collect();
        self.credit(cat, folders.iter().flat_map(|f| f.rows.iter().map(move |r| (f.folder, r))), rules)?;
        self.confirm_hits(cat, tracks);
        drop(folders);
        let covers = cratarr_catalogue::catalogue_ext::served::cover_prints(&*cat.reader()?)?;
        let served_before = self.served_artists_by_record()?;
        dirs.extend(self.dirs_whose_facts_changed(&covers)?);
        if dirs.is_empty() {
            return Ok(0);
        }
        let built = self.rebuild_dirs(
            dirs,
            &mut |folder, dir| match rows.get(&(folder, dir.to_string())) {
                Some(read) => Ok(read.clone()),
                // A folder not among the marks' (its album's facts, cover or reach): credited as read, as `finish_update` does,
                // since a restart keeps no artist's id (NAMES.25).
                None => {
                    let read = cat.served_rows_in(folder, dir)?;
                    self.credit(cat, read.iter().map(|r| (folder, r)), rules)?;
                    Ok(read)
                }
            },
            &root_of,
            rules,
            &covers,
        )?;
        self.owe_moved(cat, &served_before)?;
        Ok(built)
    }

    fn dirs_whose_facts_changed(&self, covers: &Covers) -> Result<BTreeSet<(FolderKey, String)>> {
        let facts = self.facts();
        let mut albums: BTreeSet<String> = BTreeSet::new();
        for a in self.built_albums()? {
            if album_src(&a.id, a.release.as_deref(), a.folder, &a.dir, &facts, covers) != a.src {
                albums.insert(a.id.clone());
            }
        }
        if !facts.credits.names.is_empty() {
            albums.extend(self.albums_crediting_gone(&facts.credits.names)?);
        }
        albums.extend(self.albums_crediting_moved_ids(&facts.credits.first_mbid)?);
        albums.extend(self.albums_crediting_aliased(&facts.credits.aliases)?);
        if albums.is_empty() {
            return Ok(BTreeSet::new());
        }
        self.dirs_of(&albums, &BTreeSet::new())
    }

    fn facts(&self) -> Facts {
        Facts {
            added: self.added().lock().unwrap_or_else(|p| p.into_inner()).clone(),
            originals: self.originals().lock().unwrap_or_else(|p| p.into_inner()).clone(),
            extra_genres: self.extra_genres().lock().unwrap_or_else(|p| p.into_inner()).clone(),
            store_genres: self.store_genres().lock().unwrap_or_else(|p| p.into_inner()).clone(),
            release_types: self.release_types().lock().unwrap_or_else(|p| p.into_inner()).clone(),
            incomplete: self.incomplete().lock().unwrap_or_else(|p| p.into_inner()).clone(),
            hand: self.hand().lock().unwrap_or_else(|p| p.into_inner()).clone(),
            hand_others: self.hand_others().lock().unwrap_or_else(|p| p.into_inner()).clone(),
            artists: self.artists().lock().unwrap_or_else(|p| p.into_inner()).clone(),
            credits: self.credits().lock().unwrap_or_else(|p| p.into_inner()).clone(),
            kinds: self.kinds(),
            work_titles: self.work_titles().lock().unwrap_or_else(|p| p.into_inner()).clone(),
        }
    }

    fn build_with(&self, folders: &[FolderRows], rules: &FolderRules, covers: &Covers) -> Result<()> {
        let facts = self.facts();
        let roots: HashMap<FolderKey, &str> = folders.iter().map(|f| (f.folder, f.root.as_str())).collect();
        let rows: Vec<(FolderKey, &ServedRow)> = folders.iter().flat_map(|f| f.rows.iter().map(move |r| (f.folder, r))).collect();
        // Its memory and time step by step (S4.10, measured before it is cut up: the sizing harness), said at its end.
        let (mut steps, began) = (cratarr_core::memwatch::Steps::of("whole library build"), std::time::Instant::now());
        let mut said = Vec::new();
        let mut at = |steps: &mut cratarr_core::memwatch::Steps, step: &str| {
            steps.at(step);
            said.push(format!("{step} {} ms", began.elapsed().as_millis()));
        };
        // SE1 by type: the whole build in one write_blocking.
        self.library_file().owned::<cratarr_core::db::marks::Served>().write_blocking(|tx| {
            tx.execute_batch(
                "DELETE FROM songs; DELETE FROM song_artists; DELETE FROM albums; DELETE FROM album_artists; DELETE FROM album_extras; DELETE FROM artists;
                 DELETE FROM genres; DELETE FROM songs_fts; DELETE FROM albums_fts; DELETE FROM artists_fts; DELETE FROM artist_aliases;
                 DELETE FROM songs_tri_fts; DELETE FROM albums_tri_fts; DELETE FROM artists_tri_fts;
                 DELETE FROM copies; DELETE FROM copy_files;",
            )?;
            at(&mut steps, "deleted");
            write_albums(tx, &rows, &roots, rules, &facts, covers)?;
            at(&mut steps, "albums written");
            artists_again(tx, None, &facts.credits.names, &facts.credits.aliases, &facts.credits.first_mbid)?;
            at(&mut steps, "artists");
            albums_credited_again(tx)?;
            at(&mut steps, "credited");
            genres_again(tx)?;
            at(&mut steps, "genres");
            tx.execute_batch("UPDATE songs SET cover = (SELECT a.cover FROM albums a WHERE a.id = songs.album_id);")?;
            at(&mut steps, "covers");
            // Where each catalogue folder is, so the library can be read before the catalogue is open (decision 0032).
            let roots: Vec<(FolderKey, &str)> = folders.iter().map(|f| (f.folder, f.root.as_str())).collect();
            tx.execute("INSERT OR REPLACE INTO meta (key, value) VALUES ('roots', ?1)", [serde_json::to_string(&roots)?])?;
            Ok(())
        })?;
        at(&mut steps, "committed");
        self.built_one();
        self.library_file().owned::<cratarr_core::db::marks::Served>().write_blocking(|tx| Ok(tx.execute_batch("ANALYZE;")?))?;
        at(&mut steps, "analyzed");
        drop(at);
        tracing::info!(target: "library", times = %said.join(", "), memory = %steps.line(), "library built whole, step by step");
        Ok(())
    }

    fn update_rows(&self, folders: &[FolderRows], rules: &FolderRules, covers: &Covers) -> Result<usize> {
        let facts = self.facts();
        let now: HashMap<(FolderKey, &str), &ServedRow> =
            folders.iter().flat_map(|f| f.rows.iter().filter(|r| r.track.is_some() && r.record.is_some()).map(move |r| ((f.folder, r.rel.as_str()), r))).collect();
        let built = self.built_files()?;
        let mut dirs: BTreeSet<(FolderKey, String)> = BTreeSet::new();
        for ((folder, rel), r) in &now {
            let work_title = facts.work_titles.get(&cratarr_rules::ids::song(r.track.unwrap_or_default())).map(String::as_str);
            if built.get(&(*folder, rel.to_string())).is_none_or(|b| b.src != row_src(r, work_title)) {
                dirs.insert((*folder, cratarr_domain::dir_of(rel).to_string()));
            }
        }
        for ((folder, rel), b) in &built {
            if !now.contains_key(&(*folder, rel.as_str())) {
                dirs.insert((*folder, b.dir.clone()));
            }
        }
        // Albums whose kept facts or cover files changed. Only the copy that plays shows in `albums`, so only it is compared:
        // a cover changed in another copy changes nothing built.
        for a in self.built_albums()? {
            if album_src(&a.id, a.release.as_deref(), a.folder, &a.dir, &facts, covers) != a.src {
                dirs.extend(built.values().filter(|b| b.album == a.id).map(|b| (b.folder, b.dir.clone())));
            }
        }
        // Albums a song or the album credits to an artist no longer here (joined into another: MATCH.8, MATCH.3's ghosts; or
        // forgotten): built again, so nothing stays credited to it (3a-3). Only with the catalogue's artists to say who is here.
        if !facts.credits.names.is_empty() {
            let gone = self.albums_crediting_gone(&facts.credits.names)?;
            dirs.extend(built.values().filter(|b| gone.contains(&b.album)).map(|b| (b.folder, b.dir.clone())));
        }
        // Albums crediting an artist whose own MusicBrainz id was given or changed by no build (a lookup or a hand: an open by
        // Beyond's id, a list's read; 3a-4, 3a-3's open edge): built again, so the served artist holds it at once.
        let moved = self.albums_crediting_moved_ids(&facts.credits.first_mbid)?;
        dirs.extend(built.values().filter(|b| moved.contains(&b.album)).map(|b| (b.folder, b.dir.clone())));
        // Albums crediting an artist whose aliases changed by no build (REL.7: a source's read gave or took one): built again, so
        // search finds the artist by them at once.
        let aliased = self.albums_crediting_aliased(&facts.credits.aliases)?;
        dirs.extend(built.values().filter(|b| aliased.contains(&b.album)).map(|b| (b.folder, b.dir.clone())));
        if dirs.is_empty() {
            return Ok(0);
        }
        // Each folder's rows by where they lie, as references (S4.13): only the folders `rebuild_dirs` follows are cloned, a few
        // dozen of thousands, not every row again beside `folders` (the gate: ~90 MB a copy, a partial build held two).
        let by_dir: HashMap<(FolderKey, &str), Vec<&ServedRow>> = folders.iter().fold(HashMap::new(), |mut m, f| {
            for r in &f.rows {
                m.entry((f.folder, cratarr_domain::dir_of(&r.rel))).or_insert_with(Vec::new).push(r);
            }
            m
        });
        let roots: HashMap<FolderKey, &str> = folders.iter().map(|f| (f.folder, f.root.as_str())).collect();
        self.rebuild_dirs(dirs, &mut |folder, dir| Ok(by_dir.get(&(folder, dir)).map(|rows| rows.iter().map(|r| (*r).clone()).collect()).unwrap_or_default()), &roots, rules, covers)
    }

    #[expect(clippy::excessive_nesting, reason = "over the limit when it was set (decision 0117)")]
    fn rebuild_dirs(
        &self,
        mut dirs: BTreeSet<(FolderKey, String)>,
        rows_of: &mut dyn FnMut(FolderKey, &str) -> Result<Vec<ServedRow>>,
        roots: &HashMap<FolderKey, &str>,
        rules: &FolderRules,
        covers: &Covers,
    ) -> Result<usize> {
        // The folders' rows, and every folder their albums (as built, and as they would be now) reach.
        let mut rows: Vec<(FolderKey, ServedRow)> = Vec::new();
        let mut read: BTreeSet<(FolderKey, String)> = BTreeSet::new();
        for _ in 0..8 {
            for (folder, dir) in dirs.difference(&read).cloned().collect::<Vec<_>>() {
                rows.extend(rows_of(folder, &dir)?.into_iter().map(|r| (folder, r)));
                read.insert((folder, dir));
            }
            let refs: Vec<(FolderKey, &ServedRow)> = rows.iter().map(|(f, r)| (*f, r)).collect();
            let mut albums: BTreeSet<String> = album_ids(&refs, rules);
            albums.extend(self.built_albums_in(&dirs)?);
            let tracks: BTreeSet<String> = rows.iter().filter_map(|(_, r)| r.track).map(cratarr_rules::ids::song).collect();
            let reach = self.dirs_of(&albums, &tracks)?;
            if reach.is_subset(&dirs) {
                break;
            }
            dirs.extend(reach);
        }
        if !dirs.is_subset(&read) {
            anyhow::bail!("the albums reach further than they were followed");
        }
        // Here, not before the rows: `finish_update` gives their new names ids as it reads them.
        let facts = self.facts();
        let refs: Vec<(FolderKey, &ServedRow)> = rows.iter().map(|(f, r)| (*f, r)).collect();
        // SE1 by type: what was built of them gone and built again, in one write_blocking; marked built once it commits.
        self.library_file().owned::<cratarr_core::db::marks::Served>().write_blocking(|tx| {
            // What was built of them: their albums, and the artists they credit, go. An album goes whole, as the folders followed
            // above are every one it reaches, and is found by its files, as a file need not be a song.
            let mut touched: BTreeSet<String> = BTreeSet::new();
            let mut gone_albums: BTreeSet<String> = BTreeSet::new();
            {
                let mut in_dir = tx.prepare("SELECT DISTINCT album FROM copy_files WHERE folder = ?1 AND dir = ?2")?;
                for (folder, dir) in &dirs {
                    for album in in_dir.query_map(params![folder.number(), dir], |r| r.get::<_, String>(0))? {
                        gone_albums.insert(album?);
                    }
                }
                let mut songs = tx.prepare("SELECT n, id FROM songs WHERE album_id = ?1")?;
                let mut credits = tx.prepare("SELECT artist_id FROM song_artists WHERE song_id = ?1")?;
                let mut del_fts = tx.prepare("DELETE FROM songs_fts WHERE rowid = ?1")?;
                let mut del_tri = tx.prepare("DELETE FROM songs_tri_fts WHERE rowid = ?1")?;
                let mut del_credits = tx.prepare("DELETE FROM song_artists WHERE song_id = ?1")?;
                let mut del_song = tx.prepare("DELETE FROM songs WHERE n = ?1")?;
                let mut album_n = tx.prepare("SELECT n FROM albums WHERE id = ?1")?;
                let mut album_credits = tx.prepare("SELECT artist_id FROM album_artists WHERE album_id = ?1")?;
                let mut del_album_fts = tx.prepare("DELETE FROM albums_fts WHERE rowid = ?1")?;
                let mut del_album_tri = tx.prepare("DELETE FROM albums_tri_fts WHERE rowid = ?1")?;
                let mut del_album_credits = tx.prepare("DELETE FROM album_artists WHERE album_id = ?1")?;
                let mut del_album_extras = tx.prepare("DELETE FROM album_extras WHERE album_id = ?1")?;
                let mut del_album = tx.prepare("DELETE FROM albums WHERE id = ?1")?;
                let mut del_copies = tx.prepare("DELETE FROM copies WHERE album = ?1")?;
                let mut del_files = tx.prepare("DELETE FROM copy_files WHERE album = ?1")?;
                for album in &gone_albums {
                    let found: Vec<(i64, String)> = songs.query_map([album], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
                    for (n, id) in found {
                        for a in credits.query_map([&id], |r| r.get::<_, String>(0))? {
                            touched.insert(a?);
                        }
                        del_fts.execute([n])?;
                        del_tri.execute([n])?;
                        del_credits.execute([&id])?;
                        del_song.execute([n])?;
                    }
                    for a in album_credits.query_map([album], |r| r.get::<_, String>(0))? {
                        touched.insert(a?);
                    }
                    if let Some(n) = album_n.query_row([album], |r| r.get::<_, i64>(0)).optional()? {
                        del_album_fts.execute([n])?;
                        del_album_tri.execute([n])?;
                    }
                    del_album_credits.execute([album])?;
                    del_album_extras.execute([album])?;
                    del_album.execute([album])?;
                    del_copies.execute([album])?;
                    del_files.execute([album])?;
                }
            }
            let (written, credited) = write_albums(tx, &refs, roots, rules, &facts, covers)?;
            touched.extend(credited);
            // A name changed in the catalogue (a source's answer, the hand's: NAMES.6, NAMES.14) touches its artist though no album did.
            {
                let mut st = tx.prepare("SELECT id, name FROM artists")?;
                for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
                    let (aid, name) = row?;
                    if ids::artist_number(&aid).and_then(|a| facts.credits.names.get(&a)).is_some_and(|n| *n != name) {
                        touched.insert(aid);
                    }
                }
            }
            artists_again(tx, Some(&touched), &facts.credits.names, &facts.credits.aliases, &facts.credits.first_mbid)?;
            albums_credited_again(tx)?;
            genres_again(tx)?;
            {
                let mut cover = tx.prepare("UPDATE songs SET cover = (SELECT a.cover FROM albums a WHERE a.id = songs.album_id) WHERE album_id = ?1")?;
                for album in &written {
                    cover.execute([album])?;
                }
            }
            Ok(())
        })?;
        self.built_one();
        Ok(dirs.len())
    }

    fn built_files(&self) -> Result<HashMap<(FolderKey, String), BuiltFile>> {
        let db = self.reader()?;
        let mut st = db.prepare("SELECT folder, rel, dir, album, src FROM copy_files")?;
        let rows = st.query_map([], |r| Ok(((FolderKey::of_row(r.get(0)?), r.get(1)?), BuiltFile { folder: FolderKey::of_row(r.get(0)?), dir: r.get(2)?, album: r.get(3)?, src: r.get(4)? })))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn built_albums(&self) -> Result<Vec<BuiltAlbum>> {
        let kinds = self.kinds();
        let db = self.reader()?;
        let mut copies: HashMap<String, Vec<Copy>> = HashMap::new();
        let mut st = db.prepare("SELECT album, folder, dir, format, min_kbps, bits, rate, short, added FROM copies")?;
        let rows = st.query_map([], |r| {
            let folder = FolderKey::of_row(r.get(1)?);
            let (kind, order) = kind_in(&kinds, folder);
            Ok((r.get::<_, String>(0)?, Copy { folder, dir: r.get(2)?, kind, order, format: r.get(3)?, min_kbps: r.get(4)?, bits: r.get(5)?, rate: r.get(6)?, short: r.get(7)?, added: r.get(8)? }))
        })?;
        for row in rows {
            let (album, copy) = row?;
            copies.entry(album).or_default().push(copy);
        }
        let mut st = db.prepare("SELECT id, mbid, src FROM albums")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?)))?;
        let mut out = Vec::new();
        for row in rows {
            let (id, release, src) = row?;
            if let Some(c) = copies.get(&id).and_then(|c| copy_for(c, None, &[])) {
                out.push(BuiltAlbum { folder: c.folder, dir: c.dir.clone(), id, release, src });
            }
        }
        Ok(out)
    }

    fn prepare_update(&self, cat: &cratarr_store::catalogue::Catalogue, rules: &FolderRules, paths: &[std::path::PathBuf]) -> Result<Option<UpdatePlan>> {
        let roots_now: Vec<(FolderKey, String)> = cat.folders().iter().map(|(i, p)| (i, p.display().to_string())).collect();
        if self.built_context().as_deref() != Some(context(&cat.generation(), &roots_now, &self.kinds(), rules)?.as_str()) {
            return Ok(None);
        }
        let mut dirs = BTreeSet::new();
        for path in paths {
            if let Some((folder, root)) = roots_now.iter().find(|(_, root)| path.starts_with(root))
                && let Ok(rel) = path.strip_prefix(root)
            {
                let rel = rel.components().filter_map(|c| c.as_os_str().to_str()).collect::<Vec<_>>().join("/");
                dirs.insert((*folder, cratarr_domain::dir_of(&rel).to_string()));
            }
        }
        if dirs.is_empty() {
            return Ok(None);
        }
        // A track added here takes its album's record, so it shows as one with the rest. By vote alone: these are a few
        // folders, and a whole record's birth is the whole build's, which sees every album.
        let here = dirs.iter().map(|(folder, dir)| Ok(FolderRows { folder: *folder, root: String::new(), rows: cat.served_rows_in(*folder, dir)? })).collect::<Result<Vec<_>>>()?;
        let join = here.iter().flat_map(|f| &f.rows).any(|r| r.track.is_some() && r.record.is_none()).then(|| album_copies(&here, rules));
        Ok(Some(UpdatePlan { rules: rules.clone(), dirs, roots: roots_now, join }))
    }

    fn finish_update(&self, cat: &cratarr_store::catalogue::Catalogue, plan: UpdatePlan) -> Result<usize> {
        let UpdatePlan { rules, dirs, roots, .. } = plan;
        let rules = &rules;
        let covers = cat.cover_prints()?;
        let roots: HashMap<FolderKey, &str> = roots.iter().map(|(f, r)| (*f, r.as_str())).collect();
        // No whole build came first: a retag can bring a name no build has met, and after a restart no id is kept yet.
        let mut rows_of = |folder: FolderKey, dir: &str| -> Result<Vec<ServedRow>> {
            let rows = cat.served_rows_in(folder, dir)?;
            self.credit(cat, rows.iter().map(|r| (folder, r)), rules)?;
            Ok(rows)
        };
        self.rebuild_dirs(dirs, &mut rows_of, &roots, rules, &covers)
    }

    fn lacking(&self, sourced: &std::collections::HashSet<String>) -> Result<Vec<Lacks>> {
        self.lacks_where("", None, sourced)
    }

    fn lacks_of(&self, album: &str, sourced: &std::collections::HashSet<String>) -> Result<Option<Lacks>> {
        Ok(self.lacks_where(" WHERE al.id = ?1", Some(album), sourced)?.pop())
    }
}

/// Builds the library again from these files, unless it was built from them already. Returns whether it was
/// built. Blocking.
#[cfg(any(test, feature = "test-utils"))]
pub fn refresh(library: &Library, folders: &[FolderRows], rules: &FolderRules) -> Result<bool> {
    // The print of the files as given: a test's rows have no records until `build` gives them theirs.
    let print = fingerprint(folders);
    if library.built_from().as_deref() == Some(print.as_str()) {
        return Ok(false);
    }
    crate::serve::served_library::testing::build(library, folders, rules)?;
    library.set_built_from(&print)
}

/// Each folder's cover files, as a print (`catalogue::cover_prints`): by (library folder, folder in it).
pub type Covers = HashMap<(FolderKey, String), cratarr_catalogue::catalogue_ext::served::CoverDir>;

/// The kept facts albums are built with besides their files (`Library::set_added` and the rest).
pub struct Facts {
    added: HashMap<String, i64>,
    originals: HashMap<String, u32>,
    extra_genres: HashMap<String, Vec<String>>,
    /// The words store's genres; none before its first build, when the files', the hand's and Discogs' stand in.
    store_genres: Option<StoreGenres>,
    release_types: HashMap<String, Kept>,
    incomplete: HashMap<String, Whole>,
    hand: HashMap<String, HandFacts>,
    hand_others: HashMap<String, String>,
    artists: HashMap<String, i64>,
    credits: cratarr_index::catalogue::artists::Credits,
    kinds: Vec<(i64, Kind)>,
    /// The tracks a work names, song → title (decision 0110).
    work_titles: HashMap<String, String>,
}

impl Facts {
    /// An artist's id as served. `credit` gave every name one, so one without is a fault there: a build that went on
    /// would serve someone under no id.
    fn artist(&self, name: &str) -> Result<String> {
        self.artists.get(&cratarr_domain::identity::artist_key(name)).map(|id| ids::artist(*id)).with_context(|| format!("{name} has no id"))
    }

    /// MusicBrainz ids a file gives for a field, lower case, in order: what it pairs its names with.
    fn ids_of(row: &ServedRow, field: &str) -> Vec<String> {
        row.all(field).flat_map(|v| v.split([';', '/', ','])).map(|v| v.trim().to_lowercase()).filter(|v| !v.is_empty()).collect()
    }

    /// The artist one of an album's artist names stands for, by id (NAMES.25, NAMES.10: namesakes apart, spellings together): the
    /// record's credited artist of that name's key (a credit by a source's id or the hand's: "Glass Mirage"); else the holder of the
    /// MusicBrainz id its file pairs that name with (one id spelled two ways: Caribou and Manitoba); none else.
    fn by_album_artist(&self, s: &Song, name: &str) -> Option<i64> {
        by_album_artist_in(&self.credits, s, name)
    }

    /// An album artist's served id (NAMES.25): its record's credit or its file's id, else the artist of its name (C55's first).
    fn album_artist(&self, s: &Song, name: &str) -> Result<String> {
        match self.by_album_artist(s, name) {
            Some(id) => Ok(ids::artist(id)),
            None => self.artist(name),
        }
    }

    /// A track's credited artist's served id (F54, CRED.24; MATCH.4's track rule, T-DC3-17, NAMES.25): the holder of the MusicBrainz id
    /// its file pairs it with (one for one, R6); else, where it is one of its file's album artists, that artist as the album's is
    /// (`by_album_artist`); else the artist whose name it is, among namesakes C55's first. Never by a name where its file pairs the name
    /// with an id.
    fn credited_artist(&self, s: &Song, e: &cratarr_domain::credits::Entry) -> Result<String> {
        match credited_by_id(&self.credits, s, e) {
            Some(id) => Ok(ids::artist(id)),
            None => self.artist(&e.name),
        }
    }

    /// A track's credited entry's artists, each with the name its row keeps (MATCH.11, MATCH.12): where its record's credit is the
    /// hand's, every hand main standing for the entry's spelling, by its one name (a split's "Commodo & Alfa Mist" is Commodo and
    /// Alfa Mist); else its one artist (`credited_artist`), as the entry names it.
    fn credited_artists(&self, s: &Song, e: &cratarr_domain::credits::Entry) -> Result<Vec<(String, String)>> {
        let by_hand = by_hand_in(&self.credits, s, &e.name);
        if !by_hand.is_empty() {
            return Ok(by_hand.into_iter().map(|a| (ids::artist(a), self.credits.names.get(&a).cloned().unwrap_or_else(|| e.name.clone()))).collect());
        }
        Ok(vec![(self.credited_artist(s, e)?, e.name.clone())])
    }
}

/// The artists a record's hand credit gives a name of its files (MATCH.11, MATCH.12): every hand main standing for its spelling.
fn by_hand_in(credits: &cratarr_index::catalogue::artists::Credits, s: &Song, name: &str) -> Vec<i64> {
    let key = cratarr_domain::identity::artist_key(name);
    credits.hand.get(&s.record).map(|h| h.iter().filter(|(k, _)| *k == key).map(|(_, a)| *a).collect()).unwrap_or_default()
}

/// A file as built: its folder there, its album and its row's print.
pub struct BuiltFile {
    folder: FolderKey,
    dir: String,
    album: String,
    src: String,
}

/// A record as built: what its print was made from (`album_src`), and that print.
pub struct BuiltAlbum {
    id: String,
    release: Option<String>,
    /// The copy that plays.
    folder: FolderKey,
    dir: String,
    src: String,
}

/// A record's Discogs types.
fn discogs_types<'a>(facts: &'a Facts, album: &str) -> Option<&'a Kept> {
    facts.release_types.get(&format!("dc:{album}"))
}

/// The print of the row a song is built from: everything in it (its tags, its file, its analysis); another print, a
/// song to build again.
fn row_src(r: &ServedRow, work_title: Option<&str>) -> String {
    use md5::Digest;
    // A track a work names (decision 0110) is built again when that name changes, as when its row does.
    match work_title {
        None => format!("{:x}", md5::Md5::digest(format!("{r:?}").as_bytes())),
        Some(t) => format!("{:x}", md5::Md5::digest(format!("{r:?}\u{1f}{t}").as_bytes())),
    }
}

/// The print of a folder's cover file as the catalogue's walk kept it (`catalogue::CoverDir`): the best-named one
/// (`covers::candidate_rank`, as `art::cover_file` picks on disk), its print as `art::print_of` makes it. None where it has none.
fn kept_cover_print(covers: &Covers, folder: FolderKey, root: &str, dir: &str) -> KeptCover {
    let Some(kept) = covers.get(&(folder, dir.to_string())) else { return KeptCover::None };
    let Some((_, (name, size, at))) = kept.files.iter().filter(|f| f.1 > 0).filter_map(|f| cratarr_media::covers::candidate_rank(&f.0).map(|rank| (rank, f))).min_by_key(|(rank, _)| *rank) else {
        return KeptCover::None;
    };
    if *at < KEPT_IN_NANOS {
        return KeptCover::Ask;
    }
    KeptCover::Print(cratarr_media::serve::art::print_from(&Path::new(root).join(dir).join(name), *size, u128::try_from(*at).unwrap_or(0)))
}

/// What the catalogue's walk kept of a folder's cover file (`kept_cover_print`).
enum KeptCover {
    /// Its print, made from what was kept.
    Print(String),
    /// No cover file beside the album.
    None,
    /// Kept before 0.18 (its time in seconds): the disk is asked, as before, until the walk keeps it anew.
    Ask,
}

/// The print of what an album is built from besides its songs' rows: its kept facts (added date, original year,
/// Discogs' genres, release types, missing tracks, what is set by hand), each by the record, and the cover files of the
/// folder of the copy that plays.
fn album_src(album: &str, release: Option<&str>, folder: FolderKey, dir: &str, facts: &Facts, covers: &Covers) -> String {
    use md5::Digest;
    let said = format!(
        "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
        facts.added.get(album),
        release.and_then(|m| facts.originals.get(m)),
        facts.extra_genres.get(album),
        release.and_then(|m| facts.release_types.get(&format!("mb:{m}"))),
        discogs_types(facts, album),
        covers.get(&(folder, dir.to_string())).map(|c| &c.stamp),
        facts.incomplete.get(album),
        facts.hand.get(album),
        facts.hand_others.get(album),
        ids::record_number(album).and_then(|r| facts.credits.records.get(&r)),
        ids::record_number(album).and_then(|r| facts.credits.titles.get(&r)),
        ids::record_number(album).and_then(|r| facts.credits.pictures.get(&r)),
        // DC3a: the record's credit as it prints: its phrases and what it prints beside its artists.
        ids::record_number(album).and_then(|r| facts.credits.phrases.get(&r)),
        ids::record_number(album).and_then(|r| facts.credits.extras.get(&r)),
        // FINDINGS-SF: its genres and its songs' in the words store.
        facts.store_genres.as_ref().and_then(|g| g.albums.get(album)),
    );
    format!("{:x}", md5::Md5::digest(said.as_bytes()))
}

/// What the library is built from besides its files: the catalogue's generation, its folders and their kinds, the rules.
pub fn context(generation: &str, roots: &[(FolderKey, String)], kinds: &[(i64, Kind)], rules: &FolderRules) -> Result<String> {
    use md5::Digest;
    Ok(format!("{LAYOUT} {generation} {} {} {:x}", serde_json::to_string(roots)?, serde_json::to_string(kinds)?, md5::Md5::digest(serde_json::to_string(rules)?.as_bytes())))
}

/// The files these rows make, each folder one album (`one_album_per_folder`): the library's own grouping, records or not.
fn grouped<'a>(rows: &[(FolderKey, &'a ServedRow)], rules: &FolderRules) -> Vec<Song<'a>> {
    let mut songs: Vec<Song> = rows.iter().filter(|(_, r)| r.track.is_some()).map(|(folder, r)| song(r, *folder, rules)).collect();
    one_album_per_folder(&mut songs);
    songs
}

/// The record a group's rows say it is: the catalogue's own vote, so a list serves an album as what `assign_records` gave it.
/// Where that has no answer the group has yet to be settled, or holds nothing but other albums' tracks: the record most of
/// them hold, the lowest on a tie. A row with no record has no say here.
fn group_vote<'a>(rows: impl Iterator<Item = &'a ServedRow>) -> Option<i64> {
    let said: Vec<Say> = rows.map(|r| Say { record: r.record, free: !r.shared, back: false }).collect();
    vote_of(&said, &|_| 0).or_else(|| {
        let mut held: BTreeMap<i64, usize> = BTreeMap::new();
        said.iter().filter_map(|s| s.record).for_each(|record| *held.entry(record).or_default() += 1);
        held.into_iter().max_by_key(|(record, n)| (*n, std::cmp::Reverse(*record))).map(|(record, _)| record)
    })
}

/// The songs these rows serve, each with its record (`group_vote`). A row with no record yet is not served, and it still had
/// its say in the grouping, as `album_copies` must find the same albums.
fn songs_of<'a>(rows: &[(FolderKey, &'a ServedRow)], rules: &FolderRules) -> Vec<Song<'a>> {
    let mut songs = grouped(rows, rules);
    let mut groups: HashMap<&AlbumGroup, Vec<&ServedRow>> = HashMap::new();
    for s in &songs {
        groups.entry(&s.group).or_default().push(s.row);
    }
    let records: HashMap<AlbumGroup, i64> = groups.into_iter().filter_map(|(group, rows)| Some((group.clone(), group_vote(rows.into_iter())?))).collect();
    songs.retain_mut(|s| {
        let held = s.row.record.is_some();
        if let Some(record) = records.get(&s.group).filter(|_| held) {
            s.record = *record;
            s.album_id = ids::record(*record);
        }
        held
    });
    songs
}

/// A copy of a record as a write gathers it: the files of one folder that share a `dir`, as `copy_for` reads them.
struct Gathered<'s, 'r> {
    copy: Copy,
    /// By path.
    songs: Vec<&'s Song<'r>>,
    size: i64,
}

/// Each record's copies among these songs: a group's files are one copy, at the folder they share. So an album over CD1
/// and CD2 is one, and two groups of one record at one place are one too, as a copy's key says.
fn gather<'s, 'r>(songs: &'s [Song<'r>], kinds: &[(i64, Kind)]) -> BTreeMap<String, Vec<Gathered<'s, 'r>>> {
    let mut groups: BTreeMap<(&str, &str), Vec<&'s Song<'r>>> = BTreeMap::new();
    for s in songs {
        groups.entry((s.album_id.as_str(), s.group.as_str())).or_default().push(s);
    }
    let mut records: BTreeMap<String, BTreeMap<(FolderKey, String), Vec<&'s Song<'r>>>> = BTreeMap::new();
    for ((album, _), list) in groups {
        let dirs: Vec<&str> = list.iter().map(|s| s.row.rel.rsplit_once('/').map_or("", |(d, _)| d)).collect();
        records.entry(album.to_string()).or_default().entry((list[0].folder, common_dir(&dirs))).or_default().extend(list);
    }
    records
        .into_iter()
        .map(|(album, copies)| {
            let mut gathered: Vec<Gathered> = copies.into_iter().map(|((folder, dir), mut songs)| {
                songs.sort_by(|a, b| a.row.rel.cmp(&b.row.rel));
                // One format for the whole copy, else none (mixed).
                let formats: BTreeSet<&str> = songs.iter().filter_map(|s| s.row.format.as_deref()).collect();
                let format = (formats.len() == 1).then(|| formats.iter().next().map(|f| f.to_string())).flatten();
                let (kind, order) = kind_in(kinds, folder);
                // A copy is as good as its worst file. `None` sorts first, so one file the reader has not reached leaves the
                // copy unread, and an unread copy ranks last until it gets there.
                let copy = Copy {
                    folder,
                    dir,
                    kind,
                    order,
                    format,
                    min_kbps: songs.iter().filter_map(|s| s.row.kbps).min().map(i64::from),
                    bits: songs.iter().map(|s| s.row.bits).min().flatten().map(i64::from),
                    rate: songs.iter().map(|s| s.row.rate).min().flatten().map(i64::from),
                    short: false,
                    added: songs.iter().filter_map(|s| s.row.came).min(),
                };
                let size = songs.iter().map(|s| s.row.size).sum::<u64>() as i64;
                Gathered { copy, songs, size }
            }).collect();
            // What a record lists is every copy's.
            let tracks = |c: &Gathered| c.songs.iter().filter_map(|s| s.row.track).collect::<BTreeSet<i64>>();
            let all = gathered.iter().flat_map(tracks).collect::<BTreeSet<i64>>().len();
            gathered.iter_mut().for_each(|c| c.copy.short = tracks(c).len() < all);
            (album, gathered)
        })
        .collect()
}

/// The indexes of these copies in the order they play for most people: the row copy first, then what would play were it
/// gone. Copies given, one always does (`copy_for`, with nothing off).
fn row_order(copies: &[Gathered]) -> Vec<usize> {
    let plain: Vec<Copy> = copies.iter().map(|c| c.copy.clone()).collect();
    in_order(&plain, None).iter().filter_map(|c| plain.iter().position(|p| p == c)).collect()
}

/// Which of a track's files a build writes into `songs`: the lowest wins. The one in the record the track holds, whichever
/// album a file of it was moved into; then the first of its record's copies in `row_order` (`place`) that holds it, so the row
/// copy's where it has one, and a copy lacking the file leaves the record's list as it was; then by place, so a whole build
/// and a build of some folders write the same one.
fn written_first<'a>(s: &'a Song, place: usize) -> (bool, i64, usize, i64, &'a str) {
    (s.row.record != Some(s.record), s.record, place, s.folder.number(), s.row.rel.as_str())
}

/// Every name these rows credit, as a song reads them. One song at a time: at a real library's size a list of them is not
/// worth holding for this. A song's album artists are never settled to a name no song of that folder credits, so this holds
/// what `one_album_per_folder` leaves too.
fn credited_artists<'r>(rows: impl Iterator<Item = (FolderKey, &'r ServedRow)>, rules: &FolderRules, credits: &cratarr_index::catalogue::artists::Credits) -> BTreeSet<String> {
    rows.filter(|(_, r)| r.track.is_some())
        .flat_map(|(folder, r)| {
            let s = song(r, folder, rules);
            let mut unsettled: Vec<String> = s.credited.iter().filter(|e| credited_by_id(credits, &s, e).is_none()).map(|e| e.name.clone()).collect();
            unsettled.extend(s.album_artists.iter().filter(|a| by_album_artist_in(credits, &s, a).is_none()).cloned());
            unsettled
        })
        .collect()
}

/// A track's credited entry settled by an id (NAMES.25, MATCH.4): its MusicBrainz id's holder; else, where its own file names it as
/// album artist too (T-DC3-17), the album artist it is (`by_album_artist_in`); none: its name's artist.
fn credited_by_id(credits: &cratarr_index::catalogue::artists::Credits, s: &Song, e: &cratarr_domain::credits::Entry) -> Option<i64> {
    // The hand's credit first (F2.9-hand: hand > files).
    if let Some(&id) = by_hand_in(credits, s, &e.name).first() {
        return Some(id);
    }
    if let Some(id) = e.person.as_ref().filter(|p| p.source == "musicbrainz").and_then(|p| credits.musicbrainz.get(&p.id.trim().to_lowercase())) {
        return Some(*id);
    }
    // T-DC3-17: a name pairs only with what its own file says of it as album artist; a record's credit worked out from its other
    // files' tracks (NAMES.20's rows 3 and 4) names no one for this one by a name.
    let key = cratarr_domain::identity::artist_key(&e.name);
    let own = s.album_artists.iter().any(|a| cratarr_domain::identity::artist_key(a) == key);
    by_album_artist_in(credits, s, &e.name).filter(|_| own)
}

/// The artist one of an album's artist names stands for, by id (NAMES.25, NAMES.10: namesakes apart, spellings together): the
/// record's credited artist of that name's key (a credit by a source's id or the hand's: "Glass Mirage"); else the holder of the
/// MusicBrainz id its file pairs that name with (one id spelled two ways: Caribou and Manitoba); none else.
fn by_album_artist_in(credits: &cratarr_index::catalogue::artists::Credits, s: &Song, name: &str) -> Option<i64> {
    if let Some(&id) = by_hand_in(credits, s, name).first() {
        return Some(id);
    }
    let key = cratarr_domain::identity::artist_key(name);
    if let Some((id, _)) = credits.records.get(&s.record).and_then(|c| c.iter().find(|(_, k)| *k == key)) {
        return Some(*id);
    }
    let mbids = Facts::ids_of(s.row, "musicbrainz_albumartistid");
    let at = s.album_artists.iter().position(|n| cratarr_domain::identity::artist_key(n) == key)?;
    (mbids.len() == s.album_artists.len()).then(|| mbids.get(at).and_then(|m| credits.musicbrainz.get(m)).copied()).flatten()
}

/// An album's labels as its first file that names any names them (Vorbis LABEL, MP4's, ID3v2 TPUB read as "label"), several
/// in one value split as the crates split them, the catalogue number going with the first. Each through the one tag rule: a site's
/// stamp names no label (WM.5 (d)).
fn labels_of_album(list: &[&Song]) -> Vec<(String, String)> {
    use cratarr_rules::hygiene::{Field, value};
    let labels = |s: &Song| -> Vec<String> { s.row.all("label").filter_map(|v| value(Field::Label, v)).flat_map(|v| cratarr_rules::crates::labels_of(&v)).collect() };
    // T-COU-12: the labels most of its files name, a tie to the first in track order (COU.3: nine to one keep "Harbour Tapes").
    let Some(most) = majority(list.iter().map(|s| labels(s)).filter(|l| !l.is_empty())) else { return Vec::new() };
    let Some(s) = list.iter().find(|s| labels(s) == most) else { return Vec::new() };
    let mut names: Vec<String> = Vec::new();
    // MATCH.10 (L11): a copy's labels are one by identity's label key, not by ASCII case.
    for l in labels(s) {
        if !names.iter().any(|n| cratarr_domain::identity::same_label(n, &l)) {
            names.push(l);
        }
    }
    let catno = fact(s.row, "catalognumber").unwrap_or_default();
    names.into_iter().enumerate().map(|(i, name)| (name, if i == 0 { catno.clone() } else { String::new() })).collect()
}

/// A file's place as every door shows it (FINDINGS-SF, `track_place`): its track's in its record, else its tags', else its
/// name's.
fn place_of(row: &ServedRow) -> cratarr_domain::track_place::TrackPlace {
    use cratarr_domain::track_place::{TrackPlace, shown_place};
    let (disc, number) = cratarr_rules::hygiene::file_place(&row.rel);
    shown_place(
        row.place.map(|(disc, number)| TrackPlace { disc, number }),
        TrackPlace { disc: row.first("discnumber").and_then(leading_number), number: row.first("tracknumber").and_then(leading_number) },
        TrackPlace { disc, number },
    )
}

/// A file's place in the one order (T-COU-4): the place shown; one with no number after those with one, by path.
fn track_order(row: &ServedRow) -> (u32, bool, Option<u32>, String) {
    let place = place_of(row);
    (place.disc.unwrap_or(1), place.number.is_none(), place.number, row.rel.clone())
}

/// The value most of these name, a tie to the first named (T-COU-12: by majority, a tie to the first in track order).
/// The album artist's MusicBrainz id a record's first credited artist (`name`) is given (the owner, 2026-12-08, the Bach fix's class 2):
/// by majority of its files that speak (T-COU-3), each counting only where the album-artist name it wrote the id beside is that
/// artist's (an artist's key alike). A compilation's first credited artist is no album artist: Various Artists' id was given to
/// "Rodion & Local Suicide". `said`: each file's (album-artist id, first album-artist name). Pure.
pub(crate) fn album_artist_mbid(name: &str, said: &[(Option<&str>, Option<&str>)]) -> Option<String> {
    let key = cratarr_domain::identity::artist_key(name);
    let beside = |n: &Option<&str>| n.is_some_and(|n| cratarr_domain::identity::artist_key(n) == key);
    majority(said.iter().filter(|(_, n)| beside(n)).filter_map(|(id, _)| *id)).map(str::to_string)
}


/// A file's album artists' MusicBrainz ids, lower case, in its order.
fn album_artist_ids(row: &ServedRow) -> Vec<String> {
    row.all("musicbrainz_albumartistid").flat_map(|v| v.split([';', '/', ','])).map(|v| v.trim().to_lowercase()).filter(|v| !v.is_empty()).collect()
}

/// The albums these folders make, each as the catalogue gives it a record: the library's own grouping, so a record is
/// what a list shows. Pure.
pub fn album_copies(folders: &[FolderRows], rules: &FolderRules) -> Vec<cratarr_catalogue::catalogue_ext::served::AlbumCopy> {
    use cratarr_catalogue::catalogue::identity::Listed;
    use cratarr_catalogue::catalogue::identity::RecordFacts;
    use cratarr_domain::identity::fold;
    let rows: Vec<(FolderKey, &ServedRow)> = folders.iter().flat_map(|f| f.rows.iter().map(move |r| (f.folder, r))).collect();
    let songs = grouped(&rows, rules);
    let mut albums: BTreeMap<&AlbumGroup, Vec<&Song>> = BTreeMap::new();
    for s in &songs {
        albums.entry(&s.group).or_default().push(s);
    }
    let place = |s: &Song| (s.row.first("discnumber").and_then(leading_number), s.row.first("tracknumber").and_then(leading_number));
    let mut holding: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    let mut copies: Vec<cratarr_catalogue::catalogue_ext::served::AlbumCopy> = albums
        .into_values()
        .enumerate()
        .map(|(at, mut list)| {
            let record = group_vote(list.iter().map(|s| s.row));
            if let Some(record) = record {
                holding.entry(record).or_default().push(at);
            }
            list.sort_by(|a, b| {
                let ((ad, an), (bd, bn)) = (place(a), place(b));
                (ad.unwrap_or(1), an.unwrap_or(u32::MAX), &a.row.rel).cmp(&(bd.unwrap_or(1), bn.unwrap_or(u32::MAX), &b.row.rel))
            });
            // What its record's facts are read from (T-COU-1, T-COU-12): the files that speak, by majority, a tie to the first in track
            // order; a file Cratarr placed, as placed, says nothing.
            let speak: Vec<&Song> = list.iter().copied().filter(|s| s.speaks).collect();
            let first = speak.first().copied().unwrap_or(list[0]);
            // The file that named the album: one of a folder's that disagrees was settled to it, and its own tags say another.
            let named = speak.iter().copied().find(|s| ids::album(|t| s.row.first(t), &s.raw_album_artist, s.folder) == s.group).unwrap_or(first);
            cratarr_catalogue::catalogue_ext::served::AlbumCopy {
                facts: RecordFacts {
                    release: majority(speak.iter().filter_map(|s| s.row.first("musicbrainz_albumid")).map(|v| v.trim().to_lowercase()).filter(|v| !v.is_empty())),
                    artist: fold(&first.album_artist),
                    // A copy whose files name no album says nothing of its title (WM.5, WM.15: a stamp is no title key).
                    title: majority(speak.iter().filter(|s| s.album_named).map(|s| fold(&s.album))).unwrap_or_default(),
                    tracks: list.iter().map(|s| Listed::of(&s.title, s.row.duration_ms.unwrap_or(0) as i64)).collect(),
                },
                group: majority(speak.iter().filter_map(|s| s.row.first("musicbrainz_releasegroupid")).map(|v| v.trim().to_lowercase()).filter(|v| !v.is_empty())),
                artists: first.album_artists.clone(),
                // T-COU-3: the credit's ids are the files' by majority, never the first file's alone; a file naming none says nothing.
                artist_ids: majority(speak.iter().map(|s| album_artist_ids(s.row)).filter(|ids| !ids.is_empty())).unwrap_or_default(),
                album_credit: first.album_credit.clone().map(|c| cratarr_domain::credited::FilesCredit {
                    ids: majority(speak.iter().map(|s| album_artist_ids(s.row)).filter(|ids| !ids.is_empty())).unwrap_or_default(),
                    ..c
                }),
                track_credits: speak.iter().map(|s| s.files_credit.clone()).collect(),
                keep: rules.encoding(first.folder).artist_keep.clone(),
                labels: labels_of_album(&speak),
                title: speak.iter().find(|s| s.album_named).unwrap_or(&first).album.clone(),
                artist: first.album_artist.clone(),
                // What a record not yet had is born with (a had record's year is read through the rule, never this): its
                // files' year by the one rule, MusicBrainz's original the build's to add.
                year: cratarr_domain::year::original_year(
                    None,
                    speak.iter().filter_map(|s| s.row.first("originaldate").and_then(year_of)).min(),
                    None,
                    majority(speak.iter().filter_map(|s| s.row.first("date").and_then(year_of))),
                )
                .shown,
                tracks: list
                    .iter()
                    .filter_map(|s| {
                        let (disc, number) = place(s);
                        Some((s.row.track?, disc, number))
                    })
                    .collect(),
                files: list.iter().filter(|s| s.row.track.is_some()).map(|s| (s.folder.number(), s.row.rel.clone())).collect(),
                // A shared track stays with its record, wherever a file of it lies: that settles nothing.
                split: list.iter().any(|s| s.row.record.is_none() || (s.row.record != record && !s.row.shared)),
                // The build's to give: it knows the libraries' kinds.
                rank: 0,
                folder: first.folder,
                old_id: first.group.clone(),
                old_base: first.album_base.clone(),
                pid: ids::album_pid(|t| named.row.first(t), &named.raw_album_artist),
                silent: speak.is_empty(),
            }
        })
        .collect();
    // Albums holding one record are its copies, and copies hold the same tracks. Ids apart are a track to take, or a copy that
    // no longer is one: one disc of a double album retagged, each unanimous on the record, or a track added to one of two. Of the very
    // same release one short of the longest is as it should be, and left to say otherwise every build would read it all again.
    let held = |copies: &[cratarr_catalogue::catalogue_ext::served::AlbumCopy], i: usize| copies[i].tracks.iter().map(|t| t.0).collect::<BTreeSet<i64>>();
    for albums in holding.values().filter(|a| a.len() > 1) {
        let Some(longest) = albums.iter().copied().max_by_key(|i| copies[*i].tracks.len()) else { continue };
        let all = held(&copies, longest);
        let settled = |i: usize| {
            let mine = held(&copies, i);
            mine == all || (mine.is_subset(&all) && cratarr_catalogue::catalogue::identity::same_release(&copies[i].facts, &copies[longest].facts))
        };
        if !albums.iter().all(|i| settled(*i)) {
            albums.iter().for_each(|i| copies[*i].split = true);
        }
    }
    copies
}

/// The albums these rows make.
fn album_ids(rows: &[(FolderKey, &ServedRow)], rules: &FolderRules) -> BTreeSet<String> {
    songs_of(rows, rules).into_iter().map(|s| s.album_id).collect()
}

/// Writes the songs and albums these rows make (their artists counted apart, `artists_again`): what a whole build
/// and a build of some folders share. A record is one row in `albums` and a row in `songs` for each of its tracks, the file
/// of the copy that plays for most people where it has one; every file of every copy has its row in `copy_files`. The albums
/// written, and every artist they credit.
#[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
fn write_albums(
    tx: &Connection,
    rows: &[(FolderKey, &ServedRow)],
    roots: &HashMap<FolderKey, &str>,
    rules: &FolderRules,
    facts: &Facts,
    covers: &Covers,
) -> Result<(Vec<String>, BTreeSet<String>)> {
    // SE2: the rows are written by the served's writer, in its library crate.
    let mut out = cratarr_index::build::Rows::new(tx)?;
    let mut songs = songs_of(rows, rules);
    // A song's genres are the words store's (FINDINGS-SF, Q-SF-c): its own, else its album's. Before the store's first build, or
    // for an album it has not built yet, the hand's (0.13) over its files'.
    for s in songs.iter_mut() {
        let id = cratarr_rules::ids::song(s.row.track.unwrap_or_default());
        let stored = facts.store_genres.as_ref().and_then(|g| g.of_song(&s.album_id, &id));
        if let Some(g) = stored.cloned().or_else(|| facts.hand.get(&s.album_id).and_then(|o| o.genres.clone())) {
            s.genres = g;
        }
    }
    let records = gather(&songs, &facts.kinds);
    let orders: HashMap<&str, Vec<usize>> = records.iter().map(|(album, copies)| (album.as_str(), row_order(copies))).collect();
    // The album a song's persistent key reads (COU.9, T-COU-18): its folder's, as the files that speak and name one give it most, a
    // tie to the first by path; a file naming none, or one Cratarr placed while as placed, says nothing of it (WM.5 (b), T-COU-1).
    // Read the same way at a fresh start, where no placement is known any more.
    let key_albums: HashMap<(FolderKey, &str), (String, String)> = {
        let mut by_path: Vec<&Song> = songs.iter().collect();
        by_path.sort_by(|a, b| (a.folder, &a.row.rel).cmp(&(b.folder, &b.row.rel)));
        let mut named: HashMap<(FolderKey, &str), Vec<(String, String)>> = HashMap::new();
        for s in by_path.into_iter().filter(|s| s.row.told.is_none()) {
            let Some(album) = fact(s.row, "album") else { continue };
            let artist = fact(s.row, "albumartist").or_else(|| fact(s.row, "artist")).unwrap_or_else(|| UNKNOWN_ARTIST.to_string());
            named.entry((s.folder, cratarr_domain::dir_of(&s.row.rel))).or_default().push((album, artist));
        }
        named.into_iter().filter_map(|(at, said)| majority(said.into_iter()).map(|m| (at, m))).collect()
    };
    // A track has one row in `songs`, whichever records its files lie in: keyed by track across the whole write, not record
    // by record, or one file moved into another album stops the library building for good. Every copy's tracks, so a copy
    // lacking a file for now takes nothing from the record's list. With each the place of its copy in `row_order`.
    let mut lead: HashMap<i64, (usize, &Song)> = HashMap::new();
    for (album, copies) in &records {
        for (place, copy) in orders[album.as_str()].iter().enumerate() {
            for s in copies[*copy].songs.iter().copied() {
                let held = lead.entry(s.row.track.unwrap_or_default()).or_insert((place, s));
                if written_first(s, place) < written_first(held.1, held.0) {
                    *held = (place, s);
                }
            }
        }
    }
    let mut credited: BTreeSet<String> = BTreeSet::new();
    let mut albums: BTreeMap<String, Vec<&Song>> = BTreeMap::new();
    {
        // In the order of the rows, as every file is one of these: `n` is the library's order, and it must not turn on how a
        // record's number happens to sort.
        for s in &songs {
            let r = s.row;
            let id = cratarr_rules::ids::song(r.track.unwrap_or_default());
            let suffix = r.rel.rsplit_once('.').map(|(_, e)| e.to_lowercase());
            let g = gains(r);
            let work_title = facts.work_titles.get(&id).map(String::as_str);
            let (dir, src, bpm, length) = (cratarr_domain::dir_of(&r.rel), row_src(r, work_title), bpm_of(r), r.duration_ms.map(|d| d as i64));
            out.file(params![
                s.folder.number(),
                r.rel,
                dir,
                id,
                s.album_id,
                src,
                r.size as i64,
                suffix,
                r.kbps,
                length,
                bpm,
                g.track_gain,
                g.track_peak,
                g.album_gain,
                g.album_peak,
            ])?;
            if !lead.get(&r.track.unwrap_or_default()).is_some_and(|l| std::ptr::eq(l.1, s)) {
                continue;
            }
            // A file that names no album shows its record's (WM.3), as a file Cratarr placed, as placed, does (T-COU-1); a title set by
            // hand wins (COU.13 (d)).
            let album = if s.album_named && s.speaks { s.album.as_str() } else { facts.credits.titles.get(&s.record).map_or(s.album.as_str(), String::as_str) };
            let album = facts.hand.get(&s.album_id).and_then(|o| o.title.as_deref()).unwrap_or(album);
            // Its name (decision 0110, SCENARIOS-MN MN.1): the work it's linked to names it, else its file; chosen here once, what
            // every reader reads. Its key keeps the file's title, so its identity never moves with a name.
            let title = cratarr_domain::titles::shown_title(work_title, &s.title);
            // Its persistent key: its record's settled album and its paired track (COU.9, T-COU-18), never a placed file's own tags.
            let place = place_of(r);
            let at = (place.disc, place.number);
            // A folder none of whose files speaks and names an album (all placed and as placed): its record's stored title and credit,
            // never a placed file's own tags.
            let credit = facts.credits.records.get(&s.record).map(|names| cratarr_rules::names::credit_text(&names.iter().map(|(_, n)| (n.as_str(), None)).collect::<Vec<_>>()));
            let (key_album, key_artist) = match (key_albums.get(&(s.folder, cratarr_domain::dir_of(&r.rel))), facts.credits.titles.get(&s.record), credit.as_deref()) {
                (Some((a, b)), ..) => (a.as_str(), b.as_str()),
                (None, Some(title), Some(credit)) if !credit.is_empty() => (title.as_str(), credit),
                _ => (s.album.as_str(), s.raw_album_artist.as_str()),
            };
            let n = out.song(params![
                id,
                ids::song_key(key_artist, key_album, at, &s.title),
                s.folder.number(),
                r.rel,
                s.album_id,
                title,
                s.artist_credit,
                album,
                s.album_artist,
                // Its place, the one shown at every door (FINDINGS-SF): the key's own.
                place.number,
                place.disc,
                r.first("date").and_then(year_of),
                s.genres.first(),
                bpm,
                length,
                r.size as i64,
                suffix,
                r.kbps,
                r.born,
                r.first("musicbrainz_trackid"),
                order_name(title),
                format!("{}/{}", roots.get(&s.folder).map_or("", |r| r.trim_end_matches('/')), r.rel),
                g.track_gain,
                g.track_peak,
                g.album_gain,
                g.album_peak,
                s.genres.join("\u{1f}"),
                dir,
                src,
                total_of(r),
            ])?;
            // Found by either title (MN.4): the shown one, and the file's where it differs.
            let words = if title == s.title.as_str() { title.to_string() } else { format!("{title} {}", s.title) };
            out.song_fts(params![n, words, s.artist_credit.as_deref().unwrap_or(""), album])?;
            out.song_tri(params![n, words])?;
            // The track's credited artists by F54's rule (a placeholder part never an artist), its featured ones too (CRED.24).
            // An entry the hand split is each artist it stands for (MATCH.11).
            let mut i = 0i64;
            for e in &s.credited {
                for (aid, name) in facts.credited_artists(s, e)? {
                    out.song_artist(params![id, aid, name, i, e.role == cratarr_domain::credits::ListRole::Featuring])?;
                    credited.insert(aid);
                    i += 1;
                }
            }
            albums.entry(s.album_id.clone()).or_default().push(s);
        }
    }
    // The copy that plays for most people first, then by path: rows come in the order of a whole read or of the folders a
    // build reached, and an album's first song names it.
    let place = |s: &Song| lead.get(&s.row.track.unwrap_or_default()).map_or(0, |l| l.0);
    albums.values_mut().for_each(|list| list.sort_by(|a, b| (place(a), &a.row.rel).cmp(&(place(b), &b.row.rel))));
    for (album_id, copies) in &records {
        for c in copies {
            let tracks: BTreeSet<i64> = c.songs.iter().filter_map(|s| s.row.track).collect();
            out.copy(params![
                album_id,
                c.copy.folder.number(),
                c.copy.dir,
                c.copy.format,
                c.copy.min_kbps,
                c.size,
                c.songs.iter().filter_map(|s| s.row.came).min(),
                tracks.len() as i64,
                c.copy.bits,
                c.copy.rate,
                c.copy.short,
            ])?;
        }
    }
    for (album_id, songs) in &albums {
        let first = songs[0];
        // Its name: the first song's that names one (a copy whose files name none, or only a site's stamp, says nothing: WM.3).
        // None names it: the record's stored title (WM.3, WM.12: "Long Pier" by the rule), never "[Unknown Album]" for a record that has one.
        let album_name = facts
            .hand
            .get(album_id)
            .and_then(|o| o.title.as_deref())
            .or_else(|| songs.iter().find(|s| s.album_named && s.speaks).map(|s| s.album.as_str()))
            .or_else(|| facts.credits.titles.get(&first.record).map(String::as_str))
            .unwrap_or(first.album.as_str());
        let copies = &records[album_id];
        let row = &copies[orders[album_id.as_str()][0]];
        // What the record is: what the copy that plays for most people says, and where it says nothing, any other's, as a record must
        // not lack a year or a release because that copy came without one. Never someone's own: what one person holds changes nothing
        // others see (the owner, 2026-11-07), so a record in a main library goes by that, and one only in people's own music by the
        // first copy added, which alone speaks there.
        let only_own = copies.iter().all(|c| c.copy.kind == Kind::Own);
        let speaks = |s: &Song| s.speaks && if only_own { s.folder == row.copy.folder } else { kind_in(&facts.kinds, s.folder).0 != Kind::Own };
        let said: Vec<&Song> = songs.iter().copied().filter(|s| speaks(s)).collect();
        let spoken: Vec<&Song> = said.iter().copied().chain(copies.iter().flat_map(|c| c.songs.iter().copied()).filter(|s| speaks(s))).collect();
        let every = || spoken.iter().copied();
        // T-COU-12: the release and the year most of the files that speak name, a tie to the first in track order (COU.3).
        let release = majority(said.iter().filter_map(|s| s.row.first("musicbrainz_albumid"))).or_else(|| majority(every().filter_map(|s| s.row.first("musicbrainz_albumid"))));
        let mut years: Vec<u32> = majority(said.iter().filter_map(|s| s.row.first("date").and_then(year_of))).into_iter().collect();
        if years.is_empty() {
            years = majority(every().filter_map(|s| s.row.first("date").and_then(year_of))).into_iter().collect();
        }
        // Its year by the one rule (FINDINGS-SF, "original year, edition as detail"): the hand's (0.13), else the earliest of its
        // files' original date, its release group's first as MusicBrainz says it (0.9.5) and its files' own date; the edition's
        // own year (its files' date) kept beside it as detail. `original`: the hand's, else the earlier of the two originals.
        let files_original = every().filter_map(|s| s.row.first("originaldate").and_then(year_of)).min();
        let group_first = release.and_then(|m| facts.originals.get(m)).copied();
        let set = facts.hand.get(album_id);
        let hand_year = set.and_then(|o| o.year);
        let years_of = cratarr_domain::year::original_year(hand_year, files_original, group_first, years.iter().max().copied());
        let (album_year, edition_year) = (years_of.shown, years_of.edition);
        let original = hand_year.or([files_original, group_first].into_iter().flatten().min());
        // Its genres are the words store's (FINDINGS-SF, Q-SF-c). Before the store's first build, or for an album it has not built
        // yet: its files' (its songs', the hand's over them), else Discogs' where they were asked (0.9.5; the files never written).
        let stored = facts.store_genres.as_ref().and_then(|g| g.albums.get(album_id)).map(|a| a.genres.clone());
        let mut genres = stored.clone().unwrap_or_else(|| genres_of(said.iter().copied()));
        if genres.is_empty() && stored.is_none() {
            genres = genres_of(every());
        }
        if genres.is_empty()
            && stored.is_none()
            && let Some(g) = facts.extra_genres.get(album_id)
        {
            genres = g.clone();
        }
        let dir = &row.copy.dir;
        // Its disc count from its record's places, the ones that order it (one rule per shown fact; T-COU-4): a list's place over
        // the disc tag, every song of it, the placed ones too.
        let discs = songs.iter().filter_map(|s| place_of(s.row).disc).max().unwrap_or(1);
        // NAMES.20 (DC3a): the album's artists are its record's credit, decided by the record pass (`record_artists`), each named as
        // the catalogue keeps them, with the phrases its credit prints; a record not yet credited (a build with no catalogue), its
        // first file's album artists.
        let credit: Vec<(String, String, Option<String>)> = match facts.credits.records.get(&first.record).filter(|c| !c.is_empty()) {
            Some(credited) => {
                let phrases = facts.credits.phrases.get(&first.record);
                credited
                    .iter()
                    .enumerate()
                    .map(|(i, (artist, _))| {
                        let name = facts.credits.names.get(artist).cloned().unwrap_or_default();
                        (ids::artist(*artist), name, phrases.and_then(|p| p.get(i).cloned()).flatten())
                    })
                    .collect()
            }
            None => first.album_artists.iter().map(|name| Ok((facts.album_artist(first, name)?, name.clone(), None))).collect::<Result<_>>()?,
        };
        let extras: &[CreditExtra] = facts.credits.extras.get(&first.record).map_or(&[], Vec::as_slice);
        let line = printed(
            &credit.iter().map(|(_, name, phrase)| (name.clone(), phrase.clone())).collect::<Vec<_>>(),
            &extras.iter().map(|x| (x.after, x.role.clone(), x.name.clone(), x.phrase.clone())).collect::<Vec<_>>(),
        );
        let artist_id = credit.first().map(|(id, _, _)| id.clone()).unwrap_or_else(|| ids::artist(0));
        // Rule 8 as SPLIT narrowed it (NAMES.20's rows 3 and 4, T-NAMES-9's one test): a record credited to Various Artists over five or
        // more main track artists is a compilation; a split (one to four) is none.
        let credited_various = credit.len() == 1 && cratarr_rules::crates::various(&credit[0].1);
        let main_track_artists =
            songs.iter().flat_map(|s| s.credited.iter().filter(|e| e.role == cratarr_domain::credits::ListRole::Main).map(|e| cratarr_domain::identity::artist_key(&e.name))).collect::<BTreeSet<String>>().len();
        // The art's id: the album's, with a fingerprint of its picture (see `art`).
        let root = roots.get(&row.copy.folder).copied().unwrap_or("");
        // The record's one picture resolver (COU.11, FA14): its kept cover where chosen, else its files' (T-COU-22: a cover file, else
        // the picture inside its files that speak, in track order: a file Cratarr placed, as placed, says nothing), else a service's
        // first kept: the stamp every surface and the device's covers feed go by.
        let mut speaking: Vec<&Song> = row.songs.iter().copied().filter(|s| s.speaks).collect();
        speaking.sort_by_key(|s| track_order(s.row));
        // The folder's cover file as the catalogue's walk kept it (S4.10): the best-named one's print, the disk not read again (a whole
        // build listed every album's folder over the music's mount: 126 of its 128 s); with none beside it, the picture inside its
        // files that speak, in track order (a track opened only then: rare, as the library's rule keeps covers in and beside them).
        let files_print = match kept_cover_print(covers, row.copy.folder, root, dir) {
            KeptCover::Print(print) => Some(print),
            KeptCover::None => speaking.iter().find_map(|s| cratarr_media::serve::art::embedded_print(&Path::new(root).join(&s.row.rel))),
            // Kept in seconds, before 0.18's first walk: asked of the disk as before, once, so no print changes and changes back.
            KeptCover::Ask => {
                let at = Path::new(root).join(dir);
                speaking.iter().find_map(|s| cratarr_media::serve::art::album_print(&at, Some(&Path::new(root).join(&s.row.rel)))).or_else(|| cratarr_media::serve::art::album_print(&at, None))
            }
        };
        let kept = facts.credits.pictures.get(&first.record);
        let picture = cratarr_domain::picture::resolve(kept.map(|(_, chosen)| (if *chosen { "hand" } else { cratarr_domain::picture::FIRST }, "")), files_print.as_ref().map(|_| "files"));
        let cover = match picture.shows {
            cratarr_domain::picture::Shows::Kept => kept.map(|(p, _)| p.clone()),
            cratarr_domain::picture::Shows::Files => files_print,
            cratarr_domain::picture::Shows::None => None,
        }
        .map(|p| format!("{album_id}_{p}"));
        let duration_ms = songs.iter().filter_map(|s| s.row.duration_ms).sum::<u64>();
        let whole = facts.incomplete.get(album_id);
        let titles: Vec<&str> = songs.iter().map(|s| s.title.as_str()).collect();
        let shape = Shape {
            tracks: songs.len(),
            duration_ms,
            longest_ms: songs.iter().filter_map(|s| s.row.duration_ms).max().unwrap_or(0),
            name: album_name,
            // Rule 8 as SPLIT narrowed it (VR49 (b), (f); NAMES.20's rows 3 and 4): Various Artists over five or more track artists is
            // a compilation; a split (one to four) is none.
            various: !cratarr_domain::facts::rule_secondaries(credited_various, main_track_artists).is_empty(),
            titles: &titles,
        }
        .whole(whole);
        // The files alone type a record you have (the owner, 2026-11-21, "Files only"): a service's type is its own version in the
        // facts layer, never the answer; its secondaries join the set (`secondaries_of`).
        let (mut kind, mut type_why) = release_type_of(&shape);
        let mut type_from: Option<&str> = None;
        let mut secondary = secondaries_of(release.and_then(|m| facts.release_types.get(&format!("mb:{m}"))), discogs_types(facts, album_id), shape.various);
        if let Some(k) = set.and_then(|o| o.kind.clone()) {
            (kind, type_from, type_why) = (Some(k), Some("set"), None);
        }
        if let Some(s) = set.and_then(|o| o.secondary.clone()) {
            secondary = s;
        }
        // COU.10 (d): one compilation fact, the type's secondary, read by every surface; never a file's COMPILATION=1 alone.
        let compilation = secondary.iter().any(|s| s == "compilation");
        let n = out.album(params![
            album_id,
            album_name,
            line,
            artist_id,
            album_year,
            original,
            genres.first(),
            genres.join("\u{1f}"),
            songs.len() as i64,
            duration_ms as i64,
            row.size,
            discs,
            every().filter_map(|s| s.row.born).chain(facts.added.get(album_id).copied()).min(),
            release,
            compilation,
            order_name(album_name),
            row.copy.format,
            row.copy.min_kbps,
            cover,
            kind,
            type_from,
            secondary.join("\u{1f}"),
            album_src(album_id, release, row.copy.folder, dir, facts, covers),
            type_why,
            set.map(|o| o.set.join("\u{1f}")).unwrap_or_default(),
            whole.map(|w| w.tracks).filter(|t| *t > songs.len()).map(|t| t as i64),
            first.record,
            edition_year,
        ])?;
        out.album_fts(params![n, album_name, line])?;
        out.album_tri(params![n, album_name])?;
        // T-COU-3: the album artist's MusicBrainz id the files that speak give by majority, never the first file's alone; and only to
        // the artist named beside it (`album_artist_mbid`: never Various Artists' to a compilation's first track artist).
        let ids_said: Vec<(Option<&str>, Option<&str>)> = said.iter().map(|s| (s.row.first("musicbrainz_albumartistid"), s.album_artists.first().map(String::as_str))).collect();
        for (i, (aid, name, phrase)) in credit.into_iter().enumerate() {
            let mbid = if i == 0 { album_artist_mbid(&name, &ids_said) } else { None };
            out.album_artist(params![album_id, aid, name, i as i64, mbid, phrase])?;
            credited.insert(aid);
        }
        for (n, x) in extras.iter().enumerate() {
            out.album_extra(params![album_id, n as i64, x.after, x.role, x.name, x.artist.map(|a| ids::artist(a.number())), x.phrase])?;
        }
    }
    Ok((albums.into_keys().collect(), credited))
}

/// These songs' genres, each once, as the first to name it spells it.
fn genres_of<'s, 'r: 's>(songs: impl Iterator<Item = &'s Song<'r>>) -> Vec<String> {
    let mut genres: Vec<String> = Vec::new();
    for s in songs {
        for g in &s.genres {
            if !genres.iter().any(|x| x.eq_ignore_ascii_case(g)) {
                genres.push(g.clone());
            }
        }
    }
    genres
}

// SE2: the build's parts on the served's own tables, in its library crate.
use cratarr_index::build::{albums_credited_again, artists_again, genres_again, order_name, printed};
use cratarr_index::serve::library::BUILT_MARKS;
use cratarr_index::serve::library::Change;
use cratarr_index::serve::library::CreditExtra;
use cratarr_index::serve::library::HandFacts;
use cratarr_index::serve::library::KEPT_IN_NANOS;
use cratarr_index::serve::library::Kept;
use cratarr_index::serve::library::Lacks;
use cratarr_index::serve::library::Library;
use cratarr_index::serve::library::PRINT_PARTS;
use cratarr_index::serve::library::Shape;
use cratarr_index::serve::library::StoreGenres;
use cratarr_index::serve::library::UNKNOWN_ARTIST;
use cratarr_index::serve::library::Whole;
use cratarr_index::serve::library::change_between;
use cratarr_domain::serve::library::kind_in;
use cratarr_index::serve::library::leading_number;
use cratarr_index::serve::library::majority;
use cratarr_index::serve::library::marks_failed;
use cratarr_index::serve::library::print_parts;
use cratarr_index::serve::library::release_type_of;
use cratarr_index::serve::library::secondaries_of;
use cratarr_index::serve::library::year_of;
use cratarr_catalogue::catalogue_ext::{CatalogueChanges, CatalogueFolders, CatalogueServedRows};
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use cratarr_catalogue::catalogue_folder_rules::CatalogueFolderRules;
use crate::discography_catalogue::{CatalogueArtists, CatalogueCredits, CatalogueOwed, CatalogueReferences, CatalogueRecordRows};

/// One album per folder (Cratarr's music layout, decision 0016; gonic's model): songs of one folder whose tags disagree
/// (a date or an album artist on some tracks only) would otherwise split it into several albums. The folder's album is
/// the one most of its songs name, the first in path order on a tie, so its id still comes from the tags and survives
/// a move.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
fn one_album_per_folder(songs: &mut [Song]) {
    let dir = |s: &Song| (s.folder, s.row.rel.rsplit_once('/').map_or(String::new(), |(d, _)| d.to_string()));
    // (real votes, files, group, stamped alone): a file whose ALBUM is a site's stamp has no vote (WM.16, T-WM-10), so it never
    // wins a tie; a folder of nothing but stamped files votes as before, a file a vote.
    let mut votes: HashMap<(FolderKey, String), Vec<(usize, usize, &AlbumGroup, bool)>> = HashMap::new();
    let mut order: Vec<usize> = (0..songs.len()).collect();
    order.sort_by(|a, b| songs[*a].row.rel.cmp(&songs[*b].row.rel));
    for &i in &order {
        let s = &songs[i];
        let list = votes.entry(dir(s)).or_default();
        // A stamp has no vote (WM.16), nor a file naming no album or no artist (MTC-8), nor a file Cratarr placed, as placed
        // (COU.1, T-COU-1).
        let silent = s.stamped || s.silent || !s.speaks;
        let real = usize::from(!silent);
        match list.iter_mut().find(|(_, _, id, _)| **id == s.group) {
            Some(v) => {
                v.0 += real;
                v.1 += 1;
                v.3 &= silent;
            }
            None => list.push((real, 1, &s.group, silent)),
        }
    }
    let chosen: HashMap<(FolderKey, String), (AlbumGroup, usize)> = votes
        .into_iter()
        .map(|(d, list)| {
            let any_real = list.iter().any(|v| !v.3);
            let weight = |v: &(usize, usize, &AlbumGroup, bool)| if any_real { v.0 } else { v.1 };
            let best = list.iter().filter(|v| !any_real || !v.3).max_by(|a, b| weight(a).cmp(&weight(b)).then(std::cmp::Ordering::Greater)).map(|v| v.2.clone()).unwrap_or_default();
            (d, (best, list.len()))
        })
        .collect();
    // The album's own name and artist come from a song that named it.
    type Lead = (String, bool, String, Vec<String>, AlbumGroup, String);
    let mut lead: HashMap<AlbumGroup, Lead> = HashMap::new();
    for s in songs.iter() {
        if let Some((id, _)) = chosen.get(&dir(s))
            && *id == s.group
        {
            lead.entry(id.clone())
                .or_insert_with(|| (s.album.clone(), s.album_named, s.album_artist.clone(), s.album_artists.clone(), s.album_base.clone(), s.raw_album_artist.clone()));
        }
    }
    for s in songs.iter_mut() {
        let Some((id, kinds)) = chosen.get(&dir(s)) else { continue };
        if *kinds > 1
            && let Some((album, named, artist, artists, base, raw)) = lead.get(id)
        {
            s.group = id.clone();
            s.album_base = base.clone();
            s.album = album.clone();
            s.album_named = *named;
            s.album_artist = artist.clone();
            s.album_artists = artists.clone();
            s.raw_album_artist = raw.clone();
        }
    }
}

/// The folder several paths share ("" when none).
fn common_dir(dirs: &[&str]) -> String {
    let mut common: Option<Vec<&str>> = None;
    for d in dirs {
        let parts: Vec<&str> = d.split('/').filter(|p| !p.is_empty()).collect();
        common = Some(match common {
            None => parts,
            Some(c) => c.iter().zip(&parts).take_while(|(a, b)| a == b).map(|(a, _)| *a).collect(),
        });
    }
    common.unwrap_or_default().join("/")
}

#[cfg(any(test, feature = "test-utils"))]
#[path = "served_library_tests.rs"]
mod served_library_tests;

/// Test support of the trait's sources, beside their tests: as each source named its own.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    pub use super::served_library_tests::testing::*;
}
