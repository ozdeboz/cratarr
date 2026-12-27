//! Related artists to explore, on an artist's page (0.9.2; the owner, 2026-10-25: "recommended artists, for example.
//! related artists to explore. That's the best."; "prioritize Bandcamp playable artists"): one ranked row from the
//! artists ListenBrainz finds listened to alongside (its similar artists, by MusicBrainz id) and MusicBrainz's members
//! and collaborators. One the library has opens its own page; a new one its album on Bandcamp, where one plays. Those
//! that play (the library's, and the new ones on Bandcamp) come first. Looked up in the background the first time the
//! page asks, kept 30 days for every account (userdata `related_artists`): MusicBrainz and Bandcamp at one request a
//! second.

use cratarr_domain::ids::ArtistId;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use cratarr_domain::identity::{Held, Listed, same_listed};

use super::references::Outcome;
use cratarr_outside::app::outside::Why;
use cratarr_discography::discography_catalogue::CatalogueArtists;
use crate::app::records_data::RecordsData;
use cratarr_discography::discography_data::UserDataPersons;

/// ListenBrainz's similar artists, as its own artist pages ask for them (its labs API, with the algorithm they use).
const LB_LABS: &str = "https://labs.api.listenbrainz.org/similar-artists/json";
const LB_ALGORITHM: &str = "session_based_days_7500_session_300_contribution_5_threshold_10_limit_100_filter_True_skip_30";
/// Of ListenBrainz's similar artists, how many are taken; of all, how many the row shows.
const SIMILAR: usize = 30;
const MOST: usize = 20;
/// Of the new artists, the most related this many are looked for on Bandcamp (MusicBrainz, then Bandcamp).
const BANDCAMP_LOOKS: usize = 12;
/// Looked up again after this long.
pub const FRESH_SECS: i64 = 30 * 86_400;
/// What MusicBrainz's relations rank at, against ListenBrainz's most alike (1).
const RELATED_ON_MB: f64 = 0.8;

/// An artist related to another.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
pub struct Related {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub mbid: Option<String>,
    /// Why, in a few words each: "Listened alongside", "Band member", "Worked together".
    pub why: Vec<String>,
    /// Their id in the library, whose page they open; none: new to the library.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub id: Option<String>,
    /// Their number for their name (C55, G5), as they are sent: "Name (n)" where the list holds two of a name. Never kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub number: Option<i64>,
    /// Their one picture (SCENARIOS-DC3 PIC.2), as they are sent, for one the library has: the artist store's, by their id. Never
    /// kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub picture: Option<cratarr_domain::artist::Picture>,
    /// An album of theirs that plays on Bandcamp (a new artist's way in), and its title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub bandcamp: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub album: Option<String>,
    /// How related, as ranked (kept, so Discover can weigh them: the most related 1, roughly).
    #[serde(default)]
    pub score: f64,
}

/// What a look found for an artist (by MusicBrainz id), and when.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub at: i64,
    pub artists: Vec<Related>,
    /// Read with nobody there, so Bandcamp was not asked for the new ones' albums (BC-1): read again for someone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unasked: bool,
}

/// An artist an artist page asks about (C55): who they are, and their MusicBrainz id.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    /// Their id for life, as served (`ar-<n>`).
    pub id: String,
    pub name: String,
    /// Their number among the artists of their name, and whether another artist has it (`Catalogue::artist_named`).
    pub number: Option<i64>,
    pub namesakes: bool,
    pub mbid: Option<String>,
    /// Every MusicBrainz id it holds, in the order held (MATCH.8 (f): after a join, both artists'); `mbid` alone where it holds none.
    pub mbids: Vec<String>,
}

/// The artist an artist page asks about (C55: its view, About, related artists, the photo), Cratarr's own:
/// - by their id for life, that artist, named as the catalogue names them, though another artist has the name;
/// - by name, the first artist of it (a bare name from outside opens the lowest number), named as asked.
///
/// Their MusicBrainz id is their own references' first (`Catalogue::artist_known`), else the library's row of them. None: a name
/// no artist has, or an id no artist has (forgotten, or never given). Blocking.
pub fn asked(library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, id: Option<&str>, name: &str) -> Result<Option<Asked>> {
    let cat = catalogue;
    let artist = match id {
        Some(id) => cratarr_domain::ids::served::artist_number(id),
        None if name.trim().is_empty() => None,
        None => cat.artist_of(name.trim())?,
    };
    let Some(named) = artist.map(|a| cat.artist_named(ArtistId::from_raw(a))).transpose()?.flatten() else { return Ok(None) };
    let served = cratarr_domain::ids::served::artist(named.id);
    let held: Vec<String> = cat
        .artist_known(ArtistId::from_raw(named.id))?
        .map(|(_, refs)| refs.into_iter().filter(|(r, _)| r.source == "musicbrainz" && r.kind == "artist").map(|(r, _)| r.value).collect())
        .unwrap_or_default();
    let own = held.first().cloned();
    let mbid = match own {
        Some(mbid) => Some(mbid),
        None => library.artist(&served)?.and_then(|a| a.music_brainz_id),
    };
    Ok(Some(Asked {
        id: served,
        name: if id.is_some() { named.name } else { name.trim().to_string() },
        number: named.number,
        namesakes: named.namesakes,
        mbids: if held.is_empty() { mbid.iter().filter(|m| !m.is_empty()).cloned().collect() } else { held },
        mbid: mbid.filter(|m| !m.is_empty()),
    }))
}

/// The sources a look reads the recommendations from, in the order it asks them (F8): ListenBrainz's similar artists, MusicBrainz's
/// relations. Bandcamp is asked after them only for the new artists' albums.
const LISTS: [&str; 2] = ["listenbrainz", "musicbrainz"];

/// What a look reads (F8): ListenBrainz's similar artists, MusicBrainz's relations, an album of a new artist's on Bandcamp. The
/// server's ask those services (`Services`); a test's are fakes that keep what they are asked.
pub trait Lists: Send + Sync {
    fn similar<'a>(&'a self, mbid: &'a str, by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, Vec<(String, String, f64)>>;
    fn related<'a>(&'a self, mbid: &'a str, by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, MbAnswer>;
    fn album<'a>(&'a self, mbid: &'a str, name: &'a str, by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, Option<(String, String)>>;
}

/// The services themselves, each on its kept client (O5).
pub struct Services;

impl Services {
    pub fn new() -> Arc<dyn Lists> {
        Arc::new(Services)
    }
}

impl Lists for Services {
    fn similar<'a>(&'a self, mbid: &'a str, by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, Vec<(String, String, f64)>> {
        Box::pin(lb_similar(mbid, by))
    }

    fn related<'a>(&'a self, mbid: &'a str, by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, MbAnswer> {
        Box::pin(mb_related(mbid, by))
    }

    fn album<'a>(&'a self, mbid: &'a str, name: &'a str, by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, Option<(String, String)>> {
        Box::pin(async move { Ok(on_bandcamp(mbid, name, by).await) })
    }
}

/// The artists being looked up now (by MusicBrainz id), each with the source the look asks now (F8: the page's `reading`): one look
/// each at a time.
static LOOKING: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);

fn looking() -> std::sync::MutexGuard<'static, Option<HashMap<String, &'static str>>> {
    LOOKING.lock().unwrap_or_else(|p| p.into_inner())
}

/// A look of the artist begun, asking `LISTS`' first, unless one runs already: whether it begins.
pub fn begins(mbid: &str) -> bool {
    let mut all = looking();
    let all = all.get_or_insert_with(HashMap::new);
    if all.contains_key(mbid) {
        return false;
    }
    all.insert(mbid.to_string(), LISTS[0]);
    true
}

/// A look of the artist asking `source` now.
fn asks(mbid: &str, source: &'static str) {
    if let Some(now) = looking().as_mut().and_then(|all| all.get_mut(mbid)) {
        *now = source;
    }
}

/// Ends a look of the artist, whatever becomes of it (a panic, a task dropped).
pub struct Ends(pub String);

impl Drop for Ends {
    fn drop(&mut self) {
        if let Some(all) = looking().as_mut() {
            all.remove(&self.0);
        }
        #[cfg(any(test, feature = "test-utils"))]
        LOOK_ENDED.notify_waiters();
    }
}

/// Tests: told as each look ends, for a test to wait on rather than on a count of short sleeps (TS01).
#[cfg(any(test, feature = "test-utils"))]
pub static LOOK_ENDED: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// What the last look of an artist here could not hear (F8), by MusicBrainz id: when, and each source's outcome (F1's: switched off,
/// didn't answer), in the order the look asked them; none where it heard every source.
type Unheard = HashMap<String, (i64, Vec<(&'static str, Outcome)>)>;

static UNHEARD: Mutex<Option<Unheard>> = Mutex::new(None);

fn unheard() -> std::sync::MutexGuard<'static, Option<Unheard>> {
    UNHEARD.lock().unwrap_or_else(|p| p.into_inner())
}

fn unheard_of(mbid: &str) -> Option<(i64, Vec<(&'static str, Outcome)>)> {
    unheard().as_ref()?.get(mbid).cloned()
}

/// What is kept for the artist, and whether it is due to be looked up at `now`: never, or longer ago than `FRESH_SECS`; or the last look here could not
/// hear a source (F8): one it said was switched off is read at once once it is on again (F1.6), one that did not answer after
/// `discover::LIST_RETRY_SECS` whatever is kept, not before.
pub fn kept(userdata: &cratarr_store::userdata::UserData, outside: &cratarr_outside::app::outside::Outside, mbid: &str, now: i64) -> Result<(Option<Found>, bool)> {
    let found = userdata.related_artists(mbid)?.and_then(|(_, json)| serde_json::from_str::<Found>(&json).ok());
    let old = found.as_ref().is_none_or(|f| f.unasked || now - f.at > FRESH_SECS);
    let due = match unheard_of(mbid) {
        Some((_, said)) if !super::references::still_said(outside, &said, now) => true,
        Some((at, said)) if said.iter().any(|(_, o)| *o != Outcome::Off) => now - at > super::discover::LIST_RETRY_SECS,
        _ => old,
    };
    Ok((found, due))
}

/// The artist's related artists as kept, looked up now (and kept) when none are or they are old: for Discover, which
/// waits for them in its own background look (0.9.2: the masonry's artists get their tiles from here). While another
/// look of the same artist runs, what is kept (possibly nothing).
pub async fn kept_or_look(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, name: &str, mbid: &str, by: cratarr_outside::app::outside::By) -> Result<Found> {
    // Bandcamp's hold read where the look would ask it: its job's outside services.
    let (userdata2, o, key, now) = (userdata.clone(), by.outside().clone(), mbid.to_string(), cratarr_core::app::moment::now_secs());
    let (found, due) = cratarr_core::run::spawn_blocking(move || kept(&userdata2, &o, &key, now)).await??;
    // Read with nobody there, it is due for someone alone: another read of nobody's would ask Bandcamp no more than the first.
    let due = due && !(by.why() == Why::Background && found.as_ref().is_some_and(|f| f.unasked && now - f.at <= FRESH_SECS));
    if !due || !begins(mbid) {
        // A1.2.3: marked as the library is now.
        let mut found = found.unwrap_or_default();
        found.artists = marked(catalogue, std::mem::take(&mut found.artists)).await?;
        return Ok(found);
    }
    let _ends = Ends(mbid.to_string());
    Ok(looked(catalogue, userdata, name, mbid, Services::new().as_ref(), by).await?.0)
}

/// A look (`look`) and what came of it: what it found kept for every account where it heard a source (one that heard none keeps
/// nothing, so what was kept stays and a later open asks again, F8); what it could not hear remembered (`unheard_of`), forgotten where
/// it heard every source.
pub async fn looked(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, name: &str, mbid: &str, lists: &dyn Lists, by: cratarr_outside::app::outside::By) -> Result<(Found, Option<MbAnswer>)> {
    let (found, said, heard_mb) = look(catalogue, userdata, name, mbid, lists, by).await?;
    let heard = LISTS.iter().any(|l| !said.iter().any(|(s, _)| s == l));
    {
        let mut all = unheard();
        let all = all.get_or_insert_with(HashMap::new);
        if said.is_empty() {
            all.remove(mbid);
        } else {
            all.insert(mbid.to_string(), (found.at, said));
        }
    }
    if heard {
        let (ud, key, json) = (userdata.clone(), mbid.to_string(), serde_json::to_string(&found)?);
        let at = found.at;
        cratarr_core::run::spawn_blocking(move || ud.file().write_blocking(|ud_tx| ud.set_related_artists(ud_tx, &key, at, &json))).await??;
    }
    Ok((found, heard_mb))
}

/// An artist's related artists and MusicBrainz's relations read (SCENARIOS-DC3 REL.8 (b), MATCH.8 (f); SCENARIOS-LOOKUPS LK.D4 row
/// 15): the artist's open's job, never a GET. A look of each MusicBrainz id it holds (`mbids`), each kept by its id (one running
/// already, Discover's, is left to it); MusicBrainz's relationships and aliases of them all kept as MusicBrainz's relations of the
/// artist (`keep_relations`) where it heard MusicBrainz for every id, "no such artist" as none; switched off, busy or unreachable,
/// they stay (silence is not "none"). Whether its relations changed.
pub async fn read_for(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, artist: ArtistId, name: &str, mbids: &[String], lists: &dyn Lists, by: cratarr_outside::app::outside::By) -> Result<bool> {
    let mut found = Vec::new();
    let mut heard = !mbids.is_empty();
    for mbid in mbids {
        if !begins(mbid) {
            heard = false;
            continue;
        }
        let _ends = Ends(mbid.clone());
        match looked(catalogue, userdata, name, mbid, lists, by.clone()).await?.1 {
            Some(answer) => found.extend(cratarr_domain::relations::from_musicbrainz(name, &answer.relations, &answer.aliases)),
            None => heard = false,
        }
    }
    if !heard {
        return Ok(false);
    }
    let (cat, now) = (catalogue.clone(), cratarr_core::app::moment::now_secs());
    let diff = cratarr_core::run::spawn_blocking(move || cat.file().write_blocking(|cat_tx| cat.keep_relations(cat_tx, artist, "musicbrainz", &found, now))).await??;
    for (kind, reference) in &diff.gone {
        tracing::info!(target: "artists", artist = artist.number(), "a relation MusicBrainz no longer gives went: {} {reference}", kind.as_str());
    }
    Ok(!diff.is_empty())
}

/// One MusicBrainz id's look as `artist_reads::due` sees it (`Subject::related`): when it was last kept, and when a look last could
/// not hear a source that answers now (its retry); a source said switched off then and on now is read at once (F1.6). Blocking.
pub fn look_state(userdata: &cratarr_store::userdata::UserData, outside: &cratarr_outside::app::outside::Outside, mbid: &str, now: i64) -> Result<cratarr_domain::artist_reads::List> {
    // One read with nobody there is read again at once, for whoever opens the artist (`Found::unasked`).
    let mut read = userdata.related_artists(mbid)?.filter(|(_, json)| !serde_json::from_str::<Found>(json).is_ok_and(|f| f.unasked)).map(|(at, _)| at);
    let mut failed = None;
    if let Some((at, said)) = unheard_of(mbid) {
        if !super::references::still_said(outside, &said, now) {
            read = None;
        } else if said.iter().any(|(_, o)| *o != Outcome::Off) {
            failed = Some(at);
        }
    }
    Ok(cratarr_domain::artist_reads::List { source: mbid.to_string(), read, failed, by_id: true })
}

/// An artist's related artists as kept, for its page (LK.D4 row 15: a GET reads what is kept and begins nothing): each MusicBrainz id's
/// look (`mbids`) joined into one list (`relations::one_list`: none twice, none of its own, `own` its keys), marked as the library is
/// now; whether a look of one runs now and the source it asks, else what the last look of the first could not hear.
pub async fn kept_answer(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, outside: &cratarr_outside::app::outside::Outside, mbids: &[String], own: &str, now: i64) -> Result<Answer> {
    let mut lists: Vec<Vec<Related>> = Vec::new();
    for mbid in mbids {
        let (ud, key) = (userdata.clone(), mbid.clone());
        let kept = cratarr_core::run::spawn_blocking(move || ud.related_artists(&key)).await??.and_then(|(_, json)| serde_json::from_str::<Found>(&json).ok());
        lists.push(marked(catalogue, kept.map(|f| f.artists).unwrap_or_default()).await?);
    }
    let near: Vec<Vec<cratarr_domain::relations::Near>> = lists
        .iter()
        .map(|l| {
            l.iter()
                .map(|r| cratarr_domain::relations::Near {
                    keys: r.mbid.iter().map(|m| format!("mb:{}", m.to_ascii_lowercase())).chain(r.id.clone()).collect(),
                    score: r.score,
                    plays: r.id.is_some() || r.bandcamp.is_some(),
                })
                .collect()
        })
        .collect();
    let own: Vec<String> = mbids.iter().map(|m| format!("mb:{}", m.to_ascii_lowercase())).chain(std::iter::once(own.to_string())).collect();
    let mut artists: Vec<Related> = cratarr_domain::relations::one_list(&near, &own).into_iter().map(|(l, i)| lists[l][i].clone()).collect();
    artists.truncate(MOST);
    let (looking, reading, no_list) = match mbids.iter().find_map(|m| looking().as_ref().and_then(|all| all.get(m.as_str()).copied())) {
        Some(source) => (true, Some(source), None),
        None => mbids.first().map(|m| said_now(outside, m, now)).unwrap_or_default(),
    };
    Ok(Answer { artists, read: super::references::ListRead { looking, reading, no_list } })
}

/// An artist's recommendations as their page asks for them at `now` (F8): those kept, a look begun through `lists` where due
/// (`kept`); whether a look runs (`looking`) and the source it asks now (`reading`); where none runs, what the last look could not
/// hear, and MusicBrainz where it is switched off now (`no_list`, in F1's words), in the order a look asks them.
#[derive(Debug, Default, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "RelatedAnswer"))]
pub struct Answer {
    pub artists: Vec<Related>,
    #[serde(flatten)]
    pub read: super::references::ListRead,
}

/// What the looks of the artist say at `now` (F8): whether one runs, and the source it asks now; where none runs, what the last look
/// here could not hear, and MusicBrainz where it is switched off now, in F1's words (`references::Said`), in the order a look asks them;
/// none where every source answered.
pub fn said_now(outside: &cratarr_outside::app::outside::Outside, mbid: &str, now: i64) -> (bool, Option<&'static str>, Option<Vec<super::references::Said>>) {
    if let Some(source) = looking().as_ref().and_then(|all| all.get(mbid).copied()) {
        return (true, Some(source), None);
    }
    let mut said = unheard_of(mbid).map(|(_, said)| said).unwrap_or_default();
    // Switched off now, whatever the last look heard (F8.1 (c)).
    if !cratarr_store::app::switches::is_on(cratarr_store::app::switches::MUSICBRAINZ) {
        said.retain(|(s, _)| *s != "musicbrainz");
        said.push(("musicbrainz", Outcome::Off));
    }
    let words: Vec<super::references::Said> =
        LISTS.iter().flat_map(|l| said.iter().filter(move |(s, _)| s == l)).map(|&(s, o)| super::references::Said::of(outside, s, o, now)).collect();
    (false, None, (!words.is_empty()).then_some(words))
}

/// Related artists as the library has them now (A1.2): each the catalogue's artist holding their MusicBrainz id, with albums here;
/// else, by their name, the one library artist of it holding no MusicBrainz id (a namesake holding another id, or two of the name, is
/// no one: new to the library). Marked at every answer: a look kept a month carries no marks of its own, so an artist the library
/// gained since is marked at once.
pub async fn marked(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, mut artists: Vec<Related>) -> Result<Vec<Related>> {
    let cat = catalogue.clone();
    cratarr_core::run::spawn_blocking(move || -> Result<Vec<Related>> {
        for r in artists.iter_mut() {
            r.id = cat.library_artist_of(r.mbid.as_deref(), &r.name)?.map(cratarr_domain::ids::served::artist);
        }
        Ok(artists)
    })
    .await?
}

/// ListenBrainz's similar artists: (MusicBrainz id, name, its score).
async fn lb_similar(mbid: &str, by: cratarr_outside::app::outside::By) -> Result<Vec<(String, String, f64)>> {
    #[derive(Deserialize)]
    struct Similar {
        artist_mbid: String,
        name: String,
        #[serde(default)]
        score: f64,
    }
    // For someone (an artist opened, a radio seeded), through the outside sources' gate (OS1).
    let ask = cratarr_outside::app::outside::ask(cratarr_outside::app::outside::Source::ListenBrainz, by, |c| c.get(LB_LABS).query(&[("artist_mbids", mbid), ("algorithm", LB_ALGORITHM)]));
    let list: Vec<Similar> = ask
        .await
        .context("ListenBrainz did not answer")?
        .error_for_status()?
        .json()
        .await
        .context("ListenBrainz's similar artists could not be read")?;
    Ok(list.into_iter().filter(|s| s.artist_mbid != mbid).take(SIMILAR).map(|s| (s.artist_mbid, s.name, s.score)).collect())
}

/// A related artist as MusicBrainz names them: (their MusicBrainz id, name, why).
pub type MbRelated = Vec<(String, String, &'static str)>;

/// MusicBrainz's artists related to an artist, each with why: the bands they play in and their members, those they
/// worked with, those who played with them, the person a performance name is and the names a person performs as (0.10:
/// kept, `works::persons_of`, so an alias is the real person); and those "is person" relations as found.
/// What MusicBrainz said of one artist (`mb_related`): its related artists, each with why; the persons its "is person" relations name
/// (`works::persons_of`); its artist relationships and aliases as read, for `relations::from_musicbrainz` (REL.1); `none` where it has
/// no such artist (asked, none: REL.2 (e)).
#[derive(Debug, Clone, Default)]
pub struct MbAnswer {
    pub related: MbRelated,
    pub persons: Vec<(String, String, String)>,
    pub relations: Vec<cratarr_domain::relations::MbRelation>,
    pub aliases: Vec<String>,
    pub none: bool,
}

async fn mb_related(mbid: &str, by: cratarr_outside::app::outside::By) -> Result<MbAnswer> {
    #[derive(Deserialize)]
    struct Artist {
        id: String,
        name: String,
    }
    #[derive(Deserialize)]
    struct Relation {
        #[serde(rename = "type", default)]
        kind: String,
        #[serde(default)]
        direction: String,
        #[serde(default)]
        ended: bool,
        artist: Option<Artist>,
    }
    #[derive(Deserialize)]
    struct Alias {
        #[serde(default)]
        name: String,
    }
    #[derive(Deserialize)]
    struct Lookup {
        #[serde(default)]
        relations: Vec<Relation>,
        #[serde(default)]
        aliases: Vec<Alias>,
    }
    let url = format!("https://musicbrainz.org/ws/2/artist/{mbid}?inc=artist-rels+aliases&fmt=json");
    let r = cratarr_outside::app::musicbrainz::get(url, by).await?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(MbAnswer { none: true, ..MbAnswer::default() });
    }
    let raw: serde_json::Value = r.error_for_status()?.json().await?;
    let persons = super::works::persons_of(mbid, &raw);
    let found: Lookup = serde_json::from_value(raw)?;
    let relations = found
        .relations
        .iter()
        .filter_map(|r| {
            let a = r.artist.as_ref()?;
            Some(cratarr_domain::relations::MbRelation { kind: r.kind.clone(), direction: r.direction.clone(), id: a.id.clone(), name: a.name.clone(), ended: r.ended })
        })
        .collect();
    let aliases = found.aliases.into_iter().map(|a| a.name).collect();
    let related = found
        .relations
        .into_iter()
        .filter_map(|r| {
            let why = match (r.kind.as_str(), r.direction.as_str()) {
                ("member of band", "backward") => "Band member",
                ("member of band", _) => "Their band",
                ("collaboration", _) => "Worked together",
                ("supporting musician" | "instrumental supporting musician" | "vocal supporting musician", _) => "Played together",
                ("subgroup", _) => "Their group",
                ("is person", "backward") => "Same person",
                ("is person", _) => "Performs as",
                _ => return None,
            };
            let a = r.artist?;
            (a.id != mbid).then_some((a.id, a.name, why))
        })
        .collect();
    Ok(MbAnswer { related, persons, relations, aliases, none: false })
}

/// An album of the artist that plays on Bandcamp, and its title: their own Bandcamp page only as MusicBrainz links it (O5), the first
/// album their account's own page lists (SCENARIOS-DC3 ENT.15: never the search box, never by their name). None with Bandcamp
/// switched off.
async fn on_bandcamp(mbid: &str, _name: &str, by: cratarr_outside::app::outside::By) -> Option<(String, String)> {
    if !cratarr_store::app::switches::is_on(cratarr_store::app::switches::BANDCAMP) {
        return None;
    }
    let urls = super::discover::mb_artist_urls(mbid, by.clone()).await.ok()?;
    let own = urls.iter().filter_map(|u| cratarr_outside::bandcamp_ids::page(u)).find(|p| reqwest::Url::parse(p).ok().and_then(|u| u.host_str().map(|h| h != "bandcamp.com")).unwrap_or(false))?;
    cratarr_outside::bandcamp::Bandcamp::get().account_albums(&own, by).await.ok()?.into_iter().next().map(|a| (a.title, a.page))
}

/// Looks up the artists related to one (`name`, `mbid`) through `lists`: ListenBrainz's and MusicBrainz's, the library's marked, the
/// new ones' Bandcamp albums found, ranked: those that play first, then the most related. Each source it asks said as it asks it, and
/// what it could not hear (F8): ListenBrainz or MusicBrainz not answering, MusicBrainz switched off (asked nothing then, nor for the
/// new ones' albums on Bandcamp, which it links), in F1's outcomes.
async fn look(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, name: &str, mbid: &str, lists: &dyn Lists, by: cratarr_outside::app::outside::By) -> Result<(Found, Vec<(&'static str, Outcome)>, Option<MbAnswer>)> {
    let mut said: Vec<(&'static str, Outcome)> = Vec::new();
    let mut by_id: HashMap<String, Related> = HashMap::new();
    let mut add = |id: String, name: String, why: &str, score: f64| {
        let r = by_id.entry(id.clone()).or_insert_with(|| Related { name, mbid: Some(id), why: Vec::new(), id: None, number: None, picture: None, bandcamp: None, album: None, score: 0.0 });
        if !r.why.iter().any(|w| w == why) {
            r.why.push(why.to_string());
        }
        // A second source counts extra.
        r.score = if r.score > 0.0 { r.score + score + 0.5 } else { score };
    };
    asks(mbid, "listenbrainz");
    match lists.similar(mbid, by.clone()).await {
        Ok(similar) => {
            let most = similar.iter().map(|s| s.2).fold(0.0, f64::max).max(f64::EPSILON);
            for (id, n, s) in similar {
                add(id, n, "Listened alongside", s / most);
            }
        }
        Err(e) => {
            tracing::info!("related artists of {name}: ListenBrainz: {e:#}");
            said.push(("listenbrainz", Outcome::of(&e)));
        }
    }
    let musicbrainz = cratarr_store::app::switches::is_on(cratarr_store::app::switches::MUSICBRAINZ);
    let related = if musicbrainz {
        asks(mbid, "musicbrainz");
        lists.related(mbid, by.clone()).await
    } else {
        said.push(("musicbrainz", Outcome::Off));
        Ok(Default::default())
    };
    let mut heard_mb = None;
    match related {
        Ok(answer) if musicbrainz => {
            for (id, n, why) in answer.related.iter().cloned() {
                add(id, n, why, RELATED_ON_MB);
            }
            let persons = answer.persons.clone();
            heard_mb = Some(answer);
            if !persons.is_empty() {
                let ud = userdata.clone();
                if let Err(e) = cratarr_core::run::spawn_blocking(move || ud.file().write_blocking(|ud_tx| ud.add_persons(ud_tx, &persons))).await.map_err(anyhow::Error::from).and_then(|r| r) {
                    tracing::info!("related artists of {name}: who is who not kept: {e:#}");
                }
            }
        }
        // Switched off: asked nothing, heard nothing.
        Ok(_) => {}
        Err(e) => {
            tracing::info!("related artists of {name}: MusicBrainz: {e:#}");
            said.push(("musicbrainz", Outcome::of(&e)));
        }
    }
    // A18 (MATCH.6): the page's own artist left out by its id alone, never by a name ("Orb" is not The Orb, a namesake another).
    let page = Listed { name: name.to_string(), refs: vec![Held::new("musicbrainz", mbid)] };
    let mut artists: Vec<Related> = by_id
        .into_values()
        .filter(|r| !same_listed(&Listed { name: r.name.clone(), refs: r.mbid.iter().map(|m| Held::new("musicbrainz", m)).collect() }, &page))
        .collect();
    // The library's (A1.2): by their MusicBrainz id first, by name only where it can be no other.
    artists = marked(catalogue, artists).await?;
    // The new ones on Bandcamp, the most related first; with nobody there, left to someone's read (BC-1).
    let nobody = by.why() == Why::Background;
    let unasked = nobody && musicbrainz && artists.iter().any(|r| r.id.is_none());
    artists.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.name.cmp(&b.name)));
    for (looked, r) in artists.iter_mut().filter(|r| musicbrainz && !nobody && r.id.is_none()).take(BANDCAMP_LOOKS).enumerate() {
        if looked == 0 && cratarr_store::app::switches::is_on(cratarr_store::app::switches::BANDCAMP) {
            asks(mbid, "bandcamp");
        }
        if let Some(id) = r.mbid.clone()
            && let Ok(Some((title, page))) = lists.album(&id, &r.name, by.clone()).await
        {
            (r.album, r.bandcamp) = (Some(title), Some(page));
        }
    }
    // Those that play first (the owner: "prioritize Bandcamp playable artists"), then the most related.
    artists.sort_by(|a, b| {
        let plays = |r: &Related| r.id.is_some() || r.bandcamp.is_some();
        plays(b).cmp(&plays(a)).then_with(|| b.score.total_cmp(&a.score)).then_with(|| a.name.cmp(&b.name))
    });
    artists.truncate(MOST);
    Ok((Found { at: cratarr_core::app::moment::now_secs(), artists, unasked }, said, heard_mb))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_look_reads_back_and_says_when_it_is_due() {
        let found = Found {
            at: cratarr_core::app::moment::now_secs(),
            artists: vec![Related {
                name: "Extrawelt".into(),
                mbid: Some("m1".into()),
                why: vec!["Listened alongside".into()],
                id: None,
                number: None,
                picture: None,
                bandcamp: Some("https://extrawelt.bandcamp.com/album/x".into()),
                album: Some("Fernweh".into()),
                score: 0.75,
            }],
            unasked: false,
        };
        let json = serde_json::to_string(&found).unwrap();
        let back: Found = serde_json::from_str(&json).unwrap();
        assert_eq!(back.artists[0].bandcamp.as_deref(), Some("https://extrawelt.bandcamp.com/album/x"));
        assert_eq!((back.artists[0].album.as_deref(), back.artists[0].score), (Some("Fernweh"), 0.75), "kept with its rank, for Discover");
        assert!(cratarr_core::app::moment::now_secs() - back.at <= FRESH_SECS, "fresh");
    }
}
