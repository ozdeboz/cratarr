//! The library's words (0.9.7; decision 0097, the one store): every record's genres, styles, moods and tags from
//! every source, merged in `store` and read by every reader through the crates' facts (`build`: each file's facts take
//! its record's words and its own), and by a record's view and a word's menu (`stored`).
//!
//! - **Sources**: the files' tags (Genre, STYLE, MOOD read again, Grouping), AudioMuse's styles with their scores and its
//!   moods (mood is AudioMuse's alone), MusicBrainz's genres and tags, Discogs' genres and styles, Last.fm's tags (by album,
//!   and by artist for each of the artist's albums at half their weight), a record's own Bandcamp page's tags (kept as the
//!   page is read: `keep_bandcamp`), the household's album tags, and what is set by hand (0089).
//! - **Kind** by the word, not by who said it (`store::Library`: the 26 of `shared/genres.json`, the callers' styles, the
//!   rest tags); **weight** and floor as 0.9.7's (`store::FLOOR`).

use cratarr_domain::ids::FolderKey;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use cratarr_rules::crates::word_list;

use anyhow::Result;
use cratarr_catalogue::catalogue_ext::CatalogueCrateFacts;
use cratarr_base::app::base_data::BaseData;
use cratarr_catalogue::catalogue_data::CatalogueData;
use cratarr_discography::discography_data::UserDataOverrides;
use crate::app::records_library::RecordsLibrary;
use cratarr_discography::discography_catalogue::CatalogueReferences;

pub mod catalogue;
pub mod store;

/// The kinds, in search's order.
pub const KINDS: [&str; 4] = ["genre", "style", "mood", "tag"];

/// An artist's words count for each of their albums at this share.
const ARTIST_SHARE: f32 = 0.5;

/// Words changed, by any way (a record's or a track's set by hand, aliases, a merge, a kind's sources or writing): the
/// pages read the open record, the Library and Health again (the live channel's `changed` of area `words`).
static CHANGED: std::sync::OnceLock<tokio::sync::broadcast::Sender<()>> = std::sync::OnceLock::new();

fn changed_channel() -> &'static tokio::sync::broadcast::Sender<()> {
    CHANGED.get_or_init(|| tokio::sync::broadcast::channel(16).0)
}

/// Told that the words changed.
pub fn tell_changed() {
    let _ = changed_channel().send(());
}

/// Listened to by the live channel.
pub fn subscribe() -> tokio::sync::broadcast::Receiver<()> {
    changed_channel().subscribe()
}

/// A word's key: its words as search reads them ("Hip-Hop" and "hip hop" are one).
pub fn key(word: &str) -> String {
    cratarr_rules::genres::key(word)
}


/// The store as last built with the crates' facts (`build`), kept beside them on their catalogue: each record's words by its id
/// (Cratarr's own library's), and every word by kind and key with its one spelling and every source that says it anywhere.
#[derive(Debug, Default)]
pub struct Stored {
    pub records: HashMap<String, store::Words>,
    pub words: HashMap<(cratarr_base::app::words::store::Kind, String), (String, Vec<store::Source>)>,
}

impl Stored {
    /// A word as a word's menu names it: its kind, its one spelling, its sources (`kind:` as the word crates' ids).
    pub fn word(&self, kind: &str, word: &str) -> Option<WordOf> {
        let kind = cratarr_base::app::words::store::Kind::of(kind)?;
        let (shown, sources) = self.words.get(&(kind, key(word)))?;
        Some(WordOf { kind, word: shown.clone(), sources: sources.clone() })
    }
}

/// A word with every source that says it anywhere (a word crate's `word`: its menu's header).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
pub struct WordOf {
    pub kind: cratarr_base::app::words::store::Kind,
    pub word: String,
    pub sources: Vec<store::Source>,
}

/// A track's genres as the words layer holds them (SCENARIOS-DC1b TK14, T-DC1b-21): its own where they differ from its record's,
/// else its record's, strongest first; GEN's sort and links made them (a style is never one, a blend gives none). None where the
/// store holds no words of its record.
pub fn track_genres(stored: &Stored, album: &str, track: &str) -> Vec<String> {
    stored.records.get(album).map(|w| w.of_track(track, cratarr_base::app::words::store::Kind::Genre).iter().map(|w| w.word.clone()).collect()).unwrap_or_default()
}

/// The store as last built with `catalogue`'s facts, without building it: for a reader that holds the facts it was built with.
pub fn stored_now(catalogue: &cratarr_store::catalogue::Catalogue) -> Option<Arc<Stored>> {
    let kept = catalogue.words_kept().lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    kept.downcast().ok()
}

/// The store as built with the crates' facts, built now where they were not. Blocking.
pub fn stored(catalogue: &Arc<cratarr_store::catalogue::Catalogue>) -> Result<Arc<Stored>> {
    catalogue.crate_facts_for_request()?;
    Ok(stored_now(catalogue).unwrap_or_default())
}

/// The store built (decision 0097) from the crates' facts as read (each file's tags and AudioMuse's), the services'
/// words, the household's tags and what is set by hand, and the facts' words made the store's: a file's genres,
/// styles, moods and tags become its record's and its own, so every reader of the facts reads the store. A file of no
/// record of the library is a record of its own. Blocking.
#[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
pub fn build(library: &cratarr_index::serve::library::Library, catalogue: &cratarr_store::catalogue::Catalogue, userdata: &cratarr_store::userdata::UserData, album_of: &HashMap<String, String>, facts: &mut [cratarr_rules::crates::Facts]) -> Result<()> {
    use store::{RecordIn, Said, Source, TrackIn};
    use cratarr_base::app::words::store::Kind;
    let track_id = |f: &cratarr_rules::crates::Facts| f.track.map_or_else(|| f.rel.clone(), cratarr_rules::ids::song);
    let mut order: Vec<String> = Vec::new();
    let mut files: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, f) in facts.iter().enumerate() {
        let record = f.track.and_then(|t| album_of.get(&cratarr_rules::ids::song(t))).cloned().unwrap_or_else(|| format!("line:{}", f.rel));
        files
            .entry(record.clone())
            .or_insert_with(|| {
                order.push(record);
                Vec::new()
            })
            .push(i);
    }
    // The services' words and the household's tags, by the records they are said of (an artist's: each of theirs). What is
    // said of a record no album holds now reaches nothing.
    let mut albums: HashSet<String> = HashSet::new();
    let mut by_artist: HashMap<String, Vec<String>> = HashMap::new();
    for (id, artist, _) in library.album_word_inputs()? {
        by_artist.entry(artist).or_default().push(id.clone());
        albums.insert(id);
    }
    let mut said: HashMap<String, Vec<Said>> = HashMap::new();
    for (subject, source, word, raw_kind, weight) in userdata.all_words()? {
        let Some(source) = Source::of(&source) else { continue };
        let (held, share): (&[String], f32) = match subject.split_once(':') {
            Some(("album", album)) => (albums.get(album).map_or(&[], std::slice::from_ref), 1.0),
            Some(("artist", artist)) => (by_artist.get(artist).map_or(&[], Vec::as_slice), ARTIST_SHARE),
            _ => continue,
        };
        for a in held {
            said.entry(a.clone()).or_default().push(Said { source, word: word.clone(), raw_kind: raw_kind.clone(), weight: weight as f32 * share });
        }
    }
    for (album, tag) in userdata.all_album_tags()? {
        if albums.contains(&album) {
            said.entry(album).or_default().push(Said { source: Source::Household, word: tag, raw_kind: "tag".into(), weight: 1.0 });
        }
    }
    let overrides = userdata.overrides()?;
    // Each kind's aliases and the sources switched off for it (the Catalogue sheet, 0.15); a track's own words by hand.
    let aliases = catalogue::aliases(catalogue, userdata);
    let off = catalogue::off(userdata);
    let mut own: HashMap<String, HashMap<Kind, Vec<String>>> = HashMap::new();
    for (track, kind, words) in userdata.all_track_words()? {
        if let Some(k) = Kind::of(&kind) {
            own.entry(track).or_default().insert(k, words);
        }
    }
    // A record as the store reads it, made as it is asked for: every one at once held each file's words a second time.
    let record_in = |id: &String, facts: &[cratarr_rules::crates::Facts]| {
        let tracks = files[id]
            .iter()
            .map(|&i| {
                let f = &facts[i];
                let read = f.read_words.as_deref().cloned().unwrap_or_default();
                TrackIn {
                    id: track_id(f),
                    genre: f.genres.iter().map(|w| w.to_string()).collect(),
                    style: read.style,
                    mood: read.mood,
                    tag: f.tags.iter().map(|w| w.to_string()).collect(),
                    heard: f.clap_moods.is_some(),
                    heard_styles: read.heard,
                    heard_moods: f.moods.iter().map(|w| w.to_string()).collect(),
                    hand: own.get(&track_id(f)).cloned().unwrap_or_default(),
                }
            })
            .collect();
        let hand = overrides.get(id).map(hand_of).unwrap_or_default();
        RecordIn { id: id.clone(), tracks, said: said.get(id).cloned().unwrap_or_default(), hand }
    };
    let lib = store::Library::of(order.iter().map(|id| record_in(id, facts)), &aliases).with_off(off);
    let mut out = Stored::default();
    // Each album's and song's genres, as the library shows them (FINDINGS-SF, Q-SF-c: the store the only answer).
    let mut shown = cratarr_index::serve::library::StoreGenres::default();
    for id in &order {
        let r = record_in(id, facts);
        let w = store::record(&lib, &r);
        let held = !r.id.starts_with("line:");
        let mut album = held.then(|| cratarr_index::serve::library::AlbumGenres {
            genres: w.kinds.iter().filter(|k| k.kind == Kind::Genre).flat_map(|k| k.words.iter().map(|x| x.word.clone())).collect(),
            songs: Default::default(),
        });
        for (t, &i) in r.tracks.iter().zip(&files[&r.id]) {
            let list = |k: Kind| -> Vec<String> { w.of_track(&t.id, k).iter().map(|x| x.word.clone()).collect() };
            if let Some(a) = album.as_mut() {
                a.songs.insert(t.id.clone(), list(Kind::Genre));
            }
            let f = &mut facts[i];
            (f.genres, f.styles, f.moods, f.tags) = (word_list(list(Kind::Genre)), word_list(list(Kind::Style)), word_list(list(Kind::Mood)), word_list(list(Kind::Tag)));
            f.read_words = None;
        }
        for k in w.kinds.iter().chain(w.tracks.iter().flat_map(|t| t.kinds.iter())) {
            for x in &k.words {
                let e = out.words.entry((k.kind, key(&x.word))).or_insert_with(|| (x.word.clone(), Vec::new()));
                for s in &x.sources {
                    if !e.1.contains(s) {
                        e.1.push(*s);
                    }
                }
            }
        }
        if let Some(a) = album {
            shown.albums.insert(r.id.clone(), a);
        }
        if !r.id.starts_with("line:") {
            out.records.insert(r.id.clone(), w);
        }
    }
    for (_, sources) in out.words.values_mut() {
        sources.sort();
    }
    *catalogue.words_kept().lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(out));
    library.set_store_genres(shown);
    Ok(())
}

/// A record's words as its Edit sets them by hand (0089's fields: `genres`, `styles`, … each a list, or null to reset; GEN.25):
/// each word typed into the genre or the style row routed by the word into its own row as the record shows it now (`stored`), so a
/// routed word edits that row, never a list of that word alone, and a row that gains or loses no word of its own kind is left as
/// it is. The other fields as sent.
pub fn record_by_hand(stored: &Stored, album: &str, facts: &[(String, Option<serde_json::Value>)]) -> Vec<(String, Option<serde_json::Value>)> {
    let list = |field: &str| -> Option<Vec<String>> { facts.iter().find(|(f, _)| f == field)?.1.clone().and_then(|v| serde_json::from_value(v).ok()) };
    let (genres, styles) = (list("genres"), list("styles"));
    if genres.is_none() && styles.is_none() {
        return facts.to_vec();
    }
    let shown = |kind: cratarr_base::app::words::store::Kind| -> Vec<String> {
        stored.records.get(album).and_then(|w| w.kinds.iter().find(|k| k.kind == kind)).map(|k| k.words.iter().map(|x| x.word.clone()).collect()).unwrap_or_default()
    };
    let routed = store::route(&shown(cratarr_base::app::words::store::Kind::Genre), &shown(cratarr_base::app::words::store::Kind::Style), genres.as_deref(), styles.as_deref());
    let made = [("genres", routed.genres), ("styles", routed.styles)];
    // The rows sent go; each list made comes in its row's place; a reset of a row nothing was routed into stays.
    let mut out: Vec<(String, Option<serde_json::Value>)> = facts
        .iter()
        .filter(|(f, v)| match f.as_str() {
            "genres" | "styles" => v.is_none() && !made.iter().any(|(m, l)| m == f && l.is_some()),
            _ => true,
        })
        .cloned()
        .collect();
    out.extend(made.into_iter().filter_map(|(f, l)| Some((f.to_string(), Some(serde_json::json!(l?))))));
    out
}

/// A track's own words as its Edit sets them (`genre`, `style`, … each a list, or none to go back to its record's; GEN.25): routed
/// as a record's are (`record_by_hand`), by the rows the track shows now (`album`: its record's id).
pub fn track_by_hand(stored: &Stored, album: Option<&str>, track: &str, set: Vec<(String, Option<Vec<String>>)>) -> Vec<(String, Option<Vec<String>>)> {
    let sent = |kind: &str| set.iter().find(|(k, _)| k == kind).and_then(|(_, l)| l.clone());
    let (genres, styles) = (sent("genre"), sent("style"));
    if genres.is_none() && styles.is_none() {
        return set;
    }
    let words = album.and_then(|a| stored.records.get(a));
    let shown = |kind: cratarr_base::app::words::store::Kind| -> Vec<String> { words.map(|w| w.of_track(track, kind).iter().map(|x| x.word.clone()).collect()).unwrap_or_default() };
    let routed = store::route(&shown(cratarr_base::app::words::store::Kind::Genre), &shown(cratarr_base::app::words::store::Kind::Style), genres.as_deref(), styles.as_deref());
    let made = [("genre", routed.genres), ("style", routed.styles)];
    let mut out: Vec<(String, Option<Vec<String>>)> = set
        .into_iter()
        .filter(|(k, l)| match k.as_str() {
            "genre" | "style" => l.is_none() && !made.iter().any(|(m, x)| m == k && x.is_some()),
            _ => true,
        })
        .collect();
    out.extend(made.into_iter().filter_map(|(k, l)| Some((k.to_string(), Some(l?)))));
    out
}

/// What a record's own Bandcamp page says of it, kept as it is read (GEN.60, OQ-GEN-25): where the page Cratarr just read on
/// one of its paths (`page`, with its `tags`) is a record's Bandcamp album reference, its tags become Bandcamp's words of that
/// record, each a tag at 1.0 as the page lists it (the sort is the store's, at read time). A page no record holds (a candidate,
/// Discover's, a label's) keeps nothing; Bandcamp switched off, nothing; what is kept already is not written again. Whether
/// anything was kept. Blocking.
pub fn keep_bandcamp(catalogue: &cratarr_store::catalogue::Catalogue, userdata: &cratarr_store::userdata::UserData, page: &str, tags: &[String]) -> Result<bool> {
    use cratarr_store::userdata::words::RawWord;
    if !cratarr_store::app::switches::is_on(cratarr_store::app::switches::BANDCAMP) {
        return Ok(false);
    }
    let Some(page) = cratarr_outside::bandcamp_ids::album_page(page) else { return Ok(false) };
    let mut words: Vec<RawWord> = tags.iter().map(|t| RawWord { word: t.clone(), kind: "tag".into(), weight: 1.0 }).collect();
    words.sort_by(|a, b| a.word.cmp(&b.word));
    let mut kept = false;
    for subject in catalogue.subject_of(&cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", &page))? {
        if cratarr_domain::ids::served::record_number(&subject).is_none() {
            continue;
        }
        let subject = format!("album:{subject}");
        if userdata.words_of(&subject, "bandcamp")? != words {
            userdata.file().write_blocking(|ud_tx| userdata.set_words(ud_tx, &subject, "bandcamp", &words, true, cratarr_core::app::moment::now_secs()))?;
            kept = true;
        }
    }
    Ok(kept)
}

/// [`keep_bandcamp`] beside a read Cratarr made on its own path (the panel's, a preview's, a list's), off the request's thread:
/// what it can't keep is logged, never the read's failure.
pub async fn keep_bandcamp_read(catalogue: Option<Arc<cratarr_store::catalogue::Catalogue>>, userdata: Option<Arc<cratarr_store::userdata::UserData>>, page: &str, tags: &[String]) {
    let Some((catalogue, userdata)) = catalogue.zip(userdata) else { return };
    let (page, tags) = (page.to_string(), tags.to_vec());
    match cratarr_core::run::spawn_blocking(move || keep_bandcamp(&catalogue, &userdata, &page, &tags)).await {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => tracing::debug!("Bandcamp's tags not kept: {e:#}"),
        Err(e) => tracing::debug!("Bandcamp's tags not kept: {e}"),
    }
}

/// A record's words set by hand (0089's fields), by kind.
fn hand_of(o: &cratarr_discography::discography_data::overrides::Overrides) -> HashMap<cratarr_base::app::words::store::Kind, Vec<String>> {
    use cratarr_base::app::words::store::Kind;
    [(Kind::Genre, &o.genres), (Kind::Style, &o.styles), (Kind::Mood, &o.moods), (Kind::Tag, &o.tags)].into_iter().filter_map(|(k, v)| v.clone().map(|v| (k, v))).collect()
}

/// Every word of the library by kind, with the albums that carry it (by the files' crate facts: the files' own genres,
/// AudioMuse's styles and moods, and the merged words): what search finds a word by. A word shown as a genre is not
/// also a style. The labels too (0.11, quick crates: search's label), a kind apart: a label named as a genre is both.
/// Blocking.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
pub fn index(facts: &[cratarr_rules::crates::Facts], album_of: &HashMap<String, String>, off: &HashSet<i64>) -> Vec<(&'static str, String, usize)> {
    let mut by: HashMap<(&'static str, String), (HashMap<String, usize>, HashSet<&str>)> = HashMap::new();
    // Of the libraries switched on (`off`: the folders of those switched off): what a word's crate holds.
    for f in facts.iter().filter(|f| cratarr_rules::crates::on_for(&f.folders, off)) {
        let Some(album) = f.track.and_then(|t| album_of.get(&cratarr_rules::ids::song(t))) else { continue };
        for (kind, list) in [("genre", &f.genres), ("style", &f.styles), ("mood", &f.moods), ("tag", &f.tags), ("label", &f.labels)] {
            for w in list {
                let k = key(w);
                if k.is_empty() {
                    continue;
                }
                let e = by.entry((kind, k)).or_default();
                *e.0.entry(w.to_string()).or_default() += 1;
                e.1.insert(album.as_str());
            }
        }
    }
    let genres: HashSet<String> = by.keys().filter(|(kind, _)| *kind == "genre").map(|(_, k)| k.clone()).collect();
    let mut out: Vec<(&'static str, String, usize)> = by
        .into_iter()
        .filter(|((kind, k), _)| matches!(*kind, "genre" | "label") || !genres.contains(k))
        .map(|((kind, _), (spellings, albums))| {
            let shown = spellings.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0))).map(|(w, _)| w).unwrap_or_default();
            (kind, shown, albums.len())
        })
        .collect();
    out.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
    out
}

/// The search index (`index`) as of the files' crate facts: made again when they are. The facts are held weakly: never kept alive
/// by it, and their block never given to later facts while it is held (their address alone could be a later one's).
static INDEX: Mutex<Option<Kept>> = Mutex::new(None);

/// Every word of the library by kind with how many albums carry it (`index`).
pub type Words = Vec<(&'static str, String, usize)>;

/// What `INDEX` keeps: the facts it was made of, held weakly, the folders off then, and the words.
type Kept = (std::sync::Weak<Vec<cratarr_rules::crates::Facts>>, Vec<FolderKey>, Arc<Words>);

/// Every word of the library by kind with how many albums carry it, for search. Blocking.
pub fn search_index(library: &cratarr_index::serve::library::Library, catalogue: &cratarr_store::catalogue::Catalogue, off: &HashSet<i64>) -> Result<Arc<Words>> {
    let facts = catalogue.crate_facts_for_request()?;
    let mut folders: Vec<FolderKey> = off.iter().copied().map(FolderKey::of_row).collect();
    folders.sort_unstable();
    kept_index(&facts, folders, || Ok(index(&facts, &library.song_album_map()?, off)))
}

/// The index kept (`INDEX`) for these facts with `folders` off, else `make`'s, kept for them now.
fn kept_index(facts: &Arc<Vec<cratarr_rules::crates::Facts>>, folders: Vec<FolderKey>, make: impl FnOnce() -> Result<Words>) -> Result<Arc<Words>> {
    let held = Arc::downgrade(facts);
    if let Some((of, f, i)) = INDEX.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        && std::sync::Weak::ptr_eq(of, &held)
        && *f == folders
    {
        return Ok(i.clone());
    }
    let made = Arc::new(make()?);
    *INDEX.lock().unwrap_or_else(|e| e.into_inner()) = Some((held, folders, made.clone()));
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The search index is its own facts': one taken for facts then freed (a tag edit read again); facts of as many tracks read
    /// after them where the freed ones lay (their block taken before it is filled, `new_cyclic`, so the allocator gives the freed one
    /// back) are given their own words, never the freed ones' index. Tried until the address comes back: on glibc at once; another
    /// allocator may never give it back, and the test then shows nothing.
    #[test]
    fn a_freed_facts_index_is_never_a_later_ones() {
        for _ in 0..20 {
            let first = Arc::new(vec![cratarr_rules::crates::Facts::default()]);
            let old = kept_index(&first, Vec::new(), || Ok(vec![("genre", "Ambient".to_string(), 1)])).unwrap();
            assert_eq!(old[0].1, "Ambient");
            assert_eq!(Arc::strong_count(&first), 1, "nothing else holds the first");
            let was = Arc::as_ptr(&first) as usize;
            drop(first);
            let second = Arc::new_cyclic(|_| vec![cratarr_rules::crates::Facts::default()]);
            let new = kept_index(&second, Vec::new(), || Ok(vec![("genre", "Jazz".to_string(), 1)])).unwrap();
            assert_eq!(new[0].1, "Jazz", "the later facts' own words");
            if Arc::as_ptr(&second) as usize == was {
                return;
            }
            eprintln!("the freed block not given back this time");
        }
    }

    /// SCENARIOS-DC1b TK14 (T-DC1b-21), the words layer's half. Given `tr-423`'s file GENRE read as Dub, Dub Techno and Electronic
    /// (GEN: Dub and Dub Techno are styles, Electronic one of the 26); When its sheet asks its genres (`track_genres`, what the track
    /// entity's Go to <genre> names, at most two, each opening `crate:genre:<it>`): Electronic among them, every one of the 26, and
    /// the sheet's first "Go to Electronic". Never "Go to Dub" opening `genre:Dub` for a word GEN files as a style; a raw file genre
    /// string as an entry. Red first: the track's sheet named the file's first two genres raw (TM:324).
    #[test]
    fn go_to_genre_names_the_tracks_genres_as_gen_holds_them() {
        use super::store::{RecordIn, TrackIn};
        use cratarr_domain::can::subjects::TrackFacts;
        use cratarr_domain::can::{May, Viewer};
        use cratarr_domain::sheet::{Opened, TrackOf, track_sheet};
        let file = ["Dub", "Dub Techno", "Electronic"].map(str::to_string).to_vec();
        let night = RecordIn { id: "al-42".into(), tracks: vec![TrackIn { id: "tr-423".into(), genre: file.clone(), ..TrackIn::default() }], ..RecordIn::default() };
        let lib = crate::app::words::store::Library::of(std::slice::from_ref(&night), &HashMap::new());
        let stored = Stored { records: HashMap::from([("al-42".to_string(), crate::app::words::store::record(&lib, &night))]), words: HashMap::new() };
        let genres = track_genres(&stored, "al-42", "tr-423");
        assert!(genres.contains(&"Electronic".to_string()), "{genres:?}");
        let shipped = cratarr_rules::genres::shipped();
        assert!(genres.iter().all(|g| shipped.genre_of(g) == Some(g.as_str())), "each one of the 26: {genres:?}");
        assert!(!genres.iter().any(|g| g == "Dub" || g == "Dub Techno" || g.contains('/')), "never a style, never the raw string: {genres:?}");
        let alice = Viewer::new("alice", false, None, May { request: true, offline: true, playlists: true, share: true }, None);
        let t = TrackOf {
            source: "cratarr".into(),
            id: "tr-423".into(),
            title: "Track 3".into(),
            record: Some("al-42".into()),
            word: "album".into(),
            genres,
            facts: TrackFacts { has_track: true, missing: false, in_list: None },
            ..TrackOf::default()
        };
        let go: Vec<(String, String)> = track_sheet(&alice, &t, Opened::Search).links.into_iter().filter(|l| l.name == "go_genre").map(|l| (l.title, l.href)).collect();
        assert!(!go.is_empty() && go.len() <= 2, "at most two: {go:?}");
        assert_eq!(go[0], ("Go to Electronic".to_string(), "crate:genre:Electronic".to_string()));
        assert!(go.iter().all(|(title, href)| title != "Go to Dub" && href != "crate:genre:Dub"), "{go:?}");
    }
}
