pub mod analyses;
use cratarr_core::db::file::CatalogueTx;
use cratarr_domain::ids::FolderKey;
use std::path::PathBuf;
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use cratarr_store::catalogue::Catalogue;
use cratarr_store::catalogue::PRESENT;
use cratarr_store::catalogue::PRESENT_F;
use cratarr_store::files::READ;
use crate::analyses_catalogue::analyses::ANALYSIS_COLS;
use crate::analyses_catalogue::analyses::SHAPE_JOIN;
use cratarr_store::catalogue::parts::analyses::meter_of;
use cratarr_catalogue::catalogue_ext::CatalogueFolders;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_catalogue::catalogue_ext::CatalogueCrateFacts;
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use crate::analyses_signals_store::AnalysesSignalsStore;
use cratarr_catalogue::catalogue_folder_rules::CatalogueFolderRules;
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use cratarr_store::catalogue::normalise::FolderRules;
use cratarr_store::catalogue::Place;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_core::now;
use cratarr_catalogue::catalogue_ext::served::fact_value;
use cratarr_store::catalogue::parts::folders::InUse;
use cratarr_catalogue::catalogue_ext::folders::line_in;
use std::sync::Arc;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_catalogue::catalogue_ext::identify::tracks_of_several;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_store::catalogue::parts::record_glue::KeptFacts;

/// Where a row's file lies, its first two columns: the folder and the path in it.
fn place_at(r: &rusqlite::Row) -> rusqlite::Result<Place> {
    Ok((r.get(0)?, r.get(1)?))
}

/// A file's words pointed at the one copy of each that `one_copies` holds, as its facts are read: until the build's end (`share_words`,
/// over what the steps after the read set too) every file held its own, 60 MB of the same words.
fn point_at_one_copy(f: &mut cratarr_rules::crates::Facts, one_copies: &mut HashSet<Arc<str>>) {
    for word in f.word_lists_mut().into_iter().flatten() {
        match one_copies.get(&**word) {
            Some(one) => *word = one.clone(),
            None => {
                one_copies.insert(word.clone());
            }
        }
    }
}

/// What `rows` say of `file`: rows by path, read on as far as it, so files asked for by path have theirs one at a time.
fn of_file<T>(rows: &mut std::iter::Peekable<impl Iterator<Item = rusqlite::Result<(Place, T)>>>, file: &Place) -> rusqlite::Result<Vec<T>> {
    let mut said = Vec::new();
    while let Some(row) = rows.next_if(|row| row.as_ref().map_or(true, |(at, _)| at <= file)) {
        let (at, value) = row?;
        if at == *file {
            said.push(value);
        }
    }
    Ok(said)
}

/// One `Facts` a track: `several` holds each track with more than one file present, by the place its row copy has in the
/// library (none: the first by folder). The other files lend their lines and folders and are read no further, so a
/// second copy costs no memory here: this read is what the 768 MB limit is tightest on.
#[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
pub fn read_crate_facts(db: &Connection, folders: &InUse, rules: &FolderRules, several: &HashMap<i64, Option<Place>>) -> Result<Vec<cratarr_rules::crates::Facts>> {
    // The files of the tracks that have several, with their lines.
    let mut copies: HashMap<i64, Vec<(Place, String)>> = HashMap::new();
    if !several.is_empty() {
        let mut st = db.prepare(&format!("SELECT folder, rel, track FROM files WHERE track IS NOT NULL AND {PRESENT}"))?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let track: i64 = r.get(2)?;
            if !several.contains_key(&track) {
                continue;
            }
            let place: Place = (r.get(0)?, r.get(1)?);
            if let Some(line) = line_in(folders, FolderKey::of_row(place.0), &place.1) {
                copies.entry(track).or_default().push((place, line));
            }
        }
    }
    // What each such track's `Facts` takes from its other files, and those files, left out of every read below.
    let mut lent: HashMap<i64, (Vec<String>, Vec<i64>)> = HashMap::new();
    let mut left: HashSet<Place> = HashSet::new();
    for (track, mut held) in copies {
        held.sort();
        let row = several.get(&track).and_then(Option::as_ref).and_then(|p| held.iter().position(|(h, _)| h == p)).unwrap_or(0);
        let ((row_place, _), mut lines, mut in_folders) = (held.remove(row), Vec::new(), Vec::new());
        in_folders.push(row_place.0);
        for (place, line) in held {
            lines.push(line);
            if !in_folders.contains(&place.0) {
                in_folders.push(place.0);
            }
            left.insert(place);
        }
        lent.insert(track, (lines, in_folders));
    }
    // Everything below is read by path, as the files are, a file's rows at a time (`of_file`): every file's at once were 60 MB
    // beside the facts themselves (2026-12-24).
    // The key its tags say (ID3v2 TKEY, Vorbis INITIALKEY or KEY).
    let mut st = db.prepare("SELECT folder, rel, value FROM tags WHERE folder >= 0 AND raw IN ('TKEY', 'INITIALKEY', 'KEY') ORDER BY folder, rel, n")?;
    let mut tag_keys = st.query_map([], |r| Ok((place_at(r)?, r.get::<_, String>(2)?)))?.peekable();
    // Its labels (0.11, quick crates): Vorbis LABEL or ORGANIZATION and MP4's LABEL (read as "label"), ID3v2 TPUB and
    // Vorbis PUBLISHER (lofty reads those as the publisher: kept by their raw keys). Every tag is kept, so no file
    // needs reading again for them.
    let mut st = db.prepare("SELECT folder, rel, value FROM tags WHERE folder >= 0 AND (name = 'label' OR raw IN ('TPUB', 'PUBLISHER')) ORDER BY folder, rel, n")?;
    let mut tag_labels = st.query_map([], |r| Ok((place_at(r)?, r.get::<_, String>(2)?)))?.peekable();
    let mut st = db.prepare(
        "SELECT folder, rel, name, value FROM tags WHERE folder >= 0 AND name IN ('genre', 'date', 'originaldate', 'bpm', 'artist', 'albumartist', 'mood', 'style', 'grouping') ORDER BY folder, rel, n",
    )?;
    let mut words = st.query_map([], |r| Ok((place_at(r)?, (r.get::<_, String>(2)?, r.get::<_, String>(3)?))))?.peekable();
    // The tempo where the file has no BPM tag: its analysis' when sure enough (decision 0035), while the file is as
    // it was then. The tag comes first. With it, four on the floor (0.15), measured in the same analysis.
    let mut st = db.prepare(
        "SELECT a.folder, a.rel, a.bpm, a.four FROM analysis a JOIN files f ON f.folder = a.folder AND f.rel = a.rel
         WHERE a.folder >= 0 AND (a.bpm IS NOT NULL OR a.four IS NOT NULL) AND a.size = f.size AND a.mtime = f.mtime
           AND (a.complete IS NULL OR a.complete != 0) ORDER BY a.folder, a.rel",
    )?;
    let mut analysed = st.query_map([], |r| Ok((place_at(r)?, (r.get::<_, Option<f64>>(2)?, r.get::<_, Option<f64>>(3)?))))?.peekable();
    // The time signature, where Beat this! heard the file as it is and was sure enough of one (0.15).
    let mut st = db.prepare(
        "SELECT b.folder, b.rel, b.meter FROM beat_this b JOIN files f ON f.folder = b.folder AND f.rel = b.rel
         WHERE b.folder >= 0 AND b.meter > 0 AND b.size = f.size AND b.mtime = f.mtime ORDER BY b.folder, b.rel",
    )?;
    let mut meters = st.query_map([], |r| Ok((place_at(r)?, r.get::<_, i64>(2)?.clamp(0, 255) as u8)))?.peekable();
    // AudioMuse's (decision 0054), where it heard the track: energy, style tags, CLAP's moods. By track: every file of
    // it is the one sound, and a track of two files must not weigh double in what stands out below.
    type Muse = (Option<f64>, Option<String>, Option<String>, Option<Vec<u8>>, Option<String>);
    let mut muse = db.prepare("SELECT energy, style, moods, embedding, key FROM audiomuse WHERE track = ?1")?;
    // A mood a file has: one that stands out against the library's (the owner, 2026-10-23: CLAP scores every mood
    // between about 0.5 and 0.65, so a fixed 0.3 gave every heard file all five, every mood pill the same count).
    let mut st = db.prepare(&format!("SELECT a.moods FROM audiomuse a WHERE EXISTS (SELECT 1 FROM files f WHERE f.track = a.track AND {PRESENT_F})"))?;
    let scores = st.query_map([], |r| Ok(crate::app::audiomuse::mood_scores(r.get_ref(0)?.as_str_or_null()?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let stand_out = crate::app::audiomuse::stand_out(scores.into_iter().flatten());
    // Every file present, with its track (the one similarity finds a file by it, heard or not), its length and its format and
    // bitrate (the crates' Length and Quality).
    type File = (Place, (Option<i64>, Option<i64>, Option<i64>, Option<String>, Option<i64>));
    let mut st = db.prepare(&format!(
        "SELECT folder, rel, tracks.born, files.track, files.duration_ms, files.format, files.bitrate
         FROM files LEFT JOIN tracks ON tracks.id = files.track WHERE {PRESENT} ORDER BY folder, rel"
    ))?;
    let files = st.query_map([], |r| Ok((place_at(r)?, (r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?))))?;
    let mut one_copies = HashSet::new();
    let mut facts = files
        .map(|file| {
            let (place, (born, file_track, duration_ms, format, bitrate)): File = file?;
            if left.contains(&place) {
                return Ok(None);
            }
            // A file no line can name (in a folder there is no way to from Music) is in no crate.
            let Some(line) = line_in(folders, FolderKey::of_row(place.0), &place.1) else { return Ok(None) };
            let tags = of_file(&mut words, &place)?;
            let first: BTreeMap<&str, &str> =
                tags.iter().rev().map(|(n, v)| (n.as_str(), v.as_str())).collect::<BTreeMap<_, _>>();
            let (mut genres, mut artists): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
            // The file's genres, moods, styles and grouping (0.9.7, the library's words), each value split by the one
            // split, by its library's encoding (GEN.5: the four fields alike, the owner's exceptions first).
            let encoding = rules.encoding(FolderKey::of_row(place.0));
            let (mut file_moods, mut file_styles, mut file_tags): (Vec<String>, Vec<String>, Vec<String>) = (Vec::new(), Vec::new(), Vec::new());
            for (n, v) in &tags {
                let (into, parts): (&mut Vec<String>, Vec<String>) = match n.as_str() {
                    "genre" => (&mut genres, encoding.words(v)),
                    // A compilation's album artist is no artist (as the radio has it); a site's stamp none either (WM.2).
                    "artist" | "albumartist" if !cratarr_rules::crates::various(v) => (&mut artists, fact_value(n, v).into_iter().collect()),
                    "mood" => (&mut file_moods, encoding.words(v)),
                    "style" => (&mut file_styles, encoding.words(v)),
                    "grouping" => (&mut file_tags, encoding.words(v)),
                    _ => continue,
                };
                for p in parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
                    if !into.iter().any(|g| g.eq_ignore_ascii_case(p)) {
                        into.push(p.to_string());
                    }
                }
            }
            let (mut energy, mut danceability, mut moods, mut styles, mut sound, mut clap_moods, mut muse_key) = (None, None, Vec::new(), Vec::new(), None, None, None);
            let mut heard: Vec<(String, f32)> = Vec::new();
            let said: Option<Muse> = muse.query_row([file_track], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).optional()?;
            if let Some((e, style, clap, embedding, k)) = said {
                muse_key = k;
                // Its "sounds like" (decision 0054), of unit length: what a Sounds like condition compares. Made so
                // twice: `similarity::Library` shares this vector now, and made so again what it was handed when it
                // kept a copy. Once alone is a last bit off in most vectors, and a near tie would fall the other way.
                let v: Vec<f32> = embedding.unwrap_or_default().chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
                sound = cratarr_rules::similarity::mean_sound(&[&v]).and_then(|v| cratarr_rules::similarity::mean_sound(&[&v])).map(std::sync::Arc::from);
                // Every mood's score, for a list's profile; none until CLAP heard the file (all 0).
                clap_moods = crate::app::audiomuse::mood_scores(clap.as_deref());
                moods = crate::app::audiomuse::moods_of(clap_moods, &stand_out).into_iter().map(|(m, _)| m.to_string()).collect();
                let d = crate::app::audiomuse::danceability(&analyses::AudioMuseRow { moods: clap, ..analyses::AudioMuseRow::default() });
                energy = e.map(|e| (e * 100.0).round());
                danceability = d.map(|d| (d * 100.0).round());
                // Its top styles with their scores (GEN.26): a record's AudioMuse word rises by its average score.
                heard = crate::app::audiomuse::weighted(style.as_deref()).into_iter().take(crate::app::audiomuse::STYLES).map(|(n, s)| (n, s as f32)).collect();
                styles = heard.iter().map(|(n, _)| n.clone()).collect();
            }
            // The files' STYLE and MOOD words apart from AudioMuse's, and AudioMuse's with their scores: the words' store
            // sorts and weighs them (decision 0097).
            let read_words = (!file_styles.is_empty() || !file_moods.is_empty() || !heard.is_empty())
                .then(|| Box::new(cratarr_rules::crates::ReadWords { style: file_styles, mood: file_moods, heard }));
            // Its credited artists are the catalogue's, by id, set from the library's credits (`with_credits`); its tags' artists
            // list stays its own (a list's profile).
            let (credits, credit_names) = (Vec::new(), Vec::new());
            let (lines, in_folders) = file_track.and_then(|t| lent.remove(&t)).unwrap_or_else(|| (Vec::new(), vec![place.0]));
            let (tempo, four) = of_file(&mut analysed, &place)?.pop().unwrap_or_default();
            let mut into: Vec<String> = Vec::new();
            for l in of_file(&mut tag_labels, &place)?.iter().flat_map(|said| cratarr_rules::crates::labels_of(said)) {
                if !into.iter().any(|x| x.eq_ignore_ascii_case(&l)) {
                    into.push(l);
                }
            }
            let mut f = cratarr_rules::crates::Facts {
                year: cratarr_rules::crates::year_of(&first),
                bpm: first.get("bpm").and_then(|b| cratarr_rules::crates::bpm_of(b)).or_else(|| tempo.map(f64::round)),
                four: four.map(|f| f as f32),
                meter: of_file(&mut meters, &place)?.pop().map(crate::analysis::rhythm::meter_name),
                genres: cratarr_rules::crates::word_list(&genres),
                rel: line,
                lines,
                folders: in_folders,
                born,
                energy,
                danceability,
                moods: cratarr_rules::crates::word_list(&moods),
                styles: cratarr_rules::crates::word_list(&styles),
                track: file_track,
                sound,
                credits,
                credit_names,
                artists: cratarr_rules::crates::word_list(&artists),
                clap_moods,
                length: duration_ms.filter(|d| *d > 0).map(|d| d as f64 / 1000.0),
                quality: cratarr_rules::crates::quality_of(format.as_deref(), bitrate),
                // The key the tags say, else AudioMuse's; as one spelling ("D minor").
                key: of_file(&mut tag_keys, &place)?.into_iter().next().and_then(|k| cratarr_rules::crates::key_name(&k)).or_else(|| muse_key.and_then(|k| cratarr_rules::crates::key_name(&k))),
                release_types: Vec::new(),
                tags: cratarr_rules::crates::word_list(&file_tags),
                album: None,
                labels: cratarr_rules::crates::word_list(&into),
                // Its record's (LBL.7), as the albums are read below.
                label_ids: Vec::new(),
                read_words,
                // Its record's title and its own, as served (issue #5), set below.
                record_title: None,
                title: None,
            };
            point_at_one_copy(&mut f, &mut one_copies);
            Ok(Some(f))
        })
        .filter_map(Result::transpose)
        .collect::<Result<Vec<_>>>()?;
    // Newest first, a day's by path.
    facts.sort_by_key(|f| std::cmp::Reverse(f.born));
    Ok(facts)
}

/// What analyses asks of the catalogue.
pub trait AnalysesCatalogue {
    /// Keeps a file's analysis (the pass, or an import): replaces what it had. Blocking.
    fn store_analysis(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64, a: &crate::analysis::Analysis) -> Result<()>;

    /// AudioMuse's analysis (decision 0054), all of it replaced by `rows`: what the PC's export holds now. Blocking.
    fn replace_audiomuse(&self, tx: &CatalogueTx, rows: &[analyses::AudioMuseRow]) -> Result<()>;

    /// A track's AudioMuse analysis, where it has one. Blocking.
    fn audiomuse_of(&self, track: cratarr_domain::ids::TrackId) -> Option<analyses::AudioMuseRow>;

    /// Several at once, in one transaction (an import's batch). Blocking.
    ///
    /// A file already analysed as it is (the same size and mtime, this version or newer) keeps its analysis and only
    /// takes what it lacks (0.15: rhythm, the library measured again on the PC): its beats may be Beat this!'s and its
    /// shapes worked out since, which a whole new row would throw away. Returns how many only took what they lacked.
    fn store_analyses(&self, tx: &CatalogueTx, items: &[(i64, String, u64, i64, crate::analysis::Analysis)]) -> Result<usize>;

    /// A file's analysis, while the file is as it was then (same size and mtime); any version. Blocking.
    fn analysis_of(&self, folder: FolderKey, rel: &str) -> Option<crate::analysis::Analysis>;

    /// When a file's analysis was made, and its version (the waveform's ETag), while the file is as it was then.
    fn analysis_stamp(&self, folder: FolderKey, rel: &str) -> Option<(i64, u32)>;

    /// A file's beats (decision 0046), while it is as it was analysed: `None` without such an analysis, `Some(None)`
    /// when that analysis has none worked out yet (it is from before they were kept). Blocking.
    fn beats_of(&self, folder: FolderKey, rel: &str) -> Option<Option<crate::analysis::Beats>>;

    /// Keeps a file's beats beside its analysis, which stays as it is, when that analysis is of the file as it was
    /// (`size`, `mtime`) when the beats were worked out; an analysis without a shape row gets one holding only them.
    /// Whether they were kept. Blocking.
    /// `by_beat_this`: they are Beat this!'s (decision 0049, amended), not the analysis' own grid.
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    fn store_beats(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64, beats: &crate::analysis::Beats, by_beat_this: bool) -> Result<bool>;

    /// Whether a file's kept beats are Beat this!'s (decision 0049, amended). Blocking.
    fn beats_are_beat_this(&self, folder: FolderKey, rel: &str) -> bool;

    /// Beat this!'s beats and downbeats (decision 0049, amended), in one transaction: each replaces what its file had.
    /// Blocking.
    fn store_beat_this(&self, tx: &CatalogueTx, rows: &[analyses::BeatThisRow]) -> Result<()>;

    /// A file's beats and downbeats by Beat this! (seconds), while the file is as it was heard. Blocking.
    fn beat_this_of(&self, folder: FolderKey, rel: &str) -> Option<(Vec<f64>, Vec<f64>)>;

    /// Present audio files without Beat this!'s beats for them as they are, newest first (by when the track was first
    /// seen), at most `limit`: all of them (`since` none: the PC's list), or those first seen or changed since `since`
    /// (seconds; the NAS's own, new music). (folder, rel, path, size, mtime). Blocking.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn without_beat_this(&self, since: Option<i64>, limit: usize) -> Result<Vec<(i64, String, PathBuf, u64, i64)>>;

    /// A file's signals (decision 0046, amended), as `beats_of`: `Some(None)` until the visuals first asked.
    fn signals_of(&self, folder: FolderKey, rel: &str) -> Option<Option<crate::analysis::signals::Signals>>;

    /// Keeps a file's signals beside its analysis, as `store_beats` keeps beats (and leaves them as they are).
    fn store_signals(&self, folder: FolderKey, rel: &str, size: u64, mtime: i64, signals: &crate::analysis::signals::Signals) -> Result<bool>;

    /// AN2.5's sweep: the signals kept for a file the catalogue has no row of, present or gone, dropped. Each library build's.
    fn sweep_signals(&self) -> usize;

    /// A file's waveform in three bands, as `signals_of`: `Some(None)` until it is first worked out. Apart from the shape (M1).
    fn band_wave_of(&self, folder: FolderKey, rel: &str) -> Option<Option<crate::analysis::band_wave::BandWave>>;

    /// Keeps a file's waveform in three bands, or the mark of one that failed, apart from the shape with its form (M1), where
    /// the file has an analysis as it is now (`size`, `mtime`): false where it has none.
    fn store_band_wave(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64, wave: &crate::analysis::band_wave::BandWave) -> Result<bool>;

    /// A file's spectrum (`analysis::spectrum`): None without an analysis as the file is now; Some(None) not worked
    /// out yet.
    fn spectrum_of(&self, folder: FolderKey, rel: &str) -> Option<Option<crate::analysis::spectrum::Spectrum>>;

    /// Keeps a file's spectrum beside its analysis (false: the file has no analysis as it is now); or the mark of one
    /// that could not be worked out (`spectrum::FAILED`).
    fn store_spectrum(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64, spectrum: &crate::analysis::spectrum::Spectrum) -> Result<bool>;

    /// Marks a file its waveform in three bands could not be worked out of (`band_wave::FAILED`), as it is now.
    fn store_band_wave_failed(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64) -> Result<bool>;

    /// P6 (W6): the waveform in three bands 0.16 kept in a file's shape row, copied apart where the file has none apart, is as it
    /// was analysed and as the pass took it (`size`, `mtime`), and that wave is of the current form or the mark of one that
    /// failed: what the part `band_wave` would have copied, had its mark not been set by hand (the runbook's escape). So the pass
    /// copies a kept wave and decodes none. One shape row read by its key (`KEPT_BAND_WAVE`: the signals behind it the one file's
    /// alone), never written. False: none to copy. Blocking.
    fn copy_kept_band_wave(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64) -> Result<bool>;

    /// Present files with an analysis as they are now but no waveform in three bands (or one of an older form), and not
    /// marked as failed: the analysis pass's work when it has nothing else to do, newest music first. Asked through the
    /// index of forms alone (M1, `without_band_wave_sql`). Blocking.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn without_band_wave(&self, limit: usize) -> Result<Vec<(i64, String, PathBuf, u64, i64)>>;

    /// Another live record of a record's names (folded as the had rule folds them, `identity::fold`) with a present file in one of
    /// `folders`: another edition of it there (OQ1, the owner: two records by their tracks, said by name, with no action). Its
    /// folder, the lowest. Blocking.
    fn other_edition_in(&self, record: i64, folders: &[FolderKey]) -> Result<Option<i64>>;

    /// 0.17's step's part `band_wave` (M1): the waveforms in three bands 0.16 kept in `analysis_shape`, copied into
    /// `analysis_band_wave` once, `batch` of the shape's rows at a time in key order, each batch a transaction of its own and
    /// the last one's last write the part's mark (`BAND_WAVE_MARK`). A start cut off goes on at the next from the last one
    /// copied: nothing else writes there before the mark, as the step runs before the pass and the pages. The shape is read and
    /// never written: a row rewritten is rewritten whole, its signals with it. It says it begins, and how many waves are apart
    /// at the first batch past every `BAND_WAVES_SAID` (W1), those of a start cut off counted. `after` hears each batch done but
    /// the last (what the tests cut it by). None: done before; else how many waves are apart now. Blocking.
    fn band_waves_apart(&self, batch: usize, after: &dyn Fn() -> Result<()>) -> Result<Option<u64>>;

    /// One of the shape's blobs worked out apart (`beats`, `bands`, `spectrum`), while the file is as it was analysed.
    fn shape_blob(&self, folder: FolderKey, rel: &str, column: &'static str) -> Option<Option<Vec<u8>>>;

    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    fn store_shape_blob(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64, column: &'static str, blob: &[u8]) -> Result<bool>;

    /// A present file's length as its tags were read (seconds, rounded up) and its sample rate: what a decode of it needs grows with
    /// them (SCENARIOS-AN1 AN1.2). None where neither is known. Blocking.
    fn length_of(&self, folder: FolderKey, rel: &str) -> Option<(u64, u32)>;

    /// A present file's path, size and mtime (an analysis worked out when it is asked for). Blocking.
    fn file_to_analyse(&self, folder: FolderKey, rel: &str) -> Option<(PathBuf, u64, i64)>;

    /// [`Catalogue::file_to_analyse`] read on `db`: a write's own transaction, or a reader.
    fn file_to_analyse_in(&self, db: &Connection, folder: FolderKey, rel: &str) -> Option<(PathBuf, u64, i64)>;

    /// A file the analysis pass could not hear for `work` (`analysis`, `beat_this`), as it is (`size`, `mtime`) and at the work's
    /// `version` (SCENARIOS-AN1 AN1.5): left out of the pass's questions until the file or the version changes. Blocking.
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    fn store_failed(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64, work: &str, version: u32) -> Result<()>;

    /// Present files that want an analysis: none yet, the file changed since (size or mtime), or an older version; and not marked as
    /// failed as they are now (AN1.5); newest first (by when the track was first seen), at most `limit`: (folder, rel, path, size,
    /// mtime). Blocking.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn unanalysed(&self, limit: usize) -> Result<Vec<(i64, String, PathBuf, u64, i64)>>;

    /// The "analyse again" job (the 0.19 foundation): `files`' analyses kept as an older version, so the pass (`unanalysed`) works them
    /// out anew at its own pace, while what they show (tempo, waveform) stays until then. A file with no analysis is the pass's
    /// already. Returns how many were marked. Blocking.
    fn analyse_again(&self, tx: &CatalogueTx, files: &[(i64, String)]) -> Result<usize>;

    /// The analysed present files whose genre tags take another tempo rule split than as written (`analysis::rule_changes`: as
    /// written is how the pass read them before 0.18.4; split is how it reads them since, `genres_of_file`, by their folder's
    /// encoding, the one split): the "analyse again" job's set, by (folder, rel). Blocking.
    fn tempo_changed_by_split(&self) -> Result<Vec<(i64, String)>>;

    /// How many present files have an analysis that is up to date, of how many (the pass's progress). Blocking.
    fn analysis_counts(&self) -> Result<(u64, u64)>;

    /// Tests elsewhere: these facts given, kept as a build keeps them with their core (a2), for every read until others are
    /// given: no build, no watcher. What a test states of them is what it reads.
    #[cfg(any(test, feature = "test-utils"))]
    fn facts_given_for_tests(&self, facts: Vec<cratarr_rules::crates::Facts>);

    /// Tests elsewhere: the facts as the catalogue alone reads them (`read_crate_facts` over its folders and rules, a track in
    /// several folders placed by none), given as [`Self::facts_given_for_tests`] gives them: none of what a build adds from its
    /// server (years, credits, types, words, albums, labels), nor its shaping (`share_words`, the exact size).
    #[cfg(any(test, feature = "test-utils"))]
    fn facts_read_alone_for_tests(&self);
}

impl AnalysesCatalogue for Catalogue {
    fn store_analysis(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64, a: &crate::analysis::Analysis) -> Result<()> {
        // SE1: the analysis, its shape and its bands' going, in one transaction.
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Media>();
        analyses::store_analysis(tx, folder, rel, size, mtime, a, analyses::now_secs())
    }

    fn replace_audiomuse(&self, tx: &CatalogueTx, rows: &[analyses::AudioMuseRow]) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Media>();
        tx.execute("DELETE FROM audiomuse", [])?;
        {
            let mut st = tx.prepare("INSERT OR REPLACE INTO audiomuse (track, energy, key, style, moods, embedding) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?;
            for r in rows {
                st.execute(params![r.track, r.energy, r.key, r.style, r.moods, r.embedding])?;
            }
        }
        Ok(())
    }

    fn audiomuse_of(&self, track: cratarr_domain::ids::TrackId) -> Option<analyses::AudioMuseRow> {
        let track = track.number();
        self.catalogue_file().read_or_default("audiomuse_of", |db| db
            .query_row("SELECT track, energy, key, style, moods, embedding FROM audiomuse WHERE track = ?1", [track], analyses::audiomuse_row)
            .optional()
            .ok()
            .flatten())
    }

    fn store_analyses(&self, tx: &CatalogueTx, items: &[(i64, String, u64, i64, crate::analysis::Analysis)]) -> Result<usize> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Media>();
        let now = analyses::now_secs();
        let mut filled = 0;
        for (folder, rel, size, mtime, a) in items {
            let kept = tx
                .prepare_cached("SELECT 1 FROM analysis WHERE folder = ?1 AND rel = ?2 AND size = ?3 AND mtime = ?4 AND version >= ?5")?
                .exists(params![folder, rel, *size as i64, mtime, a.version])?;
            if kept {
                tx.prepare_cached("UPDATE analysis SET four = coalesce(?3, four) WHERE folder = ?1 AND rel = ?2")?
                    .execute(params![folder, rel, a.rhythm.map(|r| r.four)])?;
                filled += 1;
            } else {
                analyses::store_analysis(tx, FolderKey::of_row(*folder), rel, *size, *mtime, a, now)?;
            }
        }
        Ok(filled)
    }

    fn analysis_of(&self, folder: FolderKey, rel: &str) -> Option<crate::analysis::Analysis> {
        self.catalogue_file().read_or_default("analysis_of", |db| {
            db.query_row(
                &format!(
                    "SELECT {ANALYSIS_COLS} FROM analysis a JOIN files f ON f.folder = a.folder AND f.rel = a.rel {SHAPE_JOIN}
                     WHERE a.folder = ?1 AND a.rel = ?2 AND a.size = f.size AND a.mtime = f.mtime"
                ),
                params![folder.number(), rel],
                analyses::analysis_row,
            )
            .optional()
            .ok()
            .flatten()
        })
    }

    fn analysis_stamp(&self, folder: FolderKey, rel: &str) -> Option<(i64, u32)> {
        self.catalogue_file().read_or_default("analysis_stamp", |db| db
            .query_row(
                "SELECT a.analysed_at, a.version FROM analysis a JOIN files f ON f.folder = a.folder AND f.rel = a.rel
                 WHERE a.folder = ?1 AND a.rel = ?2 AND a.size = f.size AND a.mtime = f.mtime",
                params![folder.number(), rel],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .ok()
            .flatten())
    }

    fn beats_of(&self, folder: FolderKey, rel: &str) -> Option<Option<crate::analysis::Beats>> {
        self.shape_blob(folder, rel, "beats").map(|b| b.map(crate::analysis::Beats))
    }

    fn store_beats(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64, beats: &crate::analysis::Beats, by_beat_this: bool) -> Result<bool> {
        let kept = self.store_shape_blob(tx, folder, rel, size, mtime, "beats", &beats.0)?;
        if kept {
            let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Media>();
        tx.execute(
                "UPDATE analysis_shape SET beats_by = ?3 WHERE folder = ?1 AND rel = ?2",
                params![folder.number(), rel, by_beat_this.then_some(1)],
            )?;
        }
        Ok(kept)
    }

    fn beats_are_beat_this(&self, folder: FolderKey, rel: &str) -> bool {
        self.catalogue_file().read_or_default("beats_are_beat_this", |db| db
            .query_row("SELECT beats_by FROM analysis_shape WHERE folder = ?1 AND rel = ?2", params![folder.number(), rel], |r| r.get::<_, Option<i64>>(0))
            .optional()
            .ok()
            .flatten()
            .flatten()
            == Some(1))
    }

    fn store_beat_this(&self, tx: &CatalogueTx, rows: &[analyses::BeatThisRow]) -> Result<()> {
        let millis = |v: &[u32]| v.iter().flat_map(|m| m.to_le_bytes()).collect::<Vec<u8>>();
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Media>();
        let now = analyses::now_secs();
        {
            let mut st = tx.prepare(
                "INSERT OR REPLACE INTO beat_this (folder, rel, size, mtime, beats, downbeats, at, meter, meter_sure)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for r in rows {
                let (meter, sure) = meter_of(&r.beats, &r.downbeats);
                st.execute(params![r.folder.number(), r.rel, r.size as i64, r.mtime, millis(&r.beats), millis(&r.downbeats), now, meter, sure])?;
            }
        }
        Ok(())
    }

    fn beat_this_of(&self, folder: FolderKey, rel: &str) -> Option<(Vec<f64>, Vec<f64>)> {
        let seconds = |b: Vec<u8>| b.chunks_exact(4).map(|c| f64::from(u32::from_le_bytes([c[0], c[1], c[2], c[3]])) / 1000.0).collect::<Vec<f64>>();
        self.catalogue_file().read_or_default("beat_this_of", |db| db
            .query_row(
                &format!(
                    "SELECT b.beats, b.downbeats FROM beat_this b JOIN files f ON f.folder = b.folder AND f.rel = b.rel
                     WHERE b.folder = ?1 AND b.rel = ?2 AND b.size = f.size AND b.mtime = f.mtime AND {PRESENT_F}"
                ),
                params![folder.number(), rel],
                |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?)),
            )
            .optional()
            .ok()
            .flatten()
            .map(|(b, d)| (seconds(b), seconds(d))))
    }

    fn without_beat_this(&self, since: Option<i64>, limit: usize) -> Result<Vec<(i64, String, PathBuf, u64, i64)>> {
        let folders = self.folders();
        let db = self.reader()?;
        let mut st = db.prepare(&format!(
            "SELECT f.folder, f.rel, f.size, f.mtime FROM files f
               LEFT JOIN beat_this b ON b.folder = f.folder AND b.rel = f.rel AND b.size = f.size AND b.mtime = f.mtime
               LEFT JOIN analysis_failed x ON x.folder = f.folder AND x.rel = f.rel AND x.work = 'beat_this' AND x.size = f.size AND x.mtime = f.mtime
               LEFT JOIN tracks t ON t.id = f.track
             WHERE {PRESENT_F} AND f.state = ?1 AND b.rel IS NULL AND x.rel IS NULL AND (?2 IS NULL OR t.born >= ?2 OR f.mtime >= ?2)
             ORDER BY t.born DESC, f.mtime DESC, f.rel LIMIT ?3"
        ))?;
        let rows = st.query_map(params![READ, since, i64::try_from(limit).unwrap_or(i64::MAX)], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?.max(0) as u64, r.get::<_, i64>(3)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (folder, rel, size, mtime) = row?;
            if let Some(root) = folders.get(FolderKey::of_row(folder)) {
                let path = root.join(&rel);
                out.push((folder, rel, path, size, mtime));
            }
        }
        Ok(out)
    }

    fn signals_of(&self, folder: FolderKey, rel: &str) -> Option<Option<crate::analysis::signals::Signals>> {
        // The file as it is now, as analysed (as `shape_blob` judges), then its signals in their own file (SCENARIOS-AN2 AN2.5).
        let (size, mtime): (i64, i64) = self.catalogue_file().read_or_default("signals_of", |c| c
            .query_row(
                "SELECT f.size, f.mtime FROM analysis a JOIN files f ON f.folder = a.folder AND f.rel = a.rel
                 WHERE a.folder = ?1 AND a.rel = ?2 AND a.size = f.size AND a.mtime = f.mtime",
                params![folder.number(), rel],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .ok()
            .flatten())?;
        Some(self.signals().get().and_then(|s| s.get(folder, rel, size, mtime)).map(crate::analysis::signals::Signals))
    }

    fn store_signals(&self, folder: FolderKey, rel: &str, size: u64, mtime: i64, signals: &crate::analysis::signals::Signals) -> Result<bool> {
        // Only for a file analysed as it is now (as `store_shape_blob` keeps the shape), in the signals' own file (AN2.5).
        let as_now = self.catalogue_file().read_blocking("store_signals", |c| Ok(c
            .query_row("SELECT 1 FROM analysis WHERE folder = ?1 AND rel = ?2 AND size = ?3 AND mtime = ?4", params![folder.number(), rel, size as i64, mtime], |_| Ok(()))
            .optional()?
            .is_some()))?;
        if !as_now {
            return Ok(false);
        }
        self.signals().get().map_or(Ok(false), |s| s.put(folder, rel, size as i64, mtime, &signals.0))
    }

    fn sweep_signals(&self) -> usize {
        let Some(signals) = self.signals().get().filter(|s| s.opened()) else { return 0 };
        self.catalogue_file().read_or_default("sweep_signals", |db| {
            let Ok(mut st) = db.prepare_cached("SELECT 1 FROM files WHERE folder = ?1 AND rel = ?2") else { return 0 };
            signals.sweep(&mut |folder, rel| !st.exists(params![folder, rel]).unwrap_or(true))
        })
    }

    fn band_wave_of(&self, folder: FolderKey, rel: &str) -> Option<Option<crate::analysis::band_wave::BandWave>> {
        self.catalogue_file().read_or_default("band_wave_of", |db| db
            .query_row(
                "SELECT w.band_wave FROM analysis a JOIN files f ON f.folder = a.folder AND f.rel = a.rel
                   LEFT JOIN analysis_band_wave w ON w.folder = a.folder AND w.rel = a.rel
                 WHERE a.folder = ?1 AND a.rel = ?2 AND a.size = f.size AND a.mtime = f.mtime",
                params![folder.number(), rel],
                |r| r.get::<_, Option<Vec<u8>>>(0),
            )
            .optional()
            .ok()
            .flatten()
            .map(|w| w.map(crate::analysis::band_wave::BandWave)))
    }

    fn store_band_wave(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64, wave: &crate::analysis::band_wave::BandWave) -> Result<bool> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Media>();
        let n = tx.execute(
            "INSERT INTO analysis_band_wave (folder, rel, form, band_wave)
               SELECT ?1, ?2, ?5, ?6 WHERE EXISTS (SELECT 1 FROM analysis a WHERE a.folder = ?1 AND a.rel = ?2 AND a.size = ?3 AND a.mtime = ?4)
             ON CONFLICT (folder, rel) DO UPDATE SET form = excluded.form, band_wave = excluded.band_wave",
            params![folder.number(), rel, size as i64, mtime, wave.form(), wave.0],
        )?;
        Ok(n > 0)
    }

    fn spectrum_of(&self, folder: FolderKey, rel: &str) -> Option<Option<crate::analysis::spectrum::Spectrum>> {
        self.shape_blob(folder, rel, "spectrum").map(|b| b.map(crate::analysis::spectrum::Spectrum))
    }

    fn store_spectrum(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64, spectrum: &crate::analysis::spectrum::Spectrum) -> Result<bool> {
        self.store_shape_blob(tx, folder, rel, size, mtime, "spectrum", &spectrum.0)
    }

    fn store_band_wave_failed(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64) -> Result<bool> {
        self.store_band_wave(tx, folder, rel, size, mtime, &crate::analysis::band_wave::BandWave(vec![crate::analysis::band_wave::FAILED]))
    }

    fn copy_kept_band_wave(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64) -> Result<bool> {
        use crate::analysis::band_wave::BandWave;
        if self.file_to_analyse_in(tx, folder, rel).is_none_or(|(_, s, m)| (s, m) != (size, mtime)) {
            return Ok(false);
        }
        // SE1: changed, in one transaction.
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Media>();
        if tx.query_row("SELECT 1 FROM analysis_band_wave WHERE folder = ?1 AND rel = ?2", params![folder.number(), rel], |_| Ok(())).optional()?.is_some() {
            return Ok(false);
        }
        let kept: Option<Vec<u8>> = tx.query_row(analyses::KEPT_BAND_WAVE, params![folder.number(), rel], |r| r.get(0)).optional()?.flatten();
        // An older form is worked out again, as the pass's question asks it to be.
        let Some(wave) = kept.map(BandWave).filter(|w| w.form() != 0) else { return Ok(false) };
        let n = tx.execute(
            "INSERT INTO analysis_band_wave (folder, rel, form, band_wave)
                   SELECT ?1, ?2, ?5, ?6 WHERE EXISTS (SELECT 1 FROM analysis a WHERE a.folder = ?1 AND a.rel = ?2 AND a.size = ?3 AND a.mtime = ?4)
                 ON CONFLICT (folder, rel) DO NOTHING",
            params![folder.number(), rel, size as i64, mtime, wave.form(), wave.0],
        )?;
        Ok(n > 0)
    }

    fn without_band_wave(&self, limit: usize) -> Result<Vec<(i64, String, PathBuf, u64, i64)>> {
        use crate::{analysis::band_wave::FAILED, analysis::band_wave::FORMAT};
        let folders = self.folders();
        let db = self.reader()?;
        let mut st = db.prepare(&analyses::without_band_wave_sql())?;
        let rows = st.query_map(params![READ, FORMAT, FAILED, limit as i64], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?.max(0) as u64, r.get::<_, i64>(3)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (folder, rel, size, mtime) = row?;
            let Some(root) = folders.get(FolderKey::of_row(folder)) else { continue };
            out.push((folder, rel.clone(), root.join(&rel), size, mtime));
        }
        Ok(out)
    }

    fn other_edition_in(&self, record: i64, folders: &[FolderKey]) -> Result<Option<i64>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        if folders.is_empty() {
            return Ok(None);
        }
        let db = self.reader()?;
        let named: Option<(String, String)> =
            db.query_row("SELECT COALESCE(artist, ''), COALESCE(title, '') FROM records WHERE id = ?1", [record], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let Some((artist, title)) = named.map(|(a, t)| (cratarr_domain::identity::fold(&a), cratarr_domain::identity::fold(&t))).filter(|(a, t)| !a.is_empty() && !t.is_empty()) else {
            return Ok(None);
        };
        let within = folders.iter().map(|f| f.number().to_string()).collect::<Vec<_>>().join(", ");
        let mut st = db.prepare(&format!(
            "SELECT COALESCE(r.artist, ''), COALESCE(r.title, ''), min(f.folder) FROM records r JOIN tracks t ON t.record = r.id JOIN files f ON f.track = t.id
             WHERE r.id != ?1 AND r.merged_into IS NULL AND {PRESENT_F} AND f.folder IN ({within}) GROUP BY r.id ORDER BY 3"
        ))?;
        let rows = st.query_map([record], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?;
        for row in rows {
            let (a, t, folder) = row?;
            if cratarr_domain::identity::fold(&a) == artist && cratarr_domain::identity::fold(&t) == title {
                return Ok(Some(folder));
            }
        }
        Ok(None)
    }

    #[expect(clippy::excessive_nesting, reason = "over the limit when it was set (decision 0117)")]
    fn band_waves_apart(&self, batch: usize, after: &dyn Fn() -> Result<()>) -> Result<Option<u64>> {
        use crate::analysis::band_wave::BandWave;
        // Where it stands, read on a reader (H1), then each batch its own write_blocking (the writer let go between batches,
        // while `after` runs). The step runs alone, so nothing moves it between the two.
        let start = self.catalogue_file().read_blocking("band_waves_apart", |db| {
            // SE2: catalogue.meta made as the catalogue, its file's owner.
            let meta_marked = cratarr_store::catalogue::as_catalogue(|| db.query_row("SELECT 1 FROM meta WHERE key = ?1", [analyses::BAND_WAVE_MARK], |_| Ok(())).optional())?.is_some();
            if meta_marked {
                return Ok(None);
            }
            let from: (i64, String) = db
                .query_row("SELECT folder, rel FROM analysis_band_wave ORDER BY folder DESC, rel DESC LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?
                .unwrap_or((i64::MIN, String::new()));
            let apart = db.query_row("SELECT count(*) FROM analysis_band_wave", [], |r| r.get::<_, i64>(0))?.max(0) as u64;
            Ok(Some((from, apart)))
        })?;
        let Some((mut from, mut apart)) = start else { return Ok(None) };
        tracing::info!(target: "library", "0.17's step, part band_wave");
        let mut said = apart / analyses::BAND_WAVES_SAID;
        loop {
            let (next, added, done) = self.catalogue_file().owned::<cratarr_core::db::marks::Media>().write_blocking(|tx| {
                let rows: Vec<(i64, String, Option<Vec<u8>>)> = tx
                    .prepare("SELECT folder, rel, band_wave FROM analysis_shape WHERE (folder, rel) > (?1, ?2) ORDER BY folder, rel LIMIT ?3")?
                    .query_map(params![from.0, from.1, batch as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .collect::<rusqlite::Result<_>>()?;
                let last = rows.len() < batch;
                let next = rows.last().map(|(folder, rel, _)| (*folder, rel.clone()));
                let mut added = 0u64;
                {
                    let mut put = tx.prepare("INSERT OR IGNORE INTO analysis_band_wave (folder, rel, form, band_wave) VALUES (?1, ?2, ?3, ?4)")?;
                    for (folder, rel, wave) in rows {
                        let Some(wave) = wave.map(BandWave) else { continue };
                        added += put.execute(params![folder, rel, wave.form(), wave.0])? as u64;
                    }
                }
                if last {
                    let all: i64 = tx.query_row("SELECT count(*) FROM analysis_band_wave", [], |r| r.get(0))?;
                    {
                        // SE2: catalogue.meta made as the catalogue, its file's owner.
                        let _catalogue = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
                        tx.execute("INSERT INTO meta (key, value) VALUES (?1, ?2)", params![analyses::BAND_WAVE_MARK, serde_json::json!({ "band_waves": all }).to_string()])?;
                    }
                    return Ok((next, added, Some(all.max(0) as u64)));
                }
                Ok((next, added, None))
            })?;
            if let Some(n) = next {
                from = n;
            }
            apart += added;
            if let Some(all) = done {
                return Ok(Some(all));
            }
            if apart / analyses::BAND_WAVES_SAID > said {
                said = apart / analyses::BAND_WAVES_SAID;
                tracing::info!(target: "library", band_waves = apart, "0.17's step: waveforms in three bands apart so far");
            }
            after()?;
        }
    }

    fn shape_blob(&self, folder: FolderKey, rel: &str, column: &'static str) -> Option<Option<Vec<u8>>> {
        self.catalogue_file().read_or_default("shape_blob", |db| db
            .query_row(
                &format!(
                    "SELECT s.{column} FROM analysis a JOIN files f ON f.folder = a.folder AND f.rel = a.rel {SHAPE_JOIN}
                     WHERE a.folder = ?1 AND a.rel = ?2 AND a.size = f.size AND a.mtime = f.mtime"
                ),
                params![folder.number(), rel],
                |r| r.get::<_, Option<Vec<u8>>>(0),
            )
            .optional()
            .ok()
            .flatten())
    }

    fn store_shape_blob(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64, column: &'static str, blob: &[u8]) -> Result<bool> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Media>();
        let n = tx.execute(
            &format!(
                "INSERT INTO analysis_shape (folder, rel, {column})
                   SELECT ?1, ?2, ?5 WHERE EXISTS (SELECT 1 FROM analysis a WHERE a.folder = ?1 AND a.rel = ?2 AND a.size = ?3 AND a.mtime = ?4)
                 ON CONFLICT (folder, rel) DO UPDATE SET {column} = excluded.{column}"
            ),
            params![folder.number(), rel, size as i64, mtime, blob],
        )?;
        Ok(n > 0)
    }

    fn length_of(&self, folder: FolderKey, rel: &str) -> Option<(u64, u32)> {
        let (ms, rate): (Option<i64>, Option<i64>) = self.catalogue_file().read_or_default("length_of", |c| c
            .query_row(&format!("SELECT duration_ms, rate FROM files WHERE folder = ?1 AND rel = ?2 AND {PRESENT}"), params![folder.number(), rel], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .ok()
            .flatten())?;
        let secs = u64::try_from(ms?).ok()?.div_ceil(1_000);
        Some((secs, rate.and_then(|r| u32::try_from(r).ok()).filter(|r| *r > 0).unwrap_or(44_100)))
    }

    fn file_to_analyse(&self, folder: FolderKey, rel: &str) -> Option<(PathBuf, u64, i64)> {
        self.catalogue_file().read_or_default("file_to_analyse", |c| self.file_to_analyse_in(c, folder, rel))
    }

    fn file_to_analyse_in(&self, db: &Connection, folder: FolderKey, rel: &str) -> Option<(PathBuf, u64, i64)> {
        let root = self.folders().get(folder).cloned()?;
        let (size, mtime): (i64, i64) = db
            .query_row(&format!("SELECT size, mtime FROM files WHERE folder = ?1 AND rel = ?2 AND {PRESENT}"), params![folder.number(), rel], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
            .ok()
            .flatten()?;
        Some((root.join(rel), size.max(0) as u64, mtime))
    }

    fn store_failed(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, size: u64, mtime: i64, work: &str, version: u32) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Media>();
        tx.execute(
            "INSERT OR REPLACE INTO analysis_failed (folder, rel, work, size, mtime, version) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![folder.number(), rel, work, size as i64, mtime, version],
        )?;
        Ok(())
    }

    fn unanalysed(&self, limit: usize) -> Result<Vec<(i64, String, PathBuf, u64, i64)>> {
        let folders = self.folders();
        let db = self.reader()?;
        let mut st = db.prepare(&format!(
            "SELECT f.folder, f.rel, f.size, f.mtime FROM files f
               LEFT JOIN analysis a ON a.folder = f.folder AND a.rel = f.rel
               LEFT JOIN analysis_failed x ON x.folder = f.folder AND x.rel = f.rel AND x.work = 'analysis' AND x.size = f.size AND x.mtime = f.mtime AND x.version >= ?2
               LEFT JOIN tracks t ON t.id = f.track
             WHERE {PRESENT_F} AND f.state = ?1 AND x.rel IS NULL
               AND (a.rel IS NULL OR a.size != f.size OR a.mtime != f.mtime OR a.version < ?2)
             ORDER BY t.born DESC, f.mtime DESC LIMIT ?3"
        ))?;
        let rows = st.query_map(params![READ, crate::analysis::VERSION, limit as i64], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?.max(0) as u64, r.get::<_, i64>(3)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (folder, rel, size, mtime) = row?;
            let Some(root) = folders.get(FolderKey::of_row(folder)) else { continue };
            out.push((folder, rel.clone(), root.join(&rel), size, mtime));
        }
        Ok(out)
    }

    fn analyse_again(&self, tx: &CatalogueTx, files: &[(i64, String)]) -> Result<usize> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Media>();
        let mut st = tx.prepare_cached("UPDATE analysis SET version = 0 WHERE folder = ?1 AND rel = ?2")?;
        let mut marked = 0;
        for (folder, rel) in files {
            marked += st.execute(params![folder, rel])?;
        }
        Ok(marked)
    }

    fn tempo_changed_by_split(&self) -> Result<Vec<(i64, String)>> {
        let rows: Vec<(i64, String, String)> = {
            let db = self.reader()?;
            let mut st = db.prepare(&format!(
                "SELECT t.folder, t.rel, t.value FROM tags t
                   JOIN files f ON f.folder = t.folder AND f.rel = t.rel
                   JOIN analysis a ON a.folder = f.folder AND a.rel = f.rel AND a.size = f.size AND a.mtime = f.mtime
                 WHERE {PRESENT_F} AND t.name = 'genre' ORDER BY t.folder, t.rel, t.n"
            ))?;
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?
        };
        let mut written: std::collections::BTreeMap<(i64, String), Vec<String>> = std::collections::BTreeMap::new();
        for (folder, rel, value) in rows {
            written.entry((folder, rel)).or_default().push(value);
        }
        let rules = self.folder_rules_field().read().unwrap_or_else(|p| p.into_inner());
        Ok(written
            .into_iter()
            .filter(|((folder, _), values)| {
                let split = rules.encoding(FolderKey::of_row(*folder)).words_of(values.iter().map(String::as_str));
                crate::analysis::rule_changes(values, &split)
            })
            .map(|(file, _)| file)
            .collect())
    }

    fn analysis_counts(&self) -> Result<(u64, u64)> {
        let db = self.reader()?;
        let (done, all): (i64, i64) = db.query_row(
            &format!(
                "SELECT count(a.rel), count(*) FROM files f LEFT JOIN analysis a
                   ON a.folder = f.folder AND a.rel = f.rel AND a.size = f.size AND a.mtime = f.mtime AND a.version >= ?2
                 WHERE {PRESENT_F} AND f.state = ?1"
            ),
            params![READ, crate::analysis::VERSION],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok((done.max(0) as u64, all.max(0) as u64))
    }

    #[cfg(any(test, feature = "test-utils"))]
    fn facts_given_for_tests(&self, facts: Vec<cratarr_rules::crates::Facts>) {
        let facts = Arc::new(facts);
        let core = Arc::new(cratarr_rules::crates::AlikeCore::of(&facts, &HashMap::new()));
        let kept = cratarr_domain::facts_due::Kept { stamps: cratarr_domain::facts_due::Stamps::default(), at: now(), took: 0 };
        let old = self.facts().lock().unwrap_or_else(|p| p.into_inner()).replace(KeptFacts { kept, facts, core });
        drop(old);
        self.tell_facts_swapped();
    }

    #[cfg(any(test, feature = "test-utils"))]
    fn facts_read_alone_for_tests(&self) {
        let reader = self.reader().expect("the catalogue's reader");
        let several: HashMap<i64, Option<Place>> = tracks_of_several(&reader).expect("its tracks in several folders").into_iter().map(|t| (t, None)).collect();
        let facts = crate::analyses_catalogue::read_crate_facts(&reader, &self.folders(), &self.folder_rules(), &several).expect("its facts as read");
        drop(reader);
        self.facts_given_for_tests(facts);
    }
}

#[cfg(any(test, feature = "test-utils"))]
mod tests;

/// Test support of the trait's sources, beside their tests: as each source named its own.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    pub use super::tests::catalogue_testing::*;
}
