//! What the trait's methods from `store`'s `catalogue::parts::served` read of their own file, as it held it.
use cratarr_domain::ids::FolderKey;
use std::collections::HashMap;
use std::path::PathBuf;
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use cratarr_store::catalogue::normalise::FolderRules;
use cratarr_store::files::PENDING;
use cratarr_store::catalogue::PRESENT;
use cratarr_store::catalogue::PRESENT_F;
use cratarr_store::catalogue::Place;
use cratarr_store::files::READ;
use crate::catalogue::identity;
use crate::catalogue::provenance;
use cratarr_domain::dir_of;
use super::folders::line_in;
use cratarr_store::catalogue::parts::folders::InUse;
use crate::files::taken_by;
use crate::catalogue_folder_rules::CatalogueFolderRules;
use crate::catalogue::same_bytes;

/// Whether copy `f` (`files.shared`) is covered on the backup's list (C41; T2, T2b): another file holds the same bytes
/// (`same_bytes!`) and is an original itself (`shared = 0`: two copies never cover each other), in a kept library (`:kept`, a
/// JSON list of catalogue folders: the main libraries and anyone's own music, never Incoming). An original in a trash covers
/// nothing (T2b: the backup errs on the safe side); a copy whose original was replaced, rewritten, deleted or moved out since is
/// its own, and is backed up. The backup's rule alone: room has its own (`FREE_OF_ROOM`), on the same test of the same bytes.
pub const SHARED_WITH: &str = concat!(
    "f.shared = 1 AND f.track IS NOT NULL AND EXISTS (SELECT 1 FROM files o WHERE ",
    same_bytes!("o", "f"),
    " AND o.shared = 0 AND o.folder IN (SELECT value FROM json_each(:kept)))"
);

/// Whether copy `f`'s bytes are still an original's (RF5, the review of runs 11 and 12, RA1): another file holds the same bytes
/// (`same_bytes!`) and is an original itself (`shared = 0`), in a kept library (`:kept`): the backup's test (`SHARED_WITH`) asked
/// of the original, whatever the copy's own mark says. Where none does, the copy is the album's only copy of those bytes.
pub(crate) const HELD_BY_ORIGINAL: &str = concat!(
    "EXISTS (SELECT 1 FROM files o WHERE ",
    same_bytes!("o", "f"),
    " AND (o.folder, o.rel) <> (f.folder, f.rel) AND o.shared = 0 AND o.folder IN (SELECT value FROM json_each(:kept)))"
);

/// Whether own-music file `f` is free of room (AL01; R.0, the owner's Q5, Q9 and (d) "Free anywhere", OQ-R1): another file holds
/// the same bytes (`same_bytes!`), the two share their blocks as their copy said (either marked `shared`), and that file lies in
/// a main library (`:main`), or in someone's own music (`:own`) and is the one there that pays for those bytes: the original
/// (`shared = 0`), else the copy that came first, then the lowest folder. So an own copy is free while Music holds its bytes,
/// whichever came first (Q9: an original too, once Music holds a copy of it), and of own-music files holding one set of bytes
/// with no main library's among them exactly one pays. Once that other file changes or leaves (rewritten, replaced, gone, in a
/// trash, parked) the copy counts in full, whoever changed it (Q5), and is free again when it is back. A copy made on a disk
/// that could not share (`shared = 0` on both) costs its size. Room's rule alone: the backup's list reads `SHARED_WITH`.
pub const FREE_OF_ROOM: &str = concat!(
    "f.track IS NOT NULL AND EXISTS (SELECT 1 FROM files g WHERE ",
    same_bytes!("g", "f"),
    " AND (g.folder, g.rel) <> (f.folder, f.rel) AND (f.shared = 1 OR g.shared = 1)",
    " AND (g.folder IN (SELECT value FROM json_each(:main)) OR (g.folder IN (SELECT value FROM json_each(:own)) AND NOT EXISTS (SELECT 1 FROM files h WHERE ",
    same_bytes!("h", "g"),
    " AND h.folder IN (SELECT value FROM json_each(:own)) AND (h.shared, ifnull(h.came, 0), h.folder, h.rel) < (g.shared, ifnull(g.came, 0), g.folder, g.rel)))))"
);

/// Whether a folder shows nothing, or is not there: how a mount that is not up looks, and no sign its files are gone.
/// A fact field's value through the one tag rule (WM.1, WM.2; the rules crate's `hygiene`): a site's stamp is none, one beside a
/// value is cut. Any other tag as it is.
pub fn fact_value(name: &str, value: &str) -> Option<String> {
    match cratarr_rules::hygiene::Field::of(name) {
        Some(field) => cratarr_rules::hygiene::value(field, value).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
        None => Some(value.to_string()),
    }
}

/// Where a file a run wrote lies now (`Catalogue::path_now`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileNow {
    /// Under a folder in use: here.
    At(PathBuf),
    /// Under a folder parked since (its library removed, or its mount gone): not on the server.
    Away,
    /// Under no folder the catalogue has held: where it was written.
    Unheld,
}

/// An album's files in one folder as the library groups them: what [`Catalogue::assign_records`] gives a record.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlbumCopy {
    pub facts: identity::RecordFacts,
    /// The MusicBrainz release group most of its files name (`records::most_named`): with `facts.release`, its record's `files`
    /// references where it is the record's first-ranked copy.
    pub group: Option<String>,
    /// Its album artists in the order its files credit them, split as the library splits them (the first is the album's
    /// artist), and the MusicBrainz artist ids the files give them, in the same order: its record's `record_artists`, and
    /// each artist's `files` reference where there is one id for each.
    pub artists: Vec<String>,
    pub artist_ids: Vec<String>,
    /// Its credit as its files give it, NAMES.20's inputs for the record pass (`cratarr_domain::credited`): its deciding file's album
    /// artist (none where no file names one: COU.10), the credit of each of its files that speak, in track order, and the names its
    /// library keeps whole. Neither given (a copy made apart from files, a test's): `artists` and `artist_ids` are its album artist.
    pub album_credit: Option<cratarr_domain::credited::FilesCredit>,
    pub track_credits: Vec<cratarr_domain::credited::FilesCredit>,
    pub keep: Vec<String>,
    /// Its labels as its files name them, each with its catalogue number ('' none): its record's `record_labels`.
    pub labels: Vec<(String, String)>,
    /// As shown, for the record's own facts.
    pub title: String,
    pub artist: String,
    pub year: Option<u32>,
    /// In the order of `facts.tracks`: (track id, disc, number).
    pub tracks: Vec<(i64, Option<u32>, Option<u32>)>,
    /// Where each of `tracks` lies: (catalogue folder, path there).
    pub files: Vec<Place>,
    /// Worth `assign_records`' reading: a track free to move holds another record or none, or albums of one record hold
    /// different tracks.
    pub split: bool,
    /// Who keeps a record of two copies that differ, the higher first (`copies::keeping`, CR18). All alike: the track count alone.
    pub rank: u8,
    /// The catalogue folder it lies in, and what 0.15 knew it by: its tag hash there and in Music's form, and the persistent
    /// id both are the hash of. What the first start's map is made of (`Catalogue::first_records`).
    pub folder: FolderKey,
    pub old_id: cratarr_domain::ids::AlbumGroup,
    pub old_base: cratarr_domain::ids::AlbumGroup,
    pub pid: String,
    /// Every file of it Cratarr placed, as placed (T-COU-1): it speaks for no one, its record's facts are another copy's or as
    /// they were.
    pub silent: bool,
}

/// The files the library serves (0.9.7): those read, and those changed since they were read, with what was read of
/// them until they are read again (an album being retagged no longer leaves the library meanwhile; the owner,
/// 2026-10-26). `alias` is the files table's, with its dot ("f.") or none.
pub fn served(alias: &str) -> String {
    format!("({alias}state = {READ} OR ({alias}state = {PENDING} AND {alias}format IS NOT NULL))")
}

/// One file as a playlist row shows it (see `Catalogue::file_rows`): `None` where the catalogue does not know.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FileRow {
    /// The server's id of the track, when matched.
    pub track_id: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<i64>,
    /// The album artist, the disc and track number, and the (original) year: the panel's orders.
    pub album_artist: Option<String>,
    pub disc: Option<u32>,
    pub track: Option<u32>,
    pub year: Option<i32>,
    /// Its tempo (decision 0035): the BPM tag, else the analysis' (while the file is as analysed); none without a beat.
    pub bpm: Option<u32>,
}

/// One album directory as the catalogue knows it (see `Catalogue::album_facts`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AlbumFact {
    /// Relative to its folder.
    pub dir: String,
    pub tracks: u32,
    pub formats: std::collections::BTreeSet<String>,
    pub min_kbps: Option<u32>,
    /// Its files' lengths summed; `None` when any file's is unknown (as `source::total_secs`).
    pub duration_ms: Option<u64>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub artist: Option<String>,
    pub release_group: Option<String>,
}

/// One file as Insights counts it (see `Catalogue::track_rows`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackRow {
    /// Its catalogue folder: whose tag rules its tags are read by (OQ-GEN-22).
    pub folder: FolderKey,
    /// Relative to its folder; for the Music folder, the same text as a playlist line.
    pub rel: String,
    /// Upper case: "FLAC", "MP3".
    pub format: Option<String>,
    pub kbps: Option<u32>,
    pub duration_ms: Option<u64>,
    pub size: u64,
    /// (name, raw value), only the names in `TAGS`.
    pub tags: Vec<(String, String)>,
}

impl TrackRow {
    pub const TAGS: [&'static str; 9] =
        ["album", "albumartist", "albumartists", "artist", "artists", "title", "genre", "date", "originaldate"];
}

impl TrackRow {
    /// The raw values of one tag.
    pub fn tag<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.tags.iter().filter(move |(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// The artists of `field` (`artist` or `albumartist`), split per its folder's `rules`: from its list tag (`artists`,
    /// `albumartists`) when the file has one, since that names each artist apart while the text tag holds the credit
    /// as written ("King Tubby meets Lee 'Scratch' Perry", decision 0016); else from the text tag.
    pub fn artists(&self, rules: &FolderRules, field: &str) -> Vec<String> {
        let list = match field {
            "albumartist" => "albumartists",
            "artist" => "artists",
            other => other,
        };
        let from = if self.tag(list).next().is_some() { list } else { field };
        let values = self.values(rules, from);
        // SCENARIOS-JA: a track's ARTISTS as every reader takes them; CRED.24 (p19)-(p21): a list joined by a bare "/" as its ids
        // number its parts, or its text tag leads it.
        let ids = |tag: &str| -> Vec<String> { self.tag(tag).flat_map(|v| v.split([';', '/', ','])).map(|v| v.trim().to_lowercase()).filter(|v| !v.is_empty()).collect() };
        match from {
            "artists" => rules.artists_listed(values, &ids("musicbrainz_artistid"), self.tag("artist").next().unwrap_or_default()),
            "albumartists" => cratarr_domain::list_values::listed_apart(&values, &ids("musicbrainz_albumartistid"), self.tag("albumartist").next().unwrap_or_default()),
            _ => values,
        }
    }

    /// The values of one of its tags, as its folder's `rules` read them.
    pub fn values(&self, rules: &FolderRules, field: &str) -> Vec<String> {
        rules.values(self.folder, field, &self.tag(field).map(str::to_string).collect::<Vec<_>>())
    }
}

/// One file as the OpenSubsonic library reads it (see `Catalogue::served_rows`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ServedRow {
    /// Relative to its folder.
    pub rel: String,
    /// The Cratarr track id (decision 0011), once the file has one.
    pub track: Option<i64>,
    /// When the track was first seen, epoch seconds.
    pub born: Option<i64>,
    /// Upper case: "FLAC", "MP3".
    pub format: Option<String>,
    pub kbps: Option<u32>,
    pub duration_ms: Option<u64>,
    pub size: u64,
    pub mtime: i64,
    /// (name, raw value), only the names in `TAGS`, in the file's order.
    pub tags: RowTags,
    /// Its analysis (decision 0035), while the file is as it was then.
    pub analysis: Option<RowAnalysis>,
    /// Bit depth and sample rate (Hz), once reader 9 has read the file.
    pub bits: Option<u32>,
    pub rate: Option<u32>,
    /// When the file first came, epoch seconds; `born` is the track's.
    pub came: Option<i64>,
    /// The record its track is of (0100), once it has one.
    pub record: Option<i64>,
    /// Its track has another file, here or gone a while: a copy's, so it stays with its record ([`vote_of`]).
    pub shared: bool,
    /// The placing folder of the copy Cratarr placed it in (COU.18), where it lies under one: what gathers it, never its tags
    /// (COU.17, T-COU-16).
    pub placed: Option<String>,
    /// A file Cratarr placed into a record's copy (a fetched track, a better copy), while it is as placed (T-COU-17): the place on
    /// its record's list it was placed for. It has no vote in its folder's album and is no source of its record's facts or picture
    /// (COU.1, COU.3, T-COU-1, T-COU-15).
    pub told: Option<(u32, u32)>,
    /// Its track's place in its record (`tracks.disc`, `tracks.number`; COU.5, T-COU-4, T-COU-11): what every surface orders by and
    /// the served song's `track` and `discNumber` are.
    pub place: Option<(Option<u32>, Option<u32>)>,
}

/// A row's tags in the file's order: the values one after the other in one text, each with its name's place in `ServedRow::TAGS`
/// and where it ends; any other name stands before its value with a "=". A whole read holds every file's at once and a build two reads
/// (2026-12-24): as pairs of strings, 38,000 files' took 72 MB for 9 MB of text, the names said again for each file. They read and print
/// as those pairs did: a file's print is made of its row (`serve::library::row_src`), and another print builds the file again.
#[derive(Clone, Default, PartialEq)]
pub struct RowTags {
    text: String,
    ends: Vec<(u8, u32)>,
}

impl RowTags {
    /// A name not in `ServedRow::TAGS`.
    const OTHER: u8 = u8::MAX;

    /// These tags, no room kept for more.
    fn of(tags: &[(String, String)]) -> Self {
        let place = |name: &str| ServedRow::TAGS.iter().position(|t| *t == name);
        let other = |name: &str| if place(name).is_none() { name.len() + 1 } else { 0 };
        let mut held = RowTags { text: String::with_capacity(tags.iter().map(|(n, v)| other(n) + v.len()).sum()), ends: Vec::with_capacity(tags.len()) };
        for (name, value) in tags {
            let at = place(name);
            if at.is_none() {
                held.text.push_str(name);
                held.text.push('=');
            }
            held.text.push_str(value);
            held.ends.push((at.map_or(Self::OTHER, |at| at as u8), held.text.len() as u32));
        }
        held
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (&str, &str)> + '_ {
        (0..self.ends.len()).map(|i| {
            let (name, end) = self.ends[i];
            let said = &self.text[i.checked_sub(1).map_or(0, |before| self.ends[before].1 as usize)..end as usize];
            ServedRow::TAGS.get(usize::from(name)).map_or_else(|| said.split_once('=').unwrap_or((said, "")), |name| (*name, said))
        })
    }

    #[cfg(any(test, feature = "test-utils"))]
    pub fn pairs(&self) -> Vec<(String, String)> {
        self.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect()
    }

    #[cfg(any(test, feature = "test-utils"))]
    pub fn push(&mut self, tag: (String, String)) {
        *self = self.pairs().into_iter().chain([tag]).collect();
    }

    #[cfg(any(test, feature = "test-utils"))]
    pub fn retain(&mut self, keep: impl FnMut(&(String, String)) -> bool) {
        *self = self.pairs().into_iter().filter(keep).collect();
    }
}

impl std::fmt::Debug for RowTags {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl FromIterator<(String, String)> for RowTags {
    fn from_iter<T: IntoIterator<Item = (String, String)>>(tags: T) -> Self {
        RowTags::of(&tags.into_iter().collect::<Vec<_>>())
    }
}

/// What the served library takes from a file's analysis: its gain and peak, its tempo when confident, and its album's
/// gain and peak once every track of the album has one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RowAnalysis {
    pub track_gain_db: f32,
    pub track_peak: f32,
    pub bpm: Option<f32>,
    pub album: Option<(f32, f32)>,
}

impl ServedRow {
    pub const TAGS: [&'static str; 29] = [
        "title",
        "artist",
        "artists",
        "albumartist",
        "albumartists",
        "album",
        "tracknumber",
        // The record's track count its tags say (0.14, Health's missing tracks without a reference).
        "totaltracks",
        "discnumber",
        "date",
        "originaldate",
        "releasedate",
        "genre",
        "bpm",
        "compilation",
        "musicbrainz_trackid",
        "musicbrainz_releasetrackid",
        "musicbrainz_albumid",
        "musicbrainz_artistid",
        "musicbrainz_albumartistid",
        "musicbrainz_releasegroupid",
        // Its record's labels and catalogue number (0100, `record_labels`).
        "label",
        "catalognumber",
        "replaygain_track_gain",
        "replaygain_track_peak",
        "replaygain_album_gain",
        "replaygain_album_peak",
        "r128_track_gain",
        "r128_album_gain",
    ];

    /// The first value of a tag, trimmed; `None` when missing or blank.
    pub fn first(&self, name: &str) -> Option<&str> {
        self.tags.iter().filter(|(n, _)| *n == name).map(|(_, v)| v.trim()).find(|v| !v.is_empty())
    }

    /// Every raw value of a tag.
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.tags.iter().filter(move |(n, _)| *n == name).map(|(_, v)| v)
    }
}

/// See `Catalogue::served_rows`; any connection to the catalogue's file.
/// How far a file's header may be from the length a whole decode measured before the measured one is served.
const LENGTH_SLACK_MS: u64 = 1_500;

pub fn served_rows(db: &Connection, folder: FolderKey, gains: Option<&dyn cratarr_core::gains::AlbumGains>) -> Result<Vec<ServedRow>> {
    served_rows_in(db, folder, None, gains)
}

/// `Catalogue::album_tags` on the caller's connection.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
pub(super) fn album_tags_in(db: &Connection, folder: FolderKey, dir: &str) -> Result<Vec<(String, Vec<(String, String)>)>> {
    let prefix = format!("{}/", dir.trim_end_matches('/'));
    let mut out: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let mut st = db.prepare(&format!(
        "SELECT rel FROM files WHERE folder = ?1 AND substr(rel, 1, ?2) = ?3 AND {PRESENT} ORDER BY rel"
    ))?;
    let rels = st.query_map(params![folder.number(), prefix.chars().count() as i64, prefix], |r| r.get::<_, String>(0))?;
    let mut index = std::collections::HashMap::new();
    for rel in rels {
        let rel = rel?;
        index.insert(rel.clone(), out.len());
        out.push((rel, Vec::new()));
    }
    let mut st = db.prepare(
        "SELECT rel, name, value FROM tags WHERE folder = ?1 AND substr(rel, 1, ?2) = ?3 AND name IS NOT NULL ORDER BY rel, n",
    )?;
    let rows = st.query_map(params![folder.number(), prefix.chars().count() as i64, prefix], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
    })?;
    for row in rows {
        let (rel, name, value) = row?;
        if let Some(&i) = index.get(&rel) {
            out[i].1.push((name, value));
        }
    }
    Ok(out)
}

/// `Catalogue::album_lengths` on the caller's connection.
pub fn album_lengths_in(db: &Connection, folder: FolderKey, dir: &str) -> Result<std::collections::HashMap<String, u64>> {
    let prefix = format!("{}/", dir.trim_end_matches('/'));
    let mut st = db.prepare(&format!(
        "SELECT rel, duration_ms FROM files WHERE folder = ?1 AND substr(rel, 1, ?2) = ?3 AND duration_ms > 0 AND {PRESENT}"
    ))?;
    let rows = st.query_map(params![folder.number(), prefix.chars().count() as i64, prefix], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u64)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The range of `rel`s under `dir` (its files and deeper), for a query on the index: `dir/` up to `dir0` ('0' follows
/// '/'). None for the top, which holds everything.
pub fn rel_range(dir: Option<&str>) -> Option<(String, String)> {
    dir.filter(|d| !d.is_empty()).map(|d| (format!("{d}/"), format!("{d}0")))
}

/// `served_rows`, of the files right in `dir` only where given (0.9.8: the library builds again just the albums
/// Cratarr wrote to, `Library::update_dirs`).
pub fn served_rows_in(db: &Connection, folder: FolderKey, dir: Option<&str>, gains: Option<&dyn cratarr_core::gains::AlbumGains>) -> Result<Vec<ServedRow>> {
    rows_in(db, folder, dir, PRESENT, gains)
}

/// `rows_in`'s rows of `folder` marked as Cratarr placed them, `index` each row's place by its file: the copy each file is of
/// (COU.18: under a placing folder, the deepest, COU.17), and the told place of a file placed, while as placed (T-COU-17: COU.1,
/// COU.3).
fn mark_placed(db: &Connection, folder: FolderKey, rows: &mut [ServedRow], index: &HashMap<String, usize>) -> Result<()> {
    // The copies Cratarr placed here (COU.18): each file under a placing folder, the deepest, is that copy's (COU.17).
    let placings: Vec<String> = db
        .prepare_cached("SELECT path FROM placements WHERE folder = ?1 AND track IS NULL AND number IS NULL")?
        .query_map([folder.number()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if !placings.is_empty() {
        for row in rows.iter_mut() {
            row.placed = placings.iter().filter(|p| !p.is_empty() && row.rel.starts_with(&format!("{p}/"))).max_by_key(|p| p.len()).cloned();
        }
    }
    // The files Cratarr placed here, while as placed (T-COU-17): their told place (COU.1, COU.3).
    let told: Vec<(String, provenance::Told)> = db
        .prepare_cached(&format!("SELECT path, disc, number, size, mtime FROM placements WHERE folder = ?1 AND number IS NOT NULL AND {}", provenance::SAME_TAGS))?
        .query_map([folder.number()], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, Option<u32>>(1)?.unwrap_or(1), r.get::<_, u32>(2)?, r.get::<_, Option<i64>>(3)?, r.get::<_, Option<i64>>(4)?))))?
        .collect::<rusqlite::Result<_>>()?;
    for (path, t) in &told {
        if let Some(&at) = index.get(path) {
            let row = &mut rows[at];
            row.told = provenance::as_placed(t, row.size as i64, row.mtime);
        }
    }
    Ok(())
}

/// `served_rows_in`, of the files `which` says, a condition on `files` as `f`; the albums' gains with their analyses where
/// `gains` is given (the analyses' reader, `Catalogue::attach_gains`).
#[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
pub(crate) fn rows_in(db: &Connection, folder: FolderKey, dir: Option<&str>, which: &str, gains: Option<&dyn cratarr_core::gains::AlbumGains>) -> Result<Vec<ServedRow>> {
    let range = rel_range(dir);
    let (lo, hi) = range.clone().unzip();
    let within = |col: &str| if range.is_some() { format!(" AND {col} >= ?2 AND {col} < ?3") } else { " AND ?2 IS NULL AND ?3 IS NULL".to_string() };
    let mut rows: Vec<ServedRow> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut st = db.prepare(&format!(
        "SELECT f.rel, f.track, t.born, f.format, f.bitrate, f.duration_ms, f.size, f.mtime, f.bits, f.rate, f.came, t.record,
           (SELECT count(*) > 1 FROM files o WHERE o.track = f.track), t.disc, t.number, t.id IS NOT NULL
         FROM files f LEFT JOIN tracks t ON t.id = f.track WHERE f.folder = ?1 AND {which} AND {}{}",
        served("f."),
        within("f.rel")
    ))?;
    let files = st.query_map(params![folder.number(), lo, hi], |r| {
        Ok(ServedRow {
            rel: r.get(0)?,
            track: r.get(1)?,
            born: r.get(2)?,
            format: r.get::<_, Option<String>>(3)?.map(|f| f.to_uppercase()),
            kbps: r.get::<_, Option<i64>>(4)?.filter(|k| *k > 0).map(|k| k as u32),
            duration_ms: r.get::<_, Option<i64>>(5)?.filter(|d| *d > 0).map(|d| d as u64),
            size: r.get::<_, i64>(6)?.max(0) as u64,
            mtime: r.get(7)?,
            tags: RowTags::default(),
            analysis: None,
            bits: r.get(8)?,
            rate: r.get(9)?,
            came: r.get(10)?,
            record: r.get(11)?,
            shared: r.get(12)?,
            placed: None,
            told: None,
            place: r.get::<_, bool>(15)?.then(|| Ok::<_, rusqlite::Error>((r.get(13)?, r.get(14)?))).transpose()?,
        })
    })?;
    for f in files {
        let f = f?;
        // Right in the folder asked for, not deeper.
        if dir.is_some_and(|d| dir_of(&f.rel) != d) {
            continue;
        }
        index.insert(f.rel.clone(), rows.len());
        rows.push(f);
    }
    // The copies Cratarr placed here, and the files as placed (COU.17, COU.18, T-COU-17).
    mark_placed(db, folder, &mut rows, &index)?;
    // Their analyses, while the files are as they were then, and their albums' gains (decision 0035).
    let albums = match gains {
        Some(g) => g.album_gains(db, folder, dir)?,
        None => HashMap::new(),
    };
    let mut st = db.prepare(&format!(
        "SELECT a.rel, a.track_gain_db, a.track_peak, a.bpm, a.duration_secs, a.complete FROM analysis a
         JOIN files f ON f.folder = a.folder AND f.rel = a.rel WHERE a.folder = ?1 AND a.size = f.size AND a.mtime = f.mtime{}",
        within("a.rel")
    ))?;
    let found = st.query_map(params![folder.number(), lo, hi], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<f64>>(1)?,
            r.get::<_, Option<f64>>(2)?,
            r.get::<_, Option<f64>>(3)?,
            r.get::<_, Option<f64>>(4)?,
            r.get::<_, Option<bool>>(5)?,
        ))
    })?;
    for a in found {
        let (rel, gain, peak, bpm, measured, complete) = a?;
        let Some(&i) = index.get(&rel) else { continue };
        match complete {
            // A decode of the whole track: its length stands where the header says otherwise (Gerry Mulligan's Night
            // Lights says ten times its length; 2026-10-16 ffmpeg check of the 52 that disagree).
            Some(true) => {
                if let Some(ms) = measured.filter(|s| *s > 0.0).map(|s| (s * 1000.0).round() as u64)
                    && rows[i].duration_ms.is_none_or(|d| d.abs_diff(ms) > LENGTH_SLACK_MS)
                {
                    rows[i].duration_ms = Some(ms);
                }
            }
            // The decoder stopped early (Symphonia on Jon Hopkins' Contact Note: 7 s of 468): its length, gain, peak
            // and tempo describe a part of the track, so none of it is served.
            Some(false) => continue,
            // Analysed before this was known: served as before.
            None => {}
        }
        let (Some(gain), Some(peak)) = (gain, peak) else { continue };
        let dir = rel.rsplit_once('/').map_or("", |(d, _)| d);
        rows[i].analysis = Some(RowAnalysis { track_gain_db: gain as f32, track_peak: peak as f32, bpm: bpm.map(|b| b as f32), album: albums.get(dir).copied() });
    }
    let names = ServedRow::TAGS.map(|n| format!("'{n}'")).join(", ");
    let mut st = db.prepare(&format!("SELECT rel, name, value, raw FROM tags WHERE folder = ?1 AND name IN ({names}){} ORDER BY rel, n", within("rel")))?;
    let mut tags = st.query(params![folder.number(), lo, hi])?;
    // A file at a time, as they come by path: its tags, and its album-artist values with the keys they were written under, as its
    // album-artist id stands only beside its own name.
    let (mut at, mut file, mut album_artists) = (None, Vec::new(), Vec::new());
    let mut keep = |at: Option<usize>, file: &mut Vec<(String, String)>, album_artists: &mut Vec<(String, String)>| {
        if !album_artist_id_stands(album_artists) {
            file.retain(|(n, _)| n != "musicbrainz_albumartistid");
        }
        if let Some(i) = at {
            rows[i].tags = RowTags::of(file);
        }
        file.clear();
        album_artists.clear();
    };
    while let Some(t) = tags.next()? {
        let of = index.get(t.get_ref(0)?.as_str()?).copied();
        if of != at {
            keep(at, &mut file, &mut album_artists);
            at = of;
        }
        if at.is_none() {
            continue;
        }
        let (name, value): (String, String) = (t.get(1)?, t.get(2)?);
        if name == "albumartist" {
            album_artists.push((t.get(3)?, value.clone()));
        }
        file.push((name, value));
    }
    keep(at, &mut file, &mut album_artists);
    Ok(rows)
}

/// An album-artist id is taken from a file's tags only with the name it was written beside (the owner, 2026-12-08: a Bach record's
/// files said `ALBUM ARTIST=Johann Sebastian Bach`, then `ALBUMARTIST=Dietrich Fischer-Dieskau` with Fischer-Dieskau's id, and Bach
/// was given it). Where a file's album-artist values name different artists, its id stands only when the first of them, the one
/// the library takes, is its format's own album-artist field (Vorbis `ALBUMARTIST`, ID3 `TPE2`, MP4 `aART`), which a tagger writes
/// the id beside; else none. `said`: (raw key, value), in the file's order. Pure.
pub(crate) fn album_artist_id_stands(said: &[(String, String)]) -> bool {
    let Some((first_key, first)) = said.first() else { return true };
    let named = cratarr_domain::identity::artist_key(first);
    if said.iter().all(|(_, v)| cratarr_domain::identity::artist_key(v) == named) {
        return true;
    }
    // A joint credit's own field written twice ("Holden & Zimpel", then "James Holden") with one id: beside which is not told, so none.
    let own = |k: &str| ["ALBUMARTIST", "TPE2", "aART"].iter().any(|own| k.eq_ignore_ascii_case(own));
    own(first_key) && !said[1..].iter().any(|(k, v)| own(k) && cratarr_domain::identity::artist_key(v) != named)
}

/// See `Catalogue::track_of_source`; on the catalogue's connection, held (`files_of_sources` asks for many at once).
pub fn track_of_source(db: &Connection, source: &str, item: &str) -> Option<i64> {
    track_of_source_in(db, source, item).ok().flatten()
}

/// `track_of_source`, its failures said.
pub fn track_of_source_in(db: &Connection, source: &str, item: &str) -> rusqlite::Result<Option<i64>> {
    if source == cratarr_core::source::CRATARR {
        // An id a take retired stands for the track that took it: a queue, an export or a crate can name it long after.
        let Some(asked) = cratarr_rules::ids::track_of(item) else { return Ok(None) };
        let track = taken_by(db, asked)?;
        let present = format!("SELECT 1 FROM files WHERE track = ?1 AND {PRESENT}");
        return Ok(db.query_row(&present, [track], |_| Ok(())).optional()?.map(|()| track));
    }
    Ok(db
        .query_row(
            &format!(
                "SELECT f.track FROM source_ids s JOIN files f ON f.folder = s.folder AND f.rel = s.rel
             WHERE s.source = ?1 AND s.track_id = ?2 AND {}",
                PRESENT_F
            ),
            params![source, item],
            |r| r.get(0),
        )
        .optional()?
        .flatten())
}

/// A file's item on a source. Cratarr's own item is the track, whichever copy the file is: its links come from `songs`, which
/// holds a track's row copy alone, so a playlist line on any other copy would have no id and stop playing.
pub fn item_at(db: &Connection, source: &str, folder: FolderKey, rel: &str) -> Result<Option<String>> {
    if source == cratarr_core::source::CRATARR {
        let mut st = db.prepare_cached(&format!("SELECT track FROM files WHERE folder = ?1 AND rel = ?2 AND {PRESENT}"))?;
        return Ok(st.query_row(params![folder.number(), rel], |r| r.get::<_, Option<i64>>(0)).optional()?.flatten().map(cratarr_rules::ids::song));
    }
    let mut st = db.prepare_cached("SELECT track_id FROM source_ids WHERE source = ?1 AND folder = ?2 AND rel = ?3 LIMIT 1")?;
    Ok(st.query_row(params![source, folder.number(), rel], |r| r.get::<_, String>(0)).optional()?)
}

/// The line of a track's `row` file where that is among its `files` as they are now, else the first that has one.
pub(crate) fn row_line_of(folders: &InUse, files: &[Place], row: Option<&Place>) -> Option<String> {
    row.filter(|r| files.contains(r)).and_then(|(f, rel)| line_in(folders, FolderKey::of_row(*f), rel)).or_else(|| files.iter().find_map(|(f, rel)| line_in(folders, FolderKey::of_row(*f), rel)))
}

/// See `Catalogue::file_of`: its failures said.
pub fn file_of_in(db: &Connection, track: i64) -> rusqlite::Result<Option<(i64, String)>> {
    db.query_row(&format!("SELECT folder, rel FROM files WHERE track = ?1 AND {PRESENT} ORDER BY folder, rel LIMIT 1"), [track], |r| Ok((r.get(0)?, r.get(1)?))).optional()
}

/// See `Catalogue::files_of`.
pub fn files_of(db: &Connection, track: i64) -> Vec<(i64, String)> {
    let Ok(mut st) = db.prepare_cached(&format!("SELECT folder, rel FROM files WHERE track = ?1 AND {PRESENT} ORDER BY folder, rel")) else { return Vec::new() };
    st.query_map([track], |r| Ok((r.get(0)?, r.get(1)?))).map(|rows| rows.flatten().collect()).unwrap_or_default()
}

/// `place_of_source`, its failures said.
pub fn place_of_source_in(db: &Connection, source: &str, item: &str) -> rusqlite::Result<Option<(i64, String)>> {
    if source == cratarr_core::source::CRATARR {
        let Some(track) = track_of_source_in(db, source, item)? else { return Ok(None) };
        return file_of_in(db, track);
    }
    db.query_row(
        &format!(
            "SELECT f.folder, f.rel FROM source_ids s JOIN files f ON f.folder = s.folder AND f.rel = s.rel
             WHERE s.source = ?1 AND s.track_id = ?2 AND f.track IS NOT NULL AND {}",
            PRESENT_F
        ),
        params![source, item],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

/// `duration_of`, its failures said.
pub fn duration_of_in(db: &Connection, folder: FolderKey, rel: &str) -> rusqlite::Result<Option<u64>> {
    let ms = db
        .query_row(&format!("SELECT duration_ms FROM files WHERE folder = ?1 AND rel = ?2 AND {PRESENT}"), params![folder.number(), rel], |r| {
            r.get::<_, Option<i64>>(0)
        })
        .optional()?;
    Ok(ms.flatten().filter(|d| *d > 0).map(|d| d as u64))
}

/// The cover files of each folder of a library folder (0.9.8), as a print: an album built again when its folder's
/// cover files change (`Library`, an album's `src`).
pub fn cover_prints(db: &Connection) -> Result<HashMap<(FolderKey, String), CoverDir>> {
    let mut st = db.prepare("SELECT folder, rel, size, mtime FROM cover_files ORDER BY folder, rel")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)))?;
    let mut out: HashMap<(FolderKey, String), CoverDir> = HashMap::new();
    for row in rows {
        let (folder, rel, size, mtime) = row?;
        let name = rel.rsplit('/').next().unwrap_or(&rel).to_string();
        let p = out.entry((FolderKey::of_row(folder), dir_of(&rel).to_string())).or_default();
        p.stamp.push_str(&format!("{name}:{size}:{mtime};"));
        p.files.push((name, u64::try_from(size).unwrap_or(0), mtime));
    }
    Ok(out)
}

/// A folder's cover files as the walk kept them: their stamp (what a change of them changes) and each one's name, size and time
/// (a cover's time in nanoseconds since the epoch, its print's: `art::print_from`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CoverDir {
    pub stamp: String,
    pub files: Vec<(String, u64, i64)>,
}

/// See `Catalogue::served_fingerprint`; any connection to the catalogue's file.
pub fn served_fingerprint(db: &Connection) -> Result<String> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    // How many are read counts too: a file changed (served as it was read) and then read again has the same size and
    // time, and its new tags are to be built.
    let (n, size, mtime, tracks, folders, read): (i64, f64, f64, f64, f64, i64) = db.query_row(
        &format!(
            "SELECT count(*), total(size), total(mtime), total(track), total(folder), count(CASE WHEN state = {READ} THEN 1 END)
             FROM files WHERE {PRESENT} AND {}",
            served("")
        ),
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
    )?;
    // A cover file changed, came or went (0.9.7) builds it again too: its album's stamp moves.
    let (covers, cover_size, cover_mtime): (i64, f64, f64) =
        db.query_row("SELECT count(*), total(size), total(mtime) FROM cover_files", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    // A kept cover picked, reset or carried builds its album again too (COU.11): its stamp moves on every surface.
    let (kept, kept_at): (i64, f64) = db.query_row("SELECT count(*), total(at) FROM record_covers", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    // A source's credit of a release kept or changed builds again too (DC3a, NAMES.20 rows 2, F54.1 (x), NAMES.22): the record pass
    // decides its record's credit with it, and its album prints it.
    let (credited, credited_at, credited_said): (i64, f64, f64) = db.query_row(
        "SELECT count(*), total(at), total(length(name) + length(coalesce(phrase, '')) + length(coalesce(person, '')))
         FROM credits WHERE track IS NULL AND guess = 0 AND word IN ('artist', 'featuring')",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    // An artist's name kept from a source, set by hand or let go builds again too (NAMES.1, NAMES.6): every surface names it so. A
    // re-read giving the same keeps its time, so builds nothing.
    let (said, said_at, said_len): (i64, f64, f64) =
        db.query_row("SELECT count(*), total(at), total(length(coalesce(name, '')) * artist) FROM artist_said", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    // A credit by id or an artist's name changed by no file and by no build builds again too (DC3a 3a-3): a hand join or its Undo
    // (MATCH.8, MATCH.3's ghosts: an artist merged, with its credits, references and alias), a hand split or change of a record's
    // artist and its Reset (MATCH.11, MATCH.12), the names 0.18's step works out (NAMES.16, its mark), an artist's MusicBrainz id a
    // lookup or a hand gave it (3a-4: an open by Beyond's id, a list's read; a build writes only the files' own, `files`): by a digest
    // of those rows. Only what a build itself never writes, so a build is never owed again by its own births.
    let ids = {
        use md5::Digest;
        let mut digest = md5::Md5::new();
        for sql in [
            "SELECT id, merged_into, NULL, NULL FROM artists WHERE merged_into IS NOT NULL ORDER BY id",
            "SELECT record, artist, position, replaces FROM record_credit_hand ORDER BY record, position",
            "SELECT key, value, NULL, NULL FROM meta WHERE key = '018:names'",
            "SELECT subject, value, how, NULL FROM \"references\" WHERE source = 'musicbrainz' AND kind = 'artist' AND how <> 'files' ORDER BY subject, value",
            // REL.7: an alias a source's read or a hand gave (search finds the artist by it; the files' own are the record pass's).
            "SELECT artist, ref, source, NULL FROM artist_relations WHERE kind = 'alias' AND source <> 'files' ORDER BY artist, ref, source",
        ] {
            let mut st = db.prepare_cached(sql)?;
            let mut rows = st.query([])?;
            while let Some(r) = rows.next()? {
                for i in 0..4 {
                    match r.get_ref(i)? {
                        rusqlite::types::ValueRef::Integer(n) => digest.update(n.to_le_bytes()),
                        rusqlite::types::ValueRef::Text(t) => digest.update(t),
                        _ => digest.update([0u8]),
                    }
                    digest.update([0x1f]);
                }
            }
            digest.update([0x1e]);
        }
        format!("{:x}", digest.finalize())
    };
    // New analyses build the library again too (their gains and tempi are the songs').
    let (analysed, at): (i64, f64) = db.query_row("SELECT count(*), total(analysed_at) FROM analysis", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    // How many are read goes with the analyses' tail (0.9.7): tags read again over unchanged files (a new reader's
    // reread of every file, hours on the NAS) build the library at most every so often, as new analyses do, and not
    // after every pass: each build had the radio and the crates read everything again, and the sim went past 768 MB.
    // A file Cratarr wrote changes its size and time, which still builds at once.
    Ok(format!(
        "{n}/{size}/{mtime}/{tracks}/{folders} covers {covers}/{cover_size}/{cover_mtime}/{kept}/{kept_at} credits {credited}/{credited_at}/{credited_said} names {said}/{said_at}/{said_len} ids {ids} analysis {analysed}/{at}/{read}"
    ))
}

#[cfg(test)]
mod album_artist_id_tests {
    use super::album_artist_id_stands;

    fn said(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    /// Bach's Cantatas as production read them (2026-12-08): the id was written beside Fischer-Dieskau's name, the library names
    /// Bach: no id for Bach. One name under both keys, or the format's own key first, keeps it; a file with one key keeps it.
    #[test]
    fn an_album_artist_id_stands_only_beside_its_name() {
        assert!(!album_artist_id_stands(&said(&[("ALBUM ARTIST", "Johann Sebastian Bach"), ("ALBUMARTIST", "Dietrich Fischer\u{2010}Dieskau")])), "Bach given Fischer-Dieskau's id");
        assert!(album_artist_id_stands(&said(&[("ALBUMARTIST", "Dietrich Fischer-Dieskau"), ("ALBUM ARTIST", "Johann Sebastian Bach")])), "the id's own name first");
        assert!(album_artist_id_stands(&said(&[("ALBUM ARTIST", "Glass Harbour"), ("ALBUMARTIST", "Glass Harbour")])), "one artist under both keys");
        assert!(album_artist_id_stands(&said(&[("ALBUM ARTIST", "Glass Harbour")])), "one key alone");
        assert!(album_artist_id_stands(&said(&[("TPE2", "Glass Harbour"), ("TXXX:ALBUM ARTIST", "Salt Meridian")])), "ID3's own field first");
        assert!(album_artist_id_stands(&[]), "no album artist: nothing to judge");
    }

    /// The owner, 2026-12-08 (the Bach fix's class 2): a joint credit's files whose own album-artist field is written twice, the joint
    /// name and its first artist ("Holden & Zimpel", "James Holden"), with one id, the first artist's: which name it was written beside
    /// is not told, so no id; "Holden & Zimpel" was given James Holden's. Production's five: Holden & Zimpel, Barker & Baumecker,
    /// Ólafur Arnalds & Nils Frahm.
    #[test]
    fn a_joint_credits_album_artist_id_written_beside_two_names_stands_for_neither() {
        assert!(!album_artist_id_stands(&said(&[("ALBUMARTIST", "Holden & Zimpel"), ("ALBUMARTIST", "James Holden")])), "Holden & Zimpel");
        assert!(!album_artist_id_stands(&said(&[("ALBUMARTIST", "Barker & Baumecker"), ("ALBUMARTIST", "Barker")])), "Barker & Baumecker");
        assert!(!album_artist_id_stands(&said(&[("ALBUMARTIST", "Ólafur Arnalds & Nils Frahm"), ("ALBUMARTIST", "Ólafur Arnalds")])), "Arnalds & Frahm");
        assert!(album_artist_id_stands(&said(&[("ALBUMARTIST", "Glass Harbour"), ("ALBUMARTIST", "glass harbour")])), "one name twice keeps it");
    }
}
