//! Discover (decision 0069; the owner, 2026-10-24: "I wouldn't be interested in suggestions within my library, but
//! suggestions outside of"; "we need a discover page next to playlists"): albums the library does not have, each with
//! why it is suggested, from the signed-in account's own listening services (decision 0068).
//!
//! - **ListenBrainz** (its user: the one the account scrobbles as): its recommendations for the user (recordings,
//!   scored; marked experimental, 204 while none are made) and the newest Weekly Exploration made for them, each
//!   recording named through ListenBrainz's metadata (its album's release group, album artist, year, cover).
//! - **Last.fm** (the user it scrobbles as, else the one it imported from; asked as the import asks, `lastfm::Auth`;
//!   without one, with the server's own key, `server_lastfm_key`): the account's most played artists in Cratarr and on
//!   Last.fm, the artists like them (`artist.getSimilar`), and of each such artist the library has not got their best
//!   known album (`artist.getTopAlbums`). Only with a key Last.fm still answers reads for.
//! - **ListenBrainz's similar artists** (`from_related`): the artists like the account's most played, by MusicBrainz id,
//!   needing no Last.fm.
//! - **The library's artists' discographies** (0.9, no service needed): each artist's albums and EPs on MusicBrainz the
//!   library has none of, the account's most played first (`from_discographies`, read a few artists a look and kept).
//! - **ListenBrainz's fresh releases** for its user: new albums and EPs by artists they listen to (`from_fresh`).
//!
//! An album the library has (Music or Incoming) is left out: by its MusicBrainz release group where both know it, else
//! by its name and artist through the import's matcher. So is one the account answered (Not interested, or wanted), and
//! every album of an artist it said no to twice. The same album from more than one source is one suggestion with all
//! their reasons, ranked higher. Looked up once a day for an account that opens Discover, as a task (`app::tasks`), and
//! kept in between.

use cratarr_domain::ids::ArtistId;
use cratarr_domain::ids::AccountId;
use cratarr_domain::ids::AlbumKey;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use cratarr_listening::app::import::Matcher;
use cratarr_rules::names::loose;
use cratarr_listening::app::lastfm::Progress;
use cratarr_outside::app::lastfm::Auth;
use cratarr_records::app::records_host::RecordsHost;
use cratarr_records::app::discover::FoundAlbum;
use cratarr_records::app::discover::FoundArtist;
use cratarr_records::app::discover::FoundBy;
use cratarr_records::app::discover::Group;
use cratarr_records::app::discover::LIST_RETRY_SECS;
use cratarr_records::app::discover::MbRelation;
use cratarr_records::app::discover::VARIOUS_ARTISTS;
use cratarr_outside::app::discover::fm;
use cratarr_records::app::discover::list_read_ended;
use cratarr_records::app::discover::mb_artist_by_name;
use cratarr_records::app::discover::mb_artist_urls;
use cratarr_records::app::discover::mb_page;
use cratarr_records::app::discover::mb_ws;
use cratarr_records::app::discover::next_offset;
use cratarr_records::app::discover::quoted;
use cratarr_outside::app::discover::server_lastfm_key;
use crate::discover_data::DiscoverData;
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueServedRows};
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use cratarr_listening::app::listening_data::{UserDataAnnotations, UserDataLeftOut, UserDataScrobbles};
use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueArtistLists, CatalogueRecordRows, CatalogueReferences};
use cratarr_index::index_data::IndexData;
use crate::discover_catalogue::DiscoverCatalogue;

/// The task's kind (`app::tasks`).
pub const KIND: &str = "discover";
/// Looked up again after this long, when the page is opened.
pub const FRESH_SECS: i64 = 86_400;
/// A new artist's albums read at a tap (SCENARIOS-LOOKUPS LK.D5): one Cratarr-owned job an artist, keyed by its MusicBrainz id.
pub const ALBUMS_KIND: &str = "discover:albums";
/// How many of ListenBrainz's Weekly Explorations are read, the newest first (the owner: two, it was one).
const EXPLORATIONS: usize = 2;
const LB_API: &str = "https://api.listenbrainz.org/1";
/// Of the user's most played artists, how many are looked from; of the artists like them, how many get an album.
const TOP_ARTISTS: &str = "25";
const SIMILAR_PER: &str = "10";
const NEW_ARTISTS: usize = 30;
/// ListenBrainz's recordings (and release groups) named at a time.
const META_BATCH: usize = 25;
/// A card's genres, at most (0069 amended: "two or three").
const GENRES: usize = 3;
/// The discographies (0069 amended, 0.9): MusicBrainz is asked for this many artists a look (one request a second),
/// and an artist's is read again after this long.
const DISCOGRAPHIES_PER_LOOK: usize = 25;
const DISCOGRAPHY_FRESH_SECS: i64 = 30 * 86_400;
/// Of the account's own most played artists (Cratarr's plays), how many seed Last.fm's artists like them.
const OWN_SEEDS: usize = 25;
/// The masonry's artists (0.9.2; the owner: more tiles should come from the related artists): of each seed
/// (`app::around`, 0.9.7), this many of its related artists new to the library, an album each; sixteen run a group past
/// the screen's edge.
const RELATED_PER_SEED: usize = 16;
/// ListenBrainz's popularity asked for this many release groups at a time (SCENARIOS-LF LF.7).
const LISTENERS_BATCH: usize = 100;
/// ListenBrainz's fresh releases: of the last this many days (90, the owner 2026-10-25: the row "New from artists you
/// have" had 3 with 30).
const FRESH_DAYS: &str = "90";

/// An album suggested.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "DiscoverAlbum"))]
pub struct Suggestion {
    /// Any account's open request for its album, wanted or coming (0.9.5, C49b): the answer's, as each card is sent; never kept.
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub request: Option<cratarr_domain::app::requests_base::Mark>,
    /// Its key: its release group, else its artist's and name's (what an answer is kept by).
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "string"))]
    pub key: AlbumKey,
    pub album: String,
    pub artist: String,
    /// The artist's key (an artist said no to twice is left out).
    pub artist_key: String,
    pub year: Option<i32>,
    pub release_group: Option<String>,
    /// A picture of it: the Cover Art Archive's, else Last.fm's.
    pub cover: Option<String>,
    /// Where to listen elsewhere.
    #[cfg_attr(any(test, feature = "test-utils"), ts(inline))]
    pub links: Vec<Link>,
    /// An artist the library has nothing of.
    pub new_artist: bool,
    /// Why, one reason a source.
    pub why: Vec<String>,
    /// Which services suggested it, by name (the owner, 2026-10-24: "where the suggestion comes from").
    #[serde(default)]
    pub sources: Vec<String>,
    /// Its album page on Bandcamp, where one was found: it plays there as a preview (decision 0071).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bandcamp: Option<String>,
    /// Its artist's MusicBrainz id, where its source says (G7: MusicBrainz's discographies, the related artists): "Go to artist"
    /// opens their page by it, never by a name another artist may share.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist_mbid: Option<String>,
    /// Its credited artists by their MusicBrainz ids, where its source names them (SCENARIOS-CI CI.1: the fresh releases), each with
    /// the artist here holding the id: the card's Go to opens them by it (CI.2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(inline))]
    pub credited: Vec<Credited>,
    /// Its artist new to the library has a picture (and so may be featured, the owner 2026-10-25): read with the look,
    /// as the artist store reads the library's (TheAudioDB, picture and description, by name).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub artist_photo: bool,
    /// How many albums its artist new to the library has released (MusicBrainz's albums of their own, as the
    /// discographies count them), read with the picture (0.9.2, the owner: under each new artist's picture).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist_albums: Option<u32>,
    /// Its artist new to the library's own Bandcamp page, as MusicBrainz keeps it (read with the picture), and whether
    /// the artist plays on Bandcamp at all: that page, or any of their albums found there (the owner, 2026-10-27: New to
    /// you puts those first; the others lower, not left out, and without Listen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist_bandcamp: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub artist_on_bandcamp: bool,
    /// What MusicBrainz calls it (Album, EP, Single…), as ListenBrainz gives it (0069 amended: the card shows as much
    /// as is known).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Its genres, `GENRES` at most: the album's own, else its artist's (`genres_of`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub genres: Vec<String>,
    /// Its length and how many tracks, of one of its releases (an official one first).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_secs: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_count: Option<u32>,
    /// MusicBrainz has not answered for it yet (LOOK-1): what its card says of its tracks, its length and its pages is what an
    /// earlier look learnt, if anything, and it is asked again (`owed`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub owed: bool,
    /// How many listen to it: ListenBrainz's listeners of its release group (LF.7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listeners: Option<u64>,
    /// How alike its artist is to each artist it was found from (Last.fm's `match`, 0 to 1), the most alike first: the
    /// masonry places it by these (0.9.2, the owner). Only Last.fm's suggestions have them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(inline))]
    pub alike: Vec<Alike>,
    /// When it came out, as closely as its source says ("YYYY-MM-DD", "YYYY-MM" or "YYYY"): Fresh reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub released: Option<String>,
    /// How well it fits each of Discover's reasons, 0 to 1, as its sources found it (`Fits`).
    #[serde(default, skip_serializing_if = "Fits::is_empty")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(inline))]
    pub fits: Fits,
    /// The account's plays of its artist, where the library has the artist (Gaps' order).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist_plays: Option<u32>,
    /// Its mode, the reason that fits it best, worked out as it is read (`modes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(inline))]
    pub mode: Option<Mode>,
    /// The look's own rank as it is kept; as it is read, its mode's fit (`modes`).
    #[serde(default)]
    pub score: f64,
}

/// Discover's modes, its pages.
pub use cratarr_domain::discover_rooms::Mode;
use cratarr_domain::discover_rooms::Card;

/// The reason a source gives: the discographies a gap; Last.fm's and the related artists an artist like the
/// account's; ListenBrainz's fresh releases a new record; its recommendations and Weekly Exploration, a record alike.
fn mode_of_source(source: &str) -> Mode {
    match source {
        "discography" => Mode::Gaps,
        "lastfm" | "related" => Mode::Artists,
        "fresh" => Mode::Fresh,
        _ => Mode::Alike,
    }
}

/// How well a suggestion fits each reason, 0 to 1 (a source's own score: how much the account plays the artist, how
/// alike the artist is, how sure ListenBrainz is). One scale for all, so the reasons can be weighed against each other.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
pub struct Fits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fresh: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alike: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gaps: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artists: Option<f64>,
}

impl Fits {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn slot(&mut self, m: Mode) -> &mut Option<f64> {
        match m {
            Mode::Fresh => &mut self.fresh,
            Mode::Alike => &mut self.alike,
            Mode::Gaps => &mut self.gaps,
            Mode::Artists => &mut self.artists,
        }
    }

    /// A reason found again: kept at its best fit.
    fn raise(&mut self, m: Mode, fit: f64) {
        let f = fit.clamp(0.0, 1.0);
        let s = self.slot(m);
        *s = Some(s.map_or(f, |x| x.max(f)));
    }
}

/// An artist new to the library as the Artists mode shows them: who, why, and their records in that mode (their keys,
/// the best fit first).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "DiscoverArtist"))]
pub struct NewArtist {
    pub name: String,
    pub artist_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<String>,
    pub why: Vec<String>,
    pub score: f64,
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "Array<string>"))]
    pub records: Vec<AlbumKey>,
}

/// How alike a suggestion's artist is to one of the account's artists (`seed`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "SeedAlike"))]
pub struct Alike {
    pub seed: String,
    pub value: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "ListenLink"))]
pub struct Link {
    pub name: String,
    pub url: String,
}

/// What a look found: the suggestions, and what the page should say of the sources (none yet from ListenBrainz, say).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "DiscoverFound"))]
pub struct Found {
    pub at: i64,
    pub albums: Vec<Suggestion>,
    pub notes: Vec<String>,
    /// The notes with a day. Apart from `notes`, which 0.20.1 reads as words: gone back to, it still reads the cards.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dated: Vec<DatedNote>,
    /// How many nights in a row Cratarr has made it by itself (LOOK-5): none where somebody did, or has opened Discover since.
    #[serde(default, skip_serializing_if = "none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(skip))]
    pub nights: u32,
    /// The Artists mode's artists, worked out as it is read (`modes`); never kept.
    #[serde(default, skip_deserializing, skip_serializing_if = "Vec::is_empty")]
    pub artists: Vec<NewArtist>,
}

/// No nights: kept without the field, as a look before 0.20.2 was.
fn none(nights: &u32) -> bool {
    *nights == 0
}

/// A line the page says of a source's last picks, and the day (epoch s) they are from, said after it (LOOK-2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "DiscoverNote"))]
pub struct DatedNote {
    pub text: String,
    pub from: i64,
}

/// Whose services: the ListenBrainz user, the Last.fm user and how to ask Last.fm; and the server's own Last.fm key,
/// asked for the artists like the account's own when it has no Last.fm.
#[derive(Debug, Clone, Default)]
pub struct Who {
    pub listenbrainz: Option<String>,
    pub lastfm: Option<(String, Auth)>,
    pub server_lastfm: Option<Auth>,
}

/// A credited artist by their MusicBrainz id (SCENARIOS-CI CI.1), and the artist here holding it, where one does: their id
/// (`ar-<n>`) and their name here. Never judged by a name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "CreditedArtist"))]
pub struct Credited {
    pub mbid: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// An album a source named, before the library and the answers are looked at. ListenBrainz's are kept so too (LOOK-2).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Candidate {
    pub album: String,
    pub artist: String,
    pub year: Option<i32>,
    pub release_group: Option<String>,
    pub cover: Option<String>,
    pub lastfm_url: Option<String>,
    /// What it is and its genres, where its source says (MusicBrainz's discographies, the fresh releases).
    pub kind: Option<String>,
    pub genres: Vec<String>,
    /// When it came out, where its source says.
    pub released: Option<String>,
    /// How alike its artist is to each artist it was found from, where its source says (Last.fm, the related artists).
    pub alike: Vec<Alike>,
    /// Its album page on Bandcamp, where its source found one (the related artists).
    pub bandcamp: Option<String>,
    /// Its artist's MusicBrainz id, where its source says (G7).
    pub artist_mbid: Option<String>,
    /// Its credited artists by their MusicBrainz ids, in the credit's order (CI.1): the fresh releases' `artist_mbids`.
    pub credited: Vec<Credited>,
    /// Which source, for the extra rank of more than one.
    #[serde(skip)]
    pub source: &'static str,
    pub why: String,
    /// 0..=1 within its source.
    pub score: f64,
}

// ---- ListenBrainz

#[derive(Deserialize)]
struct Recs {
    payload: RecsPayload,
}
#[derive(Deserialize)]
struct RecsPayload {
    mbids: Vec<Rec>,
}
#[derive(Deserialize)]
struct Rec {
    recording_mbid: String,
    score: f64,
}

/// The recordings ListenBrainz recommends for `user`, scored (none while it has made none).
async fn lb_recommended(user: &str, by: cratarr_outside::app::outside::By) -> Result<Vec<(String, f64)>> {
    let res = cratarr_outside::app::outside::ask(cratarr_outside::app::outside::Source::ListenBrainz, by, |c| c.get(format!("{LB_API}/cf/recommendation/user/{user}/recording")).query(&[("count", "100")])).await.context("ListenBrainz did not answer")?;
    if res.status() == reqwest::StatusCode::NO_CONTENT || res.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }
    let r: Recs = res.error_for_status()?.json().await.context("ListenBrainz's recommendations could not be read")?;
    Ok(r.payload.mbids.into_iter().map(|m| (m.recording_mbid, m.score)).collect())
}

/// The recordings of the newest Weekly Explorations made for `user` (`EXPLORATIONS` of them).
async fn lb_exploration(user: &str, by: cratarr_outside::app::outside::By) -> Result<Vec<String>> {
    let list: serde_json::Value = cratarr_outside::app::outside::ask(cratarr_outside::app::outside::Source::ListenBrainz, by.clone(), |c| c
        .get(format!("{LB_API}/user/{user}/playlists/createdfor"))
        .query(&[("count", "25")]))
        .await
        .context("ListenBrainz did not answer")?
        .error_for_status()?
        .json()
        .await?;
    let ext = "https://musicbrainz.org/doc/jspf#playlist";
    let ids: Vec<String> = list["playlists"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["playlist"]["extension"][ext]["additional_metadata"]["algorithm_metadata"]["source_patch"].as_str() == Some("weekly-exploration"))
        .filter_map(|p| p["playlist"]["identifier"].as_str().and_then(|u| u.rsplit('/').next()).map(str::to_string))
        .take(EXPLORATIONS)
        .collect();
    let mut out = Vec::new();
    for id in ids {
        let pl: serde_json::Value = cratarr_outside::app::outside::ask(cratarr_outside::app::outside::Source::ListenBrainz, by.clone(), |c| c.get(format!("{LB_API}/playlist/{id}"))).await?.error_for_status()?.json().await?;
        for r in pl["playlist"]["track"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t["identifier"].as_array()?.iter().find_map(|i| i.as_str()?.rsplit('/').next().map(str::to_string)))
        {
            if !out.contains(&r) {
                out.push(r);
            }
        }
    }
    Ok(out)
}

/// Recordings' albums, as ListenBrainz names them: (recording, album).
async fn lb_albums(recordings: &[String], progress: &Progress, by: cratarr_outside::app::outside::By) -> Result<HashMap<String, Candidate>> {
    let mut out = HashMap::new();
    for (i, batch) in recordings.chunks(META_BATCH).enumerate() {
        progress("Naming ListenBrainz's suggestions", (i * META_BATCH) as u64, Some(recordings.len() as u64));
        let meta: HashMap<String, serde_json::Value> = cratarr_outside::app::outside::ask(cratarr_outside::app::outside::Source::ListenBrainz, by.clone(), |c| c
            .get(format!("{LB_API}/metadata/recording/"))
            .query(&[("recording_mbids", batch.join(",").as_str()), ("inc", "artist release")]))
            .await
            .context("ListenBrainz did not answer")?
            .error_for_status()?
            .json()
            .await
            .context("ListenBrainz's names could not be read")?;
        for (rec, m) in meta {
            let r = &m["release"];
            let Some(album) = r["name"].as_str() else { continue };
            let artist = r["album_artist_name"].as_str().or(m["artist"]["name"].as_str()).unwrap_or_default();
            let rg = r["release_group_mbid"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
            let cover = rg
                .as_ref()
                .map(|g| format!("/api/covers/release-group/{g}"))
                .or_else(|| r["caa_release_mbid"].as_str().map(|m| format!("https://coverartarchive.org/release/{m}/front-250")));
            out.insert(
                rec,
                Candidate {
                    album: album.to_string(),
                    artist: artist.to_string(),
                    year: r["year"].as_i64().map(|y| y as i32),
                    release_group: rg,
                    cover,
                    ..Candidate::default()
                },
            );
        }
    }
    Ok(out)
}

/// What ListenBrainz knows of these release groups, `META_BATCH` at a time: MusicBrainz's type for each, and its
/// genres (the album's own, else its artist's).
async fn lb_group_facts(groups: &[String], by: cratarr_outside::app::outside::By) -> Result<HashMap<String, (Option<String>, Vec<String>)>> {
    let mut out = HashMap::new();
    for batch in groups.chunks(META_BATCH) {
        let meta: HashMap<String, serde_json::Value> = cratarr_outside::app::outside::ask(cratarr_outside::app::outside::Source::ListenBrainz, by.clone(), |c| c
            .get(format!("{LB_API}/metadata/release_group/"))
            .query(&[("release_group_mbids", batch.join(",").as_str()), ("inc", "tag")]))
            .await
            .context("ListenBrainz did not answer")?
            .error_for_status()?
            .json()
            .await
            .context("ListenBrainz's facts could not be read")?;
        for (g, m) in meta {
            let kind = m["release_group"]["type"].as_str().filter(|t| !t.is_empty()).map(str::to_string);
            let own = genres_of(&m["tag"]["release_group"]);
            out.insert(g, (kind, if own.is_empty() { genres_of(&m["tag"]["artist"]) } else { own }));
        }
    }
    Ok(out)
}

/// The tags that name one of MusicBrainz's genres (its curated list: those with a `genre_mbid`; no "seen live"), the
/// most given first, `GENRES` at most; one given far less than the most (under a quarter as often) is left out, so a
/// stray vote does not show.
fn genres_of(tags: &serde_json::Value) -> Vec<String> {
    let mut given: Vec<(i64, String)> = tags
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| t["genre_mbid"].as_str().is_some_and(|m| !m.is_empty()))
        .filter_map(|t| Some((t["count"].as_i64().unwrap_or(0), t["tag"].as_str()?.to_string())))
        .collect();
    given.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let least = given.first().map_or(0, |g| (g.0 / 4).max(1));
    let mut out: Vec<String> = Vec::new();
    for (n, tag) in given {
        if n < least || out.len() == GENRES {
            break;
        }
        if !out.contains(&tag) {
            out.push(tag);
        }
    }
    out
}

/// The albums ListenBrainz recommends for `user`; none while it has made no recommendations.
pub(super) async fn from_recommended(user: &str, progress: &Progress, by: cratarr_outside::app::outside::By) -> Result<Vec<Candidate>> {
    progress("Asking ListenBrainz", 0, None);
    let recs = lb_recommended(user, by.clone()).await?;
    let named = lb_albums(&recs.iter().map(|r| r.0.clone()).collect::<Vec<_>>(), progress, by).await?;
    let most = recs.iter().map(|r| r.1).fold(0.0f64, f64::max).max(f64::EPSILON);
    let pick = |(rec, score): &(String, f64)| Some(Candidate { source: "listenbrainz", why: "Recommended by ListenBrainz".into(), score: score / most, ..named.get(rec)?.clone() });
    Ok(recs.iter().filter_map(pick).collect())
}

/// The albums of the Weekly Exploration ListenBrainz made for `user`.
pub(super) async fn from_exploration(user: &str, progress: &Progress, by: cratarr_outside::app::outside::By) -> Result<Vec<Candidate>> {
    let exploring = lb_exploration(user, by.clone()).await?;
    let named = lb_albums(&exploring, progress, by).await?;
    let pick = |rec: &String| Some(Candidate { source: "exploration", why: "In your Weekly Exploration".into(), score: 0.6, ..named.get(rec)?.clone() });
    Ok(exploring.iter().filter_map(pick).collect())
}

/// Discover's note of a Last.fm failure (SCENARIOS-LF LF.3): none for its refusal of a key without Pro, which Health says once.
pub fn lastfm_note(e: &anyhow::Error) -> Option<String> {
    e.downcast_ref::<cratarr_outside::app::lastfm::ProRequired>().is_none().then(|| format!("Last.fm could not be asked: {}", cratarr_outside::app::turn::said(e)))
}

/// A number Last.fm may send as a string.
fn number(v: &serde_json::Value) -> f64 {
    v.as_f64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(0.0)
}

/// The best known album of each artist like the account's most played that the library has none of: its most played
/// in Cratarr (`own`, the most first; 0069 amended, 0.9) and, where it has a Last.fm `user`, there.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
async fn from_lastfm(user: Option<&str>, auth: &Auth, own: &[String], artists_had: &HashSet<String>, progress: &Progress, by: cratarr_outside::app::outside::By) -> Result<Vec<Candidate>> {
    progress("Asking Last.fm", 0, None);
    let mut top: Vec<String> = own.iter().take(OWN_SEEDS).cloned().collect();
    if let Some(user) = user {
        let theirs = fm(auth, by.clone(), "user.gettopartists", &[("user", user), ("period", "6month"), ("limit", TOP_ARTISTS)]).await?;
        for name in theirs["topartists"]["artist"].as_array().into_iter().flatten().filter_map(|a| a["name"].as_str()) {
            if !top.iter().any(|t| loose(t) == loose(name)) {
                top.push(name.to_string());
            }
        }
    }
    // Each artist like them: how alike in all, and which of the user's it is like (the most alike first).
    let mut like: HashMap<String, (String, f64, Vec<(f64, String)>)> = HashMap::new();
    for (i, t) in top.iter().enumerate() {
        progress("Finding artists like yours", i as u64, Some(top.len() as u64));
        let Ok(s) = fm(auth, by.clone(), "artist.getsimilar", &[("artist", t), ("limit", SIMILAR_PER), ("autocorrect", "1")]).await else { continue };
        for a in s["similarartists"]["artist"].as_array().into_iter().flatten() {
            let Some(name) = a["name"].as_str() else { continue };
            let k = loose(name);
            if artists_had.contains(&k) || top.iter().any(|x| loose(x) == k) {
                continue;
            }
            let m = number(&a["match"]);
            let e = like.entry(k).or_insert_with(|| (name.to_string(), 0.0, Vec::new()));
            e.1 += m;
            e.2.push((m, t.clone()));
        }
    }
    let mut ranked: Vec<(String, f64, Vec<(f64, String)>)> = like.into_values().collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.truncate(NEW_ARTISTS);
    let most = ranked.first().map_or(1.0, |r| r.1).max(f64::EPSILON);
    let mut out = Vec::new();
    for (i, (name, score, because)) in ranked.into_iter().enumerate() {
        progress("Choosing their albums", i as u64, Some(NEW_ARTISTS as u64));
        let Ok(albums) = fm(auth, by.clone(), "artist.gettopalbums", &[("artist", &name), ("limit", "3"), ("autocorrect", "1")]).await else { continue };
        let Some(a) = albums["topalbums"]["album"].as_array().into_iter().flatten().find(|a| a["name"].as_str().is_some_and(|n| !n.is_empty() && n != "(null)")) else {
            continue;
        };
        let mut because = because;
        because.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let alike: Vec<Alike> = because.iter().map(|(m, seed)| Alike { seed: seed.clone(), value: *m as f32 }).collect();
        let names: Vec<String> = because.into_iter().map(|b| b.1).take(2).collect();
        let why = match names.as_slice() {
            // Not ", which you play" after each: every card would say it (the owner, 2026-10-24).
            [one] => format!("Like {one}"),
            [one, two, ..] => format!("Like {one} and {two}"),
            [] => "Like what you play".into(),
        };
        let cover = a["image"].as_array().and_then(|i| i.iter().rev().find_map(|x| x["#text"].as_str().filter(|s| !s.is_empty()))).map(str::to_string);
        out.push(Candidate {
            album: a["name"].as_str().unwrap_or_default().to_string(),
            artist: name,
            cover,
            lastfm_url: a["url"].as_str().map(str::to_string),
            source: "lastfm",
            why,
            alike,
            score: score / most,
            ..Candidate::default()
        });
    }
    Ok(out)
}

/// Release groups as records a list names (0100, C48b): each a listing by its MusicBrainz id, its type in the library's words
/// ("album", "ep"), its first release date and genres. The artist's name is left for whoever knows it.
fn group_listings(groups: Vec<Group>) -> Vec<cratarr_discography::discography_catalogue::records::Listing> {
    groups
        .into_iter()
        .map(|g| cratarr_discography::discography_catalogue::records::Listing {
            kind: cratarr_discography::serve::library::release_words(g.kind.as_deref()).0,
            // Its Discogs master, where MusicBrainz links it (S13): every edition's, as the release group is.
            refs: std::iter::once(cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", &g.id.to_ascii_lowercase()))
                .chain(cratarr_records::app::discogs::id_in(&g.links, "master").map(|m| cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", &m.to_string())))
                .collect(),
            title: g.title,
            year: g.year,
            released: g.date,
            genres: g.genres,
            ..Default::default()
        })
        .collect()
}

/// An artist the library has, with how much the account plays them.
/// `mbid` is a MusicBrainz id or nothing: a row that holds a Discogs id or a Bandcamp page there holds no id this is asked by.
#[derive(Debug, Clone)]
pub struct OwnArtist {
    pub name: String,
    pub mbid: Option<String>,
    pub plays: u32,
}

/// Today as MusicBrainz writes dates (UTC).
fn today() -> String {
    let (y, m, d) = cratarr_domain::timestamp::civil(cratarr_core::app::moment::now_secs().div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// How long a related artist's albums are kept before MusicBrainz is asked again (0.9.4, the owner: "Finding artists
/// related to yours" took long, each look asking for every one of them, a second apart).
const RELATED_DISCOGRAPHY_SECS: i64 = 7 * 86_400;

/// A related artist's albums and EPs: as kept where read within a week (no call, no pause), else read from MusicBrainz
/// and kept (in the discographies, by their MusicBrainz id, as the library's artists' are); none where it cannot say.
async fn related_discography(userdata: &Arc<cratarr_store::userdata::UserData>, mbid: &str, today: &str, by: cratarr_outside::app::outside::By) -> Vec<Group> {
    let now = cratarr_core::app::moment::now_secs();
    let (ud, key) = (userdata.clone(), mbid.to_string());
    let kept = cratarr_core::run::spawn_blocking(move || ud.discography(&key)).await.ok().and_then(Result::ok).flatten();
    if let Some(groups) = kept.filter(|(at, _)| now - at <= RELATED_DISCOGRAPHY_SECS).and_then(|(_, json)| serde_json::from_str::<Vec<Group>>(&json).ok()) {
        return groups;
    }
    read_discography(Some(userdata), mbid, today, by).await.unwrap_or_else(|e| {
        tracing::info!("discover: a related artist's albums ({mbid}) could not be read from MusicBrainz: {e:#}");
        Vec::new()
    })
}

/// A release group as MusicBrainz's browse gives it (S13).
#[derive(Deserialize)]
struct Rg {
    id: String,
    title: String,
    #[serde(rename = "primary-type")]
    primary: Option<String>,
    #[serde(rename = "secondary-types", default)]
    secondary: Vec<String>,
    #[serde(rename = "first-release-date", default)]
    first: String,
    #[serde(default)]
    genres: Vec<MbGenre>,
    /// Its links (`inc=url-rels`): pages elsewhere, Discogs' master among them.
    #[serde(default)]
    relations: Vec<MbRelation>,
}

#[derive(Deserialize)]
struct MbGenre {
    name: String,
    #[serde(default)]
    count: i64,
}

/// One page of MusicBrainz's release-group browse, read (S13): an artist's albums and EPs that are out (first released by
/// `today`; MusicBrainz's dates may be only a year, which sorts before any day of it) and their own (no secondary type: no
/// compilation, live album, remix, soundtrack, demo...), each with its genres (MusicBrainz's own, the most given first,
/// `GENRES` at most) and its links (`inc=url-rels`): a Discogs master among them is the record's for free. Pure.
fn groups_of(v: &serde_json::Value, today: &str) -> Vec<Group> {
    #[derive(Deserialize)]
    struct Browse {
        #[serde(rename = "release-groups", default)]
        groups: Vec<Rg>,
    }
    let Ok(b) = Browse::deserialize(v) else { return Vec::new() };
    b.groups
        .into_iter()
        .filter(|g| matches!(g.primary.as_deref(), Some("Album" | "EP")) && g.secondary.is_empty() && !g.first.is_empty() && g.first.as_str() <= today)
        .map(|g| {
            let mut genres = g.genres;
            genres.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
            let mut links: Vec<String> = Vec::new();
            for url in g.relations.into_iter().filter_map(|r| r.url) {
                if !links.contains(&url.resource) {
                    links.push(url.resource);
                }
            }
            Group {
                year: g.first.get(..4).and_then(|y| y.parse().ok()),
                kind: g.primary,
                genres: genres.into_iter().take(GENRES).map(|x| x.name).collect(),
                id: g.id,
                title: g.title,
                date: Some(g.first),
                links,
            }
        })
        .collect()
}

/// How many release groups of an artist's are read, at most (five pages of MusicBrainz's 100).
const MOST_GROUPS: usize = 500;

/// An artist's albums and EPs on MusicBrainz (`groups_of`), with their links, every page of them up to `MOST_GROUPS`.
async fn mb_discography(artist: &str, today: &str, by: cratarr_outside::app::outside::By) -> Result<Vec<Group>> {
    let mut groups = Vec::new();
    let mut offset = 0;
    loop {
        let v = mb_page("release-group", &[("artist", artist), ("type", "album|ep"), ("inc", "genres+url-rels")], offset, by.clone()).await?;
        groups.extend(groups_of(&v, today));
        match next_offset(&v, "release-group") {
            Some(next) if next < MOST_GROUPS => offset = next,
            _ => break,
        }
    }
    Ok(groups)
}

/// An artist's albums and EPs read from MusicBrainz now (`mb_discography`), and kept for Discover whoever they are read for (LOOK-6):
/// a look, the artist's page or the monthly reread. With no user data (no server), kept nowhere.
async fn read_discography(userdata: Option<&Arc<cratarr_store::userdata::UserData>>, mbid: &str, today: &str, by: cratarr_outside::app::outside::By) -> Result<Vec<Group>> {
    let groups = mb_discography(mbid, today, by).await?;
    if let Some(ud) = userdata.cloned() {
        let (key, json, now) = (mbid.to_string(), serde_json::to_string(&groups)?, cratarr_core::app::moment::now_secs());
        let kept = cratarr_core::run::spawn_blocking(move || ud.file().write_blocking(|ud_tx| ud.set_discography(ud_tx, &key, now, &json))).await?;
        if let Err(e) = kept {
            tracing::warn!(target: "discover", "an artist's albums not kept: {e:#}");
        }
    }
    Ok(groups)
}

/// The artists a look may ask MusicBrainz about, in the order it takes them.
fn askable(artists: &[OwnArtist]) -> Vec<&OwnArtist> {
    artists.iter().filter(|a| a.mbid.as_deref().is_some_and(cratarr_store::userdata::is_mbid)).collect()
}

/// Artists' lists of albums as MusicBrainz gives them, by their ids: when each was read, and its albums and EPs.
type Discographies = HashMap<String, (i64, Vec<Group>)>;

/// The lists of these artists (the most played first) as kept, up to `most` of those due read first: those never read, then those
/// read longest ago. It ends once its time is `over`, or where MusicBrainz answers none, the rest left for the next time. How many it
/// read.
pub(super) async fn discographies(userdata: &Arc<cratarr_store::userdata::UserData>, artists: &[OwnArtist], most: usize, over: &(dyn Fn() -> bool + Sync), progress: &Progress, by: &cratarr_outside::app::outside::By) -> Result<(Discographies, usize)> {
    let ids: Vec<String> = askable(artists).into_iter().filter_map(|a| a.mbid.clone()).collect();
    let ud = userdata.clone();
    let mut kept: Discographies = cratarr_core::run::spawn_blocking(move || -> Result<_> {
        let mut out = HashMap::new();
        for id in ids {
            if let Some((at, json)) = ud.discography(&id)? {
                out.insert(id, (at, serde_json::from_str(&json).unwrap_or_default()));
            }
        }
        Ok(out)
    })
    .await??;
    let now = cratarr_core::app::moment::now_secs();
    let mut due: Vec<&OwnArtist> =
        askable(artists).into_iter().filter(|a| a.mbid.as_ref().is_some_and(|m| kept.get(m).is_none_or(|k| now - k.0 > DISCOGRAPHY_FRESH_SECS))).collect();
    // Never read before read long ago; the sort keeps the most played first among equals.
    due.sort_by_key(|a| a.mbid.as_ref().and_then(|m| kept.get(m)).map_or(i64::MIN, |k| k.0));
    due.truncate(most);
    let today = today();
    let (mut read, mut unanswered) = (0, 0);
    for (i, a) in due.iter().enumerate() {
        if over() {
            break;
        }
        progress("Reading your artists' albums", i as u64, Some(due.len() as u64));
        let Some(id) = a.mbid.clone() else { continue };
        match read_discography(Some(userdata), &id, &today, by.clone()).await {
            Ok(groups) => {
                kept.insert(id, (now, groups));
                (read, unanswered) = (read + 1, 0);
            }
            Err(e) => {
                tracing::info!("discover: {}'s albums could not be read from MusicBrainz: {e:#}", a.name);
                unanswered = if passing(&e) { unanswered + 1 } else { 0 };
                if cratarr_domain::lookups::answers_nothing(unanswered) {
                    break;
                }
            }
        }
    }
    Ok((kept, read))
}

/// Whether a source did not answer for now (out of reach, busy, its turn held): another time it may.
fn passing(e: &anyhow::Error) -> bool {
    matches!(cratarr_outside::app::turn::class(e), cratarr_domain::failures::Failure::Away(_) | cratarr_domain::failures::Failure::Paused { .. })
}

/// Gaps in the library's artists' discographies (0069 amended, 0.9: "first"): each artist's albums and EPs, as
/// MusicBrainz lists them, ranked by how much the account plays the artist (`artists`, the most played first); the
/// library's own are left out later, as every source's are. MusicBrainz is asked for `most` artists at most, the rest kept from
/// before: `DISCOGRAPHIES_PER_LOOK` a look, so the list fills over a few days, and none by night, which has read them (`night`).
async fn from_discographies(userdata: &Arc<cratarr_store::userdata::UserData>, artists: &[OwnArtist], most: usize, progress: &Progress, by: cratarr_outside::app::outside::By) -> Result<Vec<Candidate>> {
    let (kept, _) = discographies(userdata, artists, most, &|| false, progress, &by).await?;
    let most = artists.iter().map(|a| a.plays).max().unwrap_or(0).max(1) as f64;
    let mut out = Vec::new();
    for a in artists {
        let Some((_, groups)) = a.mbid.as_ref().and_then(|m| kept.get(m)) else { continue };
        let score = played_fit(a.plays, most);
        for g in groups {
            out.push(Candidate {
                album: g.title.clone(),
                artist: a.name.clone(),
                year: g.year,
                release_group: Some(g.id.clone()),
                cover: Some(format!("/api/covers/release-group/{}", g.id)),
                kind: g.kind.clone(),
                genres: g.genres.clone(),
                released: g.date.clone(),
                source: "discography",
                why: format!("Missing from {}'s albums", a.name),
                score,
                artist_mbid: a.mbid.clone(),
                ..Candidate::default()
            });
        }
    }
    Ok(out)
}

// ---- The masonry's artists: related artists as suggestions

/// For each seed (its name and MusicBrainz id), its related artists new to the library (app::related, kept a month for
/// every account, looked up now where none are), an album each: the one that plays on Bandcamp where they have one
/// (it plays at once), else their newest album on MusicBrainz with its cover. Each says "Like <seed>" and how related
/// (the most related 1), as Last.fm's suggestions do, so the page groups them with that seed's.
pub async fn from_related(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, seeds: &[(String, String)], progress: &Progress, by: cratarr_outside::app::outside::By) -> Vec<Candidate> {
    let today = today();
    let mut out = Vec::new();
    for (i, (seed, mbid)) in seeds.iter().enumerate() {
        progress("Finding artists related to yours", i as u64, Some(seeds.len() as u64));
        let found = match cratarr_records::app::related::kept_or_look(catalogue, userdata, seed, mbid, by.clone()).await {
            Ok(f) => f,
            Err(e) => {
                tracing::info!("discover: {seed}'s related artists: {e:#}");
                continue;
            }
        };
        let new: Vec<&cratarr_records::app::related::Related> = found.artists.iter().filter(|r| r.id.is_none()).take(RELATED_PER_SEED).collect();
        let most = new.iter().map(|r| r.score).fold(0.0, f64::max).max(f64::EPSILON);
        for r in new {
            let value = (r.score / most).clamp(0.0, 1.0);
            let base = Candidate {
                artist: r.name.clone(),
                artist_mbid: r.mbid.clone(),
                source: "related",
                why: format!("Like {seed}"),
                alike: vec![Alike { seed: seed.clone(), value: value as f32 }],
                score: 0.8 * value,
                ..Candidate::default()
            };
            if let (Some(page), Some(title)) = (&r.bandcamp, &r.album) {
                out.push(Candidate {
                    album: title.clone(),
                    cover: Some(format!("/api/cover/{}/{}", cratarr_outside::bandcamp_ids::SOURCE, cratarr_outside::bandcamp::track_id(page, 0))),
                    bandcamp: Some(page.clone()),
                    ..base
                });
            } else if let Some(m) = &r.mbid {
                let groups = related_discography(userdata, m, &today, by.clone()).await;
                let newest = groups.iter().filter(|g| g.kind.as_deref() == Some("Album")).max_by_key(|g| g.year).or(groups.first());
                if let Some(g) = newest {
                    out.push(Candidate {
                        album: g.title.clone(),
                        year: g.year,
                        release_group: Some(g.id.clone()),
                        cover: Some(format!("/api/covers/release-group/{}", g.id)),
                        kind: g.kind.clone(),
                        genres: g.genres.clone(),
                        released: g.date.clone(),
                        ..base
                    });
                }
            }
        }
    }
    out
}

/// The seeds of the artists like the account's (SCENARIOS-LF LF.5): its most played library artists by their MusicBrainz ids
/// (`OWN_SEEDS`, the most played first; one never played or without an id is none), then the ListenBrainz user's top artists
/// (`theirs`) not among them, each once by id.
pub fn similar_seeds(artists: &[OwnArtist], theirs: &[(String, String)]) -> Vec<(String, String)> {
    let mut played: Vec<&OwnArtist> = artists.iter().filter(|a| a.plays > 0 && a.mbid.as_deref().is_some_and(cratarr_store::userdata::is_mbid)).collect();
    played.sort_by_key(|p| std::cmp::Reverse(p.plays));
    let mut out: Vec<(String, String)> = Vec::new();
    let own = played.into_iter().take(OWN_SEEDS).filter_map(|a| Some((a.name.clone(), a.mbid.clone()?)));
    for (name, mbid) in own.chain(theirs.iter().cloned()) {
        let mbid = mbid.to_ascii_lowercase();
        if !out.iter().any(|(_, m)| *m == mbid) {
            out.push((name, mbid));
        }
    }
    out
}

/// A ListenBrainz user's top artists of the last six months as its statistics answer them (LF.5): each name and MusicBrainz id
/// (`artist_mbid`, else the first of `artist_mbids`); one without an id left out.
fn lb_top_artists_of(answer: &serde_json::Value) -> Vec<(String, String)> {
    let artists = answer["payload"]["artists"].as_array().map(Vec::as_slice).unwrap_or_default();
    artists
        .iter()
        .filter_map(|a| {
            let mbid = a["artist_mbid"].as_str().or_else(|| a["artist_mbids"].as_array()?.first()?.as_str()).filter(|m| !m.is_empty())?;
            Some((a["artist_name"].as_str().unwrap_or_default().to_string(), mbid.to_string()))
        })
        .collect()
}

/// A ListenBrainz user's top artists of the last six months (LF.5); none where it has no statistics yet (its 204).
async fn lb_top_artists(user: &str, by: cratarr_outside::app::outside::By) -> Result<Vec<(String, String)>> {
    let res = cratarr_outside::app::outside::ask(cratarr_outside::app::outside::Source::ListenBrainz, by, |c| c
        .get(format!("{LB_API}/stats/user/{user}/artists"))
        .query(&[("range", "half_yearly"), ("count", TOP_ARTISTS)]))
        .await
        .context("ListenBrainz did not answer")?
        .error_for_status()?;
    if res.status() == reqwest::StatusCode::NO_CONTENT {
        return Ok(Vec::new());
    }
    Ok(lb_top_artists_of(&res.json().await.context("ListenBrainz's top artists could not be read")?))
}

/// ListenBrainz's popularity questions for these release groups (LF.7), `LISTENERS_BATCH` a question.
fn listeners_batches(groups: &[String]) -> Vec<serde_json::Value> {
    groups.chunks(LISTENERS_BATCH).map(|b| serde_json::json!({ "release_group_mbids": b })).collect()
}

/// ListenBrainz's popularity answer (LF.7): how many listen to each release group; none it has no count for.
fn listeners_of(answer: &serde_json::Value) -> HashMap<String, u64> {
    let rows = answer.as_array().map(Vec::as_slice).unwrap_or_default();
    rows.iter()
        .filter_map(|r| Some((r["release_group_mbid"].as_str()?.to_string(), r["total_user_count"].as_u64().filter(|n| *n > 0)?)))
        .collect()
}

/// How many listen to each of these release groups, from ListenBrainz's popularity (LF.7).
async fn lb_listeners(groups: &[String], by: cratarr_outside::app::outside::By) -> Result<HashMap<String, u64>> {
    let mut out = HashMap::new();
    for batch in listeners_batches(groups) {
        let answer: serde_json::Value = cratarr_outside::app::outside::ask(cratarr_outside::app::outside::Source::ListenBrainz, by.clone(), |c| c
            .post(format!("{LB_API}/popularity/release-group"))
            .json(&batch))
            .await
            .context("ListenBrainz did not answer")?
            .error_for_status()?
            .json()
            .await
            .context("ListenBrainz's listeners could not be read")?;
        out.extend(listeners_of(&answer));
    }
    Ok(out)
}

// ---- ListenBrainz's fresh releases

/// ListenBrainz's fresh releases for `user` (0069 amended, 0.9): new albums and EPs (no singles, no compilations or
/// remixes) by artists they listen to, of the last `FRESH_DAYS` days.
pub(super) async fn from_fresh(user: &str, by: cratarr_outside::app::outside::By) -> Result<Vec<Candidate>> {
    let body: serde_json::Value = cratarr_outside::app::outside::ask(cratarr_outside::app::outside::Source::ListenBrainz, by, |c| c
        .get(format!("{LB_API}/user/{user}/fresh_releases"))
        .query(&[("days", FRESH_DAYS), ("past", "true"), ("future", "false")]))
        .await
        .context("ListenBrainz did not answer")?
        .error_for_status()?
        .json()
        .await
        .context("ListenBrainz's fresh releases could not be read")?;
    Ok(body["payload"]["releases"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| matches!(r["release_group_primary_type"].as_str(), Some("Album" | "EP")) && r["release_group_secondary_type"].as_str().is_none_or(str::is_empty))
        .filter_map(fresh_candidate)
        .collect())
}

/// One fresh release as a candidate: its credit line is the card's words alone; its artists are its `artist_mbids`, in order,
/// Various Artists none (SCENARIOS-CI CI.1), judged by `judge_credited`.
pub fn fresh_candidate(r: &serde_json::Value) -> Option<Candidate> {
    let rg = r["release_group_mbid"].as_str().filter(|g| !g.is_empty())?.to_string();
    let artist = r["artist_credit_name"].as_str()?.to_string();
    let credited = r["artist_mbids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m.as_str().map(|m| m.trim().to_ascii_lowercase()))
        .filter(|m| !m.is_empty() && m != VARIOUS_ARTISTS)
        .map(|mbid| Credited { mbid, ..Credited::default() })
        .collect();
    Some(Candidate {
        album: r["release_name"].as_str()?.to_string(),
        year: r["release_date"].as_str().and_then(|d| d.get(..4)?.parse().ok()),
        released: r["release_date"].as_str().filter(|d| !d.is_empty()).map(str::to_string),
        cover: Some(format!("/api/covers/release-group/{rg}")),
        kind: r["release_group_primary_type"].as_str().map(str::to_string),
        source: "fresh",
        why: format!("New from {artist}"),
        score: 0.8,
        release_group: Some(rg),
        artist,
        credited,
        ..Candidate::default()
    })
}

/// A candidate's credited artists judged by their MusicBrainz ids alone (SCENARIOS-CI CI.1): `had` answers the artist here holding
/// one, with albums in the library (`Catalogue::library_artist_of`), as their id and name. A fresh release's reason names those had
/// ("New from Memotone"), its credit line where none is.
pub fn judge_credited(c: &mut Candidate, had: &dyn Fn(&str) -> Option<(String, String)>) {
    for a in c.credited.iter_mut() {
        if let Some((id, name)) = had(&a.mbid) {
            (a.id, a.name) = (Some(id), Some(name));
        }
    }
    let names: Vec<&str> = c.credited.iter().filter(|a| a.id.is_some()).filter_map(|a| a.name.as_deref()).collect();
    if c.source == "fresh"
        && let Some((last, rest)) = names.split_last()
    {
        c.why = if rest.is_empty() { format!("New from {last}") } else { format!("New from {} and {last}", rest.join(", ")) };
    }
}

// ---- The library, the answers, and one list

/// What the library has: the release groups of every folder's albums (Music and Incoming), and its albums by name
/// (the import's matcher), and its artists (loosely, as Last.fm's are compared).
pub struct Have {
    pub release_groups: HashSet<String>,
    /// The library's albums alone, shared (`Matcher::library_albums`; 0.11.1: /api/discover's memory, 2026-10-30:
    /// each look, Around, an artist's missing albums and a search read every song of the library here).
    pub matcher: Arc<Matcher>,
    /// The artists the library has albums by: Last.fm's new artists are none of these.
    pub artists: HashSet<String>,
    /// Those and every artist a track credits (compilations, guests): "New to you" is for none of these (the owner,
    /// 2026-10-24: one on a compilation is not new).
    pub known: HashSet<String>,
}

impl Have {
    pub fn has(&self, c: &Candidate) -> bool {
        c.release_group.as_deref().is_some_and(|g| self.release_groups.contains(g)) || self.matcher.find_album(&c.album, Some(&c.artist)).is_some()
    }
}

/// The library as Discover compares with it.
pub fn have(library: &Arc<cratarr_index::serve::library::Library>, cat: &cratarr_store::catalogue::Catalogue, artists: impl IntoIterator<Item = String>) -> Result<Have> {
    let mut release_groups = HashSet::new();
    for i in cat.folders().ids() {
        for f in cat.album_facts(i)? {
            if let Some(g) = f.release_group.filter(|g| !g.is_empty()) {
                release_groups.insert(g);
            }
        }
    }
    {
        let artists: HashSet<String> = artists.into_iter().map(|a| loose(&a)).collect();
        Ok(Have { release_groups, matcher: Matcher::library_albums(library)?, known: artists.clone(), artists })
    }
}

/// An album's key: its release group, else its artist's and its name's.
/// The candidates with one key per album (0.19.4, the owner 2026-12-11, by question: Tricky's "Different When It's Silent" shown
/// twice, once by its release group, once by its names): a candidate with no release group takes the one rg-keyed candidate's that
/// shares its Bandcamp page, else the one whose artist and title it has; two releases of one name (two release groups) stay two.
fn joined(mut candidates: Vec<Candidate>) -> Vec<Candidate> {
    let page = |c: &Candidate| c.bandcamp.as_deref().and_then(cratarr_outside::bandcamp_ids::album_page);
    let mut by_page: HashMap<String, HashSet<String>> = HashMap::new();
    let mut by_name: HashMap<AlbumKey, HashSet<String>> = HashMap::new();
    for c in &candidates {
        let Some(g) = &c.release_group else { continue };
        if let Some(p) = page(c) {
            by_page.entry(p).or_default().insert(g.clone());
        }
        by_name.entry(AlbumKey::named(&c.artist, &c.album)).or_default().insert(g.clone());
    }
    let one = |groups: Option<&HashSet<String>>| groups.filter(|g| g.len() == 1).and_then(|g| g.iter().next().cloned());
    for c in candidates.iter_mut().filter(|c| c.release_group.is_none()) {
        c.release_group = one(page(c).and_then(|p| by_page.get(&p))).or_else(|| one(by_name.get(&AlbumKey::named(&c.artist, &c.album))));
    }
    candidates
}

fn key_of(c: &Candidate) -> AlbumKey {
    AlbumKey::of(c.release_group.as_deref(), &c.artist, &c.album)
}

/// What an account left out everywhere (decision 0083; NAMES.17), as Discover reads it: its entries, and the artists here those by
/// id are, with every artist of their names and the references each holds, so a suggestion (a Listed artist) is judged to an artist
/// here first (MATCH.5) and matched by its id.
pub struct Everywhere {
    pub out: HashSet<String>,
    pub here: Vec<cratarr_domain::identity::Here>,
    /// The release groups of the records tied to a label put out everywhere (LBL.7, T-DC3-23): a card of one is out; a card whose
    /// record no label is known for stays.
    pub groups: HashSet<String>,
}

/// What Discover leaves out for an account: the albums it answered and the artists it said no to (Discover's own,
/// `UserData::discover_answered`), and what it excluded everywhere (decision 0083). Blocking.
pub fn leaves_out(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &cratarr_store::userdata::UserData, account: &str) -> Result<(HashSet<String>, HashSet<String>, Everywhere)> {
    let (albums, no_artists) = userdata.discover_answered(&AccountId::from_raw(account) /* I2: records next */)?;
    let out = userdata.out_everywhere(account, catalogue)?;
    let ids: Vec<ArtistId> = out.iter().filter_map(|k| cratarr_domain::ids::served::artist_number(k)).map(ArtistId::from_raw).collect();
    let here = catalogue.here_with_namesakes(&ids)?;
    // A card is a release group: those of the records a label put out ties (LBL.7), by the references they hold.
    let mut groups = HashSet::new();
    if out.iter().any(|k| cratarr_rules::excluded_labels::by_id(k)) {
        for record in out.iter().filter(|k| k.starts_with(cratarr_rules::ids::ALBUM)) {
            for (r, _) in catalogue.references_of(record)? {
                if r.source == "musicbrainz" && r.kind == "release-group" {
                    groups.insert(r.value);
                }
            }
        }
    }
    Ok((albums, no_artists, Everywhere { out, here, groups }))
}

/// Whether a suggestion's artist is left out everywhere (decision 0083; NAMES.17): the artist here identity judges it to (by a
/// reference it carries, else one sure name: X8, never one of namesakes), by id; else an entry naming no artist here, by its name
/// (T-NAMES-8).
pub fn excluded_everywhere(s: &Suggestion, out: &Everywhere) -> bool {
    use cratarr_domain::identity::{Held, Listed, judge_artist};
    if out.out.is_empty() {
        return false;
    }
    if s.release_group.as_ref().is_some_and(|g| out.groups.contains(g)) {
        return true;
    }
    if cratarr_rules::excluded_artists::named_out(&s.artist, &out.out) {
        return true;
    }
    let listed = Listed { name: s.artist.clone(), refs: s.artist_mbid.iter().map(|m| Held::new("musicbrainz", m)).collect() };
    judge_artist(&listed, &out.here).artist().is_some_and(|a| out.out.contains(&cratarr_domain::ids::served::artist(a)))
}

/// The candidates as one list: the library's albums and the ones answered left out (and every album of an artist said
/// no to twice), the same album once with every reason, ranked by its sources' scores (a second source counting
/// extra). All of them: each page cuts its own (`in_rooms`).
#[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
pub fn one_list(candidates: Vec<Candidate>, have: &dyn Fn(&Candidate) -> bool, artists_had: &HashSet<String>, answered: &HashSet<String>, no_artists: &HashSet<String>) -> Vec<Suggestion> {
    let mut by: HashMap<AlbumKey, (Suggestion, HashSet<&'static str>)> = HashMap::new();
    let mut order = Vec::new();
    // The albums a candidate proved their artist had by (0.19.4): kept so, whatever another candidate says.
    let mut proven: HashSet<AlbumKey> = HashSet::new();
    for c in joined(candidates) {
        let k = key_of(&c);
        let artist_key = loose(&c.artist);
        if answered.contains(k.as_str()) || no_artists.contains(&artist_key) || have(&c) {
            continue;
        }
        let e = by.entry(k.clone()).or_insert_with(|| {
            order.push(k.clone());
            let mut links = Vec::new();
            if let Some(g) = &c.release_group {
                links.push(Link { name: "MusicBrainz".into(), url: format!("https://musicbrainz.org/release-group/{g}") });
                links.push(Link { name: "ListenBrainz".into(), url: format!("https://listenbrainz.org/album/{g}") });
            }
            (
                Suggestion {
                    request: None,
                    key: k.clone(),
                    album: c.album.clone(),
                    artist: c.artist.clone(),
                    artist_key: artist_key.clone(),
                    year: c.year,
                    release_group: c.release_group.clone(),
                    cover: c.cover.clone(),
                    links,
                    // CI.1: an artist credited by id is had by that id alone, never by the credit line.
                    new_artist: !proves_had(&c) && if c.credited.is_empty() { !artists_had.contains(&artist_key) } else { c.credited.iter().all(|a| a.id.is_none()) },
                    why: Vec::new(),
                    sources: Vec::new(),
                    bandcamp: c.bandcamp.clone(),
                    artist_mbid: c.artist_mbid.clone(),
                    credited: c.credited.clone(),
                    artist_photo: false,
                    artist_albums: None,
                    artist_bandcamp: None,
                    artist_on_bandcamp: false,
                    kind: c.kind.clone(),
                    genres: c.genres.clone(),
                    length_secs: None,
                    track_count: None,
                    owed: false,
                    listeners: None,
                    alike: Vec::new(),
                    released: c.released.clone(),
                    fits: Fits::default(),
                    artist_plays: None,
                    mode: None,
                    score: 0.0,
                },
                HashSet::new(),
            )
        });
        let (s, sources) = e;
        if !s.why.contains(&c.why) {
            s.why.push(c.why.clone());
        }
        let named = match c.source {
            "lastfm" => "Last.fm",
            "discography" => "MusicBrainz",
            _ => "ListenBrainz",
        };
        if !s.sources.iter().any(|x| x == named) {
            s.sources.push(named.to_string());
        }
        if let Some(u) = &c.lastfm_url
            && !s.links.iter().any(|l| l.name == "Last.fm")
        {
            s.links.push(Link { name: "Last.fm".into(), url: u.clone() });
        }
        if s.cover.is_none() {
            s.cover = c.cover.clone();
        }
        if s.kind.is_none() {
            s.kind = c.kind.clone();
        }
        if s.genres.is_empty() {
            s.genres = c.genres.clone();
        }
        if s.bandcamp.is_none() {
            s.bandcamp = c.bandcamp.clone();
        }
        if s.artist_mbid.is_none() {
            s.artist_mbid = c.artist_mbid.clone();
        }
        credit_merged(s, &c, &k, &mut proven);
        if s.released.is_none() {
            s.released = c.released.clone();
        }
        s.fits.raise(mode_of_source(c.source), c.score);
        // Each seed once, at its strongest; the most alike first.
        for a in &c.alike {
            match s.alike.iter_mut().find(|x| x.seed == a.seed) {
                Some(x) => x.value = x.value.max(a.value),
                None => s.alike.push(a.clone()),
            }
        }
        s.alike.sort_by(|a, b| b.value.total_cmp(&a.value).then_with(|| a.seed.cmp(&b.seed)));
        // A second source counts extra; more of one source's recordings on the album, a little.
        s.score += if sources.insert(c.source) { c.score + if sources.len() > 1 { 1.0 } else { 0.0 } } else { c.score * 0.25 };
    }
    let mut out: Vec<Suggestion> = order.into_iter().filter_map(|k| by.remove(&k).map(|e| e.0)).collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.artist.cmp(&b.artist)));
    out
}

/// Whether a candidate proves its artist had (0.19.4, the owner 2026-12-11): a gap in their albums ("Missing from X's albums",
/// the discography's), or an artist it credits held here by id (CI.1). Never a name.
fn proves_had(c: &Candidate) -> bool {
    c.source == "discography" || c.credited.iter().any(|a| a.id.is_some())
}

/// `c`'s credit merged into the album's suggestion `s` (key `k`): its credited artists where it had none, judged by their ids
/// (CI.1); had for good once any candidate proved it (`proven`, 0.19.4).
fn credit_merged(s: &mut Suggestion, c: &Candidate, k: &AlbumKey, proven: &mut HashSet<AlbumKey>) {
    if s.credited.is_empty() && !c.credited.is_empty() {
        s.credited = c.credited.clone();
        s.new_artist = c.credited.iter().all(|a| a.id.is_none());
    }
    if proves_had(c) {
        proven.insert(k.clone());
    }
    if proven.contains(k) {
        s.new_artist = false;
    }
}

/// How well an artist's record fits by how much the account plays them: from 0.4 to 0.9 by how much (the most played
/// `most`); never played, below every played artist's.
fn played_fit(plays: u32, most: f64) -> f64 {
    if plays > 0 { 0.4 + 0.5 * f64::from(plays) / most.max(1.0) } else { 0.2 }
}

/// Each suggestion by an artist the library has: the account's plays of them (Gaps' order), and a new record of theirs
/// fits Fresh as much as they are played, as a gap in their albums would (`plays` by the artist's key).
fn weigh(albums: &mut [Suggestion], plays: &HashMap<String, u32>) {
    let most = f64::from(plays.values().copied().max().unwrap_or(0));
    for s in albums {
        let Some(&p) = plays.get(&s.artist_key) else { continue };
        s.artist_plays = Some(p);
        if s.fits.fresh.is_some() {
            s.fits.fresh = Some(played_fit(p, most));
        }
    }
}

/// How many days back a record counts as fresh (the owner, 2026-10-29: "the last 3 months").
const FRESH_MODE_DAYS: i64 = 90;
/// Whether a record came out on or after `since` ("YYYY-MM-DD"): a date of only a year never does, a month's when it is
/// the month after `since`'s or later.
fn out_since(released: Option<&str>, since: &str) -> bool {
    released.is_some_and(|r| r.len() >= 7 && r >= since)
}

/// What a suggestion kept before its reasons' fits were (0.9.16 and older) is taken to fit: by its sources and reasons.
fn fits_of_old(s: &Suggestion) -> Fits {
    let mut f = Fits::default();
    for w in &s.why {
        let m = if w.starts_with("New from ") {
            Mode::Fresh
        } else if w.starts_with("Missing from ") {
            Mode::Gaps
        } else if w.starts_with("Like ") {
            Mode::Artists
        } else {
            Mode::Alike
        };
        f.raise(m, 0.5);
    }
    if f.is_empty() {
        f.raise(if s.new_artist { Mode::Artists } else { Mode::Alike }, 0.5);
    }
    f
}

/// The page a suggestion is on and its fit there, as of `since` (the first day still fresh): every reason it has is weighed by its
/// fit, and one out since then also fits Fresh as well as it fits at all (anyone's new records that fit, the owner). The best fit
/// wins; even, the narrower reason: Fresh, then Gaps, then Artists, then Alike. Pure.
fn page_of(s: &Suggestion, since: &str) -> (Mode, f64) {
    let mut f = if s.fits.is_empty() { fits_of_old(s) } else { s.fits };
    // New artists holds only artists the account has not (0.19.4): a had artist's "Like" fit counts for Alike.
    if !s.new_artist
        && let Some(a) = f.artists.take()
    {
        f.raise(Mode::Alike, a);
    }
    if out_since(s.released.as_deref(), since) {
        let best = [f.fresh, f.alike, f.gaps, f.artists].into_iter().flatten().fold(0.0, f64::max);
        f.raise(Mode::Fresh, best);
    } else {
        f.fresh = None;
    }
    let order = [Mode::Fresh, Mode::Gaps, Mode::Artists, Mode::Alike];
    let fits = order.into_iter().filter_map(|m| (*f.slot(m)).map(|x| (m, x)));
    fits.reduce(|best, next| if best.1 >= next.1 { best } else { next }).unwrap_or((Mode::Alike, 0.0))
}

/// The suggestions each page has room for (LOOK-3, `discover_rooms::kept`), as of `since`: judged by the page each is on, as the
/// page is read (`modes`), before anything is cut. Pure.
fn in_rooms(albums: Vec<Suggestion>, since: &str) -> Vec<Suggestion> {
    let cards: Vec<Card> = albums
        .iter()
        .map(|s| {
            let (mode, fit) = page_of(s, since);
            Card { mode, artist: &s.artist_key, own: !s.new_artist, fit }
        })
        .collect();
    let kept = cratarr_domain::discover_rooms::kept(&cards);
    albums.into_iter().zip(kept).filter_map(|(s, kept)| kept.then_some(s)).collect()
}

/// Each suggestion's mode and score (its mode's fit), and the Artists mode's artists, as of `since` (`page_of`).
pub fn modes(found: &mut Found, since: &str) {
    for s in &mut found.albums {
        let (mode, fit) = page_of(s, since);
        s.mode = Some(mode);
        s.score = fit;
    }
    let mut by: HashMap<String, NewArtist> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for s in found.albums.iter().filter(|s| s.mode == Some(Mode::Artists)) {
        let a = by.entry(s.artist_key.clone()).or_insert_with(|| {
            order.push(s.artist_key.clone());
            NewArtist { name: s.artist.clone(), artist_key: s.artist_key.clone(), photo: None, why: Vec::new(), score: 0.0, records: Vec::new() }
        });
        if a.photo.is_none() && s.artist_photo {
            let mut u = reqwest::Url::parse("http://cratarr/api/discover/artist/photo").expect("a fixed URL");
            u.query_pairs_mut().append_pair("name", &s.artist);
            a.photo = Some(format!("{}?{}", u.path(), u.query().unwrap_or_default()));
        }
        for w in &s.why {
            if !a.why.contains(w) {
                a.why.push(w.clone());
            }
        }
        a.score = a.score.max(s.score);
        a.records.push(s.key.clone());
    }
    let score: HashMap<&str, f64> = found.albums.iter().map(|s| (s.key.as_str(), s.score)).collect();
    let mut artists: Vec<NewArtist> = order.into_iter().filter_map(|k| by.remove(&k)).collect();
    for a in &mut artists {
        a.records.sort_by(|x, y| score.get(y.as_str()).copied().unwrap_or(0.0).total_cmp(&score.get(x.as_str()).copied().unwrap_or(0.0)));
        a.records.truncate(cratarr_domain::discover_rooms::ARTIST_RECORDS);
    }
    artists.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.name.cmp(&b.name)));
    found.artists = artists;
}

/// The first day still fresh today (`FRESH_MODE_DAYS` back, UTC).
fn fresh_since() -> String {
    let (y, m, d) = cratarr_domain::timestamp::civil(cratarr_core::app::moment::now_secs().div_euclid(86_400) - FRESH_MODE_DAYS);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Where an album can be heard elsewhere beyond the services that named it (the owner, 2026-10-24: "Bandcamp and
/// YouTube links next to the Last.fm links"): its own Bandcamp and YouTube pages where MusicBrainz keeps them (`urls`:
/// the album's releases' and its own, and the Bandcamp page found for it), else a search for it on YouTube, named so;
/// none on Bandcamp where no page was found (the owner, 2026-10-24, decision 0071).
pub fn listen_links(urls: &[String], artist: &str, album: &str) -> Vec<Link> {
    let find = |hosts: &[&str]| urls.iter().find(|u| reqwest::Url::parse(u).ok().and_then(|x| x.host_str().map(str::to_string)).is_some_and(|h| hosts.iter().any(|w| h == *w || h.ends_with(&format!(".{w}"))))).cloned();
    let words = format!("{artist} {album}");
    let search = |base: &str, key: &str, extra: &[(&str, &str)]| {
        let mut u = reqwest::Url::parse(base).expect("a fixed address");
        u.query_pairs_mut().append_pair(key, &words).extend_pairs(extra);
        u.to_string()
    };
    let mut links: Vec<Link> = find(&["bandcamp.com"]).map(|url| Link { name: "Bandcamp".into(), url }).into_iter().collect();
    links.push(match find(&["youtube.com", "youtu.be", "music.youtube.com"]) {
        Some(url) => Link { name: "YouTube".into(), url },
        None => Link { name: "Search YouTube".into(), url: search("https://www.youtube.com/results", "search_query", &[]) },
    });
    links
}

/// Whether a card's link is one of `listen_links`'.
pub(super) fn is_listen_link(l: &Link) -> bool {
    matches!(l.name.as_str(), "Bandcamp" | "YouTube" | "Search YouTube")
}

/// What MusicBrainz keeps of a release group's releases (`mb_urls`).
#[derive(Debug, Clone, Default)]
pub(super) struct MbAlbum {
    /// Their pages ("url" relations).
    pub(super) urls: Vec<String>,
    /// The Bandcamp album page among them that is the group's record's (BC-7).
    pub(super) bandcamp: Option<String>,
    /// How many tracks one of them has (an official one first), and how long it is when every track's length is known.
    pub(super) tracks: Option<u32>,
    pub(super) length_secs: Option<u32>,
}

/// The pages MusicBrainz keeps for a release group and its releases (their "url" relations), and one release's tracks and
/// length, in the one call.
pub(super) async fn mb_urls(release_group: &str, by: cratarr_outside::app::outside::By) -> Result<MbAlbum> {
    #[derive(Deserialize)]
    struct Track {
        length: Option<u64>,
    }
    #[derive(Deserialize)]
    struct Medium {
        #[serde(rename = "track-count", default)]
        count: u32,
        #[serde(default)]
        tracks: Vec<Track>,
    }
    #[derive(Deserialize)]
    struct Release {
        #[serde(default)]
        relations: Vec<MbRelation>,
        status: Option<String>,
        #[serde(default)]
        media: Vec<Medium>,
    }
    #[derive(Deserialize)]
    struct Browse {
        #[serde(default)]
        releases: Vec<Release>,
    }
    let url = format!("{}/release?release-group={release_group}&inc=url-rels+media+recordings&fmt=json&limit=10", mb_ws(&by));
    let b: Browse = cratarr_outside::app::musicbrainz::get(url, by).await?.error_for_status()?.json().await?;
    let with_tracks = |r: &&Release| r.media.iter().any(|m| m.count > 0);
    let one = b.releases.iter().filter(with_tracks).find(|r| r.status.as_deref() == Some("Official")).or_else(|| b.releases.iter().find(with_tracks));
    let tracks = one.map(|r| r.media.iter().map(|m| m.count).sum::<u32>());
    let length_secs = one.and_then(|r| {
        let all: Vec<&Track> = r.media.iter().flat_map(|m| &m.tracks).collect();
        let ms: Option<u64> = all.iter().map(|t| t.length).sum();
        ms.filter(|_| !all.is_empty()).map(|ms| (ms / 1000) as u32)
    });
    let mut urls: Vec<String> = b.releases.into_iter().flat_map(|r| r.relations).filter_map(|r| r.url.map(|u| u.resource)).collect();
    // The group's one Bandcamp page, else none (BC-7): an edition's page is neither played nor linked as the group's.
    let pages: Vec<String> = urls.iter().filter_map(|u| cratarr_outside::bandcamp_ids::album_page(u)).collect();
    let bandcamp = cratarr_domain::editions::edition_page(None, &pages);
    urls.retain(|u| cratarr_outside::bandcamp_ids::album_page(u).is_none_or(|p| Some(&p) == bandcamp.as_ref()));
    Ok(MbAlbum { urls, bandcamp, tracks, length_secs })
}

/// An artist's own page on Bandcamp among the addresses MusicBrainz keeps for them (not Bandcamp's own site).
fn own_bandcamp(urls: &[String]) -> Option<String> {
    urls.iter()
        .filter_map(|u| cratarr_outside::bandcamp_ids::page(u))
        .find(|p| reqwest::Url::parse(p).ok().and_then(|u| u.host_str().map(|h| h != "bandcamp.com")).unwrap_or(false))
}

/// An artist's own Bandcamp page and their releases there, as the page lists them (New to you's Listen, the owner 2026-10-27):
/// the page given (Discover's `artist_bandcamp`), else MusicBrainz's link for them; never Bandcamp's search box, never by the name
/// (SCENARIOS-DC3 ENT.15); none linked, none.
pub async fn bandcamp_artist(_name: &str, mbid: Option<&str>, given: Option<&str>, by: cratarr_outside::app::outside::By) -> Result<(Option<String>, Vec<cratarr_outside::bandcamp::AccountAlbum>)> {
    let mut page = given.and_then(|g| own_bandcamp(&[g.to_string()]));
    if page.is_none()
        && let Some(id) = mbid.filter(|m| !m.is_empty())
    {
        page = own_bandcamp(&mb_artist_urls(id, by.clone()).await.unwrap_or_default());
    }
    let Some(page) = page else { return Ok((None, Vec::new())) };
    let releases = cratarr_outside::bandcamp::Bandcamp::get().account_albums(&page, by).await.unwrap_or_default();
    Ok((Some(page), releases))
}

/// How many full-length studio albums an artist (their MusicBrainz id) has released (0.9.3; the owner: "how many
/// full-length studio albums. That's the golden standard."): their release groups of the primary type Album with no
/// secondary type (no compilation, live album, remix, soundtrack…), out by today, as the discographies count them.
async fn studio_albums(artist: &str, by: cratarr_outside::app::outside::By) -> Result<u32> {
    Ok(mb_discography(artist, &today(), by).await?.iter().filter(|g| g.kind.as_deref() == Some("Album")).count() as u32)
}

/// How many studio albums an artist new to the library has released, by name (a Discover artist's page, 0.9.3):
/// MusicBrainz's sure match, counted, and kept a day. None where MusicBrainz is not sure who they are.
/// How long a new artist's count is kept before a tap reads it again: a day, as before.
const ALBUMS_KEPT: i64 = 86_400;

/// The counts kept (`begin_albums`' job's), by the artist's key (`albums_key`): when read, and the count (none: MusicBrainz not sure
/// who they are).
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
fn albums_kept() -> std::sync::MutexGuard<'static, HashMap<String, (i64, Option<u32>)>> {
    static KEPT: std::sync::OnceLock<std::sync::Mutex<HashMap<String, (i64, Option<u32>)>>> = std::sync::OnceLock::new();
    KEPT.get_or_init(Default::default).lock().unwrap_or_else(|p| p.into_inner())
}

/// A new artist's key for their count: their MusicBrainz id, else their name; none without either.
fn albums_key(mbid: &str, name: &str) -> Option<String> {
    let id = cratarr_records::app::beyond::mbid(mbid);
    if cratarr_store::userdata::is_mbid(&id) {
        return Some(id);
    }
    let name = loose(name.trim());
    (!name.is_empty()).then(|| format!("name:{name}"))
}

/// A new artist's count as kept at `now` (within a day): `Some(count)`, the count none where MusicBrainz was not sure who they are;
/// none where none is kept (SCENARIOS-LOOKUPS LK.D5: the GET reads this, asking nothing).
pub fn kept_albums(mbid: &str, name: &str, now: i64) -> Option<Option<u32>> {
    let key = albums_key(mbid, name)?;
    albums_kept().get(&key).filter(|(at, _)| now - at < ALBUMS_KEPT).map(|(_, n)| *n)
}

/// A tap on a new artist's albums (`POST /api/discover/artist/albums`, LK.D5): the count kept, at once; else its read begun as one
/// Cratarr-owned job an artist (`ALBUMS_KIND`, keyed by its MusicBrainz id: two accounts tapping one artist follow one job), which
/// reads their release groups by that id, else by the name where no artist here holds it (never a search by a name an artist here
/// holds), and keeps the count a day. The count kept (none yet), and the job's task while it runs, followed by `account`.
pub async fn begin_albums(catalogue: Arc<cratarr_store::catalogue::Catalogue>, outside: Arc<cratarr_outside::app::outside::Outside>, mbid: &str, name: &str, account: Option<&str>) -> (Option<u32>, Option<cratarr_runner::Task>) {
    let Some(key) = albums_key(mbid, name) else { return (None, None) };
    if let Some(n) = kept_albums(mbid, name, cratarr_core::app::moment::now_secs()) {
        return (n, None);
    }
    if let Ok(handle) = cratarr_runner::runner().begin_keyed(ALBUMS_KIND, &key, None) {
        let (k, id, name) = (key.clone(), cratarr_records::app::beyond::mbid(mbid), name.to_string());
        let _ = cratarr_runner::jobs::run(Arc::new(handle), move |running| async move {
            // Its questions are its job's (OS2), asked as they were before the gate: for someone, so the pause never stops one midway.
            let by = cratarr_outside::app::outside::By::job(&outside, running.job());
            let artist = if cratarr_store::userdata::is_mbid(&id) {
                Some(id)
            } else {
                // By the name only where no artist here holds it (X8).
                let (cat, n) = (catalogue.clone(), name.clone());
                if cratarr_core::run::spawn_blocking(move || cat.artist_of(&n)).await??.is_some() { None } else { mb_artist_by_name(&name, by.clone()).await? }
            };
            let n = match artist {
                Some(mbid) => Some(studio_albums(&mbid, by).await?),
                None => None,
            };
            albums_kept().insert(k, (cratarr_core::app::moment::now_secs(), n));
            anyhow::Ok(serde_json::json!({ "albums": n }))
        });
    }
    (None, cratarr_runner::runner().follow(ALBUMS_KIND, &key, account.unwrap_or_default()).filter(|t| t.finished.is_none()))
}

/// The release group MusicBrainz is sure an album is (its search's score 95 or more, the name the same as the matcher
/// reads names): its id and year.
async fn mb_release_group(artist: &str, album: &str, by: cratarr_outside::app::outside::By) -> Result<Option<(String, Option<i32>)>> {
    #[derive(Deserialize)]
    struct Group {
        id: String,
        #[serde(default)]
        score: u32,
        #[serde(default)]
        title: String,
        #[serde(rename = "first-release-date", default)]
        first: String,
    }
    #[derive(Deserialize)]
    struct Search {
        #[serde(rename = "release-groups", default)]
        groups: Vec<Group>,
    }
    let mut url = reqwest::Url::parse("https://musicbrainz.org/ws/2/release-group")?;
    url.query_pairs_mut()
        .append_pair("query", &format!("releasegroup:{} AND artist:{}", quoted(album), quoted(artist)))
        .append_pair("fmt", "json")
        .append_pair("limit", "3");
    let s: Search = cratarr_outside::app::musicbrainz::get(url, by).await?.error_for_status()?.json().await?;
    Ok(s.groups.into_iter().find(|g| g.score >= 95 && loose(&g.title) == loose(album)).map(|g| (g.id, g.first.get(..4).and_then(|y| y.parse().ok()))))
}

/// TheAudioDB asked for a look's new artists a little over a second apart: outside its builder's, it has no turn of its own.
const AUDIODB_PAUSE: Duration = Duration::from_millis(1100);

/// Looks up the account's suggestions now (blocking parts apart) and keeps them: for whoever waits for it, or by itself at `night`
/// (LOOK-5), as the background's: then a source that does not answer ends it, the last look left as it is.
#[expect(clippy::too_many_lines, clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
pub async fn look(
    library: &Arc<cratarr_index::serve::library::Library>, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, data_dir: &Option<std::path::PathBuf>,
    records: &Arc<cratarr_discography::app::discography_db::DiscographyDb>,
    cat: Arc<cratarr_store::catalogue::Catalogue>,
    account: &str,
    who: &Who,
    store: Option<Arc<cratarr_records::app::artists::ArtistInfo>>,
    progress: &Progress,
    job: cratarr_core::run::job::Job,
    night: Option<super::night::Night<'_>>,
) -> Result<Found> {
    // Its questions are its job's, for the person whose Discover it is (OS2); by night, for nobody who waits.
    let by = if night.is_some() { cratarr_outside::app::outside::By::background(records.outside(), &job) } else { cratarr_outside::app::outside::By::job(records.outside(), &job) };
    let nights = night.as_ref().map_or(0, |n| n.nights);
    // Its play history off (0.9.5, the owner): what Discover can find without its listening, nothing personalised: no
    // ListenBrainz or Last.fm picks from the account's listening (the server's Last.fm key still asks for nothing).
    let (ud, a) = (userdata.clone(), account.to_string());
    let general;
    let who = if cratarr_core::run::spawn_blocking(move || ud.tracking(&AccountId::from_raw(a.clone()) /* I2: records next */)).await? {
        who
    } else {
        general = Who { listenbrainz: None, lastfm: None, server_lastfm: who.server_lastfm.clone() };
        &general
    };
    progress("Reading your library", 0, None);
    let (have, artists) = own(library, userdata, cat.clone(), account).await?;
    let mut candidates = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut dated: Vec<DatedNote> = Vec::new();
    // The library's artists' discographies first: they need no service (0069 amended, 0.9).
    let lists = if night.is_some() { 0 } else { DISCOGRAPHIES_PER_LOOK };
    match from_discographies(userdata, &artists, lists, progress, by.clone()).await {
        Ok(c) => candidates.extend(c),
        Err(e) => {
            tracing::warn!(target: "discover", "the artists' albums could not be read: {e:#}");
            notes.push("Your artists' albums could not be read.".into());
        }
    }
    if let Some(user) = &who.listenbrainz {
        let picked = super::picks::picked(userdata, &AccountId::from_raw(account), user, cratarr_core::app::moment::now_secs(), progress, &by).await;
        candidates.extend(picked.candidates);
        notes.extend(picked.notes);
        dated.extend(picked.dated);
    }
    // Last.fm with the account's own, else the server's key: the artists like the account's most played.
    let fm_auth = who.lastfm.as_ref().map(|l| l.1.clone()).or_else(|| who.server_lastfm.clone());
    if let Some(auth) = &fm_auth {
        let own: Vec<String> = artists.iter().filter(|a| a.plays > 0).map(|a| a.name.clone()).collect();
        if who.lastfm.is_some() || !own.is_empty() {
            match from_lastfm(who.lastfm.as_ref().map(|l| l.0.as_str()), auth, &own, &have.artists, progress, by.clone()).await {
                Ok(c) => candidates.extend(c),
                Err(e) if night.is_some() && passing(&e) => return Err(e.context("Last.fm")),
                Err(e) => notes.extend(lastfm_note(&e)),
            }
        }
    }
    // SCENARIOS-LF LF.5: the artists like the account's from ListenBrainz's similar artists, by id (`app::related`, kept a month,
    // as Around's), whatever Last.fm answers; Last.fm's beside them where its key reads (LF.6), one card where both find one.
    let theirs = match &who.listenbrainz {
        Some(user) => lb_top_artists(user, by.clone()).await.unwrap_or_else(|e| {
            tracing::info!("discover: ListenBrainz's top artists: {e:#}");
            Vec::new()
        }),
        None => Vec::new(),
    };
    candidates.extend(from_related(catalogue, userdata, &similar_seeds(&artists, &theirs), progress, by.clone()).await);
    // The masonry's artists are Around's own (0.9.7, `app::around`): the look waits on none of their seeds.
    // Albums named without their MusicBrainz id (Last.fm's mostly): looked up there.
    let unknown = candidates.iter().filter(|c| c.release_group.is_none()).count() as u64;
    let mut unheard = 0;
    for (n, c) in (0..).zip(candidates.iter_mut().filter(|c| c.release_group.is_none())) {
        if cratarr_domain::lookups::answers_nothing(unheard) {
            break;
        }
        progress("Finding albums on MusicBrainz", n, Some(unknown));
        let found = mb_release_group(&c.artist, &c.album, by.clone()).await;
        unheard = if found.is_err() { unheard + 1 } else { 0 };
        if let Ok(Some((g, year))) = found {
            if c.cover.is_none() {
                c.cover = Some(format!("/api/covers/release-group/{g}"));
            }
            c.year = c.year.or(year);
            c.release_group = Some(g);
        }
    }
    // CI.1: each credited artist judged by their MusicBrainz id, once a look, never by the credit line.
    let ids: Vec<String> = candidates.iter().flat_map(|c| c.credited.iter().map(|a| a.mbid.clone())).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let had: HashMap<String, (String, String)> = cratarr_core::run::spawn_blocking(move || -> Result<HashMap<String, (String, String)>> {
        let mut out = HashMap::new();
        for m in ids {
            if let Some(artist) = cat.library_artist_of(Some(&m), "")?
                && let Some(named) = cat.artist_named(ArtistId::from_raw(artist))?
            {
                out.insert(m, (cratarr_domain::ids::served::artist(artist), named.name));
            }
        }
        Ok(out)
    })
    .await??;
    for c in candidates.iter_mut() {
        judge_credited(c, &|m| had.get(m).cloned());
    }
    progress("Leaving out what you have", 0, None);
    let (catalogue2, userdata2, a) = (catalogue.clone(), userdata.clone(), account.to_string());
    let (answered, no_artists, everywhere) = cratarr_core::run::spawn_blocking(move || leaves_out(&catalogue2, &userdata2, &a)).await??;
    let mut albums = one_list(candidates, &|c: &Candidate| have.has(c), &have.known, &answered, &no_artists);
    albums.retain(|s| !excluded_everywhere(s, &everywhere));
    weigh(&mut albums, &artists.iter().map(|a| (loose(&a.name), a.plays)).collect());
    let mut albums = in_rooms(albums, &fresh_since());
    // What each is and its genres, from ListenBrainz in a few calls, so the cards show them from the first.
    progress("Reading what each album is", 0, None);
    let groups: Vec<String> = albums.iter().filter(|s| s.kind.is_none() || s.genres.is_empty()).filter_map(|s| s.release_group.clone()).collect();
    match lb_group_facts(&groups, by.clone()).await {
        Ok(facts) => {
            for s in albums.iter_mut() {
                if let Some((kind, genres)) = s.release_group.as_ref().and_then(|g| facts.get(g)) {
                    if s.kind.is_none() {
                        s.kind = kind.clone();
                    }
                    if s.genres.is_empty() {
                        s.genres = genres.clone();
                    }
                }
            }
        }
        Err(e) => tracing::info!("discover: ListenBrainz's facts of the albums could not be read: {e:#}"),
    }
    // Discogs' genres and styles where ListenBrainz gave fewer than a card shows (0.9.8), kept a while per release group.
    for s in albums.iter_mut().filter(|s| s.genres.len() < GENRES) {
        let Some(group) = s.release_group.clone() else { continue };
        match cratarr_records::app::discogs_facts::release_group(userdata, &group, by.clone()).await {
            Ok(Some(f)) => {
                for g in f.genres.into_iter().chain(f.styles) {
                    if s.genres.len() < GENRES && !s.genres.iter().any(|x| x.eq_ignore_ascii_case(&g)) {
                        s.genres.push(g);
                    }
                }
            }
            Ok(None) => {}
            Err(e) => tracing::debug!("discover: Discogs on {group}: {e:#}"),
        }
    }
    // LF.7: how many listen to each, from ListenBrainz's popularity by release group, in a few questions a look.
    let listened: Vec<String> = albums.iter().filter_map(|s| s.release_group.clone()).collect();
    match lb_listeners(&listened, by.clone()).await {
        Ok(listeners) => {
            for s in albums.iter_mut() {
                s.listeners = s.release_group.as_ref().and_then(|g| listeners.get(g)).copied();
            }
        }
        Err(e) => tracing::info!("discover: ListenBrainz's listeners could not be read: {e:#}"),
    }
    // LOOK-1: what the look before learnt of each record, there from the start and until MusicBrainz answers for it again (the
    // pick of the day, which plays, stays while a look runs).
    let (ud, a) = (userdata.clone(), AccountId::from_raw(account));
    let before = cratarr_core::run::spawn_blocking(move || super::owed::learnt(&ud, &a)).await?.unwrap_or_else(|e| {
        tracing::warn!(target: "discover", "the look before could not be read: {e:#}");
        HashMap::new()
    });
    for s in albums.iter_mut() {
        super::owed::carried(s, before.get(&s.key));
    }
    // Shown the moment they are known (the owner, 2026-10-24, 0.9): kept now, so the page lists them while the rest is
    // looked up behind them, and kept again as it fills in (the page reads them again as this step moves on).
    anyhow::ensure!(night.is_none() || !super::night::held(&by), "MusicBrainz does not answer now, or background reading is paused");
    let at = cratarr_core::app::moment::now_secs();
    keep_found(userdata, account, &Found { at, albums: albums.clone(), notes: notes.clone(), dated: dated.clone(), nights, ..Found::default() }, night.as_ref().map(|n| n.over)).await?;
    // From here on it is kept over itself.
    let over = night.as_ref().map(|_| at);
    // Where to hear each: its Bandcamp and YouTube pages as MusicBrainz knows them, else a search there in the person's own
    // browser; its album page on Bandcamp, to play it from (BC-5), through MusicBrainz's link alone (BC-2). One not answered
    // stays owed, for the job that asks again (`owed`).
    let total = albums.len() as u64;
    let mut unanswered = super::owed::Unanswered::default();
    for i in 0..albums.len() {
        if i > 0 && i % KEEP_EVERY == 0 {
            keep_found(userdata, account, &Found { at, albums: albums.clone(), notes: notes.clone(), dated: dated.clone(), nights, ..Found::default() }, over).await?;
        }
        let s = &mut albums[i];
        progress(LISTEN_STEP, i as u64, Some(total));
        let Some(group) = s.release_group.clone() else { continue };
        if night.as_ref().is_some_and(|night| night.over(&by)) {
            break;
        }
        let answer = match &night {
            Some(night) => night.asked(&group, &by).await,
            None => super::owed::asked(&group, &by).await,
        };
        match answer {
            Ok(mb) => {
                super::owed::answered(s, mb);
                unanswered.answered();
            }
            Err(e) => unanswered.heard(&e),
        }
        // The rest are left owed, to the job that asks again (LOOK-1), as where a night is over.
        if unanswered.nothing() {
            break;
        }
    }
    unanswered.say(&albums);
    // The new artists' pictures and descriptions, with the sync (the owner, 2026-10-25: "It should be in the sync",
    // "as well as description if we can get it"): the first few new artists, as the artist store reads the library's,
    // kept there; a suggestion says whether its artist has a picture, the page only features one that has.
    if let Some(store) = store {
        let mut new: Vec<String> = Vec::new();
        for s in albums.iter().filter(|s| s.new_artist) {
            if !new.contains(&s.artist) && new.len() < NEW_ARTIST_PICTURES {
                new.push(s.artist.clone());
            }
        }
        let total = new.len() as u64;
        for (i, name) in new.iter().enumerate() {
            progress("Finding new artists' pictures", i as u64, Some(total));
            // TheAudioDB's, not MusicBrainz's (which keeps its own turn); asked at a gentle pace all the same.
            if i > 0 {
                tokio::time::sleep(AUDIODB_PAUSE).await;
            }
            let photo = cratarr_records::app::artists::get_or_read_named(&store, library, catalogue, records, name, job, by.clone()).await.is_some_and(|info| !info.picture.stand_in);
            // How many albums they have released: their MusicBrainz id by name (a sure match only), their albums; and
            // their own Bandcamp page, as MusicBrainz keeps it.
            // What MusicBrainz does not answer stays as an earlier look learnt it (LOOK-1).
            let (mut released, mut own) = (None, None);
            if !unanswered.nothing()
                && let Ok(Some(mbid)) = mb_artist_by_name(name, by.clone()).await
            {
                released = studio_albums(&mbid, by.clone()).await.ok();
                own = mb_artist_urls(&mbid, by.clone()).await.ok().map(|urls| own_bandcamp(&urls));
            }
            for s in albums.iter_mut().filter(|s| &s.artist == name) {
                s.artist_photo = photo;
                s.artist_albums = released.or(s.artist_albums);
                if let Some(page) = &own {
                    s.artist_bandcamp = page.clone();
                }
            }
        }
    }
    // LOOK-4: a card MusicBrainz links no page of, through its artist's linked account.
    let told = BegunFor { userdata: userdata.clone(), records: records.clone() };
    super::linked::paged(&mut albums, catalogue, Some(&told), progress, &by).await?;
    on_bandcamp(&mut albums);
    let found = Found { at, albums, notes, dated, nights, ..Found::default() };
    keep_found(userdata, account, &found, over).await?;
    // Its covers fetched ahead and kept (0.9.5), so the page shows them at once.
    cratarr_records::app::cover_cache::warm(userdata.clone(), data_dir.clone(), records.outside().clone(), by.why(), found.albums.iter().filter_map(|s| s.cover.clone()).collect());
    Ok(found)
}

/// Whether each new artist plays on Bandcamp at all: their own page, or any of their albums found there. Pure.
pub(super) fn on_bandcamp(albums: &mut [Suggestion]) {
    let playing: HashSet<String> = albums.iter().filter(|s| s.new_artist && (s.bandcamp.is_some() || s.artist_bandcamp.is_some())).map(|s| s.artist_key.clone()).collect();
    for s in albums.iter_mut().filter(|s| s.new_artist) {
        s.artist_on_bandcamp = playing.contains(&s.artist_key);
    }
}

/// Each artist's plays as Discover weighs them: the account's own, none heard while following another (the owner,
/// 2026-10-30).
fn artist_plays(ud: &cratarr_store::userdata::UserData, account: &str) -> Result<HashMap<String, u32>> {
    Ok(ud.used(&AccountId::from_raw(account) /* I2: records next */, cratarr_store::userdata::parts::annotations::Kind::Artist)?.into_iter().map(|(id, x)| (id, x.own_count)).collect())
}

/// The library's artists, the account's most played first (its own plays, 0064, `artist_plays`), and what the library
/// has.
pub async fn own(library: &Arc<cratarr_index::serve::library::Library>, userdata: &Arc<cratarr_store::userdata::UserData>, cat: Arc<cratarr_store::catalogue::Catalogue>, account: &str) -> Result<(Have, Vec<OwnArtist>)> {
    let (lib, ud, a, library) = (library.clone(), userdata.clone(), account.to_string(), library.clone());
    cratarr_core::run::spawn_blocking(move || -> Result<(Have, Vec<OwnArtist>)> {
        let rows = lib.artist_albums()?;
        let plays = artist_plays(&ud, &a)?;
        let mut by_id: HashMap<&str, OwnArtist> = HashMap::new();
        for (id, name, mbid, _, _, _) in &rows {
            by_id.entry(id.as_str()).or_insert_with(|| OwnArtist {
                name: name.clone(),
                mbid: mbid.clone().filter(|m| !m.is_empty() && m != VARIOUS_ARTISTS),
                plays: plays.get(id).copied().unwrap_or(0),
            });
        }
        let mut artists: Vec<OwnArtist> = by_id.into_values().collect();
        artists.sort_by(|x, y| y.plays.cmp(&x.plays).then_with(|| x.name.cmp(&y.name)));
        let mut have = have(&library, &cat, rows.iter().map(|r| r.1.clone()))?;
        have.known = have.artists.iter().cloned().chain(lib.track_artist_names()?.iter().map(|a| loose(a))).collect();
        Ok((have, artists))
    })
    .await?
}

/// How many new artists' pictures a look reads (the page features one; the rest are its chips).
const NEW_ARTIST_PICTURES: usize = 12;

/// The step after which the list is kept and can be shown (lib's Discover reads it again from this step on).
pub const LISTEN_STEP: &str = "Finding where to listen";
/// Kept again after this many albums' links, so the page fills in as it goes.
pub(super) const KEEP_EVERY: usize = 10;

/// What a look found, kept for the account (`kept` reads it); with `over`, in place of the look made then alone: never of one made
/// since, nor where there is none any more (the account's history forgotten).
pub(super) async fn keep_found(userdata: &Arc<cratarr_store::userdata::UserData>, account: &str, found: &Found, over: Option<i64>) -> Result<()> {
    let (ud, a, json, at) = (userdata.clone(), AccountId::from_raw(account), serde_json::to_string(found)?, found.at);
    cratarr_core::run::spawn_blocking(move || {
        ud.file().write_blocking(|tx| {
            let there = over.is_none() || ud.discover_found_in(tx, &a)?.map(|(at, _)| at) == over;
            anyhow::ensure!(there, "another look was made since, or the history was forgotten");
            ud.set_discover_found(tx, &a, at, &json)
        })
    })
    .await?
}

/// The account's kept suggestion of an album on Bandcamp (by its page), where there is one: what Discover knows of it,
/// for the album's panel (0.9.2).
pub fn suggestion_on_bandcamp(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &cratarr_store::userdata::UserData, account: &str, page: &str) -> Result<Option<Suggestion>> {
    let bare = |u: &str| u.to_ascii_lowercase().trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_string();
    let page = bare(page);
    Ok(kept(catalogue, userdata, account)?.and_then(|f| f.albums.into_iter().find(|s| s.bandcamp.as_deref().is_some_and(|b| bare(b) == page))))
}

/// A record of an artist's the library has none of (0.9.3, the owner: an artist's page shows their missing albums; C53a: a record
/// not had, by its id), or a row of their lists no record holds (ENT.14 (e): a list row, no `al-` id): its names, year and type, its
/// cover, its pages elsewhere, an open request's mark. Serialized as the one record list's rows are (LISTS, DEL.5; a label's sections'
/// shape): its record as `id`, its artist credit as `credit`, its kind as `type`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "MissingAlbum"))]
pub struct Missing {
    /// The record's id (`al-<n>`); none for a list row no record holds, opened by its references (`POST /api/records/open`).
    #[serde(rename = "id", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub record: Option<String>,
    pub title: String,
    #[serde(rename = "credit")]
    pub artist: String,
    pub year: Option<i32>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub cover: String,
    /// Its MusicBrainz release group, where it holds one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub release_group: Option<String>,
    /// Its Discogs master and release, where it holds them: with the release group, what `POST /api/records/open` takes.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub discogs_master: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub discogs_release: Option<u64>,
    /// Its Bandcamp album page, where it holds one (0.9.5: its cover's play button, as Discover's).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub bandcamp: Option<String>,
    /// An open request's mark (0.9.5): wanted, or coming and how far; none without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub request: Option<cratarr_domain::app::requests_base::Mark>,
    /// A retired record's (OQ16): when it went from Music, "Was in Music until <date>".
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub was_until: Option<i64>,
    /// The artist whose list names it (a row's; a record's are its credits): what Out everywhere judges a row by.
    #[serde(skip)]
    pub of: Option<i64>,
    /// Its first release date as its source writes it (`2012-09-10`), where one does: what `folded` matches versions by.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub released: Option<String>,
    /// A card for several versions (`folded`): the release groups of one title, kind and date, side by side, none chosen over
    /// another; the card's own references are none. Empty for a single one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(as = "Option<Vec<Missing>>", optional))]
    pub versions: Vec<Missing>,
}

/// The owner, 2026-12-08 (the discography fold): an artist's "Not in your library" shows one card for the records of the same
/// title, kind and first release date ("2 versions"), the card holding them all, in their order, at the first one's place. A
/// title, kind or date differing keeps them apart; a row with no date is never folded (no date is not the same date). Pure.
pub fn folded(albums: Vec<Missing>) -> Vec<Missing> {
    let same = |a: &Missing, b: &Missing| a.released.is_some() && (&a.title, &a.kind, &a.released) == (&b.title, &b.kind, &b.released);
    let mut out: Vec<Missing> = Vec::with_capacity(albums.len());
    for m in albums {
        match out.iter_mut().find(|c| same(c, &m)) {
            // A card already: one more version.
            Some(card) if !card.versions.is_empty() => card.versions.push(m),
            // A second of the first one's title, kind and date: its place becomes the card of both.
            Some(first) => {
                let one = std::mem::take(first);
                *first = Missing {
                    title: one.title.clone(),
                    artist: one.artist.clone(),
                    year: one.year,
                    kind: one.kind.clone(),
                    released: one.released.clone(),
                    cover: one.cover.clone(),
                    versions: vec![one, m],
                    ..Missing::default()
                };
            }
            None => out.push(m),
        }
    }
    out
}

impl Missing {
    /// A record not had as the lists show it: its cover the record's own address (F16.1), which tries each of its pictures.
    pub fn of(q: cratarr_discography::discography_catalogue::records::Requested) -> Self {
        let group = q.groups.first().cloned();
        let discogs = |kind: &str| q.refs.iter().find(|(s, k, _)| s == "discogs" && k == kind).and_then(|(.., v)| v.parse::<u64>().ok());
        Missing {
            record: Some(cratarr_domain::ids::served::record(q.row.id)),
            cover: cratarr_records::app::cover_cache::record_address(q.row.id),
            discogs_master: discogs("master"),
            discogs_release: discogs("release"),
            title: q.row.title,
            artist: q.row.artist,
            year: q.row.year,
            kind: q.row.kind,
            release_group: group,
            // As the list shows it: `shown_missing`, the list at once.
            bandcamp: q.bandcamp,
            request: None,
            was_until: q.row.retired_at,
            of: None,
            released: q.row.released,
            versions: Vec::new(),
        }
    }

    /// A row of `artist`'s lists (named `name`) no record holds (ENT.14 (e)): no `al-` id, no request (a request is a record's); its
    /// cover the source's picture, else its release group's address; its references what an open of it takes.
    pub fn of_row(r: &cratarr_discography::discography_catalogue::artist_rows::ArtistRow, name: &str) -> Self {
        let refs = r.refs();
        let at = |source: &str, kind: &str| refs.iter().find(|x| x.source == source && x.kind == kind).map(|x| x.value.clone());
        let group = at("musicbrainz", "release-group");
        let page = at("bandcamp", "album");
        Missing {
            record: None,
            cover: r.cover.clone().or_else(|| group.as_ref().map(|g| format!("/api/covers/release-group/{g}"))).unwrap_or_default(),
            discogs_master: at("discogs", "master").and_then(|v| v.parse().ok()),
            discogs_release: at("discogs", "release").and_then(|v| v.parse().ok()),
            title: r.title.clone(),
            artist: name.to_string(),
            year: r.year,
            kind: r.kind.clone(),
            release_group: group,
            // As the list shows it: `shown_missing`, the list at once.
            bandcamp: page,
            request: None,
            was_until: None,
            of: Some(r.artist.number()),
            released: r.released.clone(),
            versions: Vec::new(),
        }
    }

    /// What "Not in your library" lists, as the lists show it (`of`, `of_row`), `name` the list's artist's.
    pub fn of_not_had(n: cratarr_discography::discography_catalogue::artist_rows::NotHad, name: &str) -> Self {
        match n {
            cratarr_discography::discography_catalogue::artist_rows::NotHad::Record(q) => Missing::of(q),
            cratarr_discography::discography_catalogue::artist_rows::NotHad::Row(r) => Missing::of_row(&r, name),
        }
    }
}

/// An artist as their lists are read (C53a): their id and name, and what each source knows them by.
pub struct ArtistAsked {
    pub id: i64,
    pub name: String,
    pub refs: Vec<cratarr_catalogue::catalogue::identity::Ref>,
    /// What MusicBrainz's links of them came to in this read (F14).
    pub links: Links,
}

/// What MusicBrainz's links of an artist (`artist/<id>?inc=url-rels`) came to in a read of their lists (F14): read (their Bandcamp page
/// and Discogs id kept as theirs, `link`), failed (MusicBrainz busy: Bandcamp's read fails with it, nothing kept as "does not know
/// them"), or not asked (no MusicBrainz id, MusicBrainz switched off, no source that reads by them).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Links {
    #[default]
    Unasked,
    Read,
    Failed,
}

/// An artist's Bandcamp page as their lists read it (F14, the owner's "MusicBrainz's link only"): the one MusicBrainz links them to,
/// kept; none where it links none; an error where MusicBrainz's links could not be had this time. Never a search. Pure.
pub fn bandcamp_page_of(a: &ArtistAsked) -> Result<Option<String>> {
    match a.at("bandcamp") {
        Some(page) => Ok(Some(page.to_string())),
        None if a.links == Links::Failed => anyhow::bail!("MusicBrainz didn't answer with their links"),
        None => Ok(None),
    }
}

impl ArtistAsked {
    /// An artist as the catalogue knows them (`artist_known`): a Bandcamp page found by a search before 0.17's round is none of
    /// theirs (F14.3 (c)): never read, let go of at the next read of MusicBrainz's links.
    pub fn of(id: i64, name: String, refs: Vec<(cratarr_catalogue::catalogue::identity::Ref, cratarr_discography::discography_catalogue::records::ReferenceRow)>) -> Self {
        let refs = refs.into_iter().filter(|(r, row)| !(r.source == "bandcamp" && r.kind == "artist" && row.how == "search")).map(|(r, _)| r).collect();
        ArtistAsked { id, name, refs, links: Links::Unasked }
    }

    /// What `source` knows them by.
    fn at(&self, source: &str) -> Option<&str> {
        self.refs.iter().find(|r| r.source == source && r.kind == "artist").map(|r| r.value.as_str())
    }

    /// Every id `source` knows them by, in the order they are held (MATCH.8 (f): after a join, each id held is read).
    pub fn ids_at(&self, source: &str) -> Vec<String> {
        self.refs.iter().filter(|r| r.source == source && r.kind == "artist").map(|r| r.value.clone()).collect()
    }

    /// The artist as a read by `id` at `source` sees them: that id first among what `source` knows them by.
    fn by(&self, source: &str, id: &str) -> ArtistAsked {
        let mut refs = self.refs.clone();
        if let Some(i) = refs.iter().position(|r| r.source == source && r.kind == "artist" && r.value == id) {
            let r = refs.remove(i);
            refs.insert(0, r);
        }
        ArtistAsked { id: self.id, name: self.name.clone(), refs, links: self.links }
    }

    /// Whether they have no list of their own (Z1): "Various Artists" by name or by MusicBrainz's id, MusicBrainz's "[unknown]"
    /// (`records::listless`).
    pub fn listless(&self) -> bool {
        crate::catalogue::records::listless(&self.name, &self.refs)
    }
}

/// What one source lists of an artist (C53a): what it knows them by, how that was found now (none: known before), and the records
/// it lists. None: the source does not know them.
pub type ListRead = Option<(cratarr_catalogue::catalogue::identity::Ref, Option<FoundBy>, Vec<cratarr_discography::discography_catalogue::records::Listing>)>;

/// One of the sources an artist's records are read from (C53a): MusicBrainz, Discogs and Bandcamp (`artist_sources`); the tests'
/// stand in for them.
pub trait ArtistList: Send + Sync {
    /// Its name, as `references.source` has it.
    fn source(&self) -> &'static str;
    /// Whether it is switched on: one switched off is not read.
    fn on(&self) -> bool {
        true
    }
    /// The artist's list there.
    fn read<'a>(&'a self, artist: &'a ArtistAsked, by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, ListRead>;
    /// An artist this source knows by a name no artist here has (F18.3): their reference there, and whether it is the source's sure
    /// match for the name; none where it knows no one of it. A source that finds no one by a name (Bandcamp: MusicBrainz's link
    /// alone) answers none.
    fn find<'a>(&'a self, _name: &'a str, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, Option<(cratarr_catalogue::catalogue::identity::Ref, bool)>> {
        Box::pin(async { Ok(None) })
    }
    /// Whether it finds an artist by a name at all (`find`): MusicBrainz and Discogs, never Bandcamp.
    fn finds(&self) -> bool {
        false
    }
}

/// MusicBrainz's list of an artist: their release groups, as a discography is read (`read_discography`: Discover's too), by the id the
/// files gave them, else MusicBrainz's sure match for their name.
struct MusicBrainzList(Option<Arc<cratarr_store::userdata::UserData>>);

impl ArtistList for MusicBrainzList {
    fn source(&self) -> &'static str {
        "musicbrainz"
    }

    fn on(&self) -> bool {
        cratarr_store::app::switches::is_on(cratarr_store::app::switches::MUSICBRAINZ)
    }

    fn read<'a>(&'a self, a: &'a ArtistAsked, by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, ListRead> {
        Box::pin(async move {
            let (mbid, how) = match a.at("musicbrainz") {
                Some(id) => (id.to_string(), None),
                None => match mb_artist_by_name(&a.name, by.clone()).await? {
                    Some(id) => (id, Some(FoundBy::Search)),
                    None => return Ok(None),
                },
            };
            let listings = group_listings(read_discography(self.0.as_ref(), &mbid, &today(), by).await?);
            Ok(Some((cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", &mbid), how, listings)))
        })
    }

    fn finds(&self) -> bool {
        true
    }

    /// MusicBrainz's sure match for the name (F18.3).
    fn find<'a>(&'a self, name: &'a str, by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, Option<(cratarr_catalogue::catalogue::identity::Ref, bool)>> {
        Box::pin(async move { Ok(mb_artist_by_name(name, by).await?.map(|id| (cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", &id), true))) })
    }
}

/// Discogs' list of an artist: their own records there, a master or a release with none (`discogs::artist_masters`), by the id
/// their facts there were found by (MusicBrainz's link, else their name).
struct DiscogsList(Arc<dyn cratarr_records::app::discogs::ArtistAsk>);

impl ArtistList for DiscogsList {
    fn source(&self) -> &'static str {
        "discogs"
    }

    /// Off with Discogs (O6): its MusicBrainz link is not asked for either.
    fn on(&self) -> bool {
        cratarr_store::app::switches::is_on(cratarr_store::app::switches::DISCOGS)
    }

    fn read<'a>(&'a self, a: &'a ArtistAsked, by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, ListRead> {
        Box::pin(async move {
            // How it was found is kept (A1.8.3): MusicBrainz's link `link` (kept by the read's links, F14, or asked here where they were
            // not), Discogs' search by the one rule `search`. MusicBrainz is never asked twice for their links in one read.
            let linked = if a.links == Links::Unasked { a.at("musicbrainz") } else { None };
            let (id, how) = match a.at("discogs").and_then(|v| v.parse::<u64>().ok()) {
                Some(id) => (id, None),
                None => match self.0.artist_found(linked, &a.name, by.clone()).await?.id {
                    Some((id, how)) => (id, Some(how)),
                    None => return Ok(None),
                },
            };
            let listings = self.0.artist_masters(id, by).await?.iter().map(discogs_listing).collect();
            Ok(Some((cratarr_catalogue::catalogue::identity::Ref::new("discogs", "artist", &id.to_string()), how, listings)))
        })
    }

    fn finds(&self) -> bool {
        true
    }

    /// Discogs' artist of the name by the one rule (F18.3, A1.8: never a namesake).
    fn find<'a>(&'a self, name: &'a str, by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, Option<(cratarr_catalogue::catalogue::identity::Ref, bool)>> {
        Box::pin(async move { Ok(self.0.artist_found(None, name, by).await?.id.map(|(id, _)| (cratarr_catalogue::catalogue::identity::Ref::new("discogs", "artist", &id.to_string()), true))) })
    }
}

/// A row of Discogs' list as a record a list names (C53a): its master, or the release Discogs gives no master of; typed where its
/// row says a format (a master's type comes with its main release, when that is read).
fn discogs_listing(l: &cratarr_records::app::discogs::Listed) -> cratarr_discography::discography_catalogue::records::Listing {
    // A1.1: a release row of the artist's own by its format words (an album or an EP), typed as they say; any other, and a master row
    // (no format: typed by its main release once read, `type_masters`), untyped here.
    let words = l.format.as_deref().unwrap_or_default();
    cratarr_discography::discography_catalogue::records::Listing {
        title: l.title.clone(),
        year: l.year,
        kind: if cratarr_records::app::discogs::own_record(words) { cratarr_discography::serve::library::release_words(words.split(',')).0 } else { None },
        cover: l.thumb.clone(),
        refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("discogs", if l.master { "master" } else { "release" }, &l.id.to_string())],
        ..Default::default()
    }
}

/// Bandcamp's list of an artist: the albums their account's own page lists (`Bandcamp::account_albums`, SCENARIOS-DC3 ENT.15), read
/// through the page MusicBrainz links them to alone (F14, `bandcamp_page_of`): never Bandcamp's search box, never by their name. Its
/// bot check is no answer about the artist: the read fails, and their list waits. Switched off, it is not read.
struct BandcampList(cratarr_outside::bandcamp::AccountPages);

impl ArtistList for BandcampList {
    fn source(&self) -> &'static str {
        "bandcamp"
    }

    fn on(&self) -> bool {
        cratarr_store::app::switches::is_on(cratarr_store::app::switches::BANDCAMP)
    }

    fn read<'a>(&'a self, a: &'a ArtistAsked, by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, ListRead> {
        Box::pin(async move {
            // F14: the page MusicBrainz links them to (kept by the read's links), never a search; none, no list.
            let Some(page) = bandcamp_page_of(a)? else { return Ok(None) };
            let how: Option<FoundBy> = None;
            let listings = self
                .0
                .account_albums(&page, by)
                .await?
                .into_iter()
                .map(|a| cratarr_discography::discography_catalogue::records::Listing { refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", &a.page)], title: a.title, cover: a.cover, ..Default::default() })
                .collect();
            Ok(Some((cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "artist", &page), how, listings)))
        })
    }
}

/// Whom a read of an artist's list is begun for, where it is for anyone (a test's bare catalogue is no one's).
#[derive(Clone)]
pub struct BegunFor {
    /// The user data, whose key Discogs is asked with.
    pub userdata: Arc<cratarr_store::userdata::UserData>,
    /// Records' handle: it says what may not be let go of, and is told the read's end.
    pub records: Arc<cratarr_discography::app::discography_db::DiscographyDb>,
}

/// The three sources an artist's records are read from (C53a).
pub fn artist_sources(dc: &cratarr_records::app::discogs::Discogs) -> Vec<Arc<dyn ArtistList>> {
    vec![Arc::new(MusicBrainzList(dc.0.clone())), Arc::new(DiscogsList(Arc::new(dc.clone()))), Arc::new(BandcampList(cratarr_outside::bandcamp::Bandcamp::account_pages()))]
}

/// The sources the paced re-read of the library's artists reads (RT01c, `retention`): MusicBrainz's and Discogs' lists. Bandcamp's
/// is read only when a page is opened.
pub fn reread_sources(dc: &cratarr_records::app::discogs::Discogs) -> Vec<Arc<dyn ArtistList>> {
    vec![Arc::new(MusicBrainzList(dc.0.clone())), Arc::new(DiscogsList(Arc::new(dc.clone())))]
}

/// An artist's list at one source read again by the paced re-read (RT01c, `retention`), as a page's is (`read_lists`): in the
/// source's one turn, so it never runs beside a page's read there, with the same cut once it asks. An error where it failed or
/// ran past the cut; read, whether the source knows them (`read_one`).
pub async fn reread_one(cat: &Arc<cratarr_store::catalogue::Catalogue>, told: Option<&BegunFor>, artist: &ArtistAsked, source: &dyn ArtistList, by: cratarr_outside::app::outside::By) -> Result<bool> {
    let _turn = turn_of(source.source()).acquire_owned().await?;
    // F14: Discogs' list by MusicBrainz's link, as a page's read has it.
    let linked = if source.source() == "discogs" && artist.at("discogs").is_none() {
        Some(with_links(cat, &Arc::new(ArtistAsked { id: artist.id, name: artist.name.clone(), refs: artist.refs.clone(), links: artist.links }), by.clone()).await)
    } else {
        None
    };
    let artist = linked.as_deref().unwrap_or(artist);
    match tokio::time::timeout(LIST_READ_AT_MOST, read_every_id(cat, told, artist, source, by)).await {
        Ok(read) => read,
        Err(_) => anyhow::bail!("no answer in time"),
    }
}

/// An artist's list at one source, as it stands: being read now; read (or known not to be there) at a time; failed at a time, and
/// how (F8: F1's outcomes, a page's section says it).
#[derive(Debug, Clone, Copy)]
pub enum Reading {
    Now,
    Done(i64),
    Failed(i64, cratarr_records::app::references::Outcome),
}

/// Who is being read where: by catalogue (its number, `Catalogue::id`), artist and source.
pub type Readings = std::sync::Mutex<HashMap<(u64, i64, &'static str), Reading>>;

pub fn readings() -> &'static Readings {
    static READINGS: std::sync::OnceLock<Readings> = std::sync::OnceLock::new();
    READINGS.get_or_init(Default::default)
}

/// How long an artist's list at a source is good for, before it is read again (as a discography was).
pub const LIST_FRESH_SECS: i64 = DISCOGRAPHY_FRESH_SECS;
/// The longest a list's read may take: past it, it counts as not read, and `looking` ends. In tests, long enough for MusicBrainz's
/// turn to come round twice (1.1 s apart): a read by every id an artist holds asks it once an id (MATCH.8 (f)).
const LIST_READ_AT_MOST: Duration = Duration::from_secs(if cfg!(any(test, feature = "test-utils")) { 3 } else { 300 });

/// One reader a source (O5): its artists' lists read one at a time, first come first served (a fair semaphore).
fn turn_of(source: &'static str) -> Arc<tokio::sync::Semaphore> {
    static TURNS: std::sync::OnceLock<std::sync::Mutex<HashMap<&'static str, Arc<tokio::sync::Semaphore>>>> = std::sync::OnceLock::new();
    TURNS.get_or_init(Default::default).lock().unwrap_or_else(|p| p.into_inner()).entry(source).or_insert_with(|| Arc::new(tokio::sync::Semaphore::new(1))).clone()
}

/// Ends a list's read, whatever becomes of its task: what it came to, else failed (a panic, a task dropped); and tells its end through
/// Records' handle it was begun for (`list_read_ended`; G2c: held here, set where it is made), where there is one (a test's bare
/// catalogue has none).
struct Settles {
    /// The read, as `readings` has it; none once it has ended.
    key: Option<(u64, i64, &'static str)>,
    /// What it came to; none: failed.
    came_to: Option<Reading>,
    begun_for: Option<BegunFor>,
}

impl Settles {
    /// Its outcome kept (none: failed, as a panic or a task dropped leaves it), once; the handle to tell through and the artist,
    /// where there is one.
    fn end(&mut self) -> Option<(Arc<cratarr_discography::app::discography_db::DiscographyDb>, ArtistId)> {
        let key = self.key.take()?;
        let state = self.came_to.unwrap_or(Reading::Failed(cratarr_core::app::moment::now_secs(), cratarr_records::app::references::Outcome::Unanswered));
        readings().lock().unwrap_or_else(|p| p.into_inner()).insert(key, state);
        Some((self.begun_for.take()?.records, ArtistId::from_raw(key.1)))
    }

    /// A read's end as it settles: kept, then told and awaited (LVA.4), so what awaits the read (an open's job) has told its end
    /// when it ends.
    async fn settle(mut self) {
        if let Some((records, artist)) = self.end() {
            let _ = cratarr_core::run::spawn_blocking(move || records.notices().artist_lists_ended(&[artist])).await;
        }
    }
}

impl Drop for Settles {
    /// A read that never settled (a panic, a task dropped, its turn's line gone): its end told behind it.
    fn drop(&mut self) {
        if let Some((records, artist)) = self.end() {
            list_read_ended(records, move |records| records.notices().artist_lists_ended(&[artist]));
        }
    }
}

/// Each of an artist's lists that is old or never read (`read_at`), read now in a task of its own (C53a); whether any is being
/// read (`looking`). A source being read is not asked twice; one that did not answer is asked again after `LIST_RETRY_SECS`. An
/// artist with no list of their own ("Various Artists", Z1) is never read. Begun by a job (LK.D4: never a GET): an artist's open's
/// for the artist whose list a spelling's page shows (A2.2), and the tests of the reads themselves.
fn read_lists(
    cat: &Arc<cratarr_store::catalogue::Catalogue>,
    told: Option<&BegunFor>,
    artist: &Arc<ArtistAsked>,
    read_at: &HashMap<String, i64>,
    sources: &[Arc<dyn ArtistList>],
    now: i64,
    by: cratarr_outside::app::outside::By,
) -> bool {
    let (looking, due) = lists_due(cat, told, artist, read_at, sources, now);
    if !due.is_empty() {
        cratarr_core::run::spawn(read_due(cat.clone(), artist.clone(), due, by));
    }
    looking
}

/// The artist's list at Bandcamp read now where it is due, as an open of them reads it (`lists_due`), by the page they are linked to
/// alone, and waited for: what Discover's look asks (LOOK-4). `read_at`: when it was last read. Whether it was due.
pub(super) async fn read_linked(cat: &Arc<cratarr_store::catalogue::Catalogue>, told: Option<&BegunFor>, artist: &Arc<ArtistAsked>, read_at: Option<i64>, by: cratarr_outside::app::outside::By) -> bool {
    let sources: [Arc<dyn ArtistList>; 1] = [Arc::new(BandcampList(cratarr_outside::bandcamp::Bandcamp::account_pages()))];
    let read_at = read_at.map(|at| ("bandcamp".to_string(), at)).into_iter().collect();
    let (_, due) = lists_due(cat, told, artist, &read_at, &sources, cratarr_core::app::moment::now_secs());
    let any = !due.is_empty();
    if any {
        read_due(cat.clone(), artist.clone(), due, by).await;
    }
    any
}

/// An artist's lists to read now, each with what its reading settles.
type DueLists = Vec<(Settles, Arc<dyn ArtistList>)>;

/// The artist's lists at `sources` to read now, each marked as being read: those old or never read, but one that failed within
/// `LIST_RETRY_SECS` or is being read already; and whether any is being read, these among them.
fn lists_due(
    cat: &Arc<cratarr_store::catalogue::Catalogue>,
    told: Option<&BegunFor>,
    artist: &ArtistAsked,
    read_at: &HashMap<String, i64>,
    sources: &[Arc<dyn ArtistList>],
    now: i64,
) -> (bool, DueLists) {
    let mut looking = false;
    let mut due: DueLists = Vec::new();
    if artist.listless() {
        return (looking, due);
    }
    for source in sources.iter().filter(|s| s.on()) {
        let key = (cat.id(), artist.id, source.source());
        {
            let mut all = readings().lock().unwrap_or_else(|p| p.into_inner());
            let is_due = match all.get(&key) {
                Some(Reading::Now) => {
                    looking = true;
                    false
                }
                Some(Reading::Done(at)) => now - at > LIST_FRESH_SECS,
                Some(Reading::Failed(at, _)) => now - at > LIST_RETRY_SECS,
                None => read_at.get(source.source()).is_none_or(|at| now - at > LIST_FRESH_SECS),
            };
            if !is_due {
                continue;
            }
            all.insert(key, Reading::Now);
        }
        looking = true;
        due.push((Settles { key: Some(key), came_to: None, begun_for: told.cloned() }, source.clone()));
    }
    (looking, due)
}

/// The artist's lists at these sources read now, in the job its open began (SCENARIOS-LOOKUPS LK.D4, SCENARIOS-DC3 ENT.14; never a
/// GET's), each source's every id held (MATCH.8 (f)), each in its source's turn, keeping what a list read keeps; a source being read
/// already is not asked twice. Whether the rows its "Not in your library" shows changed.
pub async fn read_lists_now(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, records: &Arc<cratarr_discography::app::discography_db::DiscographyDb>, artist: ArtistId, sources: &[String], by: cratarr_outside::app::outside::By) -> Result<bool> {
    let cat = catalogue;
    let c = cat.clone();
    let Some((name, refs)) = cratarr_core::run::spawn_blocking(move || c.artist_known(artist)).await?? else { return Ok(false) };
    let asked = Arc::new(ArtistAsked::of(artist.number(), name, refs));
    if asked.listless() {
        return Ok(false);
    }
    let begun_for = BegunFor { userdata: userdata.clone(), records: records.clone() };
    let mut due: DueLists = Vec::new();
    for source in artist_sources(&cratarr_records::app::discogs::Discogs::with(userdata.clone())).into_iter().filter(|s| s.on() && sources.iter().any(|n| n == s.source())) {
        let key = (cat.id(), artist.number(), source.source());
        {
            let mut all = readings().lock().unwrap_or_else(|p| p.into_inner());
            if matches!(all.get(&key), Some(Reading::Now)) {
                continue;
            }
            all.insert(key, Reading::Now);
        }
        due.push((Settles { key: Some(key), came_to: None, begun_for: Some(begun_for.clone()) }, source));
    }
    let rows = |c: Arc<cratarr_store::catalogue::Catalogue>| async move {
        cratarr_core::run::spawn_blocking(move || c.not_had_of(artist)).await?.map(|rows| rows.into_iter().map(|n| format!("{n:?}")).collect::<std::collections::BTreeSet<String>>())
    };
    let before = rows(cat.clone()).await?;
    read_due(cat.clone(), asked, due, by.clone()).await;
    // A2.2: the name's MusicBrainz id is another artist's: their page is that artist's, whose lists are begun where due.
    if let Some(holder) = held_by(cat, artist, cratarr_core::app::moment::now_secs()).filter(|h| *h != artist) {
        let c = cat.clone();
        if let Some((name, refs)) = cratarr_core::run::spawn_blocking(move || c.artist_known(holder)).await?? {
            let read_at: HashMap<String, i64> = refs.iter().filter(|(r, _)| r.kind == "artist").filter_map(|(r, row)| Some((r.source.clone(), row.read_at?))).collect();
            read_lists(cat, Some(&begun_for), &Arc::new(ArtistAsked::of(holder.number(), name, refs)), &read_at, &artist_sources(&cratarr_records::app::discogs::Discogs::with(userdata.clone())), cratarr_core::app::moment::now_secs(), by);
        }
    }
    Ok(rows(cat.clone()).await? != before)
}

/// When `source`'s list of `artist` was last read in this server's life, and when a read of it last failed (F8): what an artist's
/// reads (`artist_reads::due`) weigh beside the read time its reference keeps.
pub fn list_state(cat: &Arc<cratarr_store::catalogue::Catalogue>, artist: ArtistId, source: &'static str) -> (Option<i64>, Option<i64>) {
    match readings().lock().unwrap_or_else(|p| p.into_inner()).get(&(cat.id(), artist.number(), source)) {
        Some(Reading::Done(at)) => (Some(*at), None),
        Some(Reading::Failed(at, _)) => (None, Some(*at)),
        _ => (None, None),
    }
}

/// The lists `due` read, each settled (`read_settled`), the whole of it awaited.
async fn read_due(cat: Arc<cratarr_store::catalogue::Catalogue>, artist: Arc<ArtistAsked>, mut due: DueLists, by: cratarr_outside::app::outside::By) {
    // A2.2: an artist who holds no MusicBrainz id is first read there, which says who the name is: where its id is another artist's,
    // that artist's lists are this page's (`held_by`), and nothing is read or kept under this one at the other sources.
    let first = if artist.at("musicbrainz").is_none() { due.iter().position(|(_, s)| s.source() == "musicbrainz").map(|i| due.remove(i)) } else { None };
    if let Some((settles, source)) = first {
        read_settled(&cat, &artist, settles, source, by.clone()).await;
    }
    let held = held_by(&cat, ArtistId::from_raw(artist.id), cratarr_core::app::moment::now_secs()).is_some();
    // F14: MusicBrainz's links of them asked once in this read, where a source that reads by them is due (Discogs, Bandcamp): what
    // they link is kept as theirs, and those sources read by it.
    let artist = if !held && due.iter().any(|(_, s)| matches!(s.source(), "discogs" | "bandcamp")) { with_links(&cat, &artist, by.clone()).await } else { artist };
    let mut reads = Vec::new();
    for (mut settles, source) in due {
        if held {
            settles.came_to = Some(Reading::Done(cratarr_core::app::moment::now_secs()));
            settles.settle().await;
            continue;
        }
        let (cat, artist, by) = (cat.clone(), artist.clone(), by.clone());
        reads.push(cratarr_core::run::spawn(async move { read_settled(&cat, &artist, settles, source, by).await }));
    }
    for r in reads {
        let _ = r.await;
    }
}

/// An artist as their lists are read with MusicBrainz's links of them asked (F14, `artist_links`), as the catalogue knows them now
/// (a MusicBrainz id the read before found among them).
async fn with_links(cat: &Arc<cratarr_store::catalogue::Catalogue>, artist: &Arc<ArtistAsked>, by: cratarr_outside::app::outside::By) -> Arc<ArtistAsked> {
    let (c, id) = (cat.clone(), artist.id);
    let now = match cratarr_core::run::spawn_blocking(move || c.artist_known(ArtistId::from_raw(id))).await {
        Ok(Ok(Some((name, refs)))) => ArtistAsked::of(id, name, refs),
        _ => return artist.clone(),
    };
    let links = artist_links(cat, &now, by).await;
    let (c, id) = (cat.clone(), artist.id);
    match cratarr_core::run::spawn_blocking(move || c.artist_known(ArtistId::from_raw(id))).await {
        Ok(Ok(Some((name, refs)))) => Arc::new(ArtistAsked { links, ..ArtistAsked::of(id, name, refs) }),
        _ => Arc::new(ArtistAsked { links, ..now }),
    }
}

/// MusicBrainz's links of an artist (F14: `artist/<id>?inc=url-rels`, asked once a read): their Bandcamp page and their Discogs id kept
/// as theirs (`link`), a Bandcamp page a search found before let go of; MusicBrainz busy, failed, nothing kept or let go. Not asked
/// where they hold no MusicBrainz id or MusicBrainz is switched off.
async fn artist_links(cat: &Arc<cratarr_store::catalogue::Catalogue>, artist: &ArtistAsked, by: cratarr_outside::app::outside::By) -> Links {
    let Some(mbid) = artist.at("musicbrainz").map(str::to_string) else { return Links::Unasked };
    if !cratarr_store::app::switches::is_on(cratarr_store::app::switches::MUSICBRAINZ) {
        return Links::Unasked;
    }
    // Tests: asked of the App's fake alone (G4: `Outside::faked`); with none, not asked, as no test asks musicbrainz.org.
    #[cfg(any(test, feature = "test-utils"))]
    if by.outside().fake().is_none() {
        return Links::Unasked;
    }
    let urls = match async { mb_artist_urls(&mbid, by).await }.await {
        Ok(urls) => urls,
        Err(e) => {
            tracing::info!(target: "discover", artist = artist.id, "an artist's links not read: {e:#}");
            return Links::Failed;
        }
    };
    let (c, id) = (cat.clone(), artist.id);
    let kept = cratarr_core::run::spawn_blocking(move || -> Result<()> {
        let subject = cratarr_domain::ids::served::artist(id);
        c.file().write_blocking(|cat_tx| c.let_go_searched(cat_tx, &subject, "bandcamp", "artist"))?;
        if let Some(page) = own_bandcamp(&urls) {
            c.file().write_blocking(|cat_tx| c.set_reference(cat_tx, &subject, &cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "artist", page.trim_end_matches('/')), "link"))?;
        }
        if let Some(discogs) = cratarr_records::app::discogs::id_in(&urls, "artist") {
            c.file().write_blocking(|cat_tx| c.set_reference(cat_tx, &subject, &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "artist", &discogs.to_string()), "link"))?;
        }
        Ok(())
    })
    .await;
    match kept {
        Ok(Ok(())) => Links::Read,
        _ => Links::Failed,
    }
}

/// How many Discogs masters one typing pass reads (A1.1.2: about one question a master, once).
const MASTERS_A_PASS: usize = 50;
/// How long a master whose main release could not be read waits before it is asked again.
const MASTER_AGAIN_SECS: i64 = 15 * 60;

/// The typing pass (A1.1.2, OQ-A1.1 (a)): the Discogs masters artists' lists named that wait for a type (`artist_master_rows`),
/// each read once through `read` (its main release's format words) and its type kept by master (`discogs_master_types`): an album or
/// an EP of the artist's own is a record of theirs from then on (credited `listing`, seen now); any other none. One not answered stays
/// untyped, asked again after `MASTER_AGAIN_SECS`, never typed "none". How many it typed.
pub(crate) async fn type_masters<R, F>(cat: &Arc<cratarr_store::catalogue::Catalogue>, read: R, now: i64) -> Result<usize>
where
    R: Fn(u64) -> F,
    F: std::future::Future<Output = Result<Option<String>>>,
{
    // A1.1.6: Discogs switched off: nothing typed, the rows wait.
    if !cratarr_store::app::switches::is_on(cratarr_store::app::switches::DISCOGS) {
        return Ok(0);
    }
    let c = cat.clone();
    let due = cratarr_core::run::spawn_blocking(move || c.masters_to_type(now - MASTER_AGAIN_SECS, MASTERS_A_PASS)).await??;
    let mut typed = 0;
    for master in due {
        let _turn = turn_of("discogs").acquire_owned().await?;
        // Typed meanwhile by another pass (the monthly re-read and a page's read at once, A1.1.6): each master read once.
        let c = cat.clone();
        if !cratarr_core::run::spawn_blocking(move || c.master_untyped(master, now - MASTER_AGAIN_SECS)).await?? {
            continue;
        }
        let said = match read(master).await {
            Ok(Some(words)) => Some(cratarr_records::app::discogs::own_record(&words).then(|| cratarr_discography::serve::library::release_words(words.split(',')).0).flatten()),
            Ok(None) | Err(_) => None,
        };
        let c = cat.clone();
        cratarr_core::run::spawn_blocking(move || c.file().write_blocking(|cat_tx| c.master_typed(cat_tx, master, said, now))).await??;
        typed += 1;
    }
    Ok(typed)
}

/// One source's list of an artist read and settled (`read_lists`): in its source's one turn, cut at `LIST_READ_AT_MOST`, its outcome
/// kept by `settles`.
async fn read_settled(cat: &Arc<cratarr_store::catalogue::Catalogue>, artist: &Arc<ArtistAsked>, mut settles: Settles, source: Arc<dyn ArtistList>, by: cratarr_outside::app::outside::By) {
    // Its source's one reader, in turn (O5): the cut counts from when it asks, not from its place in the line.
    let Ok(_turn) = turn_of(source.source()).acquire_owned().await else { return };
    // How it failed (F8): F1's outcomes; past the cut, it did not answer.
    let failed = |how| Reading::Failed(cratarr_core::app::moment::now_secs(), how);
    let begun_for = settles.begun_for.clone();
    settles.came_to = Some(match tokio::time::timeout(LIST_READ_AT_MOST, read_every_id(cat, begun_for.as_ref(), artist, source.as_ref(), by)).await {
        // F47: Discogs read while MusicBrainz's links could not be had (busy), by the name or an id a search found: due again after
        // `LIST_RETRY_SECS`, when the links are asked again, not after `LIST_FRESH_SECS`.
        Ok(Ok(_)) if source.source() == "discogs" && artist.links == Links::Failed => {
            Reading::Done(cratarr_core::app::moment::now_secs() - LIST_FRESH_SECS + LIST_RETRY_SECS)
        }
        Ok(Ok(_)) => Reading::Done(cratarr_core::app::moment::now_secs()),
        Ok(Err(e)) => {
            tracing::info!(target: "discover", artist = artist.id, source = source.source(), "an artist's list not read: {e:#}");
            failed(cratarr_records::app::references::Outcome::of(&e))
        }
        Err(_) => {
            tracing::info!(target: "discover", artist = artist.id, source = source.source(), "an artist's list not read: no answer in time");
            failed(cratarr_records::app::references::Outcome::Unanswered)
        }
    });
    settles.settle().await;
}

/// The artists whose name's MusicBrainz id another artist holds (A2.2, OQ-A2.2 (a)): by catalogue (its address) and artist, the holder
/// and when it was found. Their page's "Not in your library" is the holder's for `LIST_FRESH_SECS`; MusicBrainz is asked again after.
type HeldBy = std::sync::Mutex<HashMap<(u64, i64), (std::sync::Weak<cratarr_store::catalogue::Catalogue>, i64, i64)>>;

fn held_by_all() -> &'static HeldBy {
    static HELD: std::sync::OnceLock<HeldBy> = std::sync::OnceLock::new();
    HELD.get_or_init(Default::default)
}

/// The artist who holds the MusicBrainz id `artist`'s name is (A2.2), where it was found within `LIST_FRESH_SECS` of `now`.
fn held_by(cat: &Arc<cratarr_store::catalogue::Catalogue>, artist: ArtistId, now: i64) -> Option<ArtistId> {
    held_by_all()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&(cat.id(), artist.number()))
        .filter(|(c, _, at)| now - at <= LIST_FRESH_SECS && c.upgrade().is_some_and(|c| Arc::ptr_eq(&c, cat)))
        .map(|(_, holder, _)| ArtistId::from_raw(*holder))
}

/// One source's list of the artist read by every id it knows them by (MATCH.8 (f), T-DC3-35: after a join each read keyed by one id
/// reads every id held), each as `read_one` reads it, their rows one list (`keep_listing` finds a row by its references first, so a
/// row two ids list is one). Whether the source knows them by any; an error where none was read and one failed.
/// `told`: whom the read was begun for: what is kept of a list is weighed against what Records' handle protects.
async fn read_every_id(cat: &Arc<cratarr_store::catalogue::Catalogue>, told: Option<&BegunFor>, artist: &ArtistAsked, source: &dyn ArtistList, by: cratarr_outside::app::outside::By) -> Result<bool> {
    let ids = artist.ids_at(source.source());
    if ids.len() < 2 {
        return read_one(cat, told, artist, source, true, by).await;
    }
    let (mut known, mut failed) = (false, None);
    for (i, id) in ids.into_iter().enumerate() {
        match read_one(cat, told, &artist.by(source.source(), &id), source, i == 0, by.clone()).await {
            Ok(k) => known |= k,
            Err(e) => failed = Some(e),
        }
    }
    match failed {
        Some(e) if !known => Err(e),
        _ => Ok(known),
    }
}

/// One source's list of the artist read and kept (C53a; SCENARIOS-DC3 ENT.14 (e)): what it was found by now (`list_found`: kept with
/// their rows, never a reference), its rows as the artist's list rows (`keep_artist_rows`: no record, no credit, no reference), and
/// when it was read. A source that does not know them keeps nothing. Each list sees the records its rows name, Bandcamp's too (Z4); a
/// list but Bandcamp's sees the artist's records only Bandcamp knows too (RT01), as Bandcamp's own lists only its search box's first
/// answers (O4). `whole`: its rows are the whole list (else they join those of another id of theirs read before, MATCH.8 (f)). Whether
/// the source knows them.
async fn read_one(cat: &Arc<cratarr_store::catalogue::Catalogue>, told: Option<&BegunFor>, artist: &ArtistAsked, source: &dyn ArtistList, whole: bool, by: cratarr_outside::app::outside::By) -> Result<bool> {
    let Some((known, how, listings)) = source.read(artist, by.clone()).await? else { return Ok(false) };
    let (c, id, name, list) = (cat.clone(), artist.id, artist.name.clone(), source.source());
    let sees_bandcamp_only = source.source() != "bandcamp";
    let records = told.map(|t| t.records.clone());
    let holder = cratarr_core::run::spawn_blocking(move || -> Result<Option<i64>> {
        let cat = c;
        // A2.1.3, A2.2.2: an id found now that another artist holds is theirs: no list is read or kept under this artist by it. Where
        // the holder is of this artist's own name (one key: "Coma" and "Coma (2)"), they are a namesake, and this artist's page stays
        // their own, their other lists read as ever (M2, the same-name artists rule): A2.2's redirect is another spelling's alone.
        if let Some(how) = how
            && let Some(h) = cat.file().write_blocking(|cat_tx| cat.list_found(cat_tx, ArtistId::from_raw(id), &known, how.word()))?
        {
            let holder = Some(h);
            if cat.of_one_name(h, id)? {
                tracing::info!(target: "discover", artist = id, namesake = h, source = %known.source, "an artist's list not kept: the id their name was found by is a namesake's");
                return Ok(None);
            }
            tracing::info!(target: "discover", artist = id, holder = ?holder, source = %known.source, "an artist's list not kept: the id their name was found by is another artist's");
            return Ok(holder);
        }
        let listings: Vec<cratarr_discography::discography_catalogue::records::Listing> = listings.into_iter().map(|l| cratarr_discography::discography_catalogue::records::Listing { artist: name.clone(), ..l }).collect();
        // A1.1: of Discogs' list, the records of their own alone (`Catalogue::discogs_own`); what it no longer keeps lets go of its credit.
        let listings = if known.source == "discogs" {
            // What keeps a record not had, as the top gathers it (Records' handle): where it cannot be read, no list is kept, as nothing
            // may be let go of then; where more may have to be kept than is known (P7), no credit goes. A test's bare catalogue has
            // nothing outside it to ask.
            let kept = records.as_ref().map_or_else(|| Ok(Some(std::collections::BTreeSet::new())), |r| r.all_protected())?;
            cat.file().write_blocking(|cat_tx| cat.discogs_own(cat_tx, ArtistId::from_raw(id), listings, cratarr_core::app::moment::now_secs(), kept.as_ref()))?
        } else {
            listings
        };
        cat.file().write_blocking(|cat_tx| cat.keep_artist_rows(cat_tx, ArtistId::from_raw(id), list, &listings, whole))?;
        if sees_bandcamp_only {
            cat.file().write_blocking(|cat_tx| cat.bandcamp_only_seen(cat_tx, ArtistId::from_raw(id), cratarr_core::app::moment::now_secs()))?;
        }
        Ok(None)
    })
    .await??;
    // A1.1.2: their Discogs masters waiting for a type, typed by their main releases in Discogs' turn (background reading's pause
    // holds it), the records of their own made.
    if !cfg!(any(test, feature = "test-utils")) && source.source() == "discogs" && holder.is_none() && !cratarr_store::app::switches::background_paused() {
        // Discogs with the key of whom the read is for (a test's bare catalogue is no one's: asked with none).
        let (cat, dc) = (cat.clone(), told.map(|t| cratarr_records::app::discogs::Discogs::with(t.userdata.clone())).unwrap_or_else(cratarr_records::app::discogs::Discogs::anonymous));
        cratarr_core::run::spawn(async move {
            let read = |m: u64| {
                let (dc, by) = (dc.clone(), by.clone());
                async move { cratarr_records::app::discogs::master_format(&dc, m, by).await }
            };
            if let Err(e) = type_masters(&cat, read, cratarr_core::app::moment::now_secs()).await {
                tracing::info!(target: "discover", "Discogs' masters not typed: {e:#}");
            }
        });
    }
    if let Some(holder) = holder.filter(|_| source.source() == "musicbrainz") {
        let mut all = held_by_all().lock().unwrap_or_else(|p| p.into_inner());
        all.retain(|_, (c, ..)| c.strong_count() > 0);
        all.insert((cat.id(), artist.id), (Arc::downgrade(cat), holder, cratarr_core::app::moment::now_secs()));
    }
    Ok(true)
}

/// An artist's records not had as their page's "Not in your library" asks for them (`missing_albums`; F8: what it reads and what could
/// not be read, so the section never goes silent): the rows; whether a list is being read (`looking`), and from which source now
/// (`reading`, the first in the sources' order); where none is, each source switched off and each whose last read failed (`no_list`,
/// in F1's words: `references::Said`), in the order they are read; none where every source answered.
#[derive(Debug, PartialEq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct ArtistMissing {
    /// The lists' table's place its rows are (LISTS, DEL.5: `artist_records`, kind `record`), as a label's sections name theirs.
    #[cfg_attr(any(test, feature = "test-utils"), ts(as = "String"))]
    pub place: &'static str,
    #[cfg_attr(any(test, feature = "test-utils"), ts(as = "String"))]
    pub kind: &'static str,
    pub albums: Vec<Missing>,
    /// The artist whose list it is (`ar-<n>`), where it is not the one asked about: the name's MusicBrainz id is another artist's
    /// (A2.2), or the page asked by a name (F18).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub artist: Option<String>,
    /// Whether they have a list of their own (Z1): none for "Various Artists", nor for an artist not known here.
    #[serde(skip)]
    pub listed: bool,
    #[serde(flatten)]
    #[cfg_attr(any(test, feature = "test-utils"), ts(flatten))]
    pub read: cratarr_records::app::references::ListRead,
}

impl Default for ArtistMissing {
    fn default() -> Self {
        let (place, kind) = cratarr_domain::artist_rows::LIST_PLACE;
        ArtistMissing { place, kind, albums: Vec::new(), artist: None, listed: false, read: cratarr_records::app::references::ListRead::default() }
    }
}

/// An artist's records the library has none of (C53a), newest first: the rows kept, at once (`Catalogue::missing_of`: by the one
/// had rule, a retired record per OQ16, each album once), while their lists at MusicBrainz, Discogs and Bandcamp are read in the
/// background where old or never read, each kept as records not had; whether any is being read (`looking`), so the page asks
/// again until none is. A source that does not answer is not read this time. No such artist, or one with no list of their own
/// ("Various Artists", MusicBrainz's "[unknown]", Z1: 0.16's rule carried): no list, and none read. What the reads say with it (F8,
/// `ArtistMissing`).
pub async fn missing_albums(cat: Arc<cratarr_store::catalogue::Catalogue>, artist: ArtistId, sources: &[Arc<dyn ArtistList>], by: cratarr_outside::app::outside::By) -> Result<ArtistMissing> {
    missing_at(cat, artist, sources, cratarr_core::app::moment::now_secs(), by).await
}

/// An artist page asked by a name (F18.3; SCENARIOS-DC3 ENT.2, T-DC3-1): a bare name, the artist whose shown name it is (T-NAMES-6;
/// among namesakes C55's first), its list as `?id=` gives it (`artist` its id); else nothing: a name no artist here has is a lookup,
/// never a birth, and a GET asks no source by it (an administrator's typed search does, SCENARIOS-LOOKUPS LK.D8).
pub async fn missing_by_name(cat: Arc<cratarr_store::catalogue::Catalogue>, name: &str, sources: &[Arc<dyn ArtistList>], by: cratarr_outside::app::outside::By) -> Result<ArtistMissing> {
    let name = name.trim().to_string();
    let c = cat.clone();
    match cratarr_core::run::spawn_blocking(move || c.artist_of(&name)).await?? {
        Some(artist) => {
            let mut found = missing_at(cat, ArtistId::from_raw(artist), sources, cratarr_core::app::moment::now_secs(), by).await?;
            found.artist.get_or_insert_with(|| cratarr_domain::ids::served::artist(artist));
            Ok(found)
        }
        None => Ok(ArtistMissing::default()),
    }
}

/// What "Not in your library" says of a list no read has read yet (F1's words beside `off`, `held`, `unanswered`, `none`).
pub const UNREAD: &str = "unread";

/// `missing_albums` at `now`, its lists begun reading as an artist's open's job begins them (`read_lists`), the holder's too where
/// the page is theirs (A2.2): the tests of the reads themselves, which the GET never begins (LK.D4).
#[cfg(any(test, feature = "test-utils"))]
pub async fn missing_reading_at(cat: Arc<cratarr_store::catalogue::Catalogue>, artist: ArtistId, sources: &[Arc<dyn ArtistList>], now: i64, by: cratarr_outside::app::outside::By) -> Result<ArtistMissing> {
    missing_in(cat, artist, sources, now, true, None, by).await
}

/// `missing_reading_at` for `catalogue`, its reads' ends told to its server's pages through `records` (LVA.4): the tests of
/// the telling.
#[cfg(any(test, feature = "test-utils"))]
pub async fn missing_reading_told(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, records: &Arc<cratarr_discography::app::discography_db::DiscographyDb>, artist: ArtistId, sources: &[Arc<dyn ArtistList>], now: i64, by: cratarr_outside::app::outside::By) -> Result<ArtistMissing> {
    let begun_for = BegunFor { userdata: userdata.clone(), records: records.clone() };
    missing_in(catalogue.clone(), artist, sources, now, true, Some(&begun_for), by).await
}

/// `missing_albums` at `now`.
async fn missing_at(cat: Arc<cratarr_store::catalogue::Catalogue>, artist: ArtistId, sources: &[Arc<dyn ArtistList>], now: i64, by: cratarr_outside::app::outside::By) -> Result<ArtistMissing> {
    missing_in(cat, artist, sources, now, false, None, by).await
}

/// `missing_at`, its lists begun reading first where `begin` (`missing_reading_at`'s; the GET's never), their ends told to `told`.
async fn missing_in(
    cat: Arc<cratarr_store::catalogue::Catalogue>,
    artist: ArtistId,
    sources: &[Arc<dyn ArtistList>],
    now: i64,
    begin: bool,
    told: Option<&BegunFor>,
    by: cratarr_outside::app::outside::By,
) -> Result<ArtistMissing> {
    let c = cat.clone();
    let Some((name, refs)) = cratarr_core::run::spawn_blocking(move || c.artist_known(artist)).await?? else { return Ok(ArtistMissing::default()) };
    let read_at: HashMap<String, i64> = refs.iter().filter(|(r, _)| r.kind == "artist").filter_map(|(r, row)| Some((r.source.clone(), row.read_at?))).collect();
    let asked = Arc::new(ArtistAsked::of(artist.number(), name, refs));
    if asked.listless() {
        return Ok(ArtistMissing::default());
    }
    if begin {
        read_lists(&cat, told, &asked, &read_at, sources, now, by.clone());
    }
    // A2.2 (OQ-A2.2 (a)): a name whose MusicBrainz id another artist holds shows that artist's list, whose page it is.
    if let Some(holder) = held_by(&cat, artist, now).filter(|h| *h != artist) {
        let mut theirs = Box::pin(missing_in(cat, holder, sources, now, begin, told, by)).await?;
        theirs.artist = Some(holder.served());
        return Ok(theirs);
    }
    // What the reads say, at one look, before anything else runs (F8).
    let (looking, reading, no_list) = lists_said(by.outside(), &cat, artist, &read_at, sources, now);
    let c = cat.clone();
    let rows = cratarr_core::run::spawn_blocking(move || c.not_had_of(artist)).await??;
    let mut out: Vec<Missing> = rows.into_iter().map(|n| Missing::of_not_had(n, &asked.name)).collect();
    shown_missing(&cat, &mut out).await;
    newest_first(&mut out);
    Ok(ArtistMissing { albums: out, listed: true, read: cratarr_records::app::references::ListRead { looking, reading, no_list }, ..ArtistMissing::default() })
}

/// `missing`, `artist`'s, with those of their records that are asked for (`asked`, the open requests' records) back on it where the
/// list leaves them out for another pressing the house has (`had_as_listed`): a request asks for its own edition (R26, N8), so by the
/// strict rule (`Catalogue::missing_of`) the record is not had while it stands. None for an artist with no list of their own (Z1).
pub async fn with_asked(cat: Arc<cratarr_store::catalogue::Catalogue>, artist: ArtistId, mut missing: ArtistMissing, asked: Vec<i64>) -> Result<ArtistMissing> {
    if asked.is_empty() || !missing.listed {
        return Ok(missing);
    }
    let c = cat.clone();
    let wanted = cratarr_core::run::spawn_blocking(move || -> Result<Vec<Missing>> {
        // As merged now: a request names the record it was made for.
        let asked: std::collections::BTreeSet<i64> = c.requested(&asked)?.into_values().map(|q| q.row.id).collect();
        Ok(c.missing_of(artist)?.into_iter().filter(|q| asked.contains(&q.row.id)).map(Missing::of).collect())
    })
    .await??;
    let mut back: Vec<Missing> = wanted.into_iter().filter(|m| !missing.albums.iter().any(|a| a.record == m.record)).collect();
    shown_missing(&cat, &mut back).await;
    missing.albums.extend(back);
    newest_first(&mut missing.albums);
    Ok(missing)
}

/// An artist's page's order: newest first, one year's by title.
fn newest_first(albums: &mut [Missing]) {
    albums.sort_by(|a, b| b.year.cmp(&a.year).then_with(|| a.title.cmp(&b.title)));
}

/// What an artist's list reads say at `now`, at one look (F8): whether one is being read (`looking`) and the first such in the
/// sources' order (`reading`); where none is, each source switched off and each whose last read failed, in F1's words
/// (`references::Said`), in the sources' order; none where every source answered.
fn lists_said(outside: &cratarr_outside::app::outside::Outside, cat: &Arc<cratarr_store::catalogue::Catalogue>, artist: ArtistId, read_at: &HashMap<String, i64>, sources: &[Arc<dyn ArtistList>], now: i64) -> (bool, Option<&'static str>, Option<Vec<cratarr_records::app::references::Said>>) {
    use cratarr_records::app::references::{Outcome, Said};
    let all = readings().lock().unwrap_or_else(|p| p.into_inner());
    let state = |source: &'static str| all.get(&(cat.id(), artist.number(), source)).copied();
    if let Some(source) = sources.iter().filter(|s| s.on()).map(|s| s.source()).find(|&s| matches!(state(s), Some(Reading::Now))) {
        return (true, Some(source), None);
    }
    let said: Vec<Said> = sources
        .iter()
        .filter_map(|s| match state(s.source()) {
            _ if !s.on() => Some(Said::of(outside, s.source(), Outcome::Off, now)),
            Some(Reading::Failed(_, outcome)) => Some(Said::of(outside, s.source(), outcome, now)),
            // Never read: its list not read yet (LK.D4, ENT.14: the artist's open reads it, never this GET).
            None if !read_at.contains_key(s.source()) => Some(Said { source: s.source(), said: UNREAD, until: None }),
            _ => None,
        })
        .collect();
    (false, None, (!said.is_empty()).then_some(said))
}

/// An album's Bandcamp page by a link alone (SCENARIOS-DC3 ENT.15, ENT.16; SCENARIOS-LOOKUPS LK.D1 (f)): the page a record holding the
/// release group holds as a link (never one a search found), else none. Reads what is kept: nothing asked, Discover's own memory of
/// what its search found not read. Blocking.
pub fn bandcamp_page_held(cat: &cratarr_store::catalogue::Catalogue, release_group: &str) -> Result<Option<String>> {
    for subject in cat.subject_of(&cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", release_group.trim()))? {
        let page = cat.references_of(&subject)?.into_iter().find(|(r, row)| r.source == "bandcamp" && r.kind == "album" && row.how != "search").map(|(r, _)| r.value);
        if page.is_some() {
            return Ok(page);
        }
    }
    Ok(None)
}

/// Every record not had of the library's artists (Insights › Discovery › Missing albums, 0.9.3; C53b: one query,
/// `Catalogue::missing_everywhere`), newest first, as their pages list them; and how many of those artists have a list read.
pub async fn all_missing(cat: Arc<cratarr_store::catalogue::Catalogue>) -> Result<(Vec<Missing>, usize)> {
    let (c, pages) = (cat.clone(), cat.clone());
    let (rows, artists) = cratarr_core::run::spawn_blocking(move || c.missing_everywhere()).await??;
    let named: std::collections::BTreeSet<i64> = rows.iter().filter(|(_, n)| matches!(n, cratarr_discography::discography_catalogue::artist_rows::NotHad::Row(_))).map(|(a, _)| *a).collect();
    let names: HashMap<i64, String> = cratarr_core::run::spawn_blocking(move || -> Result<HashMap<i64, String>> {
        named.into_iter().map(|a| Ok((a, cat.artist_known(ArtistId::from_raw(a))?.map(|(n, _)| n).unwrap_or_default()))).collect()
    })
    .await??;
    let mut out: Vec<Missing> = rows.into_iter().map(|(a, n)| Missing::of_not_had(n, names.get(&a).map_or("", String::as_str))).collect();
    shown_missing(&pages, &mut out).await;
    out.sort_by(|a, b| b.year.cmp(&a.year).then_with(|| a.artist.cmp(&b.artist)).then_with(|| a.title.cmp(&b.title)));
    Ok((out, artists))
}

/// Missing rows' Bandcamp pages as a list shows them (G1, CN4): the list's pages at one read.
async fn shown_missing(cat: &Arc<cratarr_store::catalogue::Catalogue>, rows: &mut [Missing]) {
    let pages = cratarr_outside::bandcamp::shown_each(std::sync::Arc::new(cratarr_discography::discography_catalogue::bandcamp_pages::Pages(cat.clone())), rows.iter_mut().map(|m| m.bandcamp.take()).collect()).await;
    for (m, page) in rows.iter_mut().zip(pages) {
        m.bandcamp = page;
    }
}

/// An album left out of Discover (Insights › Discovery › Discovery exclusions, 0.9.3): Not interested (`no`) or
/// hidden, and when.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "DiscoverExcluded"))]
pub struct Excluded {
    pub key: String,
    pub album: String,
    pub artist: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub year: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub cover: Option<String>,
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "\"no\" | \"hidden\""))]
    pub how: String,
    pub at: i64,
}

/// An artist left out of Discover: twice Not interested.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
pub struct LeftOutArtist {
    pub artist: String,
    pub key: String,
    pub at: i64,
}

/// What Discover's exclusions answer: the albums left out and the artists.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "DiscoverExclusions"))]
pub struct Exclusions {
    pub albums: Vec<Excluded>,
    pub artists: Vec<LeftOutArtist>,
}

/// The account's Discover exclusions, the newest first: each album with its names (kept with the answer since 0.9.3;
/// an older one's from the last look where it is still there, else its key's own words), and the artists left out.
pub fn exclusions(userdata: &cratarr_store::userdata::UserData, account: &str) -> Result<(Vec<Excluded>, Vec<LeftOutArtist>)> {
    let rows = userdata.discover_exclusions(&AccountId::from_raw(account) /* I2: records next */)?;
    let last: HashMap<AlbumKey, Suggestion> = userdata
        .discover_found(&AccountId::from_raw(account) /* I2: records next */)?
        .and_then(|(_, json)| serde_json::from_str::<Found>(&json).ok())
        .map(|f| f.albums.into_iter().map(|s| (s.key.clone(), s)).collect())
        .unwrap_or_default();
    let (artist_rows, rows): (Vec<_>, Vec<_>) = rows.into_iter().partition(|r| r.answer == ARTIST_ANSWER);
    let albums: Vec<Excluded> = rows
        .iter()
        .map(|r| {
            let s = last.get(&AlbumKey::from_raw(r.key.as_str()));
            let (from_key_artist, from_key_album) = r.key.split_once('|').map_or(("", "Unknown album"), |(a, b)| (a, b));
            Excluded {
                key: r.key.clone(),
                album: r.name.clone().or_else(|| s.map(|s| s.album.clone())).unwrap_or_else(|| from_key_album.to_string()),
                artist: r.artist.clone().or_else(|| s.map(|s| s.artist.clone())).unwrap_or_else(|| from_key_artist.to_string()),
                year: r.year.or_else(|| s.and_then(|s| s.year)),
                cover: r.cover.clone().or_else(|| s.and_then(|s| s.cover.clone())),
                how: r.answer.clone(),
                at: r.at,
            }
        })
        .collect();
    // Twice Not interested: the artist is left out (as `discover_answered` decides).
    let mut by_artist: HashMap<&str, (usize, i64, String)> = HashMap::new();
    for (r, a) in rows.iter().zip(&albums).filter(|(r, _)| r.answer == "no") {
        let e = by_artist.entry(r.artist_key.as_str()).or_insert((0, 0, a.artist.clone()));
        e.0 += 1;
        if r.at > e.1 {
            (e.1, e.2) = (r.at, a.artist.clone());
        }
    }
    let mut artists: Vec<LeftOutArtist> =
        by_artist.into_iter().filter(|(_, (n, _, _))| *n >= 2).map(|(k, (_, at, name))| LeftOutArtist { artist: name, key: k.to_string(), at }).collect();
    // Said no to as an artist: once, with the name it was said to.
    for r in artist_rows {
        if !artists.iter().any(|a| a.key == r.artist_key) {
            artists.push(LeftOutArtist { artist: r.artist.clone().unwrap_or_else(|| r.artist_key.clone()), key: r.artist_key.clone(), at: r.at });
        }
    }
    artists.sort_by_key(|a| std::cmp::Reverse(a.at));
    Ok((albums, artists))
}

/// An exclusion taken back, any time (as its Undo): an album (`key`) or an artist (`artist`, their key).
pub fn take_back(userdata: &cratarr_store::userdata::UserData, account: &AccountId, key: Option<&str>, artist: Option<&str>) -> Result<()> {
    if let Some(k) = key.filter(|k| !k.is_empty()) {
        userdata.file().write_blocking(|ud_tx| userdata.unanswer_discover(ud_tx, &AccountId::from_raw(account.as_str()) /* I2: records next */, k))?;
    }
    if let Some(a) = artist.filter(|a| !a.is_empty()) {
        userdata.file().write_blocking(|ud_tx| userdata.unanswer_discover_artist(ud_tx, &AccountId::from_raw(account.as_str()) /* I2: records next */, a))?;
    }
    Ok(())
}

/// How long a query's answer from MusicBrainz is kept (in memory): the page asks again as it is typed and opened.
const MB_SEARCH_KEEP: i64 = 600;

/// One of MusicBrainz's searches (`release-group`, `artist`) for the words, kept a few minutes in memory by itself: where the next
/// question fails, this one is not asked again.
async fn musicbrainz_search(kind: &'static str, text: &str, limit: usize, by: cratarr_outside::app::outside::By) -> Result<serde_json::Value> {
    use std::sync::{Mutex, OnceLock};
    static KEPT: OnceLock<Mutex<HashMap<String, (i64, serde_json::Value)>>> = OnceLock::new();
    let kept = || KEPT.get_or_init(Default::default).lock().unwrap_or_else(|p| p.into_inner());
    let (key, now) = (format!("{kind} {text}@{limit}"), cratarr_core::app::moment::now_secs());
    if let Some((_, answer)) = kept().get(&key).filter(|(at, _)| now - at < MB_SEARCH_KEEP).cloned() {
        return Ok(answer);
    }
    let mut url = reqwest::Url::parse(&format!("{}/{kind}", mb_ws(&by)))?;
    url.query_pairs_mut().append_pair("query", text).append_pair("fmt", "json").append_pair("limit", &limit.to_string());
    let answer: serde_json::Value = cratarr_outside::app::musicbrainz::get(url, by).await?.error_for_status()?.json().await?;
    let mut all = kept();
    all.retain(|_, (at, _)| now - *at < MB_SEARCH_KEEP);
    all.insert(key, (now, answer.clone()));
    Ok(answer)
}

/// MusicBrainz's release groups and artists for the words (0.9.3; C57's Beyond), its surest first, none marked: what is here is
/// the caller's to say. Each kept a few minutes per query, in memory: a cache, which makes nothing. Two MusicBrainz calls, a second
/// apart.
pub async fn musicbrainz_found(q: &str, limit: usize, by: cratarr_outside::app::outside::By) -> Result<(Vec<FoundAlbum>, Vec<FoundArtist>)> {
    let words = cratarr_domain::search::asked(q);
    if words.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let limit = limit.clamp(1, 50);
    let text = words.join(" ");
    let rg = musicbrainz_search("release-group", &text, limit, by.clone()).await?;
    let ar = musicbrainz_search("artist", &text, limit, by).await?;
    let credit = |g: &serde_json::Value| {
        g["artist-credit"].as_array().map(|c| c.iter().map(|x| format!("{}{}", x["name"].as_str().unwrap_or_default(), x["joinphrase"].as_str().unwrap_or_default())).collect::<String>()).unwrap_or_default()
    };
    let mut albums: Vec<(u64, FoundAlbum)> = rg["release-groups"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let id = g["id"].as_str()?.to_string();
            Some((
                g["score"].as_u64().unwrap_or(0),
                FoundAlbum {
                    cover: format!("/api/covers/release-group/{id}"),
                    title: g["title"].as_str()?.to_string(),
                    artist: credit(g),
                    year: g["first-release-date"].as_str().and_then(|d| d.get(..4)?.parse().ok()),
                    kind: g["primary-type"].as_str().map(str::to_string),
                    release_group: id,
                    have: false,
                },
            ))
        })
        .collect();
    albums.sort_by_key(|a| std::cmp::Reverse(a.0));
    let (whole, first) = cratarr_domain::search::whole_among(albums.iter().map(|(_, a)| (a.artist.as_str(), a.title.as_str())), &cratarr_domain::search::words(q));
    tracing::info!(target: "beyond", source = "MusicBrainz", rows = albums.len(), whole, first = first.unwrap_or(0), "a search's answer");
    let mut artists: Vec<(u64, FoundArtist)> = ar["artists"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            Some((
                a["score"].as_u64().unwrap_or(0),
                FoundArtist {
                    mbid: a["id"].as_str()?.to_string(),
                    name: a["name"].as_str()?.to_string(),
                    disambiguation: a["disambiguation"].as_str().filter(|d| !d.is_empty()).map(str::to_string),
                    have: false,
                },
            ))
        })
        .collect();
    artists.sort_by_key(|a| std::cmp::Reverse(a.0));
    Ok((albums.into_iter().map(|x| x.1).collect(), artists.into_iter().map(|x| x.1).collect()))
}

/// Whether a card Discover answers (as `mark_cards` marked it) is left out by the switches on (`on`, Discover's, `door_switches`): the
/// one engine's answer (LK4), the card read as Discover's switches name it: its sources, its artist one of the account's favourites
/// (`favourite`), had (its artist not new to the library), playable (a Bandcamp page), requested (marked, or a request waiting or
/// approved: `asked`).
pub fn left_out(card: &Suggestion, on: &[String], favourite: bool, asked: bool) -> bool {
    use cratarr_rules::lists;
    let is = lists::Card {
        sources: &card.sources,
        favourite,
        had: !card.new_artist,
        playable: card.bandcamp.is_some(),
        requested: card.request.is_some() || asked,
    };
    let discover = lists::kind("discover").expect("Discover's kind is in the one table");
    lists::leaves_out(discover, on, |k| lists::discover_is(k, &is, on)).unwrap_or(false)
}

/// What was found last for the account, the albums answered since left out.
pub fn kept(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &cratarr_store::userdata::UserData, account: &str) -> Result<Option<Found>> {
    let Some((_, json)) = userdata.discover_found(&AccountId::from_raw(account) /* I2: records next */)? else { return Ok(None) };
    let mut found: Found = serde_json::from_str(&json).unwrap_or_default();
    let (answered, no_artists, everywhere) = leaves_out(catalogue, userdata, account)?;
    found.albums.retain(|s| !answered.contains(s.key.as_str()) && !no_artists.contains(&s.artist_key) && !excluded_everywhere(s, &everywhere));
    // A look kept before 0.9 said ", which you play" after each reason: read without it.
    for w in found.albums.iter_mut().flat_map(|s| s.why.iter_mut()) {
        if let Some(short) = w.strip_suffix(", which you play") {
            *w = short.to_string();
        }
    }
    let on = cratarr_store::app::switches::is_on(cratarr_store::app::switches::MUSICBRAINZ);
    found.notes.extend(super::owed::follows(&found.albums, super::owed::looks_now(&AccountId::from_raw(account)), on));
    modes(&mut found, &fresh_since());
    // G1, CN4: its pages as every reader of the look shows them (Discover, search's Suggested, the radio).
    cratarr_outside::bandcamp::shown_all(&cratarr_discography::discography_catalogue::bandcamp_pages::Pages(catalogue.as_ref()), found.albums.iter_mut().map(|s| &mut s.bandcamp));
    Ok(Some(found))
}

/// Whose services the account uses: ListenBrainz as it scrobbles (on, not stopped); Last.fm as it scrobbles, signed in,
/// else the user and key its import kept (decision 0067).
pub fn who(userdata: &Arc<cratarr_store::userdata::UserData>, account: &str) -> Result<Who> {
    let ud = userdata;
    let targets = ud.scrobble_targets(&AccountId::from_raw(account) /* I2: records next */)?;
    let on = |t: &str| targets.iter().find(|x| x.target.as_str() == t && x.on && x.broken.is_none()).map(|x| x.name.clone()).filter(|n| !n.is_empty());
    // As it scrobbles, else the user its import keeps (the owner, 2026-10-24).
    let listenbrainz = on(cratarr_listening::app::scrobble::LISTENBRAINZ).or(ud.import_choice(&format!("listenbrainz:{account}"))?.filter(|u| !u.is_empty()));
    let signed = ud
        .scrobble_secret(&AccountId::from_raw(account) /* I2: records next */, cratarr_listening::app::scrobble::LASTFM)?
        .and_then(|s| serde_json::from_str::<cratarr_listening::app::scrobble::Secret>(&s).ok())
        .and_then(|s| Some(Auth { key: s.api_key?, signed: Some((s.session?, s.api_secret?)), source: cratarr_outside::app::outside::Source::LastFmAccount }));
    let kept = ud.import_choice(&format!("lastfm:{account}"))?.and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok());
    let kept_user = kept.as_ref().and_then(|k| k["user"].as_str()).filter(|u| !u.is_empty()).map(str::to_string);
    let lastfm = match (on(cratarr_listening::app::scrobble::LASTFM), signed) {
        (Some(user), Some(auth)) => Some((user, auth)),
        _ => kept.as_ref().and_then(|k| Some((kept_user.clone()?, Auth { key: k["key"].as_str()?.to_string(), signed: None, source: cratarr_outside::app::outside::Source::LastFmAccount }))),
    };
    let server_lastfm = server_lastfm_key(ud)?.map(|key| Auth { key, signed: None, source: cratarr_outside::app::outside::Source::LastFm });
    Ok(Who { listenbrainz, lastfm, server_lastfm })
}

/// A Last.fm API key as Last.fm gives them: 32 hexadecimal digits.
pub fn lastfm_key_ok(key: &str) -> bool {
    key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Lidarr, where it is connected and switched on: Want fetches through it.
/// What Want adds an album with: Lidarr's choices in Connections.
pub fn add_with<H: RecordsHost + ?Sized>(app: &H) -> cratarr_fetchers::lidarr::AddWith {
    let cfg = app.lidarr_config();
    cratarr_fetchers::lidarr::AddWith {
        quality: cfg.as_ref().and_then(|c| c.quality_profile),
        metadata: cfg.as_ref().and_then(|c| c.metadata_profile),
        root: cfg.and_then(|c| c.root_folder),
    }
}

pub fn lidarr<H: RecordsHost + ?Sized>(app: &H) -> Option<cratarr_fetchers::lidarr::Lidarr> {
    app.lidarr()
}

/// Looks up the account's suggestions as a task (`app::tasks`), its result the `Found`.
pub fn start<H: RecordsHost + ?Sized>(app: &Arc<H>, library: Arc<cratarr_index::serve::library::Library>, catalogue: Arc<cratarr_store::catalogue::Catalogue>, userdata: Arc<cratarr_store::userdata::UserData>, data_dir: Option<std::path::PathBuf>, account: &str, who: Who) -> Result<cratarr_runner::Task, String> {
    let (cat, a, artists) = (app.library().catalogue(), account.to_string(), app.artists().clone());
    let records = app.records().clone().ok_or_else(|| "Cratarr's own library is not open".to_string())?;
    cratarr_runner::spawn(KIND, account, false, move |h| async move {
        let job = *h.job();
        let progress = move |name: &str, done: u64, total: Option<u64>| h.step(name, done, total);
        look(&library, &catalogue, &userdata, &data_dir, &records, cat, &a, &who, artists, &progress, job, None).await
    })
}

/// The Bandcamp pages a look by night left (LOOK-5, BC-1), read as the account opens Discover, as a task of a look's kind (`KIND`): its
/// cards' artists' accounts, as any look reads them (LOOK-4), and nothing else asked. The look is theirs from then on. Its result: how
/// many cards were given a page.
pub fn start_pages<H: RecordsHost + ?Sized>(app: &Arc<H>, catalogue: Arc<cratarr_store::catalogue::Catalogue>, userdata: Arc<cratarr_store::userdata::UserData>, account: &str) -> Result<cratarr_runner::Task, String> {
    let a = AccountId::from_raw(account);
    let records = app.records().clone().ok_or_else(|| "Cratarr's own library is not open".to_string())?;
    cratarr_runner::spawn(KIND, account, false, move |h| async move {
        let by = cratarr_outside::app::outside::By::job(records.outside(), h.job());
        let (ud, of) = (userdata.clone(), a.clone());
        let Some((at, json)) = cratarr_core::run::spawn_blocking(move || ud.discover_found(&of)).await?? else { return Ok(0) };
        let mut found: Found = serde_json::from_str(&json)?;
        let told = BegunFor { userdata: userdata.clone(), records: records.clone() };
        let progress = move |name: &str, done: u64, total: Option<u64>| h.step(name, done, total);
        let gave = super::linked::paged(&mut found.albums, &catalogue, Some(&told), &progress, &by).await?;
        on_bandcamp(&mut found.albums);
        found.nights = 0;
        keep_found(&userdata, a.as_str(), &found, Some(at)).await?;
        Ok(gave)
    })
}

/// Hide (the owner, 2026-10-24: "hide suggestions without disliking"): it leaves the list and never comes back, and
/// says nothing of its artist (only Not interested counts towards leaving an artist out). Its undo token.
pub fn hide(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &cratarr_store::userdata::UserData, account: &AccountId, key: &AlbumKey) -> Result<String> {
    answer(catalogue, userdata, account.as_str(), key, "hidden")
}

/// Not interested (decision 0069): it never comes back, and an artist said no to twice is left out. Its undo token.
pub fn not_interested(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &cratarr_store::userdata::UserData, account: &AccountId, key: &AlbumKey) -> Result<String> {
    answer(catalogue, userdata, account.as_str(), key, "no")
}

/// What an artist's Not interested is kept as: an answer of its own, keyed by the artist.
pub const ARTIST_ANSWER: &str = "artist";
const ARTIST_KEY: &str = "artist:";

/// Not interested in an artist (the owner, 2026-10-29): they and every record of theirs leave Discover for good, in
/// every mode, as two albums' Not interested does. `name` as the page shows it. Its undo token.
pub fn artist_not_interested(userdata: &cratarr_store::userdata::UserData, account: &AccountId, name: &str) -> Result<String> {
    let artist = loose(name.trim());
    anyhow::ensure!(!artist.is_empty(), "Which artist?");
    let key = format!("{ARTIST_KEY}{artist}");
    userdata.file().write_blocking(|ud_tx| userdata.answer_discover(ud_tx, &AccountId::from_raw(account.as_str()) /* I2: records next */, &key, &artist, ARTIST_ANSWER))?;
    userdata.file().write_blocking(|ud_tx| userdata.name_discover_answer(ud_tx, &AccountId::from_raw(account.as_str()) /* I2: records next */, &key, name.trim(), name.trim(), None, None))?;
    Ok(format!("{UNDO}{ARTIST_ANSWER}:{key}"))
}

/// A suggestion of the account's by its key: the look's, else Around's (0.9.7).
pub fn suggestion(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &cratarr_store::userdata::UserData, account: &str, key: &AlbumKey) -> Result<Option<Suggestion>> {
    if let Some(s) = kept(catalogue, userdata, account)?.and_then(|f| f.albums.into_iter().find(|s| s.key == *key)) {
        return Ok(Some(s));
    }
    Ok(super::around_records::suggestions(userdata, account)?.into_iter().find(|s| s.key == *key))
}

fn answer(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &cratarr_store::userdata::UserData, account: &str, key: &AlbumKey, answer: &str) -> Result<String> {
    let s = suggestion(catalogue, userdata, account, key)?.context("That suggestion is gone; look again")?;
    userdata.file().write_blocking(|ud_tx| userdata.answer_discover(ud_tx, &AccountId::from_raw(account) /* I2: records next */, s.key.as_str(), &s.artist_key, answer))?;
    // Its names kept with it, for Insights' Discovery exclusions (0.9.3).
    userdata.file().write_blocking(|ud_tx| userdata.name_discover_answer(ud_tx, &AccountId::from_raw(account) /* I2: records next */, s.key.as_str(), &s.album, &s.artist, s.year, s.cover.as_deref()))?;
    Ok(format!("{UNDO}{answer}:{}", key.as_str()))
}

/// Discover's undo tokens (the one undo, decision 0026; the owner, 2026-10-24: "like all our actions, there should be
/// an undo"): `du:<answer>:<key>` takes the answer back, `dr:<answer>:<key>` gives it again. The signed-in account's own.
pub const UNDO: &str = "du:";
const REDO: &str = "dr:";

/// A Discover token undone or redone for `account`: the token that reverses it.
pub fn undo(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &cratarr_store::userdata::UserData, account: &str, token: &str) -> Result<String> {
    let (back, rest) = match (token.strip_prefix(UNDO), token.strip_prefix(REDO)) {
        (Some(r), _) => (true, r),
        (_, Some(r)) => (false, r),
        _ => anyhow::bail!("Not Discover's undo"),
    };
    let (answer, key) = rest.split_once(':').context("Not Discover's undo")?;
    anyhow::ensure!(answer == "no" || answer == "hidden" || answer == ARTIST_ANSWER, "Not Discover's undo");
    if back {
        userdata.file().write_blocking(|ud_tx| userdata.unanswer_discover(ud_tx, &AccountId::from_raw(account) /* I2: records next */, key))?;
        Ok(format!("{REDO}{answer}:{key}"))
    } else if answer == ARTIST_ANSWER {
        let artist = key.strip_prefix(ARTIST_KEY).context("Not Discover's undo")?;
        userdata.file().write_blocking(|ud_tx| userdata.answer_discover(ud_tx, &AccountId::from_raw(account) /* I2: records next */, key, artist, ARTIST_ANSWER))?;
        Ok(format!("{UNDO}{answer}:{key}"))
    } else {
        self::answer(catalogue, userdata, account, &AlbumKey::from_raw(key), answer)
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_discography::discography_catalogue::records::Listing;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_records::app::discover::FoundBy;
    use cratarr_records::app::discover::testing::THEIR_GROUPS;
    use cratarr_records::app::discover::testing::THEIR_PAGES;
    use cratarr_records::app::discover::testing::THEIR_TITLES;
    use cratarr_discography::discography_catalogue::CatalogueArtistLists;
    use crate::discover_catalogue::DiscoverCatalogue;

    /// Their Discogs list kept as `read_one` keeps it (A1.1; ENT.14 (e): as their list rows): the titles of their own alone.
    pub fn kept(cat: &Catalogue, artist: i64, rows: &[cratarr_records::app::discogs::Listed], protected: &std::collections::BTreeSet<i64>) -> Vec<String> {
        let listings: Vec<Listing> = rows.iter().map(discogs_listing).map(|l| Listing { artist: "Kite Theory".into(), ..l }).collect();
        let own = cat.file().write_blocking(|cat_tx| cat.discogs_own(cat_tx, ArtistId::from_raw(artist), listings, cratarr_core::app::moment::now_secs(), Some(protected))).unwrap();
        cat.file().write_blocking(|cat_tx| cat.keep_artist_rows(cat_tx, ArtistId::from_raw(artist), "discogs", &own, true)).unwrap();
        own.into_iter().map(|l| l.title).collect()
    }

    /// What their page's "Not in your library" lists (records not had and list rows).
    pub fn not_had(cat: &Catalogue, artist: i64) -> Vec<cratarr_discography::discography_catalogue::artist_rows::NotHad> {
        cat.not_had_of(ArtistId::from_raw(artist)).unwrap()
    }

    pub fn titles(cat: &Catalogue, artist: i64) -> Vec<String> {
        let mut t: Vec<String> = not_had(cat, artist).iter().map(|n| n.title().to_string()).collect();
        t.sort();
        t
    }

    pub fn c(album: &str, artist: &str, rg: Option<&str>, source: &'static str, why: &str, score: f64) -> Candidate {
        Candidate { album: album.into(), artist: artist.into(), release_group: rg.map(Into::into), source, why: why.into(), score, ..Candidate::default() }
    }

    /// A source of the test's own: its answer for every artist.
    pub(super) struct Stub(pub &'static str, pub fn(&ArtistAsked) -> Result<ListRead>);

    impl ArtistList for Stub {
        fn source(&self) -> &'static str {
            self.0
        }

        fn read<'a>(&'a self, a: &'a ArtistAsked, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, ListRead> {
            let answer = (self.1)(a);
            Box::pin(async move { answer })
        }
    }

    /// The list once no read runs: `looking` must end (a test fails rather than waits for good).
    pub async fn settled(cat: &Arc<Catalogue>, artist: ArtistId, sources: &[Arc<dyn ArtistList>]) -> Vec<Missing> {
        for _ in 0..500 {
            let m = missing_reading_at(cat.clone(), artist, sources, cratarr_core::app::moment::now_secs(), cratarr_outside::app::outside::By::for_tests()).await.unwrap();
            if !m.read.looking {
                return m.albums;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("still looking")
    }

    pub(super) const THEIR_ARTIST: &str = "00000000-0000-4000-8000-000000002100";

    /// Two albums of theirs the library has, untagged (staging's had halves of the doubles): MusicBrainz's group and Bandcamp's page
    /// of the one, Bandcamp's page alone of the other.
    pub(super) const KYVERDALE_GROUP: &str = "00000000-0000-4000-8000-000000002105";

    pub(super) const KYVERDALE_PAGE: &str = "https://kitetheory.bandcamp.com/album/kyverdale-road";

    pub(super) const CAMBIO_PAGE: &str = "https://kitetheory.bandcamp.com/album/cambio-wechsel";

    /// MusicBrainz's list of Kite Theory as the finding has it: three albums and an EP, "Answered", whose Discogs master MusicBrainz
    /// links; and "Kyverdale Road".
    fn their_musicbrainz_list() -> Vec<Listing> {
        THEIR_TITLES
            .iter()
            .zip(THEIR_GROUPS)
            .chain([(&"Kyverdale Road", KYVERDALE_GROUP)])
            .map(|(title, group)| {
                let answered = *title == "Answered";
                let refs = std::iter::once(Ref::new("musicbrainz", "release-group", group)).chain(answered.then(|| Ref::new("discogs", "master", "3204"))).collect();
                Listing { title: title.to_string(), kind: Some(if answered { "ep" } else { "album" }.into()), refs, ..Listing::default() }
            })
            .collect()
    }

    /// Bandcamp's list of them: the same four, "Answered" as "Answered EP", "Kyverdale Road" and "Cambio Wechsel", each with its page
    /// and no kind, as `BandcampList` reads it.
    fn their_bandcamp_list() -> Vec<Listing> {
        ["Fourth: The Golden Eagle", "The Curved Line", "Break Synonyms", "Answered EP", "Kyverdale Road", "Cambio Wechsel"]
            .iter()
            .zip(THEIR_PAGES.into_iter().chain([KYVERDALE_PAGE, CAMBIO_PAGE]))
            .map(|(title, page)| Listing { title: title.to_string(), refs: vec![Ref::new("bandcamp", "album", page)], ..Listing::default() })
            .collect()
    }

    pub fn their_musicbrainz() -> Arc<dyn ArtistList> {
        Arc::new(Stub("musicbrainz", |_| Ok(Some((Ref::new("musicbrainz", "artist", THEIR_ARTIST), Some(FoundBy::Search), their_musicbrainz_list())))))
    }

    pub fn their_bandcamp() -> Arc<dyn ArtistList> {
        Arc::new(Stub("bandcamp", |_| Ok(Some((Ref::new("bandcamp", "artist", "https://kitetheory.bandcamp.com"), Some(FoundBy::Search), their_bandcamp_list())))))
    }

    /// A source of the test's own as the server's are: on or off as its connection is switched, keeping what it is asked, its answer
    /// for every artist.
    pub struct Asking(pub &'static str, pub Arc<std::sync::Mutex<Vec<&'static str>>>, pub fn() -> Result<ListRead>);

    impl ArtistList for Asking {
        fn source(&self) -> &'static str {
            self.0
        }

        fn on(&self) -> bool {
            use cratarr_store::{
                app::switches::BANDCAMP, app::switches::DISCOGS, app::switches::is_on, app::switches::MUSICBRAINZ,
            };
            is_on(match self.0 {
                "musicbrainz" => MUSICBRAINZ,
                "discogs" => DISCOGS,
                _ => BANDCAMP,
            })
        }

        fn read<'a>(&'a self, _: &'a ArtistAsked, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, ListRead> {
            self.1.lock().unwrap().push(self.0);
            let answer = (self.2)();
            Box::pin(async move { answer })
        }
    }
}

#[cfg(test)]
mod missing_tests {
    use super::*;
    use super::testing::{Asking, Stub, settled, THEIR_ARTIST, their_musicbrainz, their_bandcamp};
    use cratarr_records::app::discover::testing::their_had;
    use cratarr_records::app::discover::testing::count_records;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_discography::discography_catalogue::records::Listing;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_records::app::discover::FoundBy;
    use cratarr_records::app::discover::LIST_RETRY_SECS;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueArtistLists, CatalogueReferences};

    const GROUP_1: &str = "00000000-0000-4000-8000-000000000170";
    const GROUP_2: &str = "00000000-0000-4000-8000-000000000171";

    /// A source that never answers.
    struct Silent;

    impl ArtistList for Silent {
        fn source(&self) -> &'static str {
            "discogs"
        }

        fn read<'a>(&'a self, _: &'a ArtistAsked, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, ListRead> {
            Box::pin(std::future::pending())
        }
    }

    fn listing(title: &str, refs: &[(&str, &str, &str)]) -> Listing {
        Listing { title: title.into(), kind: Some("album".into()), year: Some(2019), refs: refs.iter().map(|(s, k, v)| Ref::new(s, k, v)).collect(), ..Listing::default() }
    }

    /// C53a: an artist's three lists are one list: a record MusicBrainz and Discogs both list (by its master, which MusicBrainz
    /// links) is one row, and so is Bandcamp's album of the same title, which links to nothing; each source read, its time kept.
    #[tokio::test]
    async fn one_list() {
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let sources: Vec<Arc<dyn ArtistList>> = vec![
            Arc::new(Stub("musicbrainz", |_| {
                let rows = vec![listing("Night Walks", &[("musicbrainz", "release-group", GROUP_1), ("discogs", "master", "3001")]), listing("Paper Kites", &[("musicbrainz", "release-group", GROUP_2)])];
                Ok(Some((Ref::new("musicbrainz", "artist", "00000000-0000-4000-8000-000000000270"), Some(FoundBy::Search), rows)))
            })),
            Arc::new(Stub("discogs", |_| Ok(Some((Ref::new("discogs", "artist", "9001"), Some(FoundBy::Search), vec![listing("Night Walks", &[("discogs", "master", "3001")]), listing("Undertow", &[("discogs", "master", "3003")])]))))),
            Arc::new(Stub("bandcamp", |_| {
                let rows = vec![listing("Night Walks", &[("bandcamp", "album", "https://kitetheory.bandcamp.com/album/night-walks")])];
                Ok(Some((Ref::new("bandcamp", "artist", "https://kitetheory.bandcamp.com"), Some(FoundBy::Search), rows)))
            })),
        ];
        let mut titles: Vec<String> = settled(&cat, ArtistId::from_raw(artist), &sources).await.into_iter().map(|m| m.title).collect();
        titles.sort();
        assert_eq!(titles, ["Night Walks", "Paper Kites", "Undertow"]);
        let known = cat.artist_known(ArtistId::from_raw(artist)).unwrap().unwrap().1;
        assert_eq!(known.iter().filter(|(_, row)| row.read_at.is_some()).count(), 3, "each list read, its time kept: {known:?}");
    }

    /// RT01, Z4 with ENT.14 (e): Bandcamp's list (O4: its search box's first answers) sees the record it lists, as every list an
    /// artist page reads does (the owner's rule: an artist page's reads refresh what they show); the list keeps its row as a row,
    /// making no record; the artist's MusicBrainz list sees their record only Bandcamp knows too. The record is one an open made
    /// (C56), the only way a row becomes a record. Changed by design (3a-5): the list made the record before.
    #[tokio::test]
    async fn a_bandcamp_list_sees_what_it_lists() {
        const PAGE: &str = "https://kitetheory.bandcamp.com/album/night-walks";
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let opened = Listing { artist: "Kite Theory".into(), ..listing("Night Walks", &[("bandcamp", "album", PAGE)]) };
        let record = cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[opened], "link")).unwrap()[0];
        let seen_at = || cat.db_for_tests().query_row("SELECT seen_at FROM records WHERE id = ?1", [record], |r| r.get::<_, Option<i64>>(0)).unwrap();
        cat.db_for_tests().execute("UPDATE records SET seen_at = 5 WHERE id = ?1", [record]).unwrap();
        let bandcamp: Vec<Arc<dyn ArtistList>> = vec![Arc::new(Stub("bandcamp", |_| {
            Ok(Some((Ref::new("bandcamp", "artist", "https://kitetheory.bandcamp.com"), Some(FoundBy::Search), vec![listing("Night Walks", &[("bandcamp", "album", PAGE)])])))
        }))];
        let read_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
        let before = count_records(&cat);
        let listed = settled(&cat, ArtistId::from_raw(artist), &bandcamp).await;
        assert_eq!(listed.iter().map(|m| m.record.clone()).collect::<Vec<_>>(), [Some(cratarr_domain::ids::served::record(record))], "its row is the record");
        assert_eq!(count_records(&cat), before, "no record made");
        assert!(seen_at().is_some_and(|at| at >= read_at), "seen by Bandcamp's list");
        cat.db_for_tests().execute("UPDATE records SET seen_at = 5 WHERE id = ?1", [record]).unwrap();
        let musicbrainz: Vec<Arc<dyn ArtistList>> = vec![Arc::new(Stub("musicbrainz", |_| {
            Ok(Some((Ref::new("musicbrainz", "artist", "00000000-0000-4000-8000-000000000271"), Some(FoundBy::Search), vec![listing("Paper Kites", &[("musicbrainz", "release-group", GROUP_2)])])))
        }))];
        settled(&cat, ArtistId::from_raw(artist), &musicbrainz).await;
        assert!(seen_at().is_some_and(|at| at >= read_at), "the artist's MusicBrainz list sees their record only Bandcamp knows");
    }

    /// RT01c: the paced re-read reads MusicBrainz's and Discogs' lists, never Bandcamp's, and waits for a page's read of the same
    /// source (it holds the source's one turn) before it asks.
    #[tokio::test]
    async fn the_reread_reads_no_bandcamp_and_waits_for_pages() {
        use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
        assert_eq!(reread_sources(&cratarr_records::app::discogs::Discogs::anonymous()).iter().map(|s| s.source()).collect::<Vec<_>>(), ["musicbrainz", "discogs"], "never Bandcamp's");
        static ASKED: AtomicBool = AtomicBool::new(false);
        struct Counted;
        impl ArtistList for Counted {
            fn source(&self) -> &'static str {
                "reread"
            }

            fn read<'a>(&'a self, _: &'a ArtistAsked, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, ListRead> {
                ASKED.store(true, SeqCst);
                Box::pin(async { Ok(None) })
            }
        }
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let artist = ArtistAsked { id: cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap(), name: "Kite Theory".into(), refs: Vec::new(), links: Links::Unasked };
        // A page's read of the source, under way.
        let page = turn_of("reread").acquire_owned().await.unwrap();
        let c = cat.clone();
        let reread = cratarr_core::run::spawn(async move { reread_one(&c, None, &artist, &Counted, cratarr_outside::app::outside::By::for_tests()).await });
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(!ASKED.load(SeqCst), "it waits for the page's read");
        drop(page);
        reread.await.unwrap().unwrap();
        assert!(ASKED.load(SeqCst), "then it reads");
    }

    /// O5: one reader a source, first come first served: two artists' lists at one source are read one after the other, and the cut
    /// counts from when a read asks, not from its place in the line (each read here takes most of the cut).
    #[tokio::test]
    async fn one_reader_a_source_cut_only_while_asking() {
        use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
        static AT_ONCE: AtomicUsize = AtomicUsize::new(0);
        static MOST: AtomicUsize = AtomicUsize::new(0);
        struct Slow;
        impl ArtistList for Slow {
            fn source(&self) -> &'static str {
                "slow"
            }

            fn read<'a>(&'a self, _: &'a ArtistAsked, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, ListRead> {
                Box::pin(async move {
                    MOST.fetch_max(AT_ONCE.fetch_add(1, SeqCst) + 1, SeqCst);
                    tokio::time::sleep(Duration::from_millis(700)).await;
                    AT_ONCE.fetch_sub(1, SeqCst);
                    Ok(None)
                })
            }
        }
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let artists = [cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap(), cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap()];
        let sources: Vec<Arc<dyn ArtistList>> = vec![Arc::new(Slow)];
        for a in artists {
            assert!(missing_reading_at(cat.clone(), ArtistId::from_raw(a), &sources, cratarr_core::app::moment::now_secs(), cratarr_outside::app::outside::By::for_tests()).await.unwrap().read.looking, "asked");
        }
        for a in artists {
            settled(&cat, ArtistId::from_raw(a), &sources).await;
        }
        assert_eq!(MOST.load(SeqCst), 1, "one at a time");
        let read = |a: i64| matches!(readings().lock().unwrap().get(&(cat.id(), a, "slow")), Some(Reading::Done(_)));
        assert!(artists.iter().all(|a| read(*a)), "both read: the second's wait in line is not its read's time");
    }

    /// Z1 (0.16's rule carried): an artist with no list of their own is never read nor listed: "Various Artists" by their name, an
    /// artist MusicBrainz knows as "Various Artists", and MusicBrainz's "[unknown]". The re-read never comes to them, Discover's
    /// missing list lists none of their records not had, and their page lists none and reads no list; the library's other
    /// artist is come to, listed and read.
    #[tokio::test]
    async fn various_artists_is_never_read_or_listed() {
        use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        struct Counted;
        impl ArtistList for Counted {
            fn source(&self) -> &'static str {
                "musicbrainz"
            }

            fn read<'a>(&'a self, _: &'a ArtistAsked, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, ListRead> {
                ASKED.fetch_add(1, SeqCst);
                Box::pin(async { Ok(None) })
            }
        }
        let cat = Arc::new(Catalogue::open(None).unwrap());
        // A library artist: credited first on a record had, and on a record not had their list kept.
        let library = |name: &str, n: usize| {
            let (artist, had) = (cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, name)).unwrap(), cat.record_for_tests(&format!("Had {n}"), 1));
            cat.db_for_tests().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", [had, artist]).unwrap();
            cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[listing(&format!("Missing {n}"), &[("musicbrainz", "release-group", &format!("00000000-0000-4000-8000-00000000019{n}"))])], "link")).unwrap();
            artist
        };
        let various = library("Various Artists", 0);
        let tagged = library("Compilations", 1);
        let unknown = library("Unknown Artist", 2);
        let own = library("Kite Theory", 3);
        for (artist, mbid) in [(tagged, "89ad4ac3-39f7-470e-963a-56509c546377"), (unknown, "125ec42a-7229-4250-afc5-e057484327fe")] {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::artist(artist), &Ref::new("musicbrainz", "artist", mbid), "files")).unwrap());
        }
        // Every one never read: the day's thirtieth is the lowest id due, the library's own artist alone.
        assert_eq!(cat.rereads_due(1_800_000_000).unwrap(), [(own, vec!["musicbrainz", "discogs"])], "the re-read comes to the library's own artist alone");
        let (missing, _) = all_missing(cat.clone()).await.unwrap();
        assert_eq!(missing.into_iter().map(|m| m.title).collect::<Vec<_>>(), ["Missing 3"], "Discover's missing list: theirs alone");
        let sources: Vec<Arc<dyn ArtistList>> = vec![Arc::new(Counted)];
        for artist in [various, tagged, unknown] {
            assert_eq!(missing_reading_at(cat.clone(), ArtistId::from_raw(artist), &sources, cratarr_core::app::moment::now_secs(), cratarr_outside::app::outside::By::for_tests()).await.unwrap(), ArtistMissing::default(), "{artist}: nothing listed, nothing read");
        }
        assert_eq!(ASKED.load(SeqCst), 0, "no list of theirs asked for");
        assert_eq!(settled(&cat, ArtistId::from_raw(own), &sources).await.into_iter().map(|m| m.title).collect::<Vec<_>>(), ["Missing 3"]);
        assert_eq!(ASKED.load(SeqCst), 1, "the library's own artist's list read");
    }

    /// C53a: an artist no source knows has no list, and nothing is looked for long; an id no artist has, the same.
    #[tokio::test]
    async fn an_artist_known_to_none_has_no_list() {
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Nobody Knows")).unwrap();
        let none: fn(&ArtistAsked) -> Result<ListRead> = |_| Ok(None);
        let sources: Vec<Arc<dyn ArtistList>> = ["musicbrainz", "discogs", "bandcamp"].into_iter().map(|s| Arc::new(Stub(s, none)) as Arc<dyn ArtistList>).collect();
        assert!(settled(&cat, ArtistId::from_raw(artist), &sources).await.is_empty());
        assert_eq!(missing_reading_at(cat.clone(), ArtistId::from_raw(artist + 1000), &sources, cratarr_core::app::moment::now_secs(), cratarr_outside::app::outside::By::for_tests()).await.unwrap(), ArtistMissing::default(), "no such artist");
    }

    /// C53a: a source answering with its bot check (Bandcamp's artist page) or not at all is not read this time: the list shows
    /// what is kept, `looking` ends, and the source's list has no time kept, so it is asked again later, not at once.
    #[tokio::test]
    async fn a_source_behind_its_check_ends_looking() {
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Paper Lantern")).unwrap();
        cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[Listing { artist: "Paper Lantern".into(), ..listing("After Hours", &[("musicbrainz", "release-group", GROUP_1)]) }], "link")).unwrap();
        let sources: Vec<Arc<dyn ArtistList>> = vec![Arc::new(Stub("bandcamp", |_| Err(anyhow::Error::from(cratarr_outside::bandcamp::NotRead)))), Arc::new(Silent)];
        let listed: Vec<String> = settled(&cat, ArtistId::from_raw(artist), &sources).await.into_iter().map(|m| m.title).collect();
        assert_eq!(listed, ["After Hours"], "what is kept");
        assert!(cat.artist_known(ArtistId::from_raw(artist)).unwrap().unwrap().1.is_empty(), "no list read");
        assert!(!missing_reading_at(cat.clone(), ArtistId::from_raw(artist), &sources, cratarr_core::app::moment::now_secs(), cratarr_outside::app::outside::By::for_tests()).await.unwrap().read.looking, "not asked again at once");
    }

    // ---- F2: an album read from an artist's own list joins the record of its names

    /// A catalogue of its own, no read of an earlier one's address remembered (`readings` keys reads by it), and Kite Theory.
    fn fresh_catalogue() -> (Arc<Catalogue>, i64) {
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let at = cat.id();
        readings().lock().unwrap().retain(|(c, ..), _| *c != at);
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        (cat, artist)
    }

    /// A list's read is its own catalogue's: Kite Theory's Bandcamp list read for a catalogue that is then freed; one opened after
    /// it where the freed one lay (its block taken before it is filled, `new_cyclic`, so the allocator gives the freed one back) has
    /// read nothing of its own Kite Theory. Tried until the address comes back. A test's reads of an artist could be another, freed
    /// test's (`list_reads_e2`'s flake).
    #[tokio::test]
    async fn a_freed_catalogues_reads_are_never_a_later_ones() {
        for _ in 0..20 {
            let (first, artist) = fresh_catalogue();
            settled(&first, ArtistId::from_raw(artist), &[their_bandcamp()]).await;
            assert!(list_state(&first, ArtistId::from_raw(artist), "bandcamp").0.is_some(), "read for the first");
            assert_eq!(Arc::strong_count(&first), 1, "nothing else holds the first");
            let was = Arc::as_ptr(&first) as usize;
            drop(first);
            let second = Arc::new_cyclic(|_| Catalogue::open(None).unwrap());
            let again = second.file().write_blocking(|cat_tx| second.artist_for(cat_tx, "Kite Theory")).unwrap();
            assert_eq!(list_state(&second, ArtistId::from_raw(again), "bandcamp"), (None, None), "nothing read for the second");
            if Arc::as_ptr(&second) as usize == was {
                return;
            }
            eprintln!("the freed block not given back this time");
        }
    }

    const ANSWERED_GROUP: &str = "00000000-0000-4000-8000-000000002501";
    const ANSWERED_PAGE: &str = "https://kitetheory.bandcamp.com/album/answered-ep";

    fn answered_by_musicbrainz() -> Vec<Listing> {
        vec![Listing { title: "Answered".into(), kind: Some("ep".into()), refs: vec![Ref::new("musicbrainz", "release-group", ANSWERED_GROUP)], ..Listing::default() }]
    }

    fn answered_by_bandcamp() -> Vec<Listing> {
        vec![Listing { title: "Answered EP".into(), refs: vec![Ref::new("bandcamp", "album", ANSWERED_PAGE)], ..Listing::default() }]
    }

    /// A list that answers once every read gated by its barrier has asked: two lists at once (F2.5). Each its source's own reader
    /// (`turn_of`), under a name of its own (`at once: <source>`), so no other test's read of that source holds it back past the cut
    /// while the other waits at the barrier.
    struct Gated(&'static str, Arc<tokio::sync::Barrier>, fn() -> Vec<Listing>);

    impl ArtistList for Gated {
        fn source(&self) -> &'static str {
            if self.0 == "bandcamp" { "at once: bandcamp" } else { "at once: musicbrainz" }
        }

        fn read<'a>(&'a self, _: &'a ArtistAsked, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, ListRead> {
            let (gate, rows) = (self.1.clone(), (self.2)());
            let known = if self.0 == "bandcamp" { Ref::new("bandcamp", "artist", "https://kitetheory.bandcamp.com") } else { Ref::new(self.0, "artist", THEIR_ARTIST) };
            Box::pin(async move {
                gate.wait().await;
                Ok(Some((known, Some(FoundBy::Search), rows)))
            })
        }
    }

    /// The one row of "Answered" both lists name (F2.5, A2.3; ENT.14 (e)): no record made; the row holds MusicBrainz's group and
    /// Bandcamp's page; its title one of the two lists'.
    fn the_one_answered(cat: &Catalogue, shown: &[Missing], case: &str) -> String {
        assert_eq!(count_records(cat), 0, "{case}: no record made");
        let of: Vec<&Missing> = shown.iter().filter(|m| cratarr_domain::identity::title_key(&m.title) == "answered").collect();
        assert_eq!(of.len(), 1, "{case}: one row of the name, {shown:?}");
        assert_eq!((of[0].record.clone(), of[0].release_group.as_deref(), of[0].bandcamp.clone()), (None, Some(ANSWERED_GROUP), cratarr_outside::bandcamp::shown(&cratarr_discography::discography_catalogue::bandcamp_pages::Pages(cat), Some(ANSWERED_PAGE.into()))), "{case}");
        of[0].title.clone()
    }

    /// F2.5 (kind 4) with ENT.14 (e): MusicBrainz's "Answered" (its group, an EP) and Bandcamp's "Answered EP" (its page), MusicBrainz's
    /// first, Bandcamp's first, or both at once (each list's read in its task, answering through one barrier; 20 times): one row of the
    /// name each time on the artist's page, holding both, and no record made. Never two rows of one album; a record made by a list.
    /// (Changed by design, 3a-5: the lists made one record before.)
    #[tokio::test]
    async fn either_list_first_or_both_at_once_make_one_record() {
        let musicbrainz: Arc<dyn ArtistList> = Arc::new(Stub("musicbrainz", |_| Ok(Some((Ref::new("musicbrainz", "artist", THEIR_ARTIST), Some(FoundBy::Search), answered_by_musicbrainz())))));
        let bandcamp: Arc<dyn ArtistList> = Arc::new(Stub("bandcamp", |_| Ok(Some((Ref::new("bandcamp", "artist", "https://kitetheory.bandcamp.com"), Some(FoundBy::Search), answered_by_bandcamp())))));
        let mut kept = Vec::new();
        for (case, first, second) in [("MusicBrainz's first", &musicbrainz, &bandcamp), ("Bandcamp's first", &bandcamp, &musicbrainz)] {
            let (cat, artist) = fresh_catalogue();
            settled(&cat, ArtistId::from_raw(artist), std::slice::from_ref(first)).await;
            let shown = settled(&cat, ArtistId::from_raw(artist), std::slice::from_ref(second)).await;
            let named = the_one_answered(&cat, &shown, case);
            assert!(["Answered", "Answered EP"].contains(&named.as_str()), "{case}: {named}");
            kept.push(cat);
        }
        for run in 0..20 {
            let (cat, artist) = fresh_catalogue();
            let gate = Arc::new(tokio::sync::Barrier::new(2));
            let both: Vec<Arc<dyn ArtistList>> = vec![Arc::new(Gated("musicbrainz", gate.clone(), answered_by_musicbrainz)), Arc::new(Gated("bandcamp", gate, answered_by_bandcamp))];
            let shown = settled(&cat, ArtistId::from_raw(artist), &both).await;
            let named = the_one_answered(&cat, &shown, &format!("at once, run {run}"));
            assert!(["Answered", "Answered EP"].contains(&named.as_str()), "run {run}: {named}");
            // Kept to the end: a catalogue's address keys its reads, and none is given again meanwhile.
            kept.push(cat);
        }
    }

    /// F2.6 (kind 4) with ENT.14 (e): F2.1's lists read, their had albums' among them, then Bandcamp's list read again once it is old,
    /// and the monthly re-read of MusicBrainz's: the same four rows each time, none a record, none made; the had albums never listed as
    /// missing (their rows held by their names). (Changed by design, 3a-5: records found by their references before.)
    #[tokio::test]
    async fn a_later_list_finds_the_joined_record() {
        let (cat, artist) = fresh_catalogue();
        their_had(&cat, ArtistId::from_raw(artist));
        let before = count_records(&cat);
        let rows_of = |shown: Vec<Missing>| {
            let mut t: Vec<(Option<String>, String)> = shown.into_iter().map(|m| (m.record, m.title)).collect();
            t.sort();
            t
        };
        settled(&cat, ArtistId::from_raw(artist), &[their_musicbrainz()]).await;
        let first = rows_of(settled(&cat, ArtistId::from_raw(artist), &[their_bandcamp()]).await);
        assert_eq!(first.len(), 4, "the four, one row each: {first:?}");
        assert!(first.iter().all(|(r, _)| r.is_none()), "rows, no record: {first:?}");
        let (name, refs) = cat.artist_known(ArtistId::from_raw(artist)).unwrap().unwrap();
        let asked = Arc::new(ArtistAsked::of(artist, name, refs));
        let old = cratarr_core::app::moment::now_secs() + LIST_FRESH_SECS + 1;
        assert!(read_lists(&cat, None, &asked, &HashMap::new(), &[their_bandcamp()], old, cratarr_outside::app::outside::By::for_tests()), "read again");
        assert_eq!(rows_of(settled(&cat, ArtistId::from_raw(artist), &[their_bandcamp()]).await), first, "Bandcamp's again: the same rows");
        assert!(reread_one(&cat, None, &asked, their_musicbrainz().as_ref(), cratarr_outside::app::outside::By::for_tests()).await.unwrap(), "read");
        let missing = rows_of(settled(&cat, ArtistId::from_raw(artist), &[their_musicbrainz(), their_bandcamp()]).await);
        assert_eq!(missing, first, "MusicBrainz's again: the same rows");
        assert_eq!(count_records(&cat), before, "none made");
        assert!(!missing.iter().any(|(_, t)| t == "Kyverdale Road" || t == "Cambio Wechsel"), "no had album listed as missing: {missing:?}");
    }

    /// C53a's timing at production's size (about 9,000 records not had from 688 discographies, a few hundred an artist; 5,000
    /// records had): an artist page of 300 records not had answers from kept rows. `rt.sh test --ignored --nocapture`.
    #[test]
    #[ignore = "not a test: a timing at production's size, run by hand (rt.sh test --ignored)"]
    fn an_artist_page_at_production_size() {
        let d = std::env::temp_dir().join(format!("cratarr-missing-size-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        let cat = Catalogue::open(Some(&d.join("catalogue.sqlite"))).unwrap();
        let made = std::time::Instant::now();
        let artists: Vec<ArtistId> = (0..688).map(|n| ArtistId::from_raw(cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, &format!("Artist {n}"))).unwrap())).collect();
        for (n, artist) in artists.iter().enumerate() {
            let rows: Vec<Listing> = (0..if n == 0 { 300 } else { 13 })
                .map(|i| Listing { artist: format!("Artist {n}"), ..listing(&format!("Record {n}-{i}"), &[("musicbrainz", "release-group", &format!("{n:08}-0000-4000-8000-{i:012}"))]) })
                .collect();
            cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(*artist), &rows, "link")).unwrap();
        }
        for i in 0..5_000 {
            cat.record_for_tests(&format!("Had {i}"), 1);
        }
        println!("made in {:?}", made.elapsed());
        for _ in 0..3 {
            let at = std::time::Instant::now();
            let rows = cat.missing_of(artists[0]).unwrap();
            println!("an artist page of {} records not had: {:?}", rows.len(), at.elapsed());
        }
        drop(cat);
        std::fs::remove_dir_all(&d).ok();
    }

    // ---- F8 (preview 1's fix batch): an artist page's sections that wait on a read say so

    /// The missing list asked at `now` once no read runs (a test fails rather than waits for good).
    async fn ended_at(cat: &Arc<Catalogue>, artist: ArtistId, sources: &[Arc<dyn ArtistList>], now: i64) -> ArtistMissing {
        for _ in 0..500 {
            let m = missing_reading_at(cat.clone(), artist, sources, now, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
            if !m.read.looking {
                return m;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("still looking")
    }

    /// F8.1 (a), (b): an artist's "Not in your library" says it is being read while their lists are, naming the source read first
    /// (`reading`), nothing failed yet; (a) the rows come with a later answer, no reload; (b) MusicBrainz and Bandcamp unanswered
    /// (staging's 18:15: "Connection reset by peer") are named in F1's words, in the order read, beside Discogs' rows, and asked nothing
    /// at the next open; a later open after the retry time reads those two again, not Discogs, whose list is fresh. A source switched
    /// off is said so in its place, and not read.
    #[tokio::test]
    async fn an_artists_missing_list_says_what_it_reads_and_what_failed() {
        use cratarr_store::{app::switches::DISCOGS, app::switches::set_for_tests};
        let state = cratarr_records::app::references::TestState::set().await;
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let reset: fn() -> Result<ListRead> = || Err(anyhow::anyhow!("error sending request: Connection reset by peer (os error 104)"));
        let discogs: fn() -> Result<ListRead> = || Ok(Some((Ref::new("discogs", "artist", "9101"), Some(FoundBy::Search), vec![listing("Undertow", &[("discogs", "master", "3101")])])));
        let sources: Vec<Arc<dyn ArtistList>> =
            vec![Arc::new(Asking("musicbrainz", asked.clone(), reset)), Arc::new(Asking("discogs", asked.clone(), discogs)), Arc::new(Asking("bandcamp", asked.clone(), reset))];
        let asked_now = || {
            let mut a = asked.lock().unwrap().clone();
            a.sort_unstable();
            a
        };
        let t = cratarr_core::app::moment::now_secs();
        let first = missing_reading_at(cat.clone(), ArtistId::from_raw(artist), &sources, t, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        assert_eq!((first.read.looking, first.read.reading, first.read.no_list.clone()), (true, Some("musicbrainz"), None), "being read, MusicBrainz first");
        let shown = serde_json::to_value(&first).unwrap();
        assert_eq!((&shown["looking"], &shown["reading"], shown.get("no_list")), (&serde_json::json!(true), &serde_json::json!("musicbrainz"), None), "{shown}");
        // (a) the rows at a later answer; (b) the two that did not answer, in F1's words, in the order read.
        let ended = ended_at(&cat, ArtistId::from_raw(artist), &sources, t + 60).await;
        assert_eq!(ended.albums.iter().map(|m| m.title.as_str()).collect::<Vec<_>>(), ["Undertow"], "Discogs' rows");
        let shown = serde_json::to_value(&ended).unwrap();
        assert_eq!(shown["no_list"], serde_json::json!([{ "source": "musicbrainz", "said": "unanswered" }, { "source": "bandcamp", "said": "unanswered" }]), "{shown}");
        assert!(shown.get("reading").is_none() && shown["looking"] == false, "{shown}");
        assert_eq!(asked_now(), ["bandcamp", "discogs", "musicbrainz"], "each asked once");
        let again = missing_reading_at(cat.clone(), ArtistId::from_raw(artist), &sources, t + 120, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        assert_eq!((again.read.looking, &again.read.no_list), (false, &ended.read.no_list), "not asked again within the retry time");
        assert_eq!(asked_now().len(), 3);
        // A later open after the retry time: those two read again; Discogs' fresh list not.
        let later = missing_reading_at(cat.clone(), ArtistId::from_raw(artist), &sources, t + LIST_RETRY_SECS + 60, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        assert_eq!((later.read.looking, later.read.reading, later.read.no_list.clone()), (true, Some("musicbrainz"), None), "read again");
        ended_at(&cat, ArtistId::from_raw(artist), &sources, t + 60).await;
        assert_eq!(asked_now(), ["bandcamp", "bandcamp", "discogs", "musicbrainz", "musicbrainz"]);
        // Discogs switched off: said so, in its place, and not read.
        set_for_tests(state.held(), DISCOGS, false);
        let off = missing_reading_at(cat.clone(), ArtistId::from_raw(artist), &sources, t + 120, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        assert_eq!(
            serde_json::to_value(&off).unwrap()["no_list"],
            serde_json::json!([{ "source": "musicbrainz", "said": "unanswered" }, { "source": "discogs", "said": "off" }, { "source": "bandcamp", "said": "unanswered" }])
        );
        assert_eq!(asked_now().len(), 5, "Discogs not read");
    }

    /// Discogs as a test's fake answers it (G4's seam): an artist MusicBrainz links is found by the link (700001), any other by
    /// the search (12); every list empty.
    struct FakeDiscogs;

    impl cratarr_records::app::discogs::ArtistAsk for FakeDiscogs {
        fn artist_found<'a>(&'a self, mbid: Option<&'a str>, _: &'a str, _: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, cratarr_records::app::discogs::ArtistFound> {
            let id = Some(if mbid.is_some() { (700_001, FoundBy::Link) } else { (12, FoundBy::Search) });
            Box::pin(async move { Ok(cratarr_records::app::discogs::ArtistFound { id, link_unread: false }) })
        }

        fn artist_masters<'a>(&'a self, _: u64, _: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, Vec<cratarr_records::app::discogs::Listed>> {
            Box::pin(async { Ok(Vec::new()) })
        }
    }

    /// A1.8.3: how a Discogs artist id was found is kept: MusicBrainz's link `link`, Discogs' search by the one rule `search`; and
    /// Discogs' list says how its id was found as Discogs answered it (K6: read from the list over a fake Discogs), never a fixed
    /// word; an id held already says nothing.
    #[tokio::test]
    async fn a_discogs_artist_id_says_how_it_was_found() {
        let linked = ["https://www.discogs.com/artist/700001-Kite-Theory".to_string()];
        let search = serde_json::json!({ "results": [{ "title": "Kite Theory", "id": 12 }] });
        assert_eq!(cratarr_records::app::discogs::artist_id_of(&linked, Some(&search), "Kite Theory"), Some((700001, FoundBy::Link)));
        assert_eq!(cratarr_records::app::discogs::artist_id_of(&[], Some(&search), "Kite Theory"), Some((12, FoundBy::Search)));
        let list = DiscogsList(Arc::new(FakeDiscogs));
        let asked = |refs: &[(&str, &str)]| ArtistAsked {
            id: 1,
            name: "Kite Theory".into(),
            refs: refs.iter().map(|(source, value)| Ref::new(source, "artist", value)).collect(),
            links: Links::Unasked,
        };
        let how = |read: ListRead| read.map(|(r, how, _)| (r.value, how));
        let by = cratarr_outside::app::outside::By::for_tests();
        let mb = "00000000-0000-4000-8000-000000000a01";
        assert_eq!(how(list.read(&asked(&[("musicbrainz", mb)]), by.clone()).await.unwrap()), Some(("700001".into(), Some(FoundBy::Link))), "by MusicBrainz's link");
        assert_eq!(how(list.read(&asked(&[]), by.clone()).await.unwrap()), Some(("12".into(), Some(FoundBy::Search))), "by the search");
        assert_eq!(how(list.read(&asked(&[("discogs", "55")]), by).await.unwrap()), Some(("55".into(), None)), "held already");
    }

    /// A2.2.2 (OQ-A2.2 (a)), with A2.1.3's list half: "Kite Theöry" holds no MusicBrainz id, and MusicBrainz's sure match for that name is
    /// K, which "Kite Theory" holds. Their page lists the holder's rows (`artist` the holder's id), nothing read or kept under "Kite
    /// Theöry" at any source, and MusicBrainz asked for that name once in `LIST_FRESH_SECS`, not at each open (an hour apart).
    #[tokio::test]
    async fn a_spellings_page_reads_the_list_of_the_artist_who_holds_its_id() {
        // The switches as every list test reads them, one test at a time: another's Discogs switched off mid-read lost its rows here.
        let _state = cratarr_records::app::references::TestState::set().await;
        static ASKED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
        const K: &str = "00000000-0000-4000-8000-000000000a21";
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let holder = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::artist(holder), &Ref::new("musicbrainz", "artist", K), "files")).unwrap());
        let spelling = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite The\u{f6}ry")).unwrap();
        let sources: Vec<Arc<dyn ArtistList>> = vec![
            Arc::new(Stub("musicbrainz", |a| {
                ASKED.lock().unwrap().push(format!("musicbrainz {}", a.name));
                Ok(Some((Ref::new("musicbrainz", "artist", K), a.at("musicbrainz").is_none().then_some(FoundBy::Search), vec![listing("Night Walks", &[("musicbrainz", "release-group", GROUP_1)])])))
            })),
            Arc::new(Stub("discogs", |a| {
                ASKED.lock().unwrap().push(format!("discogs {}", a.name));
                Ok(Some((Ref::new("discogs", "artist", "9021"), a.at("discogs").is_none().then_some(FoundBy::Search), vec![listing("Undertow", &[("discogs", "master", "3021")])])))
            })),
        ];
        let t = cratarr_core::app::moment::now_secs();
        let first = ended_at(&cat, ArtistId::from_raw(spelling), &sources, t).await;
        assert_eq!(first.artist.as_deref(), Some(cratarr_domain::ids::served::artist(holder).as_str()), "the holder's list");
        let titles = |m: &ArtistMissing| m.albums.iter().map(|a| a.title.clone()).collect::<Vec<_>>();
        assert!(titles(&first).contains(&"Night Walks".to_string()), "the holder's rows: {:?}", titles(&first));
        assert!(cat.references_of(&cratarr_domain::ids::served::artist(spelling)).unwrap().is_empty(), "nothing kept under the spelling");
        assert!(cat.missing_of(ArtistId::from_raw(spelling)).unwrap().is_empty(), "no record credited to the spelling");
        let later = ended_at(&cat, ArtistId::from_raw(spelling), &sources, t + 3600).await;
        assert_eq!(later.artist, first.artist);
        assert_eq!(titles(&later), titles(&first));
        let asked = ASKED.lock().unwrap().clone();
        assert_eq!(asked.iter().filter(|a| a.ends_with("The\u{f6}ry")).cloned().collect::<Vec<_>>(), ["musicbrainz Kite The\u{f6}ry"], "MusicBrainz asked for the name once, nothing else read under it: {asked:?}");
        assert!(asked.iter().filter(|a| a.as_str() == "musicbrainz Kite Theory").count() <= 1, "the holder's list read once at most: {asked:?}");
    }

    /// M2 (the review of 1.2; the same-name artists rule): "Coma" #1 holds MusicBrainz id K; "Coma" #2, an artist apart (a namesake
    /// F18.2 made), holds none, and MusicBrainz's sure match for the name is K. #2's page is their own: never #1's list (`artist`
    /// none, none of #1's rows), K never on #2, and #2's other lists read and kept under them. A2.2's redirect is another spelling's
    /// alone.
    #[tokio::test]
    async fn a_namesakes_page_reads_their_own_lists_never_the_id_holders() {
        const K: &str = "00000000-0000-4000-8000-000000000a22";
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let first = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Coma")).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::artist(first), &Ref::new("musicbrainz", "artist", K), "files")).unwrap());
        let second = cat.file().write_blocking(|cat_tx| cat.artist_apart(cat_tx, "Coma")).unwrap();
        let sources: Vec<Arc<dyn ArtistList>> = vec![
            Arc::new(Stub("musicbrainz", |a| Ok(Some((Ref::new("musicbrainz", "artist", K), a.at("musicbrainz").is_none().then_some(FoundBy::Search), vec![listing("First Light", &[("musicbrainz", "release-group", GROUP_1)])]))))),
            Arc::new(Stub("discogs", |a| Ok(Some((Ref::new("discogs", "artist", "9022"), a.at("discogs").is_none().then_some(FoundBy::Search), vec![listing("Second Sight", &[("discogs", "master", "3022")])]))))),
        ];
        let page = ended_at(&cat, ArtistId::from_raw(second), &sources, cratarr_core::app::moment::now_secs()).await;
        assert_eq!(page.artist, None, "their own page, not #1's");
        assert_eq!(page.albums.iter().map(|a| a.title.as_str()).collect::<Vec<_>>(), ["Second Sight"], "their own lists' rows, none of #1's");
        assert!(cat.references_of(&cratarr_domain::ids::served::artist(second)).unwrap().is_empty(), "K never on #2; no reference by a list read (ENT.14)");
        let held: Vec<String> = cat.artist_known(ArtistId::from_raw(second)).unwrap().unwrap().1.into_iter().map(|(r, _)| format!("{}:{}", r.source, r.value)).collect();
        assert_eq!(held, ["discogs:9022"], "their Discogs id theirs, kept with their rows");
        assert_eq!(cat.subject_of(&Ref::new("musicbrainz", "artist", K)).unwrap(), [cratarr_domain::ids::served::artist(first)], "K stays #1's");
    }
}

#[cfg(test)]
mod discogs_own_tests {
    use super::*;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_discography::discography_catalogue::records::Listing;
    use cratarr_catalogue::catalogue::identity::Ref;
    use super::testing::{kept, not_had, titles};
    use cratarr_records::app::discover::testing::listed;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueArtistLists};
    use cratarr_records::app::records_catalogue::RecordsCatalogue;

    /// A1.1.1: release rows of role Main by their format words: "LP, Album", "CD, Album, RE" and "12\", EP" are theirs; "CD, Comp",
    /// "LP, Album, Comp", "7\", Single", "CDr, Ltd, Mixtape" and "12\"" (no type word) make none. Never an album while its words say Comp.
    /// (Changed by design: `discogs_listing` no longer types a "Comp" row as an album.)
    #[test]
    fn a_discogs_release_row_is_their_own_by_its_format() {
        let formats = ["LP, Album", "CD, Album, RE", "12\", EP", "CD, Comp", "LP, Album, Comp", "7\", Single", "CDr, Ltd, Mixtape", "12\""];
        assert_eq!(formats.iter().map(|f| cratarr_records::app::discogs::own_record(f)).collect::<Vec<_>>(), [true, true, true, false, false, false, false, false]);
        assert_eq!(discogs_listing(&listed(1, false, "Comp", Some("LP, Album, Comp"))).kind, None, "never typed album while it says Comp");
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let rows: Vec<_> = formats.iter().enumerate().map(|(i, f)| listed(3600100 + i as u64, false, &format!("Record {i}"), Some(f))).collect();
        assert_eq!(kept(&cat, artist, &rows, &Default::default()).len(), 3);
        assert_eq!(titles(&cat, artist), ["Record 0", "Record 1", "Record 2"]);
    }

    /// The typing pass's reader in the tests: each master's main release's format words, as kept here; none for a 404.
    fn words(m: u64) -> Option<String> {
        match m {
            5000101 => Some("Vinyl, LP, Album".into()),
            5000102 | 5000107 => Some("CD, Compilation".into()),
            5000103 => Some("Vinyl, 7\", Single".into()),
            5000104 => Some("Vinyl, 12\", EP".into()),
            5000106 => Some("CD, Album".into()),
            _ => None,
        }
    }

    /// `words` as the pass's reader, each master it is asked kept in `asked` (the test's own).
    fn formats(asked: &Arc<std::sync::Mutex<Vec<u64>>>) -> impl Fn(u64) -> std::future::Ready<Result<Option<String>>> + Clone {
        let asked = asked.clone();
        move |m| {
            asked.lock().unwrap().push(m);
            std::future::ready(Ok(words(m)))
        }
    }

    /// A1.1.2 (OQ-A1.1 (a)): master rows whose main releases say an album, a compilation, a single, an EP, and one whose main release
    /// answers 404: no row at the keeping (the rows wait); after the typing pass, rows of their Discogs list for the album and the EP
    /// (ENT.14 (e): no record; changed by design, 3a-5); their types kept, so a second pass asks nothing again of them; the 404 untyped, asked again after the wait.
    #[tokio::test]
    async fn a_discogs_master_is_their_own_once_its_main_release_says_so() {
        use cratarr_store::{app::switches::DISCOGS, app::switches::set_for_tests};
        let state = cratarr_records::app::references::TestState::set().await;
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let rows: Vec<_> = (101..=105).map(|n| listed(5000000 + n, true, &format!("Master {n}"), None)).collect();
        assert!(kept(&cat, artist, &rows, &Default::default()).is_empty(), "no row at the keeping");
        let t = cratarr_core::app::moment::now_secs();
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let read = formats(&asked);
        // A1.1.6: Discogs switched off: nothing typed, the rows wait.
        set_for_tests(state.held(), DISCOGS, false);
        let off = type_masters(&cat, read.clone(), t).await.unwrap();
        set_for_tests(state.held(), DISCOGS, true);
        assert_eq!(off, 0);
        assert!(asked.lock().unwrap().is_empty() && titles(&cat, artist).is_empty(), "off: nothing asked, nothing made");
        // A1.1.6: two passes at once (the monthly re-read and a page's read of one artist): each master read once.
        let (a, b) = tokio::join!(type_masters(&cat, read.clone(), t), type_masters(&cat, read.clone(), t));
        assert_eq!(a.unwrap() + b.unwrap(), 5);
        let mut once = asked.lock().unwrap().clone();
        once.sort_unstable();
        assert_eq!(once, [5000101, 5000102, 5000103, 5000104, 5000105], "each master read once");
        assert_eq!(titles(&cat, artist), ["Master 101", "Master 104"], "the album and the EP");
        assert!(cat.artist_rows(ArtistId::from_raw(artist)).unwrap().iter().all(|r| r.kind.is_some()), "typed");
        assert_eq!(cat.db_for_tests().query_row("SELECT count(*) FROM records", [], |r| r.get::<_, i64>(0)).unwrap(), 0, "no record made");
        assert_eq!(type_masters(&cat, read.clone(), t + 60).await.unwrap(), 0, "nothing asked again inside the wait");
        assert_eq!(type_masters(&cat, read.clone(), t + MASTER_AGAIN_SECS + 60).await.unwrap(), 1, "the 404 asked again after it");
        assert_eq!(asked.lock().unwrap()[5..], [5000105], "a typed master never read twice; the 404 untyped, asked again");
    }

    /// A1.1.3 (a pin): a Discogs row of a master MusicBrainz's record holds is found, whatever its type: nothing made or hidden.
    #[test]
    fn a_discogs_row_a_record_holds_is_found_whatever_its_type() {
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let row = Listing { title: "Night Walks".into(), artist: "Kite Theory".into(), kind: Some("album".into()), refs: vec![Ref::new("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000d01"), Ref::new("discogs", "master", "5000020")], ..Listing::default() };
        let night = cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[row], "link")).unwrap()[0];
        assert_eq!(kept(&cat, artist, &[listed(5000020, true, "Night Walks", None)], &Default::default()), ["Night Walks"], "found, kept");
        assert_eq!(not_had(&cat, artist).iter().map(|n| n.record()).collect::<Vec<_>>(), [Some(night)], "its row is the record");
    }

    /// A1.1.4: the measured shape, a stub list: 2 masters MusicBrainz's records hold, 6 untyped masters (album, album, compilation,
    /// compilation, single, EP), 4 release rows ("LP, Album", "CD, Comp", "7\", Single", "LP, Comp"): at once one row more; after the
    /// typing pass three more; the missing list grows by 4, not 10 (ENT.14 (e): rows, no record).
    #[tokio::test]
    async fn discogs_lists_keep_their_own_albums_and_eps_alone() {
        let _state = cratarr_records::app::references::TestState::set().await;
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        for (title, m) in [("Held One", "5000201"), ("Held Two", "5000202")] {
            let row = Listing { title: title.into(), artist: "Kite Theory".into(), kind: Some("album".into()), refs: vec![Ref::new("musicbrainz", "release-group", &format!("00000000-0000-4000-8000-00000000{m}")), Ref::new("discogs", "master", m)], ..Listing::default() };
            cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[row], "link")).unwrap();
        }
        let before = not_had(&cat, artist).len();
        let mut rows = vec![listed(5000201, true, "Held One", None), listed(5000202, true, "Held Two", None)];
        for (n, m) in [(1, 5000101), (2, 5000106), (3, 5000102), (4, 5000107), (5, 5000103), (6, 5000104)] {
            rows.push(listed(m, true, &format!("Master {n}"), None));
        }
        for (n, f) in ["LP, Album", "CD, Comp", "7\", Single", "LP, Comp"].iter().enumerate() {
            rows.push(listed(3600300 + n as u64, false, &format!("Release {n}"), Some(f)));
        }
        kept(&cat, artist, &rows, &Default::default());
        assert_eq!(not_had(&cat, artist).len(), before + 1, "at once: the \"LP, Album\" release");
        type_masters(&cat, formats(&Arc::default()), cratarr_core::app::moment::now_secs()).await.unwrap();
        assert_eq!(not_had(&cat, artist).len(), before + 4, "then two albums and the EP: 4, not 10");
    }
}

#[cfg(test)]
mod links_tests {
    use super::*;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_discography::discography_catalogue::records::Listing;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_records::app::discover::FoundBy;
    use cratarr_records::app::discover::LIST_RETRY_SECS;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueArtistLists, CatalogueReferences};

    const A1: &str = "00000000-0000-4000-8000-000000000b01";
    const PAGE: &str = "https://kitetheory.bandcamp.com/album/night-walks";

    type Answers = Arc<std::sync::Mutex<HashMap<String, (u16, serde_json::Value)>>>;

    /// A fake MusicBrainz (G4: the App's fake, `Outside::faked`, its questions asked by the `By` given back): each path its status
    /// and body, set by the test as it goes; anything else 404. What it was asked: the fake's count.
    fn fake_musicbrainz(answers: &Answers) -> (cratarr_outside::app::outside::By, Arc<cratarr_outside::app::fake::Fake>) {
        let answers = answers.clone();
        let fake = cratarr_outside::app::fake::Fake::new(Arc::new(move |a: &cratarr_core::app::reach::stand_ins::Asked| {
            Some(match answers.lock().unwrap().get(&a.path) {
                // A 503 says to wait a second, as MusicBrainz's does: the turn every question shares holds that long.
                Some((503, body)) => (503, format!("Retry-After: 1\n{body}")),
                Some((status, body)) => (*status, body.to_string()),
                None => (404, "no such thing".to_string()),
            })
        }));
        (cratarr_outside::app::outside::By::faked(&fake), fake)
    }

    fn links(urls: &[&str]) -> serde_json::Value {
        serde_json::json!({ "relations": urls.iter().map(|u| serde_json::json!({ "url": { "resource": u } })).collect::<Vec<_>>() })
    }

    /// A source of the test's own: its answer for every artist.
    struct Source(&'static str, fn(&ArtistAsked) -> Result<ListRead>);

    impl ArtistList for Source {
        fn source(&self) -> &'static str {
            self.0
        }

        fn read<'a>(&'a self, a: &'a ArtistAsked, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, ListRead> {
            let answer = (self.1)(a);
            Box::pin(async move { answer })
        }
    }

    static PAGES_READ: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

    /// Bandcamp's list as `BandcampList` reads it, by the page `bandcamp_page_of` gives alone: "Night Walks" at PAGE; each page read noted.
    fn bandcamp(a: &ArtistAsked) -> Result<ListRead> {
        let Some(page) = bandcamp_page_of(a)? else { return Ok(None) };
        PAGES_READ.lock().unwrap().push(format!("{} {page}", a.name));
        Ok(Some((Ref::new("bandcamp", "artist", &page), None, vec![Listing { title: "Night Walks".into(), refs: vec![Ref::new("bandcamp", "album", PAGE)], ..Listing::default() }])))
    }

    fn sources() -> Vec<Arc<dyn ArtistList>> {
        vec![
            Arc::new(Source("musicbrainz", |a| Ok(a.at("musicbrainz").map(|m| (Ref::new("musicbrainz", "artist", m), None, Vec::new()))))),
            Arc::new(Source("discogs", |a| Ok(a.at("discogs").map(|d| (Ref::new("discogs", "artist", d), None, Vec::new()))))),
            Arc::new(Source("bandcamp", bandcamp)),
        ]
    }

    async fn ended(by: &cratarr_outside::app::outside::By, cat: &Arc<Catalogue>, artist: i64, srcs: &[Arc<dyn ArtistList>], now: i64) -> ArtistMissing {
        for _ in 0..500 {
            let m = missing_reading_at(cat.clone(), ArtistId::from_raw(artist), srcs, now, by.clone()).await.unwrap();
            if !m.read.looking {
                return m;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("still looking")
    }

    /// What they are known by: their references, and the ids their lists were found by (ENT.14 (e): kept with their rows).
    fn held(cat: &Catalogue, artist: i64) -> Vec<(String, String, String)> {
        let mut out: Vec<(String, String, String)> = cat.artist_known(ArtistId::from_raw(artist)).unwrap().unwrap().1.into_iter().map(|(r, row)| (format!("{}:{}", r.source, r.kind), r.value, row.how)).collect();
        out.sort();
        out
    }

    /// F14.1 (the owner: "MusicBrainz's link only"): Kite Theory holds MusicBrainz id A1, whose links name their Bandcamp page and Discogs
    /// 700001. Their lists read: both kept as theirs (`link`), MusicBrainz asked for A1's links once, Bandcamp's list read by that page,
    /// and its row is their record not had "Night Walks" (F2, by its names), which their page shows with the album's page to play its
    /// preview. (ENT.14 (e), changed by design: the row stays a row; the record no longer takes the page as a reference.)
    #[tokio::test]
    async fn an_artists_bandcamp_page_is_musicbrainzs_link_alone() {
        let _state = cratarr_records::app::references::TestState::set().await;
        let answers: Answers = Default::default();
        answers.lock().unwrap().insert(format!("/ws/2/artist/{A1}"), (200, links(&["https://kitetheory.bandcamp.com/", "https://www.discogs.com/artist/700001-Kite-Theory"])));
        let (by, fake) = fake_musicbrainz(&answers);
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::artist(artist), &Ref::new("musicbrainz", "artist", A1), "files")).unwrap());
        let row = Listing { title: "Night Walks".into(), artist: "Kite Theory".into(), kind: Some("album".into()), refs: vec![Ref::new("discogs", "master", "5000010")], ..Listing::default() };
        let night = cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[row], "link")).unwrap()[0];
        ended(&by, &cat, artist, &sources(), cratarr_core::app::moment::now_secs()).await;
        let theirs = held(&cat, artist);
        assert!(theirs.contains(&("bandcamp:artist".into(), "https://kitetheory.bandcamp.com".into(), "link".into())), "{theirs:?}");
        assert!(theirs.contains(&("discogs:artist".into(), "700001".into(), "link".into())), "{theirs:?}");
        assert_eq!(fake.asked().iter().filter(|a| a.path.contains("/artist/")).count(), 1, "their links asked once");
        assert!(PAGES_READ.lock().unwrap().contains(&"Kite Theory https://kitetheory.bandcamp.com".to_string()), "Bandcamp's list read by that page");
        let shown = ended(&by, &cat, artist, &sources(), cratarr_core::app::moment::now_secs()).await.albums;
        let shown: Vec<(Option<String>, Option<String>)> = shown.into_iter().map(|m| (m.record, m.bandcamp)).collect();
        assert_eq!(shown, [(Some(cratarr_domain::ids::served::record(night)), cratarr_outside::bandcamp::shown(&cratarr_discography::discography_catalogue::bandcamp_pages::Pages(&*cat), Some(PAGE.to_string())))], "one row: Night Walks, with the album's page");
    }

    /// F14.2: Glass Harbour holds A2, whose links name no Bandcamp page: their lists read twice, 20 minutes apart: no Bandcamp page
    /// read, Bandcamp "does not know them" (read, not failed), and no Bandcamp failure said.
    #[tokio::test]
    async fn an_artist_musicbrainz_links_no_bandcamp_page_has_no_bandcamp_list() {
        let _state = cratarr_records::app::references::TestState::set().await;
        const A2: &str = "00000000-0000-4000-8000-000000000b02";
        let answers: Answers = Default::default();
        answers.lock().unwrap().insert(format!("/ws/2/artist/{A2}"), (200, links(&["https://www.discogs.com/artist/700002"])));
        let (by, _fake) = fake_musicbrainz(&answers);
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::artist(artist), &Ref::new("musicbrainz", "artist", A2), "files")).unwrap());
        let t = cratarr_core::app::moment::now_secs();
        let first = ended(&by, &cat, artist, &sources(), t).await;
        let later = ended(&by, &cat, artist, &sources(), t + 1200).await;
        assert!(!PAGES_READ.lock().unwrap().iter().any(|p| p.starts_with("Glass Harbour")), "no Bandcamp list read");
        for m in [&first, &later] {
            assert!(m.read.no_list.as_ref().is_none_or(|said| !said.iter().any(|s| s.source == "bandcamp")), "no Bandcamp failure: {:?}", m.read.no_list);
        }
        assert!(!held(&cat, artist).iter().any(|(k, ..)| k == "bandcamp:artist"));
    }

    /// F14.3: (a) MusicBrainz busy for their links: Bandcamp's read fails `unanswered`, asked again after the quarter hour, nothing kept
    /// as "does not know them"; (b) MusicBrainz answers later with a link: kept, Bandcamp's list read by it; (c) a Bandcamp page a
    /// search found before: let go of at the next read of the links, the linked page read, never the searched one.
    #[tokio::test]
    async fn a_busy_musicbrainz_leaves_bandcamp_unread_and_a_searched_page_is_let_go() {
        let _state = cratarr_records::app::references::TestState::set().await;
        const A4: &str = "00000000-0000-4000-8000-000000000b04";
        let answers: Answers = Default::default();
        answers.lock().unwrap().insert(format!("/ws/2/artist/{A4}"), (503, serde_json::json!({ "error": "busy" })));
        let (by, _fake) = fake_musicbrainz(&answers);
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Tape Club")).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::artist(artist), &Ref::new("musicbrainz", "artist", A4), "files")).unwrap());
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::artist(artist), &Ref::new("bandcamp", "artist", "https://another-tape-club.bandcamp.com"), "search")).unwrap());
        let t = cratarr_core::app::moment::now_secs();
        let busy = ended(&by, &cat, artist, &sources(), t).await;
        assert!(busy.read.no_list.as_ref().is_some_and(|said| said.iter().any(|s| s.source == "bandcamp" && s.said == "unanswered")), "(a) {:?}", busy.read.no_list);
        assert!(!PAGES_READ.lock().unwrap().iter().any(|p| p.starts_with("Tape Club")), "(a)/(c) never the searched page");
        answers.lock().unwrap().insert(format!("/ws/2/artist/{A4}"), (200, links(&["https://tapeclub.bandcamp.com/"])));
        let inside = ended(&by, &cat, artist, &sources(), t + 60).await;
        assert!(inside.read.no_list.as_ref().is_some_and(|said| said.iter().any(|s| s.source == "bandcamp")), "(a) not asked again inside the quarter hour");
        ended(&by, &cat, artist, &sources(), t + LIST_RETRY_SECS + 60).await;
        assert!(PAGES_READ.lock().unwrap().contains(&"Tape Club https://tapeclub.bandcamp.com".to_string()), "(b) read by the page MusicBrainz links");
        let pages: Vec<(String, String)> = held(&cat, artist).into_iter().filter(|(k, ..)| k == "bandcamp:artist").map(|(_, v, how)| (v, how)).collect();
        assert_eq!(pages, [("https://tapeclub.bandcamp.com".to_string(), "link".to_string())], "(c) the searched page let go of");
    }

    /// Discogs' list as `DiscogsList` reads it: by the Discogs id they hold, else (MusicBrainz's links failed) by their name, the one
    /// rule's id 700005 (`search`).
    fn discogs_by_name(a: &ArtistAsked) -> Result<ListRead> {
        Ok(match a.at("discogs") {
            Some(d) => Some((Ref::new("discogs", "artist", d), None, Vec::new())),
            None if a.links == Links::Failed => Some((Ref::new("discogs", "artist", "700005"), Some(FoundBy::Search), Vec::new())),
            None => None,
        })
    }

    /// F47 (b) (the owner, 2026-11-19): Glass Harbour holds MusicBrainz id A5, MusicBrainz busy for their links, so Discogs' list is read
    /// by their name. That read is no lasting one: inside the quarter hour nothing is asked again; after it, Discogs' list is read again,
    /// MusicBrainz asked for the links again, and the Discogs link it gives kept as theirs (`link`).
    #[tokio::test]
    async fn a_discogs_list_read_by_name_while_musicbrainz_was_busy_asks_for_the_link_again() {
        let _state = cratarr_records::app::references::TestState::set().await;
        const A5: &str = "00000000-0000-4000-8000-000000000b05";
        let answers: Answers = Default::default();
        answers.lock().unwrap().insert(format!("/ws/2/artist/{A5}"), (503, serde_json::json!({ "error": "busy" })));
        let (by, fake) = fake_musicbrainz(&answers);
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::artist(artist), &Ref::new("musicbrainz", "artist", A5), "files")).unwrap());
        let sources: Vec<Arc<dyn ArtistList>> = vec![
            Arc::new(Source("musicbrainz", |a| Ok(a.at("musicbrainz").map(|m| (Ref::new("musicbrainz", "artist", m), None, Vec::new()))))),
            Arc::new(Source("discogs", discogs_by_name)),
        ];
        let links_asked = || fake.asked().iter().filter(|a| a.path.contains("/artist/")).count();
        let t = cratarr_core::app::moment::now_secs();
        ended(&by, &cat, artist, &sources, t).await;
        assert_eq!(links_asked(), 1);
        assert!(held(&cat, artist).contains(&("discogs:artist".into(), "700005".into(), "search".into())), "read by the name: {:?}", held(&cat, artist));
        answers.lock().unwrap().insert(format!("/ws/2/artist/{A5}"), (200, links(&["https://www.discogs.com/artist/700005-Glass-Harbour"])));
        ended(&by, &cat, artist, &sources, t + 60).await;
        assert_eq!(links_asked(), 1, "nothing asked again inside the quarter hour");
        ended(&by, &cat, artist, &sources, t + LIST_RETRY_SECS + 60).await;
        assert_eq!(links_asked(), 2, "the link asked again after it");
        assert!(held(&cat, artist).contains(&("discogs:artist".into(), "700005".into(), "link".into())), "the link kept: {:?}", held(&cat, artist));
    }

    /// LOOK-6: an artist's list of albums read for their page, or by the monthly reread, is Discover's too: a look within the month asks
    /// MusicBrainz for none it has, and shows the albums that read brought.
    #[tokio::test]
    async fn a_list_read_for_an_artists_page_is_discovers_too() {
        let _state = cratarr_records::app::references::TestState::set().await;
        let group = serde_json::json!({ "id": "00000000-0000-4000-8000-0000000000e1", "title": "Harbour Lights", "primary-type": "Album", "secondary-types": [], "first-release-date": "2012-05-01" });
        let list = serde_json::json!({ "release-groups": [group], "release-group-count": 1, "release-group-offset": 0 });
        let (by, fake) = fake_musicbrainz(&Arc::new(std::sync::Mutex::new(HashMap::from([("/ws/2/release-group".to_string(), (200, list))]))));
        let ud = Arc::new(cratarr_store::userdata::UserData::open(None).unwrap());
        let discogs = cratarr_records::app::discogs::Discogs::with(ud.clone());
        for (n, sources) in [artist_sources(&discogs), reread_sources(&discogs)].into_iter().enumerate() {
            let mbid = format!("00000000-0000-4000-8000-000000000c0{n}");
            let asked = ArtistAsked { id: n as i64, name: "Glass Harbour".into(), refs: vec![Ref::new("musicbrainz", "artist", &mbid)], links: Links::Unasked };
            let musicbrainz = sources.iter().find(|s| s.source() == "musicbrainz").expect("MusicBrainz, of the sources");
            assert_eq!(musicbrainz.read(&asked, by.clone()).await.unwrap().map(|(_, _, records)| records.len()), Some(1));
            fake.clear();
            let artist = OwnArtist { name: "Glass Harbour".into(), mbid: Some(mbid.clone()), plays: 3 };
            let (kept, read) = discographies(&ud, &[artist], DISCOGRAPHIES_PER_LOOK, &|| false, &|_, _, _| {}, &by).await.unwrap();
            let titles: Vec<&str> = kept.get(&mbid).iter().flat_map(|(_, groups)| groups).map(|g| g.title.as_str()).collect();
            assert_eq!((read, titles, fake.asked().len()), (0, vec!["Harbour Lights"], 0), "source list {n}");
        }
    }

    /// F14.4: (a) an artist's three lists read at once ask MusicBrainz for their links once (20 rounds); (b) "Tide Tables Band", no
    /// MusicBrainz id: MusicBrainz's sure match A3 kept by its list's read first, then its links asked once, and Bandcamp's list read in
    /// the same round, never ending "does not know them" for having run first.
    #[tokio::test]
    async fn the_lists_of_one_artist_ask_musicbrainz_for_links_once() {
        let _state = cratarr_records::app::references::TestState::set().await;
        const A3: &str = "00000000-0000-4000-8000-000000000b03";
        let answers: Answers = Default::default();
        answers.lock().unwrap().insert(format!("/ws/2/artist/{A1}"), (200, links(&["https://kitetheory.bandcamp.com/"])));
        answers.lock().unwrap().insert(format!("/ws/2/artist/{A3}"), (200, links(&["https://tidetablesband.bandcamp.com/"])));
        let (by, fake) = fake_musicbrainz(&answers);
        // Each round's catalogue kept alive: a read is known by its catalogue's address, which a later one must not take.
        let mut rounds: Vec<Arc<Catalogue>> = Vec::new();
        for round in 0..20 {
            let cat = Arc::new(Catalogue::open(None).unwrap());
            rounds.push(cat.clone());
            let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::artist(artist), &Ref::new("musicbrainz", "artist", A1), "files")).unwrap());
            fake.clear();
            ended(&by, &cat, artist, &sources(), cratarr_core::app::moment::now_secs()).await;
            assert_eq!(fake.asked().iter().filter(|a| a.path.contains("/artist/")).count(), 1, "round {round}: once");
        }
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let band = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Tide Tables Band")).unwrap();
        let found: Vec<Arc<dyn ArtistList>> = vec![
            Arc::new(Source("musicbrainz", |a| Ok(Some((Ref::new("musicbrainz", "artist", A3), a.at("musicbrainz").is_none().then_some(FoundBy::Search), Vec::new()))))),
            Arc::new(Source("bandcamp", bandcamp)),
        ];
        fake.clear();
        ended(&by, &cat, band, &found, cratarr_core::app::moment::now_secs()).await;
        assert!(held(&cat, band).contains(&("musicbrainz:artist".into(), A3.into(), "search".into())), "(b) A3 kept");
        assert_eq!(fake.asked().iter().filter(|a| a.path.contains("/artist/")).count(), 1, "(b) its links asked once");
        assert!(PAGES_READ.lock().unwrap().contains(&"Tide Tables Band https://tidetablesband.bandcamp.com".to_string()), "(b) Bandcamp read in the same round");
    }
}

#[cfg(test)]
mod by_name_tests {
    use super::*;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_discography::discography_catalogue::records::Listing;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_records::app::discover::MbArtist;
    use cratarr_records::app::discover::mb_artist_by_name;
    use cratarr_records::app::discover::mb_artist_search;
    use cratarr_records::app::discover::mb_name_match;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueReferences};

    const A6: &str = "00000000-0000-4000-8000-000000000a66";

    /// A source of the test's own that finds artists by a name (`finds`): who it finds, and its list of anyone.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    struct Finder(&'static str, fn(&str) -> Result<Option<(Ref, bool)>>, fn(&ArtistAsked) -> Result<ListRead>);

    impl ArtistList for Finder {
        fn source(&self) -> &'static str {
            self.0
        }

        fn read<'a>(&'a self, a: &'a ArtistAsked, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, ListRead> {
            let answer = (self.2)(a);
            Box::pin(async move { answer })
        }

        fn on(&self) -> bool {
            self.0 != "musicbrainz" || cratarr_store::app::switches::is_on(cratarr_store::app::switches::MUSICBRAINZ)
        }

        fn finds(&self) -> bool {
            true
        }

        fn find<'a>(&'a self, name: &'a str, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, Option<(Ref, bool)>> {
            let found = (self.1)(name);
            Box::pin(async move { found })
        }
    }

    fn row(title: &str, refs: &[(&str, &str, &str)]) -> Listing {
        Listing { title: title.into(), kind: Some("album".into()), year: Some(2024), refs: refs.iter().map(|(s, k, v)| Ref::new(s, k, v)).collect(), ..Listing::default() }
    }

    /// G4 (MusicBrainz's fake, `MB_FAKE`, onto the seam): MusicBrainz's web service asked by an App with a fake (`Outside::faked`)
    /// is asked of that fake, counted there; another App's fake sees none of it. Red first: `mb_ws` pointed only at this thread's
    /// fake server, so a faked App's question reached nothing.
    #[tokio::test]
    async fn musicbrainz_is_asked_of_the_apps_own_fake() {
        let _state = cratarr_records::app::references::TestState::set().await;
        let answer: cratarr_core::app::reach::stand_ins::Answer = Arc::new(|_: &cratarr_core::app::reach::stand_ins::Asked| Some((200, r#"{"artists": []}"#.to_string())));
        let (mine, other) = (cratarr_outside::app::fake::Fake::new(answer.clone()), cratarr_outside::app::fake::Fake::new(answer));
        let found = mb_artist_by_name("Kite Theory", cratarr_outside::app::outside::By::faked(&mine)).await;
        assert!(matches!(found, Ok(None)), "answered by the fake: no one of the name ({found:?})");
        assert_eq!(mine.count_path("/ws/2/artist"), 1, "asked of the App's own fake");
        assert!(other.asked().is_empty(), "another App's fake asked nothing");
    }

    /// F18.3, F18.4, as SCENARIOS-DC3 ENT.2 (T-DC3-1, revised 2026-11-21 04:43) changes them: a page asked by a name no artist has is
    /// a lookup, never a birth. Whichever source would know the name (MusicBrainz's sure match A6, Discogs' id), none is asked and no
    /// artist made; the answer names no artist, lists nothing and reads nothing. (Was: an artist made by the source that knew the name.)
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn an_artist_page_by_a_name_none_has_makes_nothing_and_asks_no_one() {
        static ASKED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let _state = cratarr_store::app::switches::TEST_STATE.write().await;
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let mb: Arc<dyn ArtistList> = Arc::new(Finder(
            "musicbrainz",
            |name| {
                ASKED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok((name == "Glass Harbour").then(|| (Ref::new("musicbrainz", "artist", A6), true)))
            },
            |_| Ok(Some((Ref::new("musicbrainz", "artist", A6), None, vec![row("Cenotes", &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000a67")])]))),
        ));
        let discogs: Arc<dyn ArtistList> = Arc::new(Finder("discogs", |name| Ok((name == "Babon").then(|| (Ref::new("discogs", "artist", "17300128"), true))), |_| Ok(None)));
        let sources = [mb.clone(), discogs.clone()];
        for name in ["Glass Harbour", "Babon", "Nobody Knows"] {
            let m = missing_by_name(cat.clone(), name, &sources, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
            assert_eq!(cat.artist_of(name).unwrap(), None, "{name}: no artist made");
            assert!(m.artist.is_none() && !m.read.looking && m.albums.is_empty() && m.read.no_list.is_none(), "{name}: nothing answered, nothing read");
        }
        assert_eq!(ASKED.load(std::sync::atomic::Ordering::SeqCst), 0, "no source asked by a name");
        assert_eq!(cat.subject_of(&Ref::new("musicbrainz", "artist", A6)).unwrap(), Vec::<String>::new(), "no reference kept");
    }

    /// F18.5, as ENT.2 changes it: a name a build credited an artist of is that one (T-NAMES-6; among namesakes C55's first), nothing
    /// made; two asks at once by an unknown name make nothing. (Was: two asks made one artist, and A6's holder answered another spelling.)
    #[tokio::test]
    async fn an_artist_by_name_is_the_one_so_named_and_none_is_made() {
        let _state = cratarr_records::app::references::TestState::set().await;
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let mb: Arc<dyn ArtistList> = Arc::new(Finder("musicbrainz", |_| Ok(Some((Ref::new("musicbrainz", "artist", A6), true))), |_| Ok(None)));
        let sources = [mb];
        let (a, b) = tokio::join!(missing_by_name(cat.clone(), "Glass Harbour", &sources, cratarr_outside::app::outside::By::for_tests()), missing_by_name(cat.clone(), "Glass Harbour", &sources, cratarr_outside::app::outside::By::for_tests()));
        assert!(a.unwrap().artist.is_none() && b.unwrap().artist.is_none(), "an unknown name: no artist");
        let n: i64 = cat.db_for_tests().query_row("SELECT count(*) FROM artists", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0, "nothing made");
        // A build credited an artist of the name: that one.
        let built = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Tape Club")).unwrap();
        let found = missing_by_name(cat.clone(), "Tape Club", &sources, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        assert_eq!(found.artist.as_deref(), Some(cratarr_domain::ids::served::artist(built).as_str()), "C55: a bare name means the first");
    }

    /// H3 (the review of 1.2; A1.8's strict rule, as Discogs has it; X8): MusicBrainz tells namesakes apart only by a disambiguation,
    /// and answers a search for "Coma" with several "Coma"s at score 100. Never the first of them: two results of the name, whatever
    /// their scores or disambiguations, say none. One result of the name, MusicBrainz sure of it (95 or more): that one, case and
    /// quotes folded. One it is not sure of: none. The search asks for ten, so a namesake ranked past the third is seen.
    #[test]
    fn a_musicbrainz_namesake_is_never_matched_by_name() {
        let a = |id: &str, score: u32, name: &str| MbArtist { id: id.into(), score, name: name.into() };
        let (c1, c2) = ("00000000-0000-4000-8000-000000000c01", "00000000-0000-4000-8000-000000000c02");
        assert_eq!(mb_name_match(&[a(c1, 100, "Coma"), a(c2, 100, "Coma")], "Coma"), None, "two of the name at 100: neither");
        assert_eq!(mb_name_match(&[a(c1, 100, "Coma"), a("x", 98, "Comah"), a(c2, 80, "COMA")], "Coma"), None, "another of the name, however sure");
        assert_eq!(mb_name_match(&[a(c1, 100, "Coma"), a("x", 98, "Comah")], "coma"), Some(c1.to_string()), "one of the name");
        assert_eq!(mb_name_match(&[a(c1, 90, "Coma")], "Coma"), None, "one it is not sure of");
        assert_eq!(mb_name_match(&[a(c1, 100, "Coma"), a(c1, 100, "Coma")], "Coma"), Some(c1.to_string()), "one id answered twice is one");
        let url = mb_artist_search("Coma", &cratarr_outside::app::outside::By::for_tests()).unwrap();
        assert!(url.query_pairs().any(|(k, v)| k == "limit" && v == "10"), "ten asked: {url}");
    }
}

#[cfg(test)]
mod listing_tests {
    use super::*;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_records::app::discover::Group;
    use cratarr_records::app::discover::label_listings;
    use cratarr_records::app::discover::label_named;
    use cratarr_records::app::discover::next_offset;

    fn fixture(name: &str) -> serde_json::Value {
        let text = match name {
            "groups" => include_str!("../../../../tests/fixtures/listings/mb-release-groups-url-rels.json"),
            "offset 100" => include_str!("../../../../tests/fixtures/listings/mb-release-groups-offset100.json"),
            "label search" => include_str!("../../../../tests/fixtures/listings/mb-label-search.json"),
            _ => include_str!("../../../../tests/fixtures/listings/mb-label-releases.json"),
        };
        serde_json::from_str(text).unwrap()
    }

    /// S13: an artist's release groups with their links (`inc=url-rels`, MusicBrainz's answer trimmed): the albums and EPs of
    /// their own that are out, each with its pages elsewhere, a Discogs master among them, which a kept discography's listing
    /// takes as a reference; where the next page starts, and none past the end.
    #[test]
    fn an_artists_groups_carry_their_links_and_their_pages() {
        let v = fixture("groups");
        let groups = groups_of(&v, "2026-11-16");
        assert_eq!(
            groups.iter().map(|g| (g.title.as_str(), g.kind.as_deref(), g.year)).collect::<Vec<_>>(),
            [("Trans Canada Highway", Some("EP"), Some(2006)), ("Music Has the Right to Children", Some("Album"), Some(1998)), ("Inferno", Some("Album"), Some(2026)), ("Hi Scores", Some("EP"), Some(1996))],
            "no demo, compilation or single"
        );
        assert_eq!(cratarr_records::app::discogs::id_in(&groups[1].links, "master"), Some(1893), "{:?}", groups[1].links);
        assert_eq!(groups[1].links.len(), 3, "AllMusic, Discogs, Wikidata, each once");
        assert!(groups_of(&v, "2026-01-01").iter().all(|g| g.title != "Inferno"), "not out on that day");
        assert_eq!(next_offset(&v, "release-group"), Some(7));
        assert_eq!(next_offset(&fixture("offset 100"), "release-group"), None, "past the end: the count and no rows");
        let listings = group_listings(groups.clone());
        assert_eq!(listings[1].refs, [Ref::new("musicbrainz", "release-group", &groups[1].id), Ref::new("discogs", "master", "1893")]);
        let kept_before: Vec<Group> = serde_json::from_str(r#"[{"id":"x","title":"Old","kind":"Album","year":2001}]"#).unwrap();
        assert!(kept_before[0].links.is_empty(), "a discography kept before links were read");
    }

    /// S13: a label by its name, with "Records" or without: the imprint, which MusicBrainz names shorter than the company
    /// behind it; none for another name. A label's releases, each release group once, with its type and first year.
    #[test]
    fn a_label_by_its_name_and_its_releases() {
        let search = fixture("label search");
        let imprint = "46f0f4cd-8aab-4b33-b698-f459faf64190";
        assert_eq!(label_named(&search, "Warp Records").as_deref(), Some(imprint));
        assert_eq!(label_named(&search, "warp").as_deref(), Some(imprint));
        assert_eq!(label_named(&search, "Wharf"), None);
        // A real answer (`inc=release-groups+artist-credits`, captured 2026-11-16 on the owner's yes), trimmed.
        let v = fixture("label releases");
        let listed = label_listings(&v);
        assert_eq!(
            listed.iter().map(|l| (l.title.as_str(), l.artist.as_str(), l.kind.as_deref(), l.year, l.released.as_deref())).collect::<Vec<_>>(),
            [
                ("Surfing on Sine Waves", "Polygon Window", Some("album"), Some(1992), Some("1992")),
                ("Hothead EP", "DIY", Some("single"), Some(1993), Some("1993-02-22")),
                ("Hey! Hey! Can U Relate", "DJ Mink featuring The K.I.D & Carruthers", Some("single"), Some(1990), Some("1990-04-23")),
            ],
            "two releases of one group, one record, by its group's title (the release says \"Hothead\"); each artist as the release credits              them, joined as it joins them: the names the files and `track_fetch` give, not MusicBrainz's own (\"DiY\", \"The K.I.D.\")"
        );
        assert_eq!(listed[0].refs, [Ref::new("musicbrainz", "release-group", "0afb7bd6-33a9-3a01-8765-f1de0a1f0972")]);
        assert_eq!(next_offset(&v, "release"), Some(4));
    }
}

#[cfg(test)]
mod folded_tests {
    use super::{Missing, folded};

    fn row(group: &str, title: &str, kind: &str, released: Option<&str>) -> Missing {
        Missing {
            record: None,
            title: title.into(),
            artist: "Wax Tailor".into(),
            year: released.and_then(|d| d[..4].parse().ok()),
            kind: Some(kind.into()),
            cover: format!("/api/covers/release-group/{group}"),
            release_group: Some(group.into()),
            discogs_master: None,
            discogs_release: None,
            bandcamp: None,
            request: None,
            was_until: None,
            of: None,
            released: released.map(Into::into),
            versions: Vec::new(),
        }
    }

    fn shown(v: &[Missing]) -> Vec<String> {
        v.iter()
            .map(|m| match m.versions.is_empty() {
                true => m.release_group.clone().unwrap_or_default(),
                false => format!("[{}]", m.versions.iter().map(|x| x.release_group.clone().unwrap_or_default()).collect::<Vec<_>>().join(" ")),
            })
            .collect()
    }

    /// Seen: Wax Tailor's "Dusty Rainbow From the Dark" (Album, 2012-09-10), two MusicBrainz release groups, two cards.
    #[test]
    fn the_same_title_kind_and_date_is_one_card_of_its_versions() {
        let dusty = "Dusty Rainbow From the Dark";
        let v = folded(vec![
            row("a", "Hope & Sorrow", "Album", Some("2007-04-02")),
            row("b", dusty, "Album", Some("2012-09-10")),
            row("c", "In the Mood for Life", "Album", Some("2009-09-21")),
            row("d", dusty, "Album", Some("2012-09-10")),
        ]);
        assert_eq!(shown(&v), ["a", "[b d]", "c"], "one card at the first one's place, its versions in their order");
        let card = &v[1];
        assert_eq!((card.title.as_str(), card.kind.as_deref(), card.released.as_deref(), card.year), (dusty, Some("Album"), Some("2012-09-10"), Some(2012)));
        assert_eq!((&card.record, &card.release_group, &card.bandcamp), (&None, &None, &None), "the card chooses none of them: no references of its own");
    }

    #[test]
    fn a_title_kind_or_date_differing_keeps_them_apart() {
        let apart = |a: Missing, b: Missing| shown(&folded(vec![a, b]));
        let base = || row("a", "Dusty Rainbow From the Dark", "Album", Some("2012-09-10"));
        assert_eq!(apart(row("a", "X (Bonus 1)", "Album", Some("2012-09-10")), row("b", "X (Bonus 2)", "Album", Some("2012-09-10"))), ["a", "b"], "titles");
        assert_eq!(apart(base(), row("b", "Dusty Rainbow From the Dark", "EP", Some("2012-09-10"))), ["a", "b"], "kinds");
        assert_eq!(apart(base(), row("b", "Dusty Rainbow From the Dark", "Album", Some("2012-09-11"))), ["a", "b"], "dates");
        assert_eq!(apart(base(), row("b", "Dusty Rainbow From the Dark", "Album", Some("2012"))), ["a", "b"], "a year is not the date");
        assert_eq!(apart(row("a", "T", "Album", None), row("b", "T", "Album", None)), ["a", "b"], "no date is not the same date");
        assert_eq!(apart(base(), base()).len(), 1, "the same: one card");
        let three = folded(vec![base(), row("b", "Dusty Rainbow From the Dark", "Album", Some("2012-09-10")), row("c", "Dusty Rainbow From the Dark", "Album", Some("2012-09-10"))]);
        assert_eq!(shown(&three), ["[a b c]"], "three versions, one card");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::testing::c;
    use cratarr_records::app::discover::FoundBy;
    use cratarr_records::app::discover::MB_BUSY_PAUSE;
    use cratarr_records::app::discover::VARIOUS_ARTISTS;
    use cratarr_records::app::discover::mb_page;
    use cratarr_listening::app::listening_data::UserDataPlays;

    /// K6: how an id was found is a type, kept as its word.
    #[test]
    fn how_an_id_was_found_is_kept_as_its_word() {
        assert_eq!([FoundBy::Link.word(), FoundBy::Search.word()], ["link", "search"]);
    }

    /// O6c: a background read under a busy MusicBrainz waits only the gate's refusals (`busy_reads`).
    #[tokio::test(start_paused = true)]
    async fn a_background_page_of_musicbrainz_waits_only_the_gates_refusals() {
        let read = mb_page("release-group", &[("artist", "0f0e0d0c-0b0a-4909-8807-060504030201")], 0, cratarr_outside::app::outside::By::background_for_tests());
        cratarr_records::app::busy_reads::waits_only_the_gates_refusals(true, MB_BUSY_PAUSE, read).await;
    }

    #[test]
    fn an_artists_plays_are_ones_own_none_heard_while_following() {
        let u = cratarr_store::userdata::UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-1", "p1"), "al-1", &["ar-a".to_string()], 100)).unwrap();
        let along = cratarr_store::userdata::parts::annotations::Heard { event: Some("f1".into()), followed: true, ..cratarr_store::userdata::parts::annotations::Heard::counted(200) };
        u.file().write_blocking(|ud_tx| u.record(ud_tx, &AccountId::from_raw("me"), ("tr-2", "p2"), "al-2", &["ar-a".to_string(), "ar-b".to_string()], &along)).unwrap();
        let plays = artist_plays(&u, "me").unwrap();
        assert_eq!(plays.get("ar-a"), Some(&1), "the followed play left out");
        assert_eq!(plays.get("ar-b").copied().unwrap_or(0), 0, "only heard while following: not played");
    }

    #[test]
    fn an_albums_own_pages_else_a_search_there() {
        let own = listen_links(
            &["https://www.discogs.com/master/1".into(), "https://artist.bandcamp.com/album/x".into(), "https://www.youtube.com/playlist?list=OLAK5uy".into()],
            "Bonobo",
            "Migration",
        );
        assert_eq!(own[0], Link { name: "Bandcamp".into(), url: "https://artist.bandcamp.com/album/x".into() });
        assert_eq!(own[1].name, "YouTube");
        let none = listen_links(&[], "Bonobo", "Migration");
        assert_eq!(none.len(), 1, "no Bandcamp link without its page (decision 0071)");
        assert_eq!(none[0].name, "Search YouTube");
        assert!(none[0].url.contains("search_query=Bonobo+Migration"));
    }

    /// SCENARIOS-CI CI.1: a fresh release's credited artists judged by their MusicBrainz ids, never by its credit line. "For
    /// Clarinets" by "Tara Clerkin & Memotone", Memotone had: not new, "New from Memotone". An id nobody here holds, whose line is a
    /// had artist's name: new, the name deciding nothing. Various Artists is nobody's.
    #[test]
    fn fresh_judges_each_credited_artist_by_id() {
        let (tara, memotone) = ("4a1b0000-0000-4000-8000-000000000001", "4a1b0000-0000-4000-8000-000000000002");
        let release = |line: &str, ids: &[&str]| {
            serde_json::json!({ "release_group_mbid": "rg-fc", "release_name": "For Clarinets", "release_date": "2026-11-20",
                "release_group_primary_type": "Album", "artist_credit_name": line, "artist_mbids": ids })
        };
        let had = |m: &str| (m == memotone).then(|| ("ar-2286".to_string(), "Memotone".to_string()));
        let mut fc = fresh_candidate(&release("Tara Clerkin & Memotone", &[tara, memotone])).unwrap();
        assert_eq!(fc.credited.iter().map(|a| a.mbid.as_str()).collect::<Vec<_>>(), [tara, memotone], "one per id, in the credit's order");
        judge_credited(&mut fc, &had);
        assert_eq!(fc.why, "New from Memotone");
        assert_eq!(fc.artist, "Tara Clerkin & Memotone", "the line stays the card's words");
        let list = one_list(vec![fc], &|_: &Candidate| false, &HashSet::new(), &HashSet::new(), &HashSet::new());
        assert!(!list[0].new_artist, "a credited artist had: not new to you");
        assert_eq!(list[0].credited[0], Credited { mbid: tara.into(), id: None, name: None });
        assert_eq!(list[0].credited[1], Credited { mbid: memotone.into(), id: Some("ar-2286".into()), name: Some("Memotone".into()) });
        let mut other = fresh_candidate(&release("Memotone", &[tara])).unwrap();
        judge_credited(&mut other, &had);
        let known: HashSet<String> = [loose("Memotone")].into();
        let list = one_list(vec![other], &|_: &Candidate| false, &known, &HashSet::new(), &HashSet::new());
        assert!(list[0].new_artist, "judged by the id alone, never by the line");
        assert_eq!(list[0].why, ["New from Memotone"], "none had: the line");
        assert!(fresh_candidate(&release("Various Artists", &[VARIOUS_ARTISTS])).unwrap().credited.is_empty());
    }

    /// SCENARIOS-LF LF.3: Last.fm's refusal is no note on Discover (Health says it, once); any other failure is.
    #[test]
    fn a_pro_refusal_is_no_discover_note() {
        assert_eq!(lastfm_note(&anyhow::Error::new(cratarr_outside::app::lastfm::ProRequired)), None);
        assert_eq!(lastfm_note(&anyhow::anyhow!("Last.fm did not answer")).as_deref(), Some("Last.fm could not be asked: Last.fm did not answer"));
    }

    /// LF.3, LOOK-2: the note of a question Last.fm never answered is its trouble in plain words, no address and no system's error.
    #[tokio::test(start_paused = true)]
    async fn a_last_fm_note_is_its_trouble_alone() {
        let fake = cratarr_outside::app::fake::Fake::new(Arc::new(|_: &cratarr_core::app::reach::stand_ins::Asked| None));
        fake.silence("lastfm");
        let auth = Auth { key: ["0123456789abcdef"; 2].concat(), signed: None, source: cratarr_outside::app::outside::Source::LastFmAccount };
        let e = fm(&auth, cratarr_outside::app::outside::By::faked_alone(&fake), "artist.getSimilar", &[]).await.unwrap_err();
        assert_eq!(lastfm_note(&e).as_deref(), Some("Last.fm could not be asked: Last.fm did not answer in time"));
    }

    /// SCENARIOS-LF LF.5: the artists like the account's come from ListenBrainz's similar artists (`from_related`, judged by id),
    /// seeded by the most played library artists by their MusicBrainz ids, then the ListenBrainz user's top artists not among them.
    #[test]
    fn similar_artists_come_from_listenbrainz_by_id() {
        let id = |n: usize| format!("5c4a6d1e-9f8b-4c3a-8d2e-{n:012x}");
        let own = |name: &str, mbid: Option<&str>, plays: u32| OwnArtist { name: name.into(), mbid: mbid.map(Into::into), plays };
        let artists = vec![
            own("Less", Some(&id(3)), 3),
            own("Unplayed", Some(&id(4)), 0),
            own("No id", None, 50),
            own("Most", Some(&id(9)), 9),
        ];
        let theirs = vec![("Most".to_string(), id(9).to_uppercase()), ("Theirs".to_string(), id(7))];
        let pair = |n: &str, m: String| (n.to_string(), m);
        assert_eq!(similar_seeds(&artists, &theirs), [pair("Most", id(9)), pair("Less", id(3)), pair("Theirs", id(7))]);
        let many: Vec<OwnArtist> = (0..OWN_SEEDS + 5).map(|i| own(&format!("A{i}"), Some(&id(1_000 + i)), 100 - i as u32)).collect();
        assert_eq!(similar_seeds(&many, &[]).len(), OWN_SEEDS);
        let look = cratarr_test_utils::code::production(include_str!("discover.rs"));
        assert_eq!(look.matches(["from_related(catalogue, userdata, &similar", "_seeds("].concat().as_str()).count(), 1, "the look asks it");
    }

    /// A look asks MusicBrainz by a MusicBrainz id alone: an artist row's `mbid` is filled from the album's artist credit,
    /// whatever source that was, so it can hold a Discogs artist id, a Discogs number or a Bandcamp page. MusicBrainz answers
    /// those with 400, they are never kept, and each sorts first every look and spends one of its twenty-five again.
    #[test]
    fn a_look_asks_musicbrainz_by_a_musicbrainz_id_alone() {
        let own = |name: &str, mbid: Option<&str>, plays: u32| OwnArtist { name: name.into(), mbid: mbid.map(Into::into), plays };
        let artists = vec![
            own("Bobby Donny", Some("370175"), 9),
            own("Ace Series", Some("4065073"), 8),
            own("Bobby Donny & Ace Series", Some("https://bobbydonny-aceseries.bandcamp.com"), 7),
            own("No id", None, 6),
            own("A real one", Some("5c4a6d1e-9f8b-4c3a-8d2e-1a7b3c9d5e6f"), 1),
        ];
        let asked: Vec<&str> = askable(&artists).iter().filter_map(|a| a.mbid.as_deref()).collect();
        assert!(!asked.contains(&"370175"), "a Discogs artist id is no id MusicBrainz answers by");
        assert!(!asked.contains(&"4065073"), "a Discogs number is no id MusicBrainz answers by");
        assert!(!asked.iter().any(|m| m.starts_with("https://")), "a Bandcamp page is no id MusicBrainz answers by");
        assert_eq!(asked, ["5c4a6d1e-9f8b-4c3a-8d2e-1a7b3c9d5e6f"], "the one real id, asked; the most played are not asked by what they hold");
    }

    /// A seed is a MusicBrainz id alone (LF.5): `similar_seeds` hands ListenBrainz the most played artists' ids, and one that is
    /// a Discogs artist id, a Discogs number or a Bandcamp page is answered with 400 there too.
    #[test]
    fn a_seed_is_a_musicbrainz_id_alone() {
        let own = |name: &str, mbid: Option<&str>| OwnArtist { name: name.into(), mbid: mbid.map(Into::into), plays: 1 };
        let artists = vec![
            own("Bobby Donny", Some("370175")),
            own("Ace Series", Some("4065073")),
            own("Bobby Donny & Ace Series", Some("https://bobbydonny-aceseries.bandcamp.com")),
            own("No id", None),
            own("A real one", Some("5c4a6d1e-9f8b-4c3a-8d2e-1a7b3c9d5e6f")),
        ];
        assert_eq!(
            similar_seeds(&artists, &[]),
            [("A real one".to_string(), "5c4a6d1e-9f8b-4c3a-8d2e-1a7b3c9d5e6f".to_string())],
            "a seed is a MusicBrainz id alone: a Discogs artist id, a Discogs number and a Bandcamp page seed nothing"
        );
    }

    /// LF.5: a ListenBrainz user's top artists read by their MusicBrainz ids; one without an id is no seed.
    #[test]
    fn top_artists_are_read_by_id() {
        let answer = serde_json::json!({ "payload": { "artists": [
            { "artist_name": "One", "artist_mbid": "m-1", "listen_count": 9 },
            { "artist_name": "Two", "artist_mbids": ["m-2", "m-x"], "listen_count": 5 },
            { "artist_name": "Nobody", "listen_count": 4 },
        ] } });
        assert_eq!(lb_top_artists_of(&answer), [("One".to_string(), "m-1".to_string()), ("Two".to_string(), "m-2".to_string())]);
        assert!(lb_top_artists_of(&serde_json::json!({})).is_empty());
    }

    /// LF.6: a key with Pro still adds Last.fm's picks beside ListenBrainz's; an album both find is one card with both sources,
    /// its fit the best of either, no source ranked above the other.
    #[test]
    fn a_pro_key_adds_last_fm_beside_listenbrainz() {
        let cards = listed(vec![
            c("Both", "Theirs", Some("rg-b"), "lastfm", "Like Mine", 0.6),
            c("Both", "Theirs", Some("rg-b"), "related", "Like Yours", 0.9),
        ]);
        assert_eq!(cards.len(), 1);
        let mut sources = cards[0].sources.clone();
        sources.sort();
        assert_eq!(sources, ["Last.fm", "ListenBrainz"]);
        let mut why = cards[0].why.clone();
        why.sort();
        assert_eq!(why, ["Like Mine", "Like Yours"]);
        assert_eq!(cards[0].fits.artists, Some(0.9));
    }

    /// LF.7: a card's listeners are ListenBrainz's listeners of its release group, asked in a few batches a look; Last.fm's album
    /// info is asked no more.
    #[test]
    fn listeners_come_from_listenbrainz_in_one_batch() {
        let groups: Vec<String> = (0..LISTENERS_BATCH * 2 + 1).map(|i| format!("rg-{i}")).collect();
        let batches = listeners_batches(&groups);
        assert_eq!(batches.len(), 3);
        assert_eq!(batches[0]["release_group_mbids"].as_array().map(Vec::len), Some(LISTENERS_BATCH));
        assert_eq!(batches[2]["release_group_mbids"], serde_json::json!([format!("rg-{}", LISTENERS_BATCH * 2)]));
        assert!(listeners_batches(&[]).is_empty());
        let answer = serde_json::json!([
            { "release_group_mbid": "rg-a", "total_listen_count": 900, "total_user_count": 12000 },
            { "release_group_mbid": "rg-none", "total_listen_count": null, "total_user_count": null },
            { "release_group_mbid": "rg-zero", "total_listen_count": 0, "total_user_count": 0 },
        ]);
        assert_eq!(listeners_of(&answer), HashMap::from([("rg-a".to_string(), 12000u64)]));
        let look = cratarr_test_utils::code::production(include_str!("discover.rs"));
        assert!(!look.contains(["\"album", ".getinfo\""].concat().as_str()), "Last.fm's album info asked no more");
    }

    /// One list of `candidates`, nothing had or answered.
    /// G7: a card carries its artist's MusicBrainz id where its source gave one, as one of two sources' did; none where neither.
    #[test]
    fn a_card_carries_its_artists_musicbrainz_id() {
        let m = "00000000-0000-4000-8000-000000000394";
        let cards = listed(vec![
            c("Moon", "Zero 7", Some("rg-m"), "lastfm", "Like Air", 0.8),
            Candidate { artist_mbid: Some(m.into()), ..c("Moon", "Zero 7", Some("rg-m"), "related", "Like Bonobo", 0.5) },
            c("Lamplight", "Kite Theory", Some("rg-l"), "listenbrainz", "Recommended by ListenBrainz", 0.4),
        ]);
        let ids: Vec<(&str, Option<&str>)> = cards.iter().map(|s| (s.album.as_str(), s.artist_mbid.as_deref())).collect();
        assert_eq!(ids, [("Moon", Some(m)), ("Lamplight", None)]);
    }

    fn listed(candidates: Vec<Candidate>) -> Vec<Suggestion> {
        one_list(candidates, &|_: &Candidate| false, &HashSet::new(), &HashSet::new(), &HashSet::new())
    }

    fn mode_of(found: &Found, album: &str) -> (Option<Mode>, f64) {
        let s = found.albums.iter().find(|s| s.album == album).unwrap();
        (s.mode, s.score)
    }

    #[test]
    fn each_source_fits_its_own_reason() {
        let list = listed(vec![
            c("Gap", "Mine", Some("rg-g"), "discography", "Missing from Mine's albums", 0.7),
            c("Gap", "Mine", Some("rg-g"), "listenbrainz", "Recommended by ListenBrainz", 0.4),
            c("Like", "Theirs", Some("rg-l"), "lastfm", "Like Mine", 0.9),
            c("Like", "Theirs", Some("rg-l"), "related", "Like Mine", 0.95),
            c("New", "Mine", Some("rg-n"), "fresh", "New from Mine", 0.8),
        ]);
        let fits = |a: &str| list.iter().find(|s| s.album == a).unwrap().fits;
        assert_eq!(fits("Gap"), Fits { gaps: Some(0.7), alike: Some(0.4), ..Fits::default() });
        assert_eq!(fits("Like"), Fits { artists: Some(0.95), ..Fits::default() }, "the best of one reason kept");
        assert_eq!(fits("New"), Fits { fresh: Some(0.8), ..Fits::default() });
    }

    #[test]
    fn the_reason_that_fits_best_is_the_mode() {
        let fresh = Candidate { released: Some("2026-10-01".into()), ..c("Out now", "Theirs", Some("rg-o"), "listenbrainz", "Recommended by ListenBrainz", 0.3) };
        let old = Candidate { released: Some("2026-01-01".into()), ..c("Out long ago", "Theirs", Some("rg-x"), "listenbrainz", "Recommended by ListenBrainz", 0.3) };
        let mut found = Found {
            albums: listed(vec![
                c("Gap wins", "Mine", Some("rg-g"), "discography", "Missing from Mine's albums", 0.7),
                c("Gap wins", "Mine", Some("rg-g"), "listenbrainz", "Recommended by ListenBrainz", 0.5),
                c("Alike wins", "Mine", Some("rg-a"), "discography", "Missing from Mine's albums", 0.3),
                c("Alike wins", "Mine", Some("rg-a"), "listenbrainz", "Recommended by ListenBrainz", 0.9),
                c("Even", "New one", Some("rg-e"), "related", "Like Mine", 0.6),
                c("Even", "New one", Some("rg-e"), "listenbrainz", "Recommended by ListenBrainz", 0.6),
                fresh,
                old,
            ]),
            ..Found::default()
        };
        modes(&mut found, "2026-08-01");
        assert_eq!(mode_of(&found, "Gap wins"), (Some(Mode::Gaps), 0.7));
        assert_eq!(mode_of(&found, "Alike wins"), (Some(Mode::Alike), 0.9));
        assert_eq!(mode_of(&found, "Even"), (Some(Mode::Artists), 0.6), "even: the narrower reason");
        assert_eq!(mode_of(&found, "Out now"), (Some(Mode::Fresh), 0.3), "out in the last three months: fresh, as well as it fits");
        assert_eq!(mode_of(&found, "Out long ago"), (Some(Mode::Alike), 0.3));
    }

    /// 0.19.4 (the owner, 2026-12-11, by question: New artists listed Lee 'Scratch' Perry, held here, by Return of Wax with
    /// "Missing from…" and "Like The Heptones"): New artists holds only artists the account has not. A suggestion with a reason or
    /// a credit proving the artist had never takes the Artists mode, its "Like" fit counting for Alike; a merge keeps had once
    /// either candidate proved it, in either order.
    #[test]
    fn new_artists_holds_only_artists_the_account_has_not() {
        let gap = c("Return of Wax", "Lee 'Scratch' Perry", Some("rg-w"), "discography", "Missing from Lee 'Scratch' Perry's albums", 0.5);
        let like = c("Return of Wax", "Lee 'Scratch' Perry", Some("rg-w"), "related", "Like The Heptones", 0.9);
        for (order, list) in [("the gap first", vec![gap.clone(), like.clone()]), ("the like first", vec![like.clone(), gap.clone()])] {
            let mut found = Found { albums: listed(list), ..Found::default() };
            assert!(!found.albums[0].new_artist, "{order}: had, as its gap proves");
            modes(&mut found, "2026-08-01");
            assert_eq!(mode_of(&found, "Return of Wax"), (Some(Mode::Alike), 0.9), "{order}: its Like counts for Alike, never Artists");
            assert!(found.artists.is_empty(), "{order}: no New artists entry");
        }
        let closer = c("Return of Wax", "Lee 'Scratch' Perry", Some("rg-w"), "discography", "Missing from Lee 'Scratch' Perry's albums", 0.95);
        let mut found = Found { albums: listed(vec![like.clone(), closer]), ..Found::default() };
        modes(&mut found, "2026-08-01");
        assert_eq!(mode_of(&found, "Return of Wax"), (Some(Mode::Gaps), 0.95), "the gap fitting better: Gaps");
        let unheld = Credited { mbid: "00000000-0000-4000-8000-000000000791".into(), id: None, name: None };
        let credited = Candidate { credited: vec![unheld], ..c("Return of Wax", "Lee 'Scratch' Perry", Some("rg-w"), "related", "Like The Heptones", 0.9) };
        for (order, list) in [("the gap first", vec![gap.clone(), credited.clone()]), ("the credit first", vec![credited.clone(), gap.clone()])] {
            assert!(!listed(list)[0].new_artist, "{order}: a credit by no id here never undoes the gap's proof");
        }
    }

    /// 0.19.4 (the owner, 2026-12-11, by question): one card per album. A suggestion with no release group joins the one with it that
    /// shares its Bandcamp page, or the only one of its artist and title, in either order, every reason kept; two releases of one name
    /// stay two, and one by that name alone joins neither.
    #[test]
    fn one_card_per_album_by_its_page_or_its_one_release_group() {
        let (rg, rg2) = ("95c61411-9db3-436a-97f5-d82cdb224f31", "95c61411-9db3-436a-97f5-d82cdb224f32");
        let page = "https://tricky.bandcamp.com/album/different-when-its-silent-2";
        let album = "Different When It's Silent";
        let with = Candidate { bandcamp: Some(page.into()), ..c(album, "Tricky", Some(rg), "related", "Like Nightmares On Wax", 0.6) };
        let paged = Candidate { bandcamp: Some(page.into()), ..c(album, "Tricky", None, "lastfm", "Like Waldeck", 0.5) };
        let named = c(album, "Tricky", None, "lastfm", "Like Waldeck", 0.5);
        for (how, other) in [("by its page", paged), ("by its name", named.clone())] {
            for (order, list) in [("with first", vec![with.clone(), other.clone()]), ("without first", vec![other.clone(), with.clone()])] {
                let l = listed(list);
                assert_eq!(l.len(), 1, "{how}, {order}: one card");
                assert_eq!(l[0].key, key_of(&with), "{how}, {order}: by its release group");
                assert!(l[0].why.iter().any(|w| w == "Like Nightmares On Wax") && l[0].why.iter().any(|w| w == "Like Waldeck"), "{how}, {order}: every reason");
            }
        }
        let plain = c(album, "Tricky", Some(rg), "related", "Like Nightmares On Wax", 0.6);
        let reissue = c(album, "Tricky", Some(rg2), "related", "Like Massive Attack", 0.6);
        assert_eq!(listed(vec![plain, reissue, named]).len(), 3, "two releases of one name stay two; one by the name alone joins neither");
    }

    /// LOOK-3: a composer's 96 gaps and 600 other gaps, all fitting better, leave every new record of the library's artists on Fresh
    /// and Alike its own, though new records known from the discographies alone fit no better than a gap does.
    #[test]
    fn no_page_takes_another_pages_places() {
        let gap = |n: usize, artist: &str, released: &str, fit: f64| {
            let of = format!("Missing from {artist}'s albums");
            Candidate { released: Some(released.into()), ..c(&format!("{artist} {n}"), artist, Some(&format!("rg-{artist}-{n}")), "discography", &of, fit) }
        };
        let mut found: Vec<Candidate> = (0..96).map(|n| gap(n, "Composer", "1890", 0.9)).collect();
        found.extend((0..600).map(|n| gap(0, &format!("Artist {n}"), "2001-05-01", 0.6)));
        found.extend((0..51).map(|n| gap(0, &format!("Out now {n}"), "2026-09-15", 0.2)));
        found.extend((0..30).map(|n| c(&format!("Alike {n}"), "Someone", Some(&format!("rg-alike-{n}")), "listenbrainz", "Recommended by ListenBrainz", 0.1)));
        let mut look = Found { albums: in_rooms(listed(found), "2026-08-01"), ..Found::default() };
        modes(&mut look, "2026-08-01");
        let on = |m: Mode| look.albums.iter().filter(|s| s.mode == Some(m)).count();
        assert_eq!((on(Mode::Fresh), on(Mode::Alike), on(Mode::Gaps)), (51, 30, 240));
        assert_eq!(look.albums.iter().filter(|s| s.artist == "Composer").count(), 3, "a few of the composer's");
    }

    #[test]
    fn a_fresh_source_out_of_date_is_not_fresh() {
        let mut found = Found {
            albums: listed(vec![Candidate { released: Some("2025-12-01".into()), ..c("Was new", "Mine", Some("rg-w"), "fresh", "New from Mine", 0.8) }]),
            ..Found::default()
        };
        modes(&mut found, "2026-08-01");
        assert_eq!(mode_of(&found, "Was new").0, Some(Mode::Alike), "a reason it no longer has is no mode");
    }

    #[test]
    fn a_date_is_fresh_only_as_far_as_it_says() {
        assert!(out_since(Some("2026-08-01"), "2026-08-01"));
        assert!(out_since(Some("2026-09"), "2026-08-15"));
        assert!(!out_since(Some("2026-08"), "2026-08-15"), "a month that began before");
        assert!(!out_since(Some("2026"), "2026-01-01"), "a year alone never");
        assert!(!out_since(None, "2026-01-01"));
    }

    #[test]
    fn the_artists_mode_lists_each_artist_once_with_their_records_best_first() {
        let mut found = Found {
            albums: listed(vec![
                c("First", "New one", Some("rg-1"), "related", "Like Mine", 0.5),
                c("Second", "New one", Some("rg-2"), "lastfm", "Like Yours", 0.9),
                c("Other", "Another", Some("rg-3"), "related", "Like Mine", 0.7),
                c("Gap", "Mine", Some("rg-4"), "discography", "Missing from Mine's albums", 0.6),
            ]),
            ..Found::default()
        };
        found.albums.iter_mut().find(|s| s.album == "First").unwrap().artist_photo = true;
        modes(&mut found, "2026-08-01");
        let names: Vec<&str> = found.artists.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["New one", "Another"], "the best fit first");
        let one = &found.artists[0];
        assert_eq!(one.records, [AlbumKey::group("rg-2"), AlbumKey::group("rg-1")]);
        assert_eq!(one.why, ["Like Yours", "Like Mine"], "the best record's reasons first");
        assert_eq!(one.score, 0.9);
        assert_eq!(one.photo.as_deref(), Some("/api/discover/artist/photo?name=New+one"));
        assert!(found.artists[1].photo.is_none());
    }

    #[test]
    fn a_look_kept_before_the_fits_gets_its_mode_from_its_reasons() {
        let s = |why: &str, new_artist: bool| Suggestion { why: vec![why.into()], new_artist, ..listed(vec![c("A", "B", Some("rg"), "listenbrainz", "x", 0.5)]).remove(0) };
        let mut found = Found { albums: vec![], ..Found::default() };
        for (album, why, new) in [("g", "Missing from B's albums", false), ("f", "New from B", false), ("l", "Like C", true), ("r", "Recommended by ListenBrainz", true)] {
            let mut x = s(why, new);
            x.album = album.into();
            x.key = AlbumKey::from_raw(album);
            x.fits = Fits::default();
            found.albums.push(x);
        }
        modes(&mut found, "2026-08-01");
        let m: Vec<Option<Mode>> = found.albums.iter().map(|s| s.mode).collect();
        assert_eq!(m, [Some(Mode::Gaps), Some(Mode::Alike), Some(Mode::Artists), Some(Mode::Alike)], "New from without a date is not fresh");
    }

    #[test]
    fn plays_weigh_the_gaps_and_the_fresh() {
        let mut list = listed(vec![
            c("Gap", "Mine", Some("rg-g"), "discography", "Missing from Mine's albums", 0.9),
            c("New", "Mine", Some("rg-n"), "fresh", "New from Mine", 0.8),
            c("Theirs", "Theirs", Some("rg-t"), "fresh", "New from Theirs", 0.8),
        ]);
        weigh(&mut list, &HashMap::from([("mine".to_string(), 10), ("most".to_string(), 20)]));
        let of = |a: &str| list.iter().find(|s| s.album == a).unwrap().clone();
        assert_eq!(of("Gap").artist_plays, Some(10));
        assert!((of("New").fits.fresh.unwrap() - 0.65).abs() < 1e-9, "a new record fits as much as its artist is played");
        assert_eq!((of("Theirs").artist_plays, of("Theirs").fits.fresh), (None, Some(0.8)), "an artist the library has not: as found");
    }

    #[test]
    fn one_album_from_two_sources_is_one_suggestion_with_both_reasons_and_first() {
        let list = one_list(
            vec![
                c("Black Sands", "Bonobo", Some("rg-bs"), "listenbrainz", "Recommended by ListenBrainz", 0.9),
                c("Moon Safari", "Air", None, "lastfm", "Like Bonobo", 1.0),
                c("Black Sands", "Bonobo", Some("rg-bs"), "exploration", "In your Weekly Exploration", 0.6),
                c("Black Sands", "Bonobo", Some("rg-bs"), "listenbrainz", "Recommended by ListenBrainz", 0.5),
            ],
            &|_: &Candidate| false,
            &HashSet::from([loose("Bonobo")]),
            &HashSet::new(),
            &HashSet::new(),
        );
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].album, "Black Sands", "two sources rank higher");
        assert_eq!(list[0].why, ["Recommended by ListenBrainz", "In your Weekly Exploration"], "each reason once");
        assert!(!list[0].new_artist);
        assert!(list[1].new_artist, "an artist the library has nothing of");
        assert_eq!(list[1].key.as_str(), "air|moonsafari", "without a release group, by artist and name");
    }

    #[test]
    fn what_the_library_has_and_what_was_answered_is_left_out() {
        let list = one_list(
            vec![
                c("Had", "X", Some("rg-had"), "lastfm", "w", 1.0),
                c("Said no", "Y", Some("rg-no"), "lastfm", "w", 1.0),
                c("Other", "Twice", Some("rg-tw"), "lastfm", "w", 1.0),
                c("Kept", "Z", Some("rg-ok"), "lastfm", "w", 1.0),
            ],
            &|c: &Candidate| c.release_group.as_deref() == Some("rg-had"),
            &HashSet::new(),
            &HashSet::from(["rg-no".to_string()]),
            &HashSet::from([loose("Twice")]),
        );
        assert_eq!(list.iter().map(|s| s.album.as_str()).collect::<Vec<_>>(), ["Kept"]);
    }

    /// LBL.7's Discover half (T-DC3-23): a card whose record a label put out everywhere ties is left out; a card whose record no label is
    /// known for stays; never a card left out by a label's name.
    #[test]
    fn a_card_of_a_record_tied_to_a_label_out_everywhere_is_left_out() {
        let list = one_list(
            vec![c("Geogaddi", "Boards of Canada", Some("rg-warp"), "lastfm", "w", 1.0), c("Unknown Label", "Someone", Some("rg-none"), "lastfm", "w", 1.0), c("Warp", "Warp", Some("rg-name"), "lastfm", "w", 1.0)],
            &|_: &Candidate| false,
            &HashSet::new(),
            &HashSet::new(),
            &HashSet::new(),
        );
        let out = Everywhere { out: HashSet::from(["la-301".to_string(), "al-391".to_string()]), here: Vec::new(), groups: HashSet::from(["rg-warp".to_string()]) };
        let mut left: Vec<&str> = list.iter().filter(|s| !excluded_everywhere(s, &out)).map(|s| s.album.as_str()).collect();
        left.sort();
        assert_eq!(left, ["Unknown Label", "Warp"], "Warp's card left out; the card with no known label stays; never by a name");
    }

    #[test]
    fn a_source_that_knows_what_an_album_is_says_so_and_is_named() {
        let mut fresh = c("New One", "Air", Some("rg-new"), "fresh", "New from Air", 0.8);
        (fresh.kind, fresh.genres) = (Some("EP".into()), vec!["electronic".into()]);
        let gap = Candidate { kind: Some("Album".into()), ..c("Talkie Walkie", "Air", Some("rg-tw"), "discography", "Missing from Air's albums", 0.9) };
        let list = one_list(vec![fresh, gap, c("New One", "Air", Some("rg-new"), "listenbrainz", "Recommended by ListenBrainz", 0.5)], &|_: &Candidate| false, &HashSet::new(), &HashSet::new(), &HashSet::new());
        let new_one = list.iter().find(|s| s.album == "New One").unwrap();
        assert_eq!((new_one.kind.as_deref(), new_one.genres.as_slice()), (Some("EP"), &["electronic".to_string()][..]));
        assert_eq!(new_one.sources, ["ListenBrainz"], "fresh releases are ListenBrainz's");
        let tw = list.iter().find(|s| s.album == "Talkie Walkie").unwrap();
        assert_eq!(tw.sources, ["MusicBrainz"], "a discography is MusicBrainz's");
        assert_eq!(tw.why, ["Missing from Air's albums"]);
    }

    #[test]
    fn how_alike_to_each_seed_is_kept_at_its_strongest_the_most_alike_first() {
        let a = |seed: &str, value: f32| Alike { seed: seed.into(), value };
        let first = Candidate { alike: vec![a("Air", 0.4), a("Bonobo", 0.9)], ..c("Moon", "Zero 7", Some("rg-m"), "lastfm", "Like Bonobo and Air", 0.8) };
        let again = Candidate { alike: vec![a("Air", 0.7)], ..c("Moon", "Zero 7", Some("rg-m"), "lastfm", "Like Air", 0.5) };
        let list = one_list(vec![first, again], &|_: &Candidate| false, &HashSet::new(), &HashSet::new(), &HashSet::new());
        assert_eq!(list[0].alike, vec![a("Bonobo", 0.9), a("Air", 0.7)]);
        let lb = one_list(vec![c("X", "Y", Some("rg-x"), "listenbrainz", "Recommended", 1.0)], &|_: &Candidate| false, &HashSet::new(), &HashSet::new(), &HashSet::new());
        assert!(lb[0].alike.is_empty(), "only Last.fm says how alike");
        assert!(!serde_json::to_string(&lb[0]).unwrap().contains("\"alike\":["), "left out when empty");
    }

    #[test]
    fn a_last_fm_key_is_32_hexadecimal_digits() {
        assert!(lastfm_key_ok("0123456789abcdef0123456789ABCDEF"));
        assert!(!lastfm_key_ok("0123456789abcdef"));
        assert!(!lastfm_key_ok("0123456789abcdef0123456789abcdeg"));
    }

    #[test]
    fn today_is_a_date_musicbrainz_compares() {
        let t = today();
        assert_eq!(t.len(), 10);
        assert!("2001" < t.as_str() && "2001-05" < t.as_str(), "a year-only date sorts before any day after it");
    }

    #[test]
    fn genres_are_tags_that_name_a_genre_the_most_given_first() {
        let tags = serde_json::json!([
            {"tag": "rock", "count": 8, "genre_mbid": "g1"},
            {"tag": "alternative rock", "count": 12, "genre_mbid": "g2"},
            {"tag": "jazz", "count": 1, "genre_mbid": "g3"},
            {"tag": "alternative", "count": 30},
            {"tag": "pop rock", "count": 5, "genre_mbid": "g4"},
            {"tag": "indie rock", "count": 4, "genre_mbid": "g5"}
        ]);
        assert_eq!(genres_of(&tags), ["alternative rock", "rock", "pop rock"], "no tag without a genre, three at most, a stray vote left out");
        assert!(genres_of(&serde_json::json!([])).is_empty());
        assert_eq!(genres_of(&serde_json::json!([{"tag": "ambient", "count": 1, "genre_mbid": "g"}])), ["ambient"], "one vote is enough alone");
    }

    #[test]
    fn the_library_is_matched_by_release_group_or_by_name_and_artist() {
        let mut m = Matcher::default();
        m.add_album("al-1", "Moon Safari", Some("Air"));
        let have = Have { release_groups: HashSet::from(["rg-1".to_string()]), matcher: Arc::new(m), artists: HashSet::new(), known: HashSet::new() };
        assert!(have.has(&c("Anything", "Anyone", Some("rg-1"), "lastfm", "", 0.0)));
        assert!(have.has(&c("Moon Safari (Remastered)", "AIR", None, "lastfm", "", 0.0)), "loosely, as imports match");
        assert!(!have.has(&c("Talkie Walkie", "Air", Some("rg-2"), "lastfm", "", 0.0)));
    }

    /// BC-7 on Discover's cards: a release group whose 2024 release links the deluxe edition's page (listed first) and whose 2012
    /// release links when-can gives its card neither page, to play or to link (nothing chosen between two); a group with one page
    /// among its releases gives it.
    #[tokio::test]
    async fn a_cards_bandcamp_page_is_its_groups_only_one() {
        const GROUP: &str = "00000000-0000-4000-8000-00000000b701";
        const DELUXE: &str = "https://artist.bandcamp.com/album/when-can-deluxe-edition";
        const WHEN_CAN: &str = "https://artist.bandcamp.com/album/when-can";
        let _state = cratarr_records::app::references::TestState::set().await;
        let editions = |a: Option<&'static str>, b: Option<&'static str>| {
            cratarr_records::app::references::testing::editions_musicbrainz(GROUP, vec![("00000000-0000-4000-8000-00000000b724", a), ("00000000-0000-4000-8000-00000000b712", b)])
        };
        {
            let by = editions(Some(DELUXE), Some(WHEN_CAN));
            let mb = mb_urls(GROUP, by).await.unwrap();
            assert_eq!(mb.bandcamp, None, "two pages: none chosen");
            assert!(!mb.urls.iter().any(|u| cratarr_outside::bandcamp_ids::album_page(u).is_some()), "nor either linked: {:?}", mb.urls);
        }
        {
            let by = editions(None, Some(WHEN_CAN));
            let mb = mb_urls(GROUP, by).await.unwrap();
            assert_eq!(mb.bandcamp.as_deref(), Some(WHEN_CAN), "the group's one page");
        }
    }
}
