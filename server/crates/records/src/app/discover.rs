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
//!   known album (`artist.getTopAlbums`).
//! - **The library's artists' discographies** (0.9, no service needed): each artist's albums and EPs on MusicBrainz the
//!   library has none of, the account's most played first (`from_discographies`, read a few artists a look and kept).
//! - **ListenBrainz's fresh releases** for its user: new albums and EPs by artists they listen to (`from_fresh`).
//!
//! An album the library has (Music or Incoming) is left out: by its MusicBrainz release group where both know it, else
//! by its name and artist through the import's matcher. So is one the account answered (Not interested, or wanted), and
//! every album of an artist it said no to twice. The same album from more than one source is one suggestion with all
//! their reasons, ranked higher. Looked up once a day for an account that opens Discover, as a task (`app::tasks`), and
//! kept in between.

#[cfg(any(test, feature = "test-utils"))]
use cratarr_domain::ids::ArtistId;
use std::collections::HashSet;
use std::sync::Arc;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use cratarr_rules::{names::key, names::loose};
/// MusicBrainz's "Various Artists": no discography of its own.
pub const VARIOUS_ARTISTS: &str = "89ad4ac3-39f7-470e-963a-56509c546377";

/// MusicBrainz's web service (T6's seam), where `mb_artist_by_name`, `mb_page` and Beyond's search (`musicbrainz_found`) ask, for a
/// question `by` asks.
#[cfg(not(any(test, feature = "test-utils")))]
pub fn mb_ws(_by: &cratarr_outside::app::outside::By) -> String {
    "https://musicbrainz.org/ws/2".to_string()
}

/// Tests: MusicBrainz's web service at its own address where `by`'s App has a fake (G4: `Outside::faked`), which answers and counts
/// it; else, in a process given over to the stand-ins (LOOKUPS LK.0's scan) or while a test's stand-ins take it
/// (`with_musicbrainz_ws`), its own address too, which they answer and count before any connection; else an address that reaches
/// nothing (plain http, which `reach::client` never asks): no test asks musicbrainz.org.
#[cfg(any(test, feature = "test-utils"))]
pub fn mb_ws(by: &cratarr_outside::app::outside::By) -> String {
    if by.outside().fake().is_some() || cratarr_core::app::reach::stand_ins::musicbrainz_ws() {
        "https://musicbrainz.org/ws/2".to_string()
    } else {
        "http://127.0.0.1:9/ws/2".to_string()
    }
}

/// MusicBrainz's web service at its own address: for a question asked there before `mb_ws` was its seam (a release group's
/// releases, BC-7), which every test's stand-ins, and an App's fake, answer and count without `with_musicbrainz_ws`. Never the
/// address that reaches nothing.
pub fn mb_ws_own() -> String {
    "https://musicbrainz.org/ws/2".to_string()
}

// ---- MusicBrainz's discographies

/// An album of an artist's as MusicBrainz lists their release groups (kept, `UserData::discography`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub title: String,
    pub kind: Option<String>,
    pub year: Option<i32>,
    #[serde(default)]
    pub genres: Vec<String>,
    /// Its first release's date, as MusicBrainz writes it (kept from 0.9.17; older ones have none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// Its pages elsewhere as MusicBrainz links them (`inc=url-rels`, 0.17; older ones have none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
}

/// An artist's albums and EPs on MusicBrainz that are out (first released by `today`; MusicBrainz's dates may be only
/// a year, which sorts before any day of it) and their own (no secondary type: no compilation, live album, remix,
/// soundtrack…), each with its genres (MusicBrainz's own, the most given first, `GENRES` at most).
/// How long to wait before asking MusicBrainz again when it says it is busy (503).
pub const MB_BUSY_PAUSE: std::time::Duration = std::time::Duration::from_secs(3);

/// Where the next page of a MusicBrainz browse starts (`what`: "release-group", "release"): past this page's rows, while
/// there are more than that; none at the end, or on a page with no rows (an offset past the end answers none, and the count).
pub fn next_offset(v: &serde_json::Value, what: &str) -> Option<usize> {
    let count = v[format!("{what}-count").as_str()].as_u64()? as usize;
    let offset = v[format!("{what}-offset").as_str()].as_u64().unwrap_or(0) as usize;
    let rows = v[format!("{what}s").as_str()].as_array().map_or(0, Vec::len);
    (rows > 0 && offset + rows < count).then_some(offset + rows)
}

/// One page of a MusicBrainz browse or search (`path` under /ws/2/, its query without paging), from `offset`, in MusicBrainz's
/// turn; once more after a pause when MusicBrainz is busy (503, the owner's sync 2026-10-25), not the read lost.
pub async fn mb_page(path: &str, query: &[(&str, &str)], offset: usize, by: cratarr_outside::app::outside::By) -> Result<serde_json::Value> {
    let mut url = reqwest::Url::parse(&format!("{}/{path}", mb_ws(&by)))?;
    url.query_pairs_mut().extend_pairs(query).append_pair("fmt", "json").append_pair("limit", "100").append_pair("offset", &offset.to_string());
    let mut again = true;
    loop {
        let r = match cratarr_outside::app::musicbrainz::get(url.clone(), by.clone()).await {
            // Once more for a page or a person; the background's has waited the gate's refusals out already (O6).
            Err(e) if e.is::<cratarr_outside::app::turn::Paused>() && by.why() != cratarr_outside::app::outside::Why::Background && std::mem::take(&mut again) => {
                tokio::time::sleep(MB_BUSY_PAUSE).await;
                continue;
            }
            r => r?,
        };
        return Ok(r.error_for_status()?.json().await?);
    }
}

/// A label's MusicBrainz id by its name (S13): of the search's labels of that name, the "Records" or "Recordings" a sleeve
/// adds taken off both, the one named shortest (MusicBrainz names an imprint without the word, the company behind it with
/// it), then the best scored. None where no label is called so. Pure.
pub fn label_named(v: &serde_json::Value, name: &str) -> Option<String> {
    let bare = |n: &str| {
        let folded = key(n);
        ["recordings", "records"].iter().find_map(|w| folded.strip_suffix(w).filter(|b| !b.is_empty()).map(str::to_string)).unwrap_or(folded)
    };
    let wanted = bare(name);
    v["labels"]
        .as_array()?
        .iter()
        .filter_map(|l| Some((l["id"].as_str()?, l["name"].as_str()?, l["score"].as_i64().unwrap_or(0))))
        .filter(|(_, n, _)| bare(n) == wanted)
        .min_by_key(|(_, n, score)| (n.chars().count(), -score))
        .map(|(id, ..)| id.to_string())
}

/// A label's MusicBrainz id by its name (`label_named`), MusicBrainz's search asked in its turn.
pub(super) async fn mb_label_by_name(name: &str, by: cratarr_outside::app::outside::By) -> Result<Option<String>> {
    let query = format!("label:\"{}\"", name.replace('"', ""));
    Ok(label_named(&mb_page("label", &[("query", &query)], 0, by).await?, name))
}

/// A page of a label's releases on MusicBrainz, read (S13): each release group once, as a record a list names, by its
/// release group, with its first release's date and year, its type in the library's words, and its artist as credited
/// where the answer has it (`inc=artist-credits`). Every type: a label's list is its catalogue. Pure.
pub fn label_listings(v: &serde_json::Value) -> Vec<cratarr_discography::discography_catalogue::records::Listing> {
    let mut out: Vec<cratarr_discography::discography_catalogue::records::Listing> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for r in v["releases"].as_array().into_iter().flatten() {
        let g = &r["release-group"];
        let (Some(id), Some(title)) = (g["id"].as_str(), g["title"].as_str()) else { continue };
        if !seen.insert(id.to_ascii_lowercase()) {
            continue;
        }
        let first = g["first-release-date"].as_str().filter(|d| !d.is_empty());
        let words = g["primary-type"].as_str().into_iter().chain(g["secondary-types"].as_array().into_iter().flatten().filter_map(serde_json::Value::as_str));
        let credit = r["artist-credit"].as_array().map(Vec::as_slice).unwrap_or_default();
        let artist: String = credit.iter().map(|c| format!("{}{}", c["name"].as_str().unwrap_or_default(), c["joinphrase"].as_str().unwrap_or_default())).collect();
        // A2.3.1: the Discogs release MusicBrainz links the release to (`url-rels`), so the label's Discogs row of it is the same album;
        // F18.1 (a): the credit's one artist by their MusicBrainz id (a collaboration names none: no one artist is it).
        let discogs = r["relations"].as_array().into_iter().flatten().filter_map(|rel| rel["url"]["resource"].as_str()).find_map(|u| super::discogs::id_in(&[u.to_string()], "release"));
        let credited = match credit {
            [one] => one["artist"]["id"].as_str().filter(|a| cratarr_store::userdata::is_mbid(a)).map(|a| cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", &a.to_ascii_lowercase())),
            _ => None,
        };
        out.push(cratarr_discography::discography_catalogue::records::Listing {
            title: title.to_string(),
            artist: artist.trim().to_string(),
            year: first.and_then(|d| d.get(..4)?.parse().ok()),
            kind: cratarr_discography::serve::library::release_words(words).0,
            released: first.map(str::to_string),
            refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", &id.to_ascii_lowercase())],
            says: discogs.map(|d| cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", &d.to_string())).into_iter().chain(credited).collect(),
            ..Default::default()
        });
    }
    out
}

/// A page of a label's releases on MusicBrainz from `offset` (`label_listings`; a label runs to thousands, OQ10, so a page at
/// a time), and where the next starts, none at the end.
pub(super) async fn mb_label_releases(label: &str, offset: usize, by: cratarr_outside::app::outside::By) -> Result<(Vec<cratarr_discography::discography_catalogue::records::Listing>, Option<usize>)> {
    let v = mb_page("release", &[("label", label), ("inc", "release-groups+artist-credits+url-rels")], offset, by).await?;
    Ok((label_listings(&v), next_offset(&v, "release")))
}

#[derive(Deserialize)]
pub struct MbUrl {
    pub resource: String,
}

#[derive(Deserialize)]
pub struct MbRelation {
    pub url: Option<MbUrl>,
}

/// The pages MusicBrainz keeps for an artist (their "url" relations).
pub async fn mb_artist_urls(artist: &str, by: cratarr_outside::app::outside::By) -> Result<Vec<String>> {
    #[derive(Deserialize)]
    struct Artist {
        #[serde(default)]
        relations: Vec<MbRelation>,
    }
    let url = format!("{}/artist/{artist}?inc=url-rels&fmt=json", mb_ws(&by));
    let a: Artist = cratarr_outside::app::musicbrainz::get(url, by).await?.error_for_status()?.json().await?;
    Ok(a.relations.into_iter().filter_map(|r| r.url.map(|u| u.resource)).collect())
}

/// The artist MusicBrainz is sure a name is (`mb_name_match`: the one result of the name, its score 95 or more; never one of
/// namesakes, H3), of its answer to `artist:"<name>"`. The monthly read's question, every open's (T6, `beyond::open_asking`), and
/// a page asked by a name (F18.3).
pub async fn mb_artist_by_name(name: &str, by: cratarr_outside::app::outside::By) -> Result<Option<String>> {
    #[derive(Deserialize)]
    struct Search {
        #[serde(default)]
        artists: Vec<MbArtist>,
    }
    let s: Search = cratarr_outside::app::musicbrainz::get(mb_artist_search(name, &by)?, by).await?.error_for_status()?.json().await?;
    Ok(mb_name_match(&s.artists, name))
}

/// One of MusicBrainz's answers to an artist search (`mb_artist_by_name`).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct MbArtist {
    pub id: String,
    #[serde(default)]
    pub score: u32,
    #[serde(default)]
    pub name: String,
}

/// MusicBrainz's search for an artist by their name, as `mb_artist_by_name` asks it.
pub fn mb_artist_search(name: &str, by: &cratarr_outside::app::outside::By) -> Result<reqwest::Url> {
    let mut url = reqwest::Url::parse(&format!("{}/artist", mb_ws(by)))?;
    url.query_pairs_mut().append_pair("query", &format!("artist:{}", quoted(name))).append_pair("fmt", "json").append_pair("limit", "10");
    Ok(url)
}

/// The MusicBrainz id a name is, of a search's answers, by the one rule A1.8 gave Discogs (H3, X8; the same-name artists rule):
/// MusicBrainz tells namesakes apart only by a disambiguation, and answers each of them at the same score. So: the one result whose
/// name is the name (as the matcher folds names), MusicBrainz sure of it (95 or more); where two or more results of the name are
/// there, whatever their scores or disambiguations, none: no id by a name that is shared. Pure.
pub fn mb_name_match(results: &[MbArtist], name: &str) -> Option<String> {
    let want = loose(name.trim());
    if want.is_empty() {
        return None;
    }
    let mut of_name = results.iter().filter(|a| loose(&a.name) == want);
    let one = of_name.next()?;
    if of_name.any(|a| a.id != one.id) {
        return None;
    }
    (one.score >= 95).then(|| one.id.clone())
}

/// A name as MusicBrainz's search reads it: in quotes, its own quotes and backslashes escaped.
pub fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// How a source's id for an artist was found now (A1.8.3; K6: a type, its word written alone): MusicBrainz's link from their id,
/// or the source's search by their name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundBy {
    Link,
    Search,
}

impl FoundBy {
    /// Its word, as `references.how` keeps it.
    pub fn word(self) -> &'static str {
        match self {
            FoundBy::Link => "link",
            FoundBy::Search => "search",
        }
    }
}
/// How long a source that did not answer (its bot check, out of reach, too slow) is left before it is asked again.
pub const LIST_RETRY_SECS: i64 = 15 * 60;

/// A list read's end told now (SCENARIOS-DC3 LVA.4, F8), whatever it found or failed, after its outcome is kept: through Records'
/// handle of the server it was begun for, off the async thread.
pub fn list_read_ended(records: Arc<cratarr_discography::app::discography_db::DiscographyDb>, tell: impl FnOnce(&cratarr_discography::app::discography_db::DiscographyDb) + Send + 'static) {
    if tokio::runtime::Handle::try_current().is_ok() {
        drop(cratarr_core::run::spawn_blocking(move || tell(&records)));
    }
}

/// An album MusicBrainz finds for "Find more music" (0.9.3, the owner: global search's last resort), and whether the
/// library has it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FoundAlbum {
    pub release_group: String,
    pub title: String,
    pub artist: String,
    pub year: Option<i32>,
    pub kind: Option<String>,
    pub cover: String,
    pub have: bool,
}

/// An artist MusicBrainz finds, and whether the library has them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FoundArtist {
    pub mbid: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disambiguation: Option<String>,
    pub have: bool,
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use cratarr_store::catalogue::Catalogue;

    pub fn listed(id: u64, master: bool, title: &str, format: Option<&str>) -> super::super::discogs::Listed {
        super::super::discogs::Listed { id, master, main_release: None, title: title.into(), artist: "Kite Theory".into(), year: Some(2020), thumb: None, format: format.map(str::to_string), catno: None }
    }

    /// MusicBrainz's release groups of the finding's four records, and Bandcamp's pages of them.
    pub const THEIR_GROUPS: [&str; 4] = ["00000000-0000-4000-8000-000000002101", "00000000-0000-4000-8000-000000002102", "00000000-0000-4000-8000-000000002103", "00000000-0000-4000-8000-000000002104"];

    pub const THEIR_PAGES: [&str; 4] = [
        "https://kitetheory.bandcamp.com/album/fourth-the-golden-eagle",
        "https://kitetheory.bandcamp.com/album/the-curved-line",
        "https://kitetheory.bandcamp.com/album/break-synonyms",
        "https://kitetheory.bandcamp.com/album/answered-ep",
    ];

    pub const THEIR_TITLES: [&str; 4] = ["Fourth: The Golden Eagle", "The Curved Line", "Break Synonyms", "Answered"];

    /// Their two had albums, "Kyverdale Road" and "Cambio Wechsel": untagged (no reference), their files crediting `artist`.
    pub fn their_had(cat: &Catalogue, artist: ArtistId) -> [i64; 2] {
        ["Kyverdale Road", "Cambio Wechsel"].map(|title| {
            let record = cat.record_for_tests(title, 3);
            cat.db_for_tests().execute("UPDATE records SET artist = 'Kite Theory' WHERE id = ?1", [record]).unwrap();
            cat.db_for_tests().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", [record, artist.number()]).unwrap();
            record
        })
    }

    pub fn count_records(cat: &Catalogue) -> i64 {
        cat.db_for_tests().query_row("SELECT count(*) FROM records", [], |r| r.get(0)).unwrap()
    }
}
