//! The References door (CU15, `ports::References`): the one way Cratarr asks an outside source who a record is. Three questions:
//! a reference's tracklist (C51a's reader: MusicBrainz's release or release group, Discogs' release or master, Bandcamp's album),
//! the recordings AcoustID knows a print as, and the releases MusicBrainz finds by an artist and a title. Identification only (Q10):
//! Discover's discographies, labels and related artists stay where they are.
//!
//! - **The real adapter** (`Real`) asks each source in its own turn (TN) and keeps each answer's class (Paused, Away, NotFound …):
//!   it adds no pace of its own. It alone calls `acoustid::lookup`, MusicBrainz's release search and `references::read_reference`
//!   (`only_the_door_asks_who_a_record_is`).
//! - **The callers** take the door as it is installed, made for their server (`door(served)`): the gate (`track_fetch`), a card's hearing (`intake_card`),
//!   matching, and Soulseek's list (through `references::tracklist`'s reader, `read`). A test hands a stand-in (`StandIn`) to its own
//!   server (`StandIn::hand`, G4), never to a thread or the process: it answers only the questions it was built with, and any other
//!   is a violation.

use std::sync::Arc;

use anyhow::{Result, bail};
use serde_json::Value;

use cratarr_outside::{acoustid::Found, acoustid::Print};
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_domain::facts::RefTrack;
use cratarr_core::source::Fut;

use super::references::{Read, ReadMore};

/// What a reference's list answers: its tracks, the release they were read from where the reference was a release group's (R25),
/// what the answer says besides (`ReadMore`), and, for a MusicBrainz release, what matching reads of it besides its list (`About`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listing {
    pub tracks: Vec<RefTrack>,
    pub release: Option<Ref>,
    pub more: ReadMore,
    pub about: Option<About>,
}

impl Listing {
    /// As `references::tracklist`'s reader answers (`Read`).
    pub fn read(self) -> Read {
        (self.tracks, self.release, self.more)
    }

    /// A reader's answer as a listing, with nothing about it besides.
    pub fn of_read((tracks, release, more): Read) -> Listing {
        Listing { tracks, release, more, about: None }
    }
}

/// What a MusicBrainz release says of itself besides its list, as matching reads it: its title, artist (and the first credit's
/// id), year, first medium's format, release group, and each track's first artist's id, in the list's order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct About {
    pub title: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub year: Option<u32>,
    pub format: String,
    pub group: Option<String>,
    pub by: Vec<Option<String>>,
}

/// A release MusicBrainz's search finds by an artist and a title: its id, the search's score (0 to 100) and its tracks' count
/// where the answer gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub id: String,
    pub score: i64,
    pub tracks: Option<usize>,
}

/// The door (`ports::References`, CU15): who a record is, asked of the outside world. Each answer keeps its class (TN.1): a source
/// paused says until when, one switched off says so, one with no such thing answers none. Each question says who asks (OS2).
pub trait References: Send + Sync {
    /// A reference's list (C51a's reader): none where the source has no such thing.
    fn tracklist(&self, r: Ref, by: cratarr_outside::app::outside::By) -> Fut<'_, Option<Listing>>;
    /// The recordings AcoustID knows a print as, each with its score.
    fn recordings<'a>(&'a self, print: &'a Print, by: cratarr_outside::app::outside::By) -> Fut<'a, Vec<Found>>;
    /// Whether AcoustID has any fingerprints of a recording (SKR1.5): asked of a requested recording, never of a file.
    fn prints<'a>(&'a self, recording: &'a str, by: cratarr_outside::app::outside::By) -> Fut<'a, bool>;
    /// The releases MusicBrainz's search finds by an artist and a title, the best first.
    fn find<'a>(&'a self, artist: &'a str, title: &'a str, by: cratarr_outside::app::outside::By) -> Fut<'a, Vec<Candidate>>;
    /// The masters Discogs' search finds by an artist and a title ("Artist - Title" as the album's), in the search's order (F53.7:
    /// an arrival's job asks it beside MusicBrainz's, each once). Its key needed: none without.
    fn find_masters<'a>(&'a self, artist: &'a str, title: &'a str, by: cratarr_outside::app::outside::By) -> Fut<'a, Vec<Candidate>>;
}

/// The real adapter: each source in its own turn, as each always was asked. AcoustID with the server's key, or the one it was made
/// with (the tests').
#[derive(Default)]
pub struct Real {
    acoustid_key: Option<String>,
    /// The user data of the server it was made for (G2.3), whose AcoustID key it asks with; none: AcoustID not set up.
    userdata: Option<Arc<cratarr_store::userdata::UserData>>,
}

impl Real {
    /// The adapter with `userdata`'s own keys (none: no AcoustID).
    pub fn of(userdata: Option<&Arc<cratarr_store::userdata::UserData>>) -> Real {
        Real { acoustid_key: None, userdata: userdata.cloned() }
    }

    /// Discogs as its server's user data asks it; none, anonymous: a keyed test's door, or a tracklist reader made with no server.
    fn discogs(&self) -> super::discogs::Discogs {
        match &self.userdata {
            Some(ud) => super::discogs::Discogs::with(ud.clone()),
            None => super::discogs::Discogs::anonymous(),
        }
    }

    /// The adapter asking AcoustID with `key` (the tests', whose fake AcoustID wants one).
    #[cfg(any(test, feature = "test-utils"))]
    pub fn keyed(key: &str) -> Real {
        Real { acoustid_key: Some(key.to_string()), userdata: None }
    }
}

/// Where the server's AcoustID key is kept (user data's server choices).
pub const ACOUSTID_KEY: &str = "acoustid:key";

/// The server's AcoustID key, where set. Blocking.
pub fn acoustid_key(ud: &cratarr_store::userdata::UserData) -> Result<Option<String>> {
    Ok(ud.import_choice(ACOUSTID_KEY)?.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
}

impl References for Real {
    fn tracklist(&self, r: Ref, by: cratarr_outside::app::outside::By) -> Fut<'_, Option<Listing>> {
        Box::pin(async move {
            if r.source == "musicbrainz" && r.kind == "release" {
                return musicbrainz_release(&r.value, by).await;
            }
            Ok(super::references::read_reference(self.discogs(), r, by).await?.map(Listing::of_read))
        })
    }

    fn recordings<'a>(&'a self, print: &'a Print, by: cratarr_outside::app::outside::By) -> Fut<'a, Vec<Found>> {
        Box::pin(async move {
            let ud = self.userdata.clone();
            let key = match (self.acoustid_key.clone(), ud) {
                (Some(key), _) => Some(key),
                (None, Some(ud)) => cratarr_core::run::spawn_blocking(move || acoustid_key(&ud)).await??,
                (None, None) => None,
            };
            let Some(key) = key else { bail!("AcoustID is not set up: Settings › Server") };
            cratarr_outside::acoustid::lookup(&key, print, by).await
        })
    }

    fn prints<'a>(&'a self, recording: &'a str, by: cratarr_outside::app::outside::By) -> Fut<'a, bool> {
        Box::pin(async move {
            let ud = self.userdata.clone();
            let key = match (self.acoustid_key.clone(), ud) {
                (Some(key), _) => Some(key),
                (None, Some(ud)) => cratarr_core::run::spawn_blocking(move || acoustid_key(&ud)).await??,
                (None, None) => None,
            };
            let Some(key) = key else { bail!("AcoustID is not set up: Settings › Server") };
            cratarr_outside::acoustid::has_prints(&key, recording, by).await
        })
    }

    fn find<'a>(&'a self, artist: &'a str, title: &'a str, by: cratarr_outside::app::outside::By) -> Fut<'a, Vec<Candidate>> {
        Box::pin(async move { musicbrainz_search(artist, title, by).await })
    }

    fn find_masters<'a>(&'a self, artist: &'a str, title: &'a str, by: cratarr_outside::app::outside::By) -> Fut<'a, Vec<Candidate>> {
        Box::pin(async move {
            Ok(super::discogs::masters_by_names(&self.discogs(), artist, title, by).await?.into_iter().map(|id| Candidate { id: id.to_string(), score: 100, tracks: None }).collect())
        })
    }
}

/// A MusicBrainz release read whole, in MusicBrainz's turn (`track_fetch_records::release_by_id`): its list, its Bandcamp page where
/// it links one, and what matching reads of it. None where MusicBrainz has no such release.
async fn musicbrainz_release(id: &str, by: cratarr_outside::app::outside::By) -> Result<Option<Listing>> {
    let not_found = |e: &anyhow::Error| e.downcast_ref::<reqwest::Error>().and_then(reqwest::Error::status) == Some(reqwest::StatusCode::NOT_FOUND);
    match super::track_fetch_records::release_by_id(id, by).await {
        Ok(v) => {
            let about = About {
                title: v.title.clone(),
                artist: v.artist.clone(),
                artist_id: v.artist_id.clone(),
                year: v.year,
                format: v.format.clone(),
                group: v.group.clone(),
                by: v.tracks.iter().map(|t| t.artist_id.clone()).collect(),
            };
            Ok(Some(Listing { tracks: super::references::list_of_release(&v), release: None, more: super::references::musicbrainz_more(&v.links, &v.credit), about: Some(about) }))
        }
        Err(e) if not_found(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

/// A Lucene phrase, its quotes and backslashes escaped.
fn phrase(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// MusicBrainz's search for releases by their title and artist (matching's, 0.9.7), in its turn: up to ten, the best first.
async fn musicbrainz_search(artist: &str, title: &str, by: cratarr_outside::app::outside::By) -> Result<Vec<Candidate>> {
    let query = format!("release:{} AND artist:{}", phrase(title), phrase(artist));
    let mut url = reqwest::Url::parse(&format!("{}/release", super::discover::mb_ws(&by)))?;
    url.query_pairs_mut().append_pair("query", &query).append_pair("limit", "10").append_pair("fmt", "json");
    let v: Value = cratarr_outside::app::musicbrainz::get(url, by).await?.error_for_status()?.json().await?;
    Ok(v["releases"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| Some(Candidate { id: r["id"].as_str()?.to_string(), score: r["score"].as_i64().unwrap_or(0), tracks: r["track-count"].as_u64().map(|n| n as usize) }))
        .collect())
}

/// Tests: the stand-in a test handed to a server (`StandIn::hand`), kept with that server's outside services (`Outside::stand_in`), as
/// it stands in for asking them: no other server, and so no other test, ever sees it.
#[cfg(any(test, feature = "test-utils"))]
#[derive(Default)]
struct Handed(std::sync::Mutex<Option<Arc<dyn References>>>);

/// Tests: the stand-in handed to `outside`, if a test handed one.
#[cfg(any(test, feature = "test-utils"))]
fn handed(outside: Option<&Arc<cratarr_outside::app::outside::Outside>>) -> Option<Arc<dyn References>> {
    outside.and_then(|outside| outside.stand_in::<Handed>().0.lock().unwrap_or_else(|p| p.into_inner()).clone())
}

/// Outside the tests nobody hands one.
#[cfg(not(any(test, feature = "test-utils")))]
fn handed(_: Option<&Arc<cratarr_outside::app::outside::Outside>>) -> Option<Arc<dyn References>> {
    None
}

/// The door as installed, made for `userdata` (G2.3: its keys; none: a tracklist's reader, which asks AcoustID nothing): the real
/// adapter, or the stand-in a test handed to `outside`.
pub fn door(userdata: Option<&Arc<cratarr_store::userdata::UserData>>, outside: Option<&Arc<cratarr_outside::app::outside::Outside>>) -> Arc<dyn References> {
    if let Some(d) = handed(outside) {
        return d;
    }
    Arc::new(Real::of(userdata))
}

/// The door as installed, the real adapter asking AcoustID with `key` (the server's, read by its caller): what a job begun by a
/// handler takes with it, as the process's own server may not be the one it reads.
pub fn door_with_acoustid(outside: &Arc<cratarr_outside::app::outside::Outside>, key: Option<String>) -> Arc<dyn References> {
    if let Some(d) = handed(Some(outside)) {
        return d;
    }
    Arc::new(Real { acoustid_key: key, userdata: None })
}

/// `references::tracklist`'s reader (C51a) through the door as installed now.
pub fn read(userdata: Option<&Arc<cratarr_store::userdata::UserData>>, outside: Option<&Arc<cratarr_outside::app::outside::Outside>>, r: Ref, by: cratarr_outside::app::outside::By) -> impl std::future::Future<Output = Result<Option<Read>>> + Send + 'static + use<> {
    let d = door(userdata, outside);
    async move { Ok(d.tracklist(r, by).await?.map(Listing::read)) }
}

/// A reader through `d`.
pub fn read_through(d: Arc<dyn References>, by: cratarr_outside::app::outside::By) -> impl Fn(Ref) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Option<Read>>> + Send>> + Send + Sync + Clone + 'static {
    move |r: Ref| {
        let (d, by) = (d.clone(), by.clone());
        Box::pin(async move { Ok(d.tracklist(r, by).await?.map(Listing::read)) })
    }
}

/// What AcoustID knows of a print, through the door as installed now, made for `userdata`.
pub fn recordings(userdata: Option<&Arc<cratarr_store::userdata::UserData>>, outside: Option<&Arc<cratarr_outside::app::outside::Outside>>, print: Print, by: cratarr_outside::app::outside::By) -> impl std::future::Future<Output = Result<Vec<Found>>> + Send + 'static + use<> {
    let d = door(userdata, outside);
    async move { d.recordings(&print, by).await }
}

/// Whether AcoustID has fingerprints of `recording`, through the door as installed now.
pub fn prints(userdata: Option<&Arc<cratarr_store::userdata::UserData>>, outside: Option<&Arc<cratarr_outside::app::outside::Outside>>, recording: String, by: cratarr_outside::app::outside::By) -> impl std::future::Future<Output = Result<bool>> + Send + 'static + use<> {
    let d = door(userdata, outside);
    async move { d.prints(&recording, by).await }
}

/// A stand-in door for the tests (CU15's fakes): built with the questions it expects, each answered as scripted. Anything else is a
/// violation, answered with an error and kept (`violations`); every question is kept as asked (`asked`).
#[cfg(any(test, feature = "test-utils"))]
#[derive(Default)]
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
pub struct StandIn {
    lists: std::sync::Mutex<Vec<(Ref, Answer<Option<Listing>>)>>,
    prints: std::sync::Mutex<Option<Answer<Vec<Found>>>>,
    has_prints: std::sync::Mutex<Vec<(String, Answer<bool>)>>,
    finds: std::sync::Mutex<Vec<((String, String), Answer<Vec<Candidate>>)>>,
    masters: std::sync::Mutex<Vec<((String, String), Answer<Vec<Candidate>>)>>,
    asked: std::sync::Mutex<Vec<Asked>>,
    violations: std::sync::Mutex<Vec<String>>,
}

/// A scripted answer: as given, or an error made fresh at each question (an error is no `Clone`).
#[cfg(any(test, feature = "test-utils"))]
pub enum Answer<T> {
    Gives(T),
    Fails(Arc<dyn Fn() -> anyhow::Error + Send + Sync>),
}

#[cfg(any(test, feature = "test-utils"))]
impl<T: Clone> Answer<T> {
    fn give(&self) -> Result<T> {
        match self {
            Answer::Gives(t) => Ok(t.clone()),
            Answer::Fails(e) => Err(e()),
        }
    }
}

/// A question the stand-in was asked: a tracklist by its reference, a print's recordings by its fingerprint and length, a find by its
/// artist and title.
#[cfg(any(test, feature = "test-utils"))]
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    Tracklist(Ref),
    Recordings { fingerprint: String, duration_secs: f64 },
    Prints(String),
    Find(String, String),
    FindMasters(String, String),
}

#[cfg(any(test, feature = "test-utils"))]
impl StandIn {
    pub fn new() -> Self {
        Self::default()
    }

    /// Expects `r`'s list, answering `list`.
    pub fn tracklist(self, r: Ref, list: Option<Listing>) -> Self {
        self.lists.lock().unwrap().push((r, Answer::Gives(list)));
        self
    }

    /// Expects `r`'s list, failing with what `e` makes.
    pub fn tracklist_fails(self, r: Ref, e: impl Fn() -> anyhow::Error + Send + Sync + 'static) -> Self {
        self.lists.lock().unwrap().push((r, Answer::Fails(Arc::new(e))));
        self
    }

    /// Expects prints' recordings (any print), answering `found`.
    pub fn recordings(self, found: Vec<Found>) -> Self {
        *self.prints.lock().unwrap() = Some(Answer::Gives(found));
        self
    }

    /// Expects whether `recording` has fingerprints, answering `has`.
    pub fn prints_of(self, recording: &str, has: bool) -> Self {
        self.has_prints.lock().unwrap().push((recording.to_string(), Answer::Gives(has)));
        self
    }

    /// Expects prints' recordings, failing with what `e` makes.
    pub fn recordings_fail(self, e: impl Fn() -> anyhow::Error + Send + Sync + 'static) -> Self {
        *self.prints.lock().unwrap() = Some(Answer::Fails(Arc::new(e)));
        self
    }

    /// Expects a find of `artist`'s `title`, answering `found`.
    pub fn find(self, artist: &str, title: &str, found: Vec<Candidate>) -> Self {
        self.finds.lock().unwrap().push(((artist.to_string(), title.to_string()), Answer::Gives(found)));
        self
    }

    /// Expects a find of `artist`'s `title`, failing with `e` (MusicBrainz refusing it).
    pub fn find_fails(self, artist: &str, title: &str, e: impl Fn() -> anyhow::Error + Send + Sync + 'static) -> Self {
        self.finds.lock().unwrap().push(((artist.to_string(), title.to_string()), Answer::Fails(Arc::new(e))));
        self
    }

    /// Expects Discogs' masters of `artist`'s `title`, answering `found`.
    pub fn masters(self, artist: &str, title: &str, found: Vec<Candidate>) -> Self {
        self.masters.lock().unwrap().push(((artist.to_string(), title.to_string()), Answer::Gives(found)));
        self
    }

    /// The questions asked, in order.
    pub fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }

    /// The questions it did not expect.
    pub fn violations(&self) -> Vec<String> {
        self.violations.lock().unwrap().clone()
    }

    /// This stand-in as `outside`'s door (G4: a test hands its stand-in to its own server's, never to the process): what it was asked
    /// read through what this gives back.
    pub fn hand(self, outside: &cratarr_outside::app::outside::Outside) -> Arc<StandIn> {
        let me = Arc::new(self);
        *outside.stand_in::<Handed>().0.lock().unwrap_or_else(|p| p.into_inner()) = Some(me.clone());
        me
    }

    fn violation<T>(&self, said: String) -> Result<T> {
        self.violations.lock().unwrap().push(said.clone());
        bail!("not expected: {said}")
    }
}

#[cfg(any(test, feature = "test-utils"))]
impl References for StandIn {
    fn tracklist(&self, r: Ref, _by: cratarr_outside::app::outside::By) -> Fut<'_, Option<Listing>> {
        Box::pin(async move {
            self.asked.lock().unwrap().push(Asked::Tracklist(r.clone()));
            let answer = self.lists.lock().unwrap().iter().find(|(k, _)| *k == r).map(|(_, a)| a.give());
            match answer {
                Some(a) => a,
                None => self.violation(format!("tracklist {}:{}:{}", r.source, r.kind, r.value)),
            }
        })
    }

    fn recordings<'a>(&'a self, print: &'a Print, _by: cratarr_outside::app::outside::By) -> Fut<'a, Vec<Found>> {
        Box::pin(async move {
            self.asked.lock().unwrap().push(Asked::Recordings { fingerprint: print.fingerprint.clone(), duration_secs: print.duration_secs });
            let answer = self.prints.lock().unwrap().as_ref().map(Answer::give);
            match answer {
                Some(a) => a,
                None => self.violation("recordings".to_string()),
            }
        })
    }

    fn prints<'a>(&'a self, recording: &'a str, _by: cratarr_outside::app::outside::By) -> Fut<'a, bool> {
        Box::pin(async move {
            self.asked.lock().unwrap().push(Asked::Prints(recording.to_string()));
            let answer = self.has_prints.lock().unwrap().iter().find(|(r, _)| r.eq_ignore_ascii_case(recording)).map(|(_, a)| a.give());
            match answer {
                Some(a) => a,
                None => self.violation(format!("prints of {recording}")),
            }
        })
    }

    fn find<'a>(&'a self, artist: &'a str, title: &'a str, _by: cratarr_outside::app::outside::By) -> Fut<'a, Vec<Candidate>> {
        Box::pin(async move {
            self.asked.lock().unwrap().push(Asked::Find(artist.to_string(), title.to_string()));
            let answer = self.finds.lock().unwrap().iter().find(|((a, t), _)| a == artist && t == title).map(|(_, a)| a.give());
            match answer {
                Some(a) => a,
                None => self.violation(format!("find {artist} / {title}")),
            }
        })
    }

    fn find_masters<'a>(&'a self, artist: &'a str, title: &'a str, _by: cratarr_outside::app::outside::By) -> Fut<'a, Vec<Candidate>> {
        Box::pin(async move {
            self.asked.lock().unwrap().push(Asked::FindMasters(artist.to_string(), title.to_string()));
            let answer = self.masters.lock().unwrap().iter().find(|((a, t), _)| a == artist && t == title).map(|(_, a)| a.give());
            match answer {
                Some(a) => a,
                None => self.violation(format!("masters {artist} / {title}")),
            }
        })
    }
}

/// A list of `tracks` (title, ms), on disc 1 in order, as a stand-in's tracklist answers it.
#[cfg(any(test, feature = "test-utils"))]
pub fn listing(tracks: &[(&str, Option<i64>)]) -> Listing {
    let tracks = tracks.iter().zip(1..).map(|((title, ms), position)| RefTrack { side: None, disc: 1, position, title: title.to_string(), length_ms: *ms, recording: None }).collect();
    Listing { tracks, ..Listing::default() }
}

#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// A MusicBrainz release's reference.
    pub fn release(id: &str) -> Ref {
        Ref::new("musicbrainz", "release", id)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use super::testing::release;
    use cratarr_outside::app::turn::class_at;
    use cratarr_domain::failures::Failure;

    /// A search's phrase: its quotes and backslashes escaped (matching's, moved with the search into the door).
    #[test]
    fn a_search_phrase_is_escaped() {
        assert_eq!(phrase(r#"He said "hi"\"#), r#""He said \"hi\"\\""#);
    }

    /// A file's production code (`code::walk`'s) without its comment lines.
    fn uncommented(code: &str) -> String {
        code.lines().filter(|l| !l.trim_start().starts_with("//")).map(|l| format!("{l}\n")).collect()
    }

    /// The production code of the server's crates and binary, each file's (`code::walk`: no test's, whatever its file or gate).
    fn server_sources() -> Vec<(std::path::PathBuf, String)> {
        let server = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut out = cratarr_test_utils::code::walk(server.join("crates")).unwrap();
        out.extend(cratarr_test_utils::code::walk(server.join("src")).unwrap());
        out
    }

    /// CU15.5: only the door asks who a record is. Outside the tests, AcoustID's lookup and `references::read_reference` are called
    /// only from the door's adapter (this file), and matching asks MusicBrainz nothing itself. Never a new caller outside it.
    #[test]
    fn only_the_door_asks_who_a_record_is() {
        let word = |code: &str, w: &str| {
            code.match_indices(w).any(|(at, _)| {
                let before = code[..at].chars().next_back();
                let after = code[at + w.len()..].chars().next();
                !before.is_some_and(|c| c.is_alphanumeric() || c == '_') && !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
            })
        };
        let mut found = Vec::new();
        for (path, text) in server_sources() {
            if path.ends_with("references_door.rs") {
                continue;
            }
            let code = uncommented(&text);
            for line in code.lines() {
                let defines = line.contains("fn read_reference") || line.contains("fn lookup(") || line.contains("fn has_prints(");
                if !defines && (line.contains("acoustid::lookup(") || line.contains("acoustid::has_prints(") || word(line, "read_reference")) {
                    found.push(format!("{}: {}", path.display(), line.trim()));
                }
            }
            if path.ends_with("matching.rs") {
                for asks in ["musicbrainz.org", "musicbrainz::get(", "asked_in(", "mb_ws("] {
                    if code.contains(asks) {
                        found.push(format!("{}: matching asks MusicBrainz itself ({asks})", path.display()));
                    }
                }
            }
        }
        assert!(found.is_empty(), "asked outside the door:\n{}", found.join("\n"));
    }

    /// CU15.6: the real adapter keeps each source's class through the door: MusicBrainz held until t0+60 answers Paused until then,
    /// at once, its question never sent; AcoustID's code 14 answers Paused until its minute is out. The door adds no pace of its own:
    /// its questions go at each source's turn. One App of the test's own, on a clock of its own at t0 (PRF-1): no pin, nothing shared
    /// held and put back.
    #[tokio::test(start_paused = true)]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn the_door_keeps_each_sources_class() {
        let _one = cratarr_store::app::switches::TEST_STATE.read().await;
        let t0 = 1_800_000_000;
        let clock = cratarr_core::run::clock::Clock::at(t0);
        let class = |e: &anyhow::Error| class_at(e, clock.now_secs());
        // Its fake answers AcoustID: the first ask, then its code 14 (MusicBrainz, held, is never asked).
        let error = r#"{"status":"error","error":{"code":14,"message":"rate limit exceeded"}}"#;
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let fake = {
            let asked = asked.clone();
            cratarr_outside::app::fake::Fake::new(Arc::new(move |_: &cratarr_core::app::reach::stand_ins::Asked| {
                let mut asked = asked.lock().unwrap();
                asked.push(tokio::time::Instant::now());
                let (status, body) = if asked.len() == 1 { (200, r#"{"status":"ok","results":[]}"#) } else { (429, error) };
                Some((status, body.to_string()))
            }))
        };
        let by = cratarr_outside::app::outside::By::faked_on(&fake, clock);
        by.outside().turn(cratarr_outside::app::outside::Source::MusicBrainz).hold_for(Duration::from_secs(60));
        let door = Real::keyed("key");
        let start = tokio::time::Instant::now();
        let held = door.tracklist(release("00000000-0000-4000-8000-000000000301"), by.clone()).await;
        let group = door.tracklist(Ref::new("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000302"), by.clone()).await;
        assert_eq!(class(&held.unwrap_err()), Failure::Paused { until: t0 + 60 }, "paused until then, never NotFound or Away");
        assert_eq!(class(&group.unwrap_err()), Failure::Paused { until: t0 + 60 }, "a release group's read alike");
        assert_eq!(tokio::time::Instant::now(), start, "told at once: no wait of the door's own");
        assert!(asked.lock().unwrap().is_empty(), "MusicBrainz never asked while held");

        let print = cratarr_outside::app::turn::fakes::print();
        door.recordings(&print, by.clone()).await.unwrap();
        let limited = door.recordings(&print, by).await.unwrap_err();
        assert_eq!(class(&limited), Failure::Paused { until: t0 + 60 }, "AcoustID's limit is its minute's pause");
        let sent = asked.lock().unwrap().clone();
        assert_eq!(sent[1] - sent[0], Duration::from_millis(350), "at AcoustID's turn, and no more apart");
    }

    /// CU15.7: two askers at once share AcoustID's one turn through the real door: a card's hearing of 7 tracks and an item's check of
    /// 5 files, 12 lookups in all, each 350 ms or more after the one before, in the order they came. One asker's error stays its own.
    #[tokio::test(start_paused = true)]
    async fn two_askers_share_acoustids_one_turn() {
        let asked = Arc::new(std::sync::Mutex::new(Vec::<(tokio::time::Instant, String)>::new()));
        let (by, _fake) = {
            let asked = asked.clone();
            cratarr_outside::acoustid::faked(move |form| {
                let print = form.iter().find(|(k, _)| k == "fingerprint").map(|(_, v)| v.clone()).unwrap_or_default();
                asked.lock().unwrap().push((tokio::time::Instant::now(), print.clone()));
                // The card's third track is a print AcoustID cannot read (its code 3): the card's error alone.
                let body = if print == "card-3" { r#"{"status":"error","error":{"code":3,"message":"invalid fingerprint"}}"# } else { r#"{"status":"ok","results":[{"score":0.97,"recordings":[{"id":"r"}]}]}"# };
                (200, body.to_string())
            })
        };
        let door: Arc<dyn References> = Arc::new(Real::keyed("key"));
        let print = |name: String| Print { fingerprint: name, ..cratarr_outside::app::turn::fakes::print() };
        let asker = |who: &'static str, n: usize| {
            let (door, by) = (door.clone(), by.clone());
            async move {
                let mut answers = Vec::new();
                for i in 1..=n {
                    answers.push(door.recordings(&print(format!("{who}-{i}")), by.clone()).await.map(|f| f.len()));
                }
                answers
            }
        };
        let (card, check) = tokio::join!(asker("card", 7), asker("check", 5));
        let sent = asked.lock().unwrap().clone();
        assert_eq!(sent.len(), 12, "every lookup asked once");
        assert!(sent.windows(2).all(|w| w[1].0 - w[0].0 >= Duration::from_millis(350)), "{sent:?}");
        let order = |who: &str| sent.iter().filter(|(_, p)| p.starts_with(who)).map(|(_, p)| p.clone()).collect::<Vec<_>>();
        assert_eq!(order("card"), (1..=7).map(|i| format!("card-{i}")).collect::<Vec<_>>(), "in the order they came");
        assert_eq!(order("check"), (1..=5).map(|i| format!("check-{i}")).collect::<Vec<_>>());
        assert!(card[2].is_err() && card.iter().enumerate().all(|(i, a)| i == 2 || a.is_ok()), "the card's error is the card's: {card:?}");
        assert!(check.iter().all(|a| matches!(a, Ok(1))), "none of it on the check: {check:?}");
    }
}
