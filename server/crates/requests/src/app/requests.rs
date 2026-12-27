//! Requests (decision 0070): an album asked for from Discover is kept by Cratarr with its own status (pending,
//! approved, declined, cancelled); an approved one is handed to a fetcher (`ports::Fetcher`, Lidarr first), and the
//! album's own state (being fetched, in Incoming, in the library) read beside it. Seerr's model (MIT,
//! github.com/seerr-team/seerr), not its code. Who may ask and answer everyone's: the account's permissions
//! (`serve::users::Permissions`), an administrator's all. Since 0.17 (AL02, the owner's "No approval per request") "Request records"
//! is the gate: a Want goes ahead with no one's yes, and its asker's room is a brake, not an approval: over it, a new Want waits,
//! saying so, and goes by itself at the requests' round once they are under, oldest first. A request done in a library is
//! delivered ((c)): kept in the history, it pulls no copy, room, right or search any more. Below the disk floor (AL03, `room::space`)
//! a user's new Want waits for space the same way, and one Lidarr only looks for is told to stop till there is space; an
//! administrator's goes on.

use cratarr_domain::ids::FolderKey;
use cratarr_domain::ids::AccountId;
use cratarr_domain::ids::AlbumKey;
use cratarr_domain::request::{Handed, Lidarr, On};
use cratarr_core::run::Blocking;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use cratarr_fetchers::lidarr::Progress;
use cratarr_base::{ports::Fetcher, ports::LidarrFetcher};
use cratarr_domain::serve::users::Permissions;
use cratarr_store::userdata::Request;

use cratarr_base::{app::requests_base::Album, app::requests_base::Fetching, app::requests_base::Marks, app::requests_base::RequestState, app::requests_base::rights, app::requests_base::View, app::requests_base::viewer};
use cratarr_domain::app::requests_base::Mark;
use cratarr_outside::app::requests_turn::release_day;
use cratarr_domain::request::Requester;
use cratarr_base::app::own_library::OwnStores;
use super::requests_host::RequestsHost;
pub const DECLINED: &str = "declined";
pub const CANCELLED: &str = "cancelled";
/// Closed by its arrival's deletion (W4, the owner's answer (c)): wanted again, it is a new request.
pub const REJECTED: &str = "rejected";
/// Closed once its album is done in a library for its asker (AL02.8, the owner's (c) "Closes when done"): it stays in the history,
/// and pulls no copy, room, right or Soulseek search any more; wanted again, it is a new request.
pub const DELIVERED: &str = "delivered";
/// Why a request is rejected, as its reason says.
pub const REJECTED_WHY: &str = "Rejected";

/// The most requests a list shows.
pub const LIST: usize = 200;
/// The most albums of Lidarr's Wanted the page shows.
const WATCHED: usize = 50;

/// A request's state (W5): `RequestState`, from the request as kept, how its record is held for its asker (`holding`), Lidarr's
/// progress for its group, and Soulseek's word of its item. A request of an album the asker has, or that arrived, reads so whatever
/// its answer was to be; one held only in another's own music is still wanted, for its asker's copy (I05). One waiting for room
/// reads so (AL02.2), its numbers 0 till a view gives them (`views_of`); one waiting for space too (AL03); either of them before the
/// album being done for its asker (RF17, the review of run 13, RM1: a Want the house meets waits for its asker's copy, though
/// Music's is in everyone's view). Pure.
pub fn request_state(r: &Request, held: Holding, lidarr: Option<&Progress>, soulseek: Option<&cratarr_base::app::soulseek_base::Word>) -> RequestState {
    match r.status.as_str() {
        DECLINED => return RequestState::Declined,
        CANCELLED => return RequestState::Cancelled,
        REJECTED => return RequestState::Rejected,
        DELIVERED => return RequestState::Delivered,
        _ => {}
    }
    match held {
        Holding::Done if !(waits_for_room(r) || waits_for_space(r)) => RequestState::Done,
        Holding::Arrived => RequestState::Arrived,
        _ if r.status != APPROVED => RequestState::WaitingForApproval,
        _ if waits_for_room(r) => RequestState::WaitingForRoom { used: 0, room: 0 },
        _ if waits_for_space(r) => RequestState::WaitingForSpace,
        _ if waits_for_admin(r) => RequestState::WaitingForApproval,
        Holding::Done => RequestState::Done,
        Holding::Partly { has, of } => RequestState::PartlyThere { has, of },
        Holding::None | Holding::Elsewhere => {
            let lidarr = lidarr.and_then(|p| match *p {
                Progress::Looking => Some(Fetching::Looking),
                // Importing reads as fetching, as it did before Lidarr's step was read (RQ01.3: the story's part tells it).
                Progress::Fetching { done } | Progress::Importing { done } => Some(Fetching::Fetching { done }),
                Progress::Fetched { .. } => Some(Fetching::Fetching { done: 1.0 }),
                Progress::Stuck { .. } => Some(Fetching::Stuck),
                Progress::NotWanted | Progress::Unknown => None,
                // Said of what it took alone: it was asked of the others too.
                Progress::Away => super::handover::lidarr_at_it(r.fetched.as_deref()).then_some(Fetching::NotAnswering),
            });
            RequestState::Wanted { lidarr, soulseek: soulseek.cloned() }
        }
    }
}

/// The album state the page has read so far (decision 0070), from the one state (W5): run 9's page reads `state` itself.
fn album_state_of(s: &RequestState) -> Album {
    use cratarr_base::app::soulseek_base::Word;
    match s {
        RequestState::Done | RequestState::Delivered => Album::InLibrary,
        RequestState::Arrived => Album::InIncoming,
        RequestState::PartlyThere { has, of } => Album::PartlyThere { tracks: *has, of: *of },
        RequestState::Wanted { lidarr: Some(Fetching::Fetching { done }), .. } => Album::Fetching { done: *done },
        RequestState::Wanted { soulseek: Some(Word::Fetching { percent }), .. } => Album::Fetching { done: (*percent / 100.0) as f32 },
        RequestState::Wanted { soulseek: Some(Word::Checking), .. } => Album::Fetching { done: 1.0 },
        RequestState::Wanted { lidarr: Some(Fetching::Looking), .. } | RequestState::Wanted { soulseek: Some(Word::Searching | Word::Found), .. } => Album::Looking,
        RequestState::Wanted { lidarr: None, soulseek: None } => Album::Unknown,
        RequestState::Wanted { .. }
        | RequestState::WaitingForApproval
        | RequestState::WaitingForRoom { .. }
        | RequestState::WaitingForSpace
        | RequestState::Declined
        | RequestState::Cancelled
        | RequestState::Rejected => Album::Requested,
    }
}

/// Whether no fetcher has said a word of a request (W5, G2): none written, or only that it was not handed over: an approved one still
/// wanted shows it (`View::hand_over_again`).
fn no_fetcher_spoke(r: &Request) -> bool {
    r.fetched.is_none() || super::handover::lidarr_missed(r.fetched.as_deref())
}

/// The Requests page: the account's own requests, everyone's waiting ones for those who answer them, and what the
/// account may do.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "RequestsView"))]
#[cfg_attr(test, ts(export))]
pub struct Listing {
    pub mine: Vec<View>,
    pub waiting: Option<Vec<View>>,
    pub may: Permissions,
    /// The fetchers connected, set up and switched on (decision 0099's amendment, the owner 2026-11-03: Lidarr and
    /// Soulseek siblings, either or both): "lidarr", "soulseek". An approved request goes to each.
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "Array<\"lidarr\" | \"soulseek\">"))]
    pub fetchers: Vec<&'static str>,
    /// How many there are in all, past the lists' cap (issue #2).
    pub totals: Totals,
}

/// The Requests page's totals (issue #2): every request counted, though each list shows only its newest `LIST`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct Totals {
    /// All of the account's requests.
    pub mine: usize,
    /// The account's requests that wait for an answer, an administrator's among them (WNT-4).
    pub mine_waiting: usize,
    /// Everyone's requests waiting for an answer; none for an account that answers none (as `Listing::waiting`).
    pub waiting: Option<usize>,
}

/// The totals for `account`, of everyone's waiting requests (`waits`, as `waiting_listed` reads them): its own among them, and all of
/// them where it answers requests (`manages`).
pub fn totals(ud: &cratarr_store::userdata::UserData, account: &AccountId, manages: bool, waits: &[Request]) -> Result<Totals> {
    Ok(Totals { mine: ud.request_count(Some(account), None)?, mine_waiting: waits.iter().filter(|r| &r.user == account).count(), waiting: manages.then_some(waits.len()) })
}

/// Which of the Requests page's lists reads on (`more`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Which {
    /// The account's own.
    Mine,
    /// Everyone's waiting, for one who answers them.
    Waiting,
}

/// More of a Requests list (issue #2): the next `LIST` older than request `before` (the last one shown), each with its album's
/// state, as `list` shows them. Everyone's waiting is refused as a right to one who answers none.
pub async fn more(app: &dyn RequestsHost, stores: &OwnStores, account: &str, which: Which, before: i64, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<View>> {
    let may = rights(&stores.accounts, acting);
    let rs = match which {
        Which::Mine => {
            let account = AccountId::from_raw(account.to_owned());
            stores.userdata.blocking(move |ud| ud.requests_before(Some(&account), None, LIST, Some(before))).await?
        }
        Which::Waiting if may.manage_requests => {
            let waits = waiting_listed(stores).await?;
            let from = waits.iter().position(|r| r.id == before).map_or(waits.len(), |at| at + 1);
            waits.into_iter().skip(from).take(LIST).collect()
        }
        Which::Waiting => bail!("Answering requests is not yours to do"),
    };
    let f = fetcher(app);
    let views = views(app.soulseek(), stores, f.as_deref(), rs).await;
    Ok(shown_to(views, cratarr_accounts::serve::access::administering(Some(&*stores.accounts), acting)))
}

/// Want's right, by `decide()` at the top of each Want (CN2, CN9): without "Request records", or by a key that changes nothing, it
/// is refused as a right (a 403) in the table's words, and no request is made. Its state (had, one's own request open) is the
/// request's own to answer: asked again, the open request is the answer (CN11), and a record had is judged as it is asked for. The
/// record's facts come with RS01's actions (DC1a): here none are read, and none is needed for a right.
fn may_want(accounts: &Arc<cratarr_accounts::serve::accounts::Accounts>, acting: &cratarr_domain::serve::who::Acting) -> Result<()> {
    use cratarr_domain::can::{Action, Decision, Record, Why, decide};
    let not_had = Record { copies: Vec::new(), plays: None, preview: false, holding: cratarr_rules::holding::Holding::NotHad, open_requests: Vec::new(), rights: Vec::new() };
    match decide(&viewer(accounts, acting), &Action::Want, &not_had) {
        Decision::Deny(Why::Right(words)) => Err(cratarr_core::app::error::ToggleError::Forbidden(words.into()).into()),
        _ => Ok(()),
    }
}

/// The fetcher approved requests are handed to: Lidarr, where it is connected and switched on, with the profiles and
/// root folder chosen on its page in Connections.
pub fn fetcher(app: &dyn RequestsHost) -> Option<Box<dyn Fetcher>> {
    let lidarr = app.lidarr()?;
    Some(Box::new(LidarrFetcher { lidarr, with: app.lidarr_add_with() }))
}

/// What a Want is handed with (AL02): Lidarr where it is connected, whether Soulseek is, the house's copy of a record held whole
/// into its asker's own music (C52, T5: `App::copy_for`), and the disk floor (AL03, `room::Floor`). The tests' stand in
/// for each.
pub struct Hands<'a> {
    pub lidarr: Option<&'a dyn Fetcher>,
    pub soulseek: bool,
    pub house: &'a dyn House,
    pub floor: super::room::Floor<'a>,
}

/// What a Want is handed with now: the fetchers as `fetchers` read them, the app's house, and the server's own disks.
fn hands<'a>(app: &'a dyn RequestsHost, lidarr: Option<&'a dyn Fetcher>, soulseek: bool) -> Hands<'a> {
    let floor = super::room::Floor { data_dir: app.data_folder().and_then(|d| d.as_deref()), disks: &super::room::TheDisks };
    Hands { lidarr, soulseek, house: app.house(), floor }
}

/// The house's copy of a record into an account's own music (C52, T5): what it came to. `sharing`: made only where it shares its
/// blocks with what it is made of, taking no new space (below the floor, AL03.1); else not made (`WantCopy::NoSpace`).
pub trait House: Send + Sync {
    fn copy_into_own<'a>(&'a self, account: &'a str, record: i64, sharing: bool, acting: &'a cratarr_domain::serve::who::Acting) -> std::pin::Pin<Box<dyn std::future::Future<Output = WantCopy> + Send + 'a>>;
}

/// The fetchers as they are now, for a `Hands`: Lidarr where connected and switched on, and whether Soulseek is.
async fn fetchers(app: &dyn RequestsHost) -> (Option<Box<dyn Fetcher>>, bool) {
    (fetcher(app), super::soulseek::connected(app.soulseek()).await)
}

/// A suggestion of the account's Discover asked for: a Want, gone ahead (`ask_for`). Asked again, the request already open is the
/// answer.
pub async fn ask(app: &dyn RequestsHost, stores: &OwnStores, account: &str, key: &AlbumKey, acting: &cratarr_domain::serve::who::Acting) -> Result<Request> {
    may_want(&stores.accounts, acting)?;
    let s = cratarr_discover::app::discover::suggestion(&stores.catalogue, &stores.userdata, account, key)?.context("That suggestion is gone; look again")?;
    if let Some(r) = open_request(&stores.userdata, account, &s.key)? {
        return Ok(r);
    }
    let record = record_of_album_in(&stores.catalogue, &stores.userdata, s.release_group.clone(), &s.artist, &s.album, s.year, s.cover.clone(), s.bandcamp.clone()).await?;
    let (lidarr, soulseek) = fetchers(app).await;
    asked_record(&hands(app, lidarr.as_deref(), soulseek), stores, account, record, Some(s.key), s.release_group, acting).await
}

/// Any album asked for by its names (0.9.3, the owner: Want for any album an artist's page says is missing): keyed as
/// Discover keys albums (its release group, else its artist's and its name's), so its suggestion leaves Discover too; its
/// record found or made first (`record_of_album`, C49a), whose names the request shows.
#[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
pub async fn ask_album(app: &dyn RequestsHost, stores: &OwnStores, account: &AccountId, release_group: Option<String>, artist: &str, album: &str, year: Option<i32>, cover: Option<String>, page: Option<String>, acting: &cratarr_domain::serve::who::Acting) -> Result<Request> {
    may_want(&stores.accounts, acting)?;
    // An album with no title would be a record named nothing for life (W6).
    if album.trim().is_empty() {
        bail!("An album needs its title");
    }
    let release_group = release_group.filter(|g| !g.is_empty());
    let cover = cover.filter(|c| cover_kept(c));
    let key = AlbumKey::of(release_group.as_deref(), artist, album);
    if let Some(r) = open_request(&stores.userdata, account.as_str(), &key)? {
        return Ok(r);
    }
    let record = record_of_album_in(&stores.catalogue, &stores.userdata, release_group.clone(), artist, album, year, cover, page).await?;
    let (lidarr, soulseek) = fetchers(app).await;
    asked_record(&hands(app, lidarr.as_deref(), soulseek), stores, account.as_str(), record, Some(key), release_group, acting).await
}

/// A record asked for by its id (C49a): an artist's or a label's missing record, any record not had. The account's open
/// request for it is the answer where there is one.
pub async fn ask_record<H: RequestsHost>(app: &Arc<H>, stores: &OwnStores, account: &AccountId, record: i64, acting: &cratarr_domain::serve::who::Acting) -> Result<Request> {
    let (lidarr, soulseek) = fetchers(&**app).await;
    ask_record_with(&hands(&**app, lidarr.as_deref(), soulseek), stores, account, record, acting).await
}

/// [`ask_record`], handed with `h`.
pub async fn ask_record_with(h: &Hands<'_>, stores: &OwnStores, account: &AccountId, record: i64, acting: &cratarr_domain::serve::who::Acting) -> Result<Request> {
    may_want(&stores.accounts, acting)?;
    asked_record(h, stores, account.as_str(), record, None, None, acting).await
}

/// The request for `record` (`asked_of`), asked for and gone ahead (`ask_for`).
async fn asked_record(h: &Hands<'_>, stores: &OwnStores, account: &str, record: i64, key: Option<AlbumKey>, asked: Option<String>, acting: &cratarr_domain::serve::who::Acting) -> Result<Request> {
    let cat = stores.catalogue.clone();
    let asked = cratarr_core::run::spawn_blocking(move || asked_of(&cat, record, key, asked)).await??;
    ask_for(h, stores, account, asked, acting).await
}

/// What a request for `record` is made of: its names, year and cover the record's; its release group the one it was asked with
/// (`group_asked`), and that group on the record too, as found by names (`search`), where the record holds none (R21, N1); its
/// key the one given (Discover's, so its suggestion leaves it), else its group, else its names'. Blocking.
pub fn asked_of(cat: &cratarr_store::catalogue::Catalogue, record: i64, key: Option<AlbumKey>, asked: Option<String>) -> Result<Asked> {
    let row = cat.record(record)?.context("That record is gone")?;
    let held: Vec<String> = cat.references_of(&cratarr_domain::ids::served::record(row.id))?.into_iter().filter(|(r, _)| r.source == "musicbrainz" && r.kind == "release-group").map(|(r, _)| r.value).collect();
    let group = group_asked(asked, &held);
    // Never onto an owned record (W2, B2): one found by its names, where the group would make another album had.
    let owned = cat.requested(&[row.id])?.get(&row.id).is_some_and(|q| q.holder == Some(row.id));
    if held.is_empty()
        && !owned
        && let Some(g) = &group
    {
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(row.id), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", g), "search"))?;
    }
    let key = key.unwrap_or_else(|| AlbumKey::of(group.as_deref(), &row.artist, &row.title));
    // The row keeps only a cover every account may be shown (Y5): this is the one way a request row is written.
    let cover = row.cover.filter(|c| cover_kept(c));
    Ok(Asked { record: row.id, key, artist_key: cratarr_rules::names::loose(&row.artist), release_group: group, album: row.title, artist: row.artist, year: row.year, cover })
}

/// The release group a request names (F15, R21): the one it was asked with, whatever its record holds (a record found by names
/// holds no group against it, `request_record_in`), else the record's first. A record may hold two (a file's tag and a match that
/// disagree): the one asked for is the one wanted. Pure.
fn group_asked(asked: Option<String>, held: &[String]) -> Option<String> {
    asked.map(|g| g.to_ascii_lowercase()).filter(|g| cratarr_store::userdata::is_mbid(g)).or_else(|| held.first().cloned())
}

/// The account's open request (pending or approved) for an album by its key, where there is one, among all its requests (W6).
pub fn open_request(userdata: &cratarr_store::userdata::UserData, account: &str, key: &AlbumKey) -> Result<Option<Request>> {
    userdata.open_request(&AccountId::from_raw(account) /* I2: requests next */, None, key)
}

/// Whether a Want's cover is one every account may be shown: in `catalogue::records`, below the requests (SPLIT-PLAN P7).
pub(crate) use cratarr_discography::discography_catalogue::records::cover_kept;

/// Views as a viewer may read them (W6): an administrator the fetchers' own words too; any other account the states alone, never
/// Lidarr's text (its errors name its address), Soulseek's whys in Cratarr's own words (OQ-RQ1 (a), `own_words`).
pub fn shown_to(mut views: Vec<View>, administering: bool) -> Vec<View> {
    if !administering {
        for v in &mut views {
            v.request.fetched = None;
            if let RequestState::Wanted { soulseek: Some(cratarr_base::app::soulseek_base::Word::Waiting { why: Some(why) } | cratarr_base::app::soulseek_base::Word::Stuck { why: Some(why) }), .. } = &mut v.state {
                *why = own_words(why);
            }
        }
    }
    views
}

/// A why as a user reads it (OQ-RQ1 (a)): Cratarr's own words, up to its first ": ", where an error's own text (an address, a path)
/// begins. Pure.
fn own_words(why: &str) -> String {
    why.split(": ").next().unwrap_or_default().to_string()
}

use cratarr_discography::discography_catalogue::records::record_of_album_paged;

/// `record_of_album` for a Want (R22, N2): its Bandcamp album page the card's, else the one Discover found for it by its release
/// group or by its names (`bandcamp_found`, as a page is found when an album is opened), made plain; else, once its record is
/// known, the one found by a release group the record holds (the owner's GROUCH request: 0.16 found its page by the group its card
/// knew, and it was asked for by Bandcamp's names). Where neither its group nor its page names a record yet and it has no group, its
/// record is named as Bandcamp lists the album (W1, `bandcamp::named_by_page`, read as kept): Bandcamp's bot check leaves the names
/// sent.
#[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
pub async fn record_of_album_in(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, release_group: Option<String>, artist: &str, album: &str, year: Option<i32>, cover: Option<String>, page: Option<String>) -> Result<i64> {
    let (cat, ud) = (catalogue.clone(), userdata.clone());
    let group = release_group.filter(|g| !g.is_empty());
    // Its page by a link alone (SCENARIOS-LOOKUPS LK.P3; SCENARIOS-DC3 ENT.16): one Discover found by a name or a title (its memory) is
    // a guess, never a record's reference nor read for it here, whether the card or the body sends it.
    let page = {
        let (ud, named) = (ud.clone(), group.is_some());
        let page = page.filter(|p| !p.is_empty()).and_then(|p| cratarr_outside::bandcamp_ids::album_page(&p));
        cratarr_core::run::spawn_blocking(move || -> Result<Option<String>> {
            Ok(match page {
                Some(p) if ud.bandcamp_guessed(&p, named)? => None,
                page => page,
            })
        })
        .await??
    };
    // Named as its page's facts are kept, else as the request sends it: the page is read by the record's own job (`record:read`, begun
    // by the Want's open), never in the Want's handler (LK.P3; THE Bandcamp rule, 0109).
    let kept = page.as_deref().and_then(|p| cratarr_outside::bandcamp::Bandcamp::get().kept_album(p));
    let named = cratarr_outside::bandcamp::named_by_page(kept.as_ref(), artist, album);
    // Its credit split as the record pass splits a file's (W6), by the default rules: a value of no file is no library's
    // (OQ-GEN-22).
    let artists = catalogue.folder_rules().install().values("albumartist", std::slice::from_ref(&named.artist));
    cratarr_core::run::spawn_blocking(move || record_of_album_paged(&cat, group.as_deref(), named, artists, year, cover, page)).await?
}

/// What a request asks for: a record, by its key and its artist's, and what to show of it.
pub struct Asked {
    record: i64,
    key: AlbumKey,
    artist_key: String,
    pub release_group: Option<String>,
    album: String,
    artist: String,
    year: Option<i32>,
    pub cover: Option<String>,
}

/// The request for `s`: the account's open one for that album where there is one, else a new one, approved at once with no one's
/// yes ("Request records" is the gate, checked by the caller: AL02.1) and gone ahead (`go_ahead`): handed over, or waiting for room.
async fn ask_for(h: &Hands<'_>, stores: &OwnStores, account: &str, s: Asked, acting: &cratarr_domain::serve::who::Acting) -> Result<Request> {
    if let Some(r) = stores.userdata.open_request(&AccountId::from_raw(account) /* I2: requests next */, Some(s.record), &s.key)? {
        return Ok(r);
    }
    let now = cratarr_core::app::moment::now_secs();
    let mut r = Request {
        id: 0,
        user: AccountId::from_raw(account.to_string()) /* I2: requests next */,
        album_key: s.key,
        artist_key: s.artist_key,
        release_group: s.release_group,
        album: s.album,
        artist: s.artist,
        year: s.year,
        cover: s.cover,
        at: now,
        status: APPROVED.to_string(),
        reason: None,
        decided_by: Some(account.to_string()),
        decided_at: Some(now),
        fetched: None,
        record: Some(s.record),
    };
    r.id = match stores.userdata.blocking({ let r = r.to_owned(); move |ud| ud.file().write_blocking(|ud_tx| ud.add_request(ud_tx, &r)) }).await {
        Ok(id) => id,
        // Asked twice at once (W6): the account's one open request of the record is the answer.
        Err(e) => return stores.userdata.open_request(&AccountId::from_raw(account) /* I2: requests next */, Some(s.record), &r.album_key)?.ok_or(e),
    };
    r.fetched = Some(go_ahead(h, stores, &r, acting).await);
    Ok(r)
}

/// What a Want of an account over its room says, on its line, until its asker is under (AL02.2): its state then reads
/// `waiting_for_room`, and the requests' round hands it by itself once they are under, oldest first (`hand_waiting`).
pub const WAITS_FOR_ROOM: &str = "Waits for room";

/// Whether an approved request waits for its asker's room (AL02.2): its line the room's word.
pub fn waits_for_room(r: &Request) -> bool {
    r.status == APPROVED && matches!(super::handover::wait_of(r.fetched.as_deref()), Some((cratarr_domain::request::Wait::Room, _)))
}

/// What a user's Want says, on its line, while the server is short of space (AL03): below the disk floor it is handed to no fetcher,
/// or told to stop where Lidarr only looks for it; its state then reads `waiting_for_space`, and the requests' round hands it by
/// itself once there is space, oldest first (`hand_waiting`).
pub const WAITS_FOR_SPACE: &str = "Waits for space";

/// Whether an approved request waits for space (AL03): its line the floor's word.
pub fn waits_for_space(r: &Request) -> bool {
    r.status == APPROVED && matches!(super::handover::wait_of(r.fetched.as_deref()), Some((cratarr_domain::request::Wait::Space, _)))
}

/// What a request says, on its line, while its record is whole only in someone else's own music and its asker gets no copy of it
/// (WNT-4): they have no own music, or the one who holds it switched theirs off. No fetcher is asked, and nothing is copied: an
/// administrator who saves that copy into a main library answers it, and the requests' round delivers it then. Every round looks at it
/// again (`copy_for_askers`).
pub const WAITS_FOR_ADMIN: &str = "Waits for an administrator";

/// Whether an approved request waits for an administrator (WNT-4): its line that word.
pub fn waits_for_admin(r: &Request) -> bool {
    r.status == APPROVED && super::handover::for_admin(r.fetched.as_deref())
}

/// A Want goes ahead (AL02, the owner's "No approval per request": room is a brake, not an approval): its asker over their room,
/// it waits, saying so (`WAITS_FOR_ROOM`), handed to no fetcher and copied from nothing (AL02.5: a Want the house would meet waits
/// too, and a copy's cost is read from its rows once made, never guessed); a user's below the disk floor goes only as far as it
/// takes no new space (`below_the_floor`, AL03.1); else it is handed (`hand_with`). An administrator has no room, and the floor
/// holds nothing of theirs, so theirs always goes. What it says.
async fn go_ahead(h: &Hands<'_>, stores: &OwnStores, r: &Request, acting: &cratarr_domain::serve::who::Acting) -> String {
    if full(stores, r.user.as_str()).await {
        return wait_for_room(&stores.userdata, r);
    }
    if held_by_floor(h, stores, r.user.as_str()) {
        return below_the_floor(h, &stores.library, &stores.catalogue, &stores.userdata, r, acting).await;
    }
    hand_with(h, &stores.library, &stores.catalogue, &stores.userdata, r, acting).await
}

/// `r` set to wait for its asker's room (AL02.2): the word on its line, which a restart keeps. The word.
fn wait_for_room(userdata: &cratarr_store::userdata::UserData, r: &Request) -> String {
    if let Err(e) = userdata.file().write_blocking(|ud_tx| userdata.set_request_fetched(ud_tx, r.id, WAITS_FOR_ROOM)) {
        tracing::warn!("request {}: that it waits for room was not kept: {e:#}", r.id);
    }
    tracing::info!(target: "requests", request = r.id, user = %r.user, "a Want waits for its asker's room");
    WAITS_FOR_ROOM.to_string()
}

/// `r` set to wait for space (AL03): the floor's word on its line, which a restart keeps. The word.
fn wait_for_space(userdata: &cratarr_store::userdata::UserData, r: &Request) -> String {
    if let Err(e) = userdata.file().write_blocking(|ud_tx| userdata.set_request_fetched(ud_tx, r.id, WAITS_FOR_SPACE)) {
        tracing::warn!("request {}: that it waits for space was not kept: {e:#}", r.id);
    }
    tracing::info!(target: "requests", request = r.id, user = %r.user, "a Want waits for space: the server is short of space");
    WAITS_FOR_SPACE.to_string()
}

/// Whether `account` is a user (AL01, AL03): an account that is not an administrator. One not known is neither held by the floor nor
/// given a room, as room reads it.
fn is_user(accounts: &cratarr_accounts::serve::accounts::Accounts, account: &str) -> bool {
    accounts.users.get(account).is_some_and(|u| !u.admin)
}

/// Whether the disk floor holds `account`'s new Wants now (AL03.1): a user's, while the server is short of space (`Floor::short`,
/// the floor as `h` holds it). Never an administrator's.
fn held_by_floor(h: &Hands<'_>, stores: &OwnStores, account: &str) -> bool {
    is_user(&stores.accounts, account) && h.floor.short(&stores.library, &stores.catalogue, &stores.userdata)
}

/// A user's Want below the floor (AL03.1): the house's copy of a record it holds whole is made only where it shares its blocks, which
/// takes no new space; a record Incoming holds whole is had, and no fetcher's (W3); any other waits for space, handed to no fetcher,
/// and goes by itself at the round once there is space (`hand_waiting`). What it says.
async fn below_the_floor(h: &Hands<'_>, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, r: &Request, acting: &cratarr_domain::serve::who::Acting) -> String {
    let of = named(library, catalogue, std::slice::from_ref(r)).await.pop().flatten();
    match of.map(|o| (o.holding, o.holder)) {
        Some((Holding::Done | Holding::Elsewhere, Some(holder))) => match h.house.copy_into_own(r.user.as_str(), holder, true, acting).await {
            WantCopy::NoneWhole => wait_for_space(userdata, r),
            copied => hand_after(h.lidarr, h.soulseek, library, catalogue, userdata, r, copied).await,
        },
        Some((Holding::Arrived, _)) => hand_to(h.lidarr, h.soulseek, library, catalogue, userdata, r).await,
        _ => wait_for_space(userdata, r),
    }
}

/// Whether `account` is a user over their room now (AL01's `room::rooms`, one read): an administrator, an account not known, or a
/// room that cannot be read (said in the log) is not.
async fn full(stores: &OwnStores, account: &str) -> bool {
    rooms_now(stores, std::slice::from_ref(&account.to_string())).await.get(account).is_some_and(|r| r.full)
}

/// The accounts of `accounts` over their room now (AL01, one read): Soulseek's own picks of theirs wait for room (SK3.5).
pub(crate) async fn full_askers(stores: &OwnStores, accounts: &[String]) -> std::collections::HashSet<String> {
    rooms_now(stores, accounts).await.into_iter().filter(|(_, r)| r.full).map(|(a, _)| a).collect()
}

/// The rooms of `accounts` now, by name (`room::rooms_in`, one read, who asked first read now and not as kept: a room just freed is
/// seen at once): none for an administrator or an account not known, nor where they cannot be read (said in the log).
async fn rooms_now(stores: &OwnStores, accounts: &[String]) -> HashMap<String, super::room::Room> {
    let users: Vec<cratarr_accounts::serve::users::User> = accounts.iter().filter_map(|a| stores.accounts.users.get(a)).filter(|u| !u.admin).collect();
    if users.is_empty() {
        return HashMap::new();
    }
    let (cat, ud, kinds) = (stores.catalogue.clone(), stores.userdata.clone(), stores.library.kinds());
    let read = cratarr_core::run::spawn_blocking(move || super::room::rooms_in(&cat, &kinds, &requesters_in(&cat, &ud, &kinds), &users)).await;
    match read.map_err(anyhow::Error::from).and_then(|r| r) {
        Ok(rooms) => rooms,
        Err(e) => {
            tracing::warn!(target: "requests", reason = %format!("{e:#}"), "the rooms were not read: Wants go ahead");
            HashMap::new()
        }
    }
}

/// The fetchers connected, Lidarr's given (`lidarr`): in the order the page lists them.
async fn connected(sk: &super::soulseek::Soulseek, lidarr: bool) -> Vec<&'static str> {
    let mut out = Vec::new();
    if lidarr {
        out.push("lidarr");
    }
    if super::soulseek::connected(sk).await {
        out.push("soulseek");
    }
    out
}

/// What a request handed to Soulseek says (`hand`).
pub const SOULSEEK_SEARCHES: &str = "Soulseek searches for it";

/// What a request of an album not out yet says until it is (X1): both fetchers wait for its release, Lidarr asked then (`start`).
pub const WAITS_FOR_RELEASE: &str = "Waits for its release:";

/// What a request says once its album arrived and Lidarr was told to stop looking for it (X1: the first arrival stops the other).
pub const STOPPED_ON_ARRIVAL: &str = "Lidarr told to stop: it arrived";

/// When each fetcher was last found out of reach and has stayed so (X1: a dead fetcher raises a Health item), by its name.
static DOWN: std::sync::Mutex<std::collections::BTreeMap<&'static str, i64>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// How long a fetcher may be out of reach before Health says so (X1).
pub const DOWN_FOR: i64 = 3600;

/// What a fetcher's last word was, now: reached, or out of reach (since the first time it was).
pub fn fetcher_said(fetcher: &'static str, reached: bool) {
    fetcher_said_at(fetcher, reached, cratarr_core::app::moment::now_secs());
}

/// `fetcher_said`, at `at`.
pub(crate) fn fetcher_said_at(fetcher: &'static str, reached: bool, at: i64) {
    let mut down = DOWN.lock().unwrap_or_else(|p| p.into_inner());
    if reached {
        down.remove(fetcher);
    } else {
        down.entry(fetcher).or_insert(at);
    }
}

/// The fetchers out of reach for over `DOWN_FOR` at `now`, each with since when (Health's item).
pub fn fetchers_down(now: i64) -> Vec<(&'static str, i64)> {
    DOWN.lock().unwrap_or_else(|p| p.into_inner()).iter().filter(|(_, since)| now - **since > DOWN_FOR).map(|(f, s)| (*f, *s)).collect()
}

/// Health's word on the Wants' hand-overs now (DW6, DW17): the approved requests read once, Lidarr's refusals and the Wants nothing
/// fetches by the switches as they are (`health_requests::lidarr_refused`, `health_requests::nothing_fetches`).
pub async fn handover_findings(app: &dyn RequestsHost, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>) -> Result<Vec<cratarr_domain::app::health_findings::Finding>> {
    let open = userdata.blocking(|ud| ud.requests(None, Some(APPROVED), OPEN)).await?;
    let lidarr = fetcher(app);
    let on = on_now(app.soulseek(), lidarr.as_deref()).await;
    let short = shorts(library, catalogue, userdata).await?;
    Ok(super::health_requests::lidarr_refused(&open)
        .into_iter()
        .chain(super::health_requests::nothing_fetches(&open, on))
        .chain(super::health_requests::arrived_short(&short))
        .collect())
}

/// The Wants whose copy, placed for their record, arrived short now (K7: `shorts_in`).
async fn shorts(library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>) -> Result<Vec<super::health_requests::Short>> {
    let (ud, cat, kinds) = (userdata.clone(), catalogue.clone(), library.kinds());
    cratarr_core::run::spawn_blocking(move || shorts_in(&ud, &cat, &kinds)).await?
}

/// The views Accept is open for (K7, in the asker's Requests view too): those `short` names (`shorts_in`'s requests), as their state
/// says partly there. Pure.
fn mark_accept(views: &mut [View], short: &std::collections::HashSet<i64>) {
    for v in views {
        v.accept = short.contains(&v.request.id) && matches!(v.state, RequestState::PartlyThere { .. });
    }
}

/// `mark_accept` over the requests that arrived short now, read only where a view is partly there (most lists have none). One
/// that cannot be read opens none, and says so.
async fn accept_open(library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, views: &mut [View]) {
    if !views.iter().any(|v| matches!(v.state, RequestState::PartlyThere { .. })) {
        return;
    }
    match shorts(library, catalogue, userdata).await {
        Ok(short) => mark_accept(views, &short.iter().map(|s| s.request).collect()),
        Err(e) => tracing::warn!(target: "requests", "which requests arrived short, for their Accept: {e:#}"),
    }
}

/// The approved Wants whose copy arrived short (K7, P31-P35, P45), oldest first: their record's holding in the asker's view Partly
/// (some of its list's tracks in a library the asker reads, not all), and its copies all placed for it (`only_placed_copies`), as
/// the domain's `arrived_short` has it. Never one waiting for room or space (RF17). Blocking.
pub fn shorts_in(ud: &cratarr_store::userdata::UserData, cat: &cratarr_store::catalogue::Catalogue, kinds: &[(i64, cratarr_domain::settings::LibraryKind)]) -> Result<Vec<super::health_requests::Short>> {
    let approved: Vec<Request> = ud.requests(None, Some(APPROVED), usize::MAX)?.into_iter().filter(|r| !waits_for_room(r) && !waits_for_space(r)).collect();
    let of = records_held(cat, &approved, kinds)?;
    let partly: Vec<(&Request, i64, u32, u32)> = approved
        .iter()
        .zip(of)
        .filter_map(|(r, o)| {
            let o = o?;
            match o.holding {
                Holding::Partly { has, of: all } => Some((r, o.record, has, all)),
                _ => None,
            }
        })
        .collect();
    let placed = cat.only_placed_copies(&partly.iter().map(|(_, record, ..)| *record).collect::<Vec<_>>())?;
    let mut out: Vec<super::health_requests::Short> = partly
        .into_iter()
        .filter_map(|(r, record, has, all)| {
            let (has, of) = cratarr_domain::request::arrived_short(placed.contains(&record), has, all)?;
            Some(super::health_requests::Short { request: r.id, record, album: r.album.clone(), has, of })
        })
        .collect();
    out.sort_by_key(|s| s.request);
    Ok(out)
}

/// The approved requests a copy arrived for (W4): those whose record it is or whose record it holds (R13), asked before it came,
/// as R32 has it for a requester's rights; each as the pages show it (its record's group). Read before the copy goes, as its going
/// ends the holding. A copy whose coming is not known arrived for none.
pub async fn arrived_for(library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, record: i64, came: Option<i64>) -> Vec<Request> {
    let Some(came) = came else { return Vec::new() };
    let approved = userdata.blocking(move |ud| ud.requests(None, Some(APPROVED), OPEN)).await.unwrap_or_default();
    let of = named(library, catalogue, &approved).await;
    approved
        .into_iter()
        .zip(of)
        .filter(|(r, o)| r.at <= came && o.as_ref().is_some_and(|o| o.record == record || o.holder == Some(record)))
        .map(|(r, o)| shown(r, o.as_ref()))
        .collect()
}

/// The open requests of a copy's record (V2): pending or approved, whose record it is or whose record it holds, each as the pages
/// show it. Read before the copy goes, as `arrived_for`: one a Delete leaves keeps a fetcher (`deleted`).
pub async fn open_of(library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, record: i64) -> Vec<Request> {
    let open: Vec<Request> = userdata.blocking(move |ud| ud.requests(None, None, OPEN)).await.unwrap_or_default().into_iter().filter(|r| r.status == PENDING || r.status == APPROVED).collect();
    let of = named(library, catalogue, &open).await;
    open.into_iter().zip(of).filter(|(_, o)| o.as_ref().is_some_and(|o| o.record == record || o.holder == Some(record))).map(|(r, o)| shown(r, o.as_ref())).collect()
}

/// The requests a Delete of their arrival closes (Y4): an administrator's, every one the copy arrived for; anyone else's, their
/// own alone, the other askers' staying as they were. Pure.
pub fn closed_by(arrived: Vec<Request>, administering: bool, viewer: Option<&str>) -> Vec<Request> {
    arrived.into_iter().filter(|r| administering || viewer == Some(r.user.as_str())).collect()
}

/// What a Delete's journal entry keeps the requests it closed under (Y4), for its Undo (`reopen`).
pub const CLOSED_BY_DELETE: &str = "requests-closed";

/// A request a Delete closed, as it was before (Y4): what its Undo puts back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Closed {
    pub id: i64,
    pub status: String,
    pub reason: Option<String>,
    pub decided_by: Option<String>,
    pub decided_at: Option<i64>,
}

/// Requests whose arrival was deleted from Incoming, closed (W4, the owner's answer (c)): each "rejected", its reason "Rejected".
/// What it closed, each as it was, is kept on the Delete's journal entry (`undo`) before anyone is told, so its Undo opens them
/// again (`reopen`, Y4). Then Lidarr, where it is given (none where another request of the record is left: `deleted`, V2), told
/// to stop by each one's record's group, as far as it can be (a failure is said in the log); Soulseek woken, which drops its item
/// unless it is under way. Wanted again, it is a new request. What it closed.
pub async fn reject(lidarr: Option<&dyn Fetcher>, ud: &Arc<cratarr_store::userdata::UserData>, rs: &[Request], undo: Option<(&cratarr_store::journal::Journal, cratarr_store::journal::EventId)>) -> Vec<Closed> {
    let mut closed = Vec::new();
    for r in rs {
        match ud.blocking({ let id = r.id; move |ud| ud.file().write_blocking(|ud_tx| ud.set_request_status(ud_tx, id, APPROVED, REJECTED, Some(REJECTED_WHY), None)) }).await {
            Ok(true) => closed.push(Closed { id: r.id, status: r.status.clone(), reason: r.reason.clone(), decided_by: r.decided_by.clone(), decided_at: r.decided_at }),
            // Answered otherwise meanwhile (W6): as it is.
            Ok(false) => {}
            Err(e) => tracing::warn!("request {}: not closed as rejected: {e:#}", r.id),
        }
    }
    if let Some((journal, id)) = undo
        && !closed.is_empty()
        && let Err(e) = journal.write_blocking(|tx| journal.done(tx, id, CLOSED_BY_DELETE, cratarr_core::app::moment::now_secs(), &serde_json::json!(closed)))
    {
        tracing::warn!("the requests a Delete closed were not kept for its Undo: {e:#}");
    }
    for r in rs.iter().filter(|r| closed.iter().any(|c| c.id == r.id)) {
        if let (Some(f), Some(group)) = (lidarr, r.release_group.as_deref())
            && let Err(e) = f.cancel(group).await
        {
            tracing::warn!("request {}: Lidarr not told to stop: {e:#}", r.id);
        }
    }
    if !rs.is_empty() {
        super::soulseek::wake();
    }
    closed
}

/// A Delete of a copy in Incoming, for its requests (W4, Y4, V2, U5, RF3): those it closes (`closed_by`) closed as rejected
/// (`reject`). Where it leaves an approved request of the record (`open`, read before the copy went: `open_of`) whose record it no
/// longer holds, the fetchers go on for it, Lidarr as Soulseek, whoever's copy it was (V2, the owner's default: "Lidarr keeps looking
/// for them, and so does Soulseek"). Each one's status is read again now the copy has gone (U5): a pending one alone is no reason to
/// fetch, and one cancelled meanwhile is not handed again.
/// - A copy Lidarr brought first has its own grab marked failed in Lidarr's history (U5, T9: `whose`), and only that grab, whose
///   import is the deleted copy: Lidarr blocklists that release and looks for another, so the next asker is not handed the same bad
///   rip. A copy no fetcher's known (dropped by hand), one whose grab is not found (a manual import, a history cleaned), and another
///   fetcher's mark none, and Lidarr goes on all the same (RF3).
/// - Lidarr is not told to stop, as when one of two requests is taken back (`tell_stopped`), and each one closed says so
///   (`LIDARR_KEPT`).
/// - Lidarr away (`Whose::Unknown`): it is not asked again now. Each one left is Soulseek's meanwhile, saying Lidarr is asked again
///   once it answers (`LIDARR_AWAY`), and the requests' round hands it to Lidarr then (`ask_lidarr_again`).
///
/// Each one left is handed to the fetchers again (`hand_to`), its word that Lidarr was told to stop on the arrival gone. Whether
/// Lidarr goes on (one is left): Incoming's handler then puts back what it stopped for the copy (`Incoming::keep_fetching`), where
/// Lidarr is away once it answers (the handler is run again then: `Incoming::catch_up`).
#[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
pub async fn deleted(lidarr: Option<&dyn Fetcher>, soulseek: bool, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, closing: &[Request], open: Vec<Request>, copy: Option<&DeletedCopy>, undo: Option<(&cratarr_store::journal::Journal, cratarr_store::journal::EventId)>) -> bool {
    // Approved now, as the copy has gone (U5).
    let open: Vec<Request> = open.into_iter().filter(|r| !closing.iter().any(|c| c.id == r.id)).collect();
    // Each read again, together off the workers (SCENARIOS-ST1.6).
    let left: Vec<Request> = userdata
        .blocking(move |ud| Ok(open.into_iter().filter(|r| ud.request(r.id).ok().flatten().is_some_and(|now| now.status == APPROVED)).collect()))
        .await
        .unwrap_or_default();
    // Had still, by another whole copy: none left wants it.
    let of = named(library, catalogue, &left).await;
    let left: Vec<Request> = left.into_iter().zip(of).filter(|(_, o)| !o.as_ref().is_some_and(RecordOf::had)).map(|(r, _)| r).collect();
    if left.is_empty() {
        reject(lidarr, userdata, closing, undo).await;
        return false;
    }
    // Whose the copy was (U5, T9): Lidarr's own grab of it marked failed first, by the group Lidarr was asked by. Whoever's it was,
    // Lidarr goes on for those left (V2, RF3); away, it is asked again once it answers (one wait, and one warning).
    let was = match copy {
        Some(copy) => whose(lidarr, copy, left.iter().chain(closing).find_map(|r| r.release_group.as_deref())).await,
        None => Whose::Another,
    };
    let away = was == Whose::Unknown;
    // Never told to stop while another asks for it.
    let closed = reject(None, userdata, closing, undo).await;
    for r in closing.iter().filter(|r| closed.iter().any(|c| c.id == r.id)) {
        // X2, DW1': its stop in place of any before it (the arrival's), so the line reads again; one Lidarr never took, none.
        if let Some(text) = super::handover::stop_line(r.fetched.as_deref(), Lidarr::KeptForAnother) {
            let _ = userdata.blocking({ let id = r.id; move |ud| ud.file().write_blocking(|ud_tx| ud.set_request_fetched(ud_tx, id, &text)) }).await;
        }
    }
    for r in &left {
        if away {
            hand_while_away(soulseek, userdata, r);
        } else {
            hand_to(lidarr, soulseek, library, catalogue, userdata, r).await;
        }
    }
    true
}

/// What a request a Delete left says while Lidarr is away (RF3): not handed to it now, and handed to it once it answers (the requests'
/// round: `ask_lidarr_again`). It begins as a hand-over Lidarr did not take, so every reader takes it as one Lidarr is not at
/// (`stop_arrived`, `tell_stopped`, below the floor, Soulseek's first search).
pub const LIDARR_AWAY: &str = "Not handed over to Lidarr: away, asked again once it answers";

/// A request a Delete left while Lidarr is away (RF3): Soulseek's meanwhile, where it is connected (woken), its line saying Lidarr
/// is asked again once it answers (`LIDARR_AWAY`).
fn hand_while_away(soulseek: bool, userdata: &cratarr_store::userdata::UserData, r: &Request) {
    let said = if soulseek {
        super::soulseek::wake();
        format!("{LIDARR_AWAY}; {SOULSEEK_SEARCHES}")
    } else {
        LIDARR_AWAY.to_string()
    };
    if let Err(e) = userdata.file().write_blocking(|ud_tx| userdata.set_request_fetched(ud_tx, r.id, &said)) {
        tracing::warn!("request {}: what the fetchers were told was not kept: {e:#}", r.id);
    }
}

/// The approved requests a Delete left while Lidarr was away (RF3: `LIDARR_AWAY`), handed to Lidarr now it answers (`hand_to`, Soulseek
/// with it), oldest first, each once. Where it is still away, the first one asked keeps its line for the next round, and the others are
/// not asked this round (one wait a round). A request taken back meanwhile is not handed. Their ids handed.
pub async fn ask_lidarr_again(lidarr: Option<&dyn Fetcher>, soulseek: bool, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>) -> Result<Vec<i64>> {
    let Some(f) = lidarr else { return Ok(Vec::new()) };
    let mut waiting: Vec<Request> = userdata.blocking(move |ud| ud.requests(None, Some(APPROVED), OPEN)).await?.into_iter().filter(|r| super::handover::lidarr_away(r.fetched.as_deref())).collect();
    waiting.sort_by_key(|r| (r.at, r.id));
    let mut handed = Vec::new();
    for r in waiting {
        let said = hand_to(Some(f), soulseek, library, catalogue, userdata, &r).await;
        if super::handover::lidarr_away(Some(&said)) {
            // Still away: its line as it was, asked again at the next round. Any other answer (it doesn't know it, refused it)
            // is kept as said.
            if let Some(was) = r.fetched.as_deref() {
                userdata.blocking({ let id = r.id; let was = was.to_owned(); move |ud| ud.file().write_blocking(|ud_tx| ud.set_request_fetched(ud_tx, id, &was)) }).await?;
            }
            break;
        }
        handed.push(r.id);
    }
    Ok(handed)
}

/// A deleted Incoming copy, as its Delete tells its requests (U5, T9): the fetcher its library names (none: a library from before
/// 0.15's fetchers, as staging's `lidarr-music`), and its folder there (`Artist/Album (Year)`), which Lidarr's history is matched by.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeletedCopy {
    pub fetcher: Option<String>,
    pub folder: String,
}

/// Whose a deleted Incoming copy is, for the requests it leaves (T9). Lidarr goes on for those left whichever it is (RF3), only later
/// where it is away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// Another fetcher's, its library naming it (Soulseek's): Lidarr is not asked.
    Another,
    /// No fetcher's known: its library names none and Lidarr's history imported nothing into its folder (dropped there by hand).
    Nobody,
    /// Lidarr's, its library naming Lidarr or its history importing into the folder; `failed`: its own grab marked failed.
    Lidarr { failed: bool },
    /// Not asked: Lidarr not connected, or no release group to ask by.
    NotAsked,
    /// Not known: Lidarr away or answering wrongly. It is asked again for those left once it answers (`ask_lidarr_again`).
    Unknown,
}

/// Whose a deleted Incoming copy is (T9, the review of run 10, finding 9), Lidarr asked by `group`, the release group it was asked
/// by. A library naming another fetcher says so alone. Else Lidarr's history says what it imported into the copy's folder, and the
/// grab of the album's newest import is marked failed only where that import went there (`Lidarr::fail_grab`): a good release
/// another asker waits for, a download under way, or a copy dropped by hand is never blocklisted. A library naming Lidarr is
/// Lidarr's whatever the history says; one naming none, only by that history. Lidarr away: the warning logged once, here.
pub async fn whose(lidarr: Option<&dyn Fetcher>, copy: &DeletedCopy, group: Option<&str>) -> Whose {
    use cratarr_fetchers::lidarr::Imported;
    let named = copy.fetcher.as_deref();
    if named.is_some_and(|f| f != "lidarr") {
        return Whose::Another;
    }
    let (Some(f), Some(group)) = (lidarr, group) else { return Whose::NotAsked };
    match f.fail_grab(group, &copy.folder).await {
        Ok(Imported::Failed) => Whose::Lidarr { failed: true },
        Ok(Imported::Unmarked) => {
            tracing::info!(target: "requests", group = %group, folder = %copy.folder, "a deleted copy's grab not marked: Lidarr's newest import of the album went elsewhere, or its grab is not in the history; Lidarr goes on for those left");
            Whose::Lidarr { failed: false }
        }
        Ok(Imported::Not) if named.is_some() => {
            tracing::info!(target: "requests", group = %group, folder = %copy.folder, "a deleted copy's grab is not in Lidarr's history: Lidarr goes on for those left");
            Whose::Lidarr { failed: false }
        }
        Ok(Imported::Not) => {
            tracing::info!(target: "requests", group = %group, folder = %copy.folder, "a deleted copy Lidarr never imported (dropped by hand): no grab marked, Lidarr goes on for those left");
            Whose::Nobody
        }
        Err(e) => {
            tracing::warn!(target: "requests", group = %group, reason = %format!("{e:#}"), "a deleted copy's grab not marked failed: Lidarr away; Soulseek looks for those left, and Lidarr is asked again once it answers");
            Whose::Unknown
        }
    }
}

/// The requests a Delete closed, opened again by its Undo (Y4), each as it was (`Closed`), where it still reads as the Delete
/// left it: an answer since stands, and so does a request of the record its account made since (one open request a record,
/// W6). The ids opened. Blocking.
pub fn reopen(ud: &cratarr_store::userdata::UserData, closed: &[Closed]) -> Vec<i64> {
    let mut opened = Vec::new();
    for c in closed {
        match ud.file().write_blocking(|ud_tx| ud.restore_request_status(ud_tx, c.id, REJECTED, &c.status, c.reason.as_deref(), c.decided_by.as_deref().map(AccountId::from_raw).as_ref() /* I2: requests next */, c.decided_at)) {
            Ok(true) => opened.push(c.id),
            Ok(false) => {}
            Err(e) => tracing::warn!("request {}: not opened again: {e:#}", c.id),
        }
    }
    opened
}

/// What a request of a record the library has says, handed to no fetcher (W3).
pub const ALREADY_HAD: &str = "Already in the library";

/// An approved request handed to every fetcher connected (decision 0099's amendment), as its record is named and referenced
/// (`shown`, C51b): Lidarr told to want it; Soulseek woken to take it in (it reads the approved Requests itself, each judged
/// by its record's list; one with none says so on its row). What each said (or why it could not), kept on the request. A
/// release group Lidarr found by the record's names is kept on the record, as found by names (`search`): its state can be
/// read from then on.
async fn hand_with(h: &Hands<'_>, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, r: &Request, acting: &cratarr_domain::serve::who::Acting) -> String {
    // A record the library has already (C52, OQ3): the asker's own copy of it, in their own music, as Copy to makes one (T5: from
    // anyone's whole copy).
    let copied = copied_for(h.house, library, catalogue, r, acting).await;
    hand_after(h.lidarr, h.soulseek, library, catalogue, userdata, r, copied).await
}

/// What a Want says once its asker's copy was looked at (T5): made, "Copied into your music" (whose music it came from is not said:
/// the owner's OQ-I); not made, why, in the log (`requests`) and on its line, never "Already in the library"; not made below the floor
/// as it would not share its blocks, waiting for space (AL03.1); no copy known whole, handed to the fetchers past a had record's
/// shortcut, said in the log; nothing to do, as [`hand_to`] (whole only in someone else's own music, it waits for an administrator).
pub async fn hand_after(lidarr: Option<&dyn Fetcher>, soulseek: bool, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, r: &Request, copied: WantCopy) -> String {
    let record = r.record.map_or_else(|| "none".to_string(), |n| n.to_string());
    let said = match copied {
        WantCopy::Made => COPIED_INTO_OWN.to_string(),
        WantCopy::NoSpace => return wait_for_space(userdata, r),
        WantCopy::Failed(why) => {
            tracing::warn!(target: "requests", "request {}, record {record}: its asker's copy was not made: {why}", r.id);
            format!("{NOT_COPIED}: {why}")
        }
        WantCopy::NoneWhole => {
            tracing::warn!(target: "requests", "request {}, record {record}: no copy of it is known whole: handed to the fetchers", r.id);
            return hand_to_as(lidarr, soulseek, library, catalogue, userdata, r, false).await;
        }
        WantCopy::Nothing => return hand_to(lidarr, soulseek, library, catalogue, userdata, r).await,
    };
    if let Err(e) = userdata.blocking({ let id = r.id; let said = said.to_owned(); move |ud| ud.file().write_blocking(|ud_tx| ud.set_request_fetched(ud_tx, id, &said)) }).await {
        tracing::warn!("request {}: what was done was not kept: {e:#}", r.id);
    }
    said
}

use cratarr_base::app::albums_base::WantCopy;
use crate::app::requests_data::{RequestsData, UserDataRequests};
use cratarr_discover::bandcamp_found::UserDataBandcampFound;
use cratarr_domain::app::requests::APPROVED;
use cratarr_domain::app::requests::PENDING;
use cratarr_discography::discography_catalogue::{CatalogueReferences, CatalogueHoldings, CatalogueRecordRows};
use cratarr_catalogue::catalogue_folder_rules::CatalogueFolderRules;
use cratarr_base::app::base_data::BaseData;
use cratarr_catalogue::catalogue_ext::CatalogueFolders;
use crate::app::requests_catalogue::RequestsCatalogue;

/// What a request of a record the library has says once its asker's copy is made in their own music (C52).
pub const COPIED_INTO_OWN: &str = "Copied into your music";

/// What a request of a record the library has says where its asker's copy could not be made (T5), before why.
pub const NOT_COPIED: &str = "Not copied into your music";

/// A request whose record the library holds whole (C52, OQ3: "Add to Your music" any stored record, through Want), in its asker's
/// view or only in another's own music (T5, I05): its asker's copy of it in their own music (`App::copy_for`). Nothing to do where
/// it is not held whole by its list.
async fn copied_for(house: &dyn House, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, r: &Request, acting: &cratarr_domain::serve::who::Acting) -> WantCopy {
    let Some(of) = named(library, catalogue, std::slice::from_ref(r)).await.pop().flatten() else { return WantCopy::Nothing };
    match (of.holding, of.holder) {
        (Holding::Done | Holding::Elsewhere, Some(holder)) => house.copy_into_own(r.user.as_str(), holder, false, acting).await,
        _ => WantCopy::Nothing,
    }
}

/// [`hand`] to Lidarr where it is connected (the tests' stands in for it), and to Soulseek where it is.
pub async fn hand_to(lidarr: Option<&dyn Fetcher>, soulseek: bool, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, r: &Request) -> String {
    hand_to_as(lidarr, soulseek, library, catalogue, userdata, r, true).await
}

/// [`hand_to`]; `had`: whether a record held is said to be had and handed to no fetcher (W3), as it is unless no copy of it is known
/// whole (T5).
async fn hand_to_as(lidarr: Option<&dyn Fetcher>, soulseek: bool, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, r: &Request, had: bool) -> String {
    let of = named(library, catalogue, std::slice::from_ref(r)).await.pop().flatten();
    let r = shown(r.clone(), of.as_ref());
    // Its record had (W3, F4): no fetcher's to fetch, so neither is asked (Lidarr would fetch it again where its own folder no
    // longer holds it, and Soulseek takes no item of it, R26). It reads as had; C52 makes the asker's copy of it (OQ3).
    // Had in someone else's own music alone, with no copy made for its asker: an administrator's to answer (WNT-4).
    if had && let Some(of) = of.as_ref().filter(|o| o.had()) {
        let said = if of.holding == Holding::Elsewhere { WAITS_FOR_ADMIN } else { ALREADY_HAD };
        keep_fetched(userdata, r.id, said, "what the fetchers were not told").await;
        return said.to_string();
    }
    // An album not out yet waits for its release, for both fetchers (X1): Lidarr is asked once it is out (`start`'s round), and
    // Soulseek's turn comes then too (`soulseek::first_search`).
    if let Some(day) = of.as_ref().and_then(|o| o.released.clone()).filter(|d| release_day(d).is_some_and(|at| at > cratarr_core::app::moment::now_secs())) {
        let said = format!("{WAITS_FOR_RELEASE} {day}");
        keep_fetched(userdata, r.id, &said, "what the fetchers were not told").await;
        return said;
    }
    let mut said = Vec::new();
    if let Some(f) = lidarr {
        let credited: Vec<String> = of.as_ref().map(|o| o.artists.clone()).unwrap_or_default();
        said.push(match f.want(r.release_group.as_deref(), &r.artist, &credited, &r.album).await {
            Ok(handed) => took_by_lidarr(catalogue, userdata, &r, handed).await,
            Err(e) => missed_by_lidarr(r.id, &e),
        });
    }
    if soulseek {
        super::soulseek::wake();
        said.push(SOULSEEK_SEARCHES.to_string());
    }
    let said = if said.is_empty() { "Not handed over: no fetcher is connected, or they are switched off".to_string() } else { said.join("; ") };
    keep_fetched(userdata, r.id, &said, "what the fetcher said").await;
    said
}

/// A request's hand-over line kept (DW1'), a failure warned in the log as `what` not kept.
async fn keep_fetched(userdata: &Arc<cratarr_store::userdata::UserData>, id: i64, said: &str, what: &str) {
    if let Err(e) = userdata.blocking({ let said = said.to_owned(); move |ud| ud.file().write_blocking(|ud_tx| ud.set_request_fetched(ud_tx, id, &said)) }).await {
        tracing::warn!("request {id}: {what} was not kept: {e:#}");
    }
}

/// Lidarr took the request's record (X1): the group it was asked with kept on the request, what it is told to stop by, and its
/// guess of the group onto a record no reference speaks for (X3). Lidarr's words.
async fn took_by_lidarr(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, r: &Request, handed: cratarr_fetchers::lidarr::Handed) -> String {
    fetcher_said("lidarr", true);
    let asked = r.release_group.clone().unwrap_or_else(|| handed.release_group.to_ascii_lowercase());
    if let Err(e) = userdata.blocking({ let id = r.id; let asked = asked.to_owned(); move |ud| ud.file().write_blocking(|ud_tx| ud.keep_request_group(ud_tx, id, &asked)) }).await {
        tracing::warn!("request {}: the group Lidarr was asked by was not kept: {e:#}", r.id);
    }
    if r.release_group.is_none()
        && let Some(record) = r.record
    {
        keep_lidarrs_group(catalogue, r.id, record, handed.release_group.to_ascii_lowercase()).await;
    }
    handed.said
}

/// Lidarr's guess of a record's release group, by names, kept only on a record no reference speaks for at all (X3): over a Bandcamp
/// page or a Discogs release it would become the list Soulseek judges by.
async fn keep_lidarrs_group(catalogue: &Arc<cratarr_store::catalogue::Catalogue>, id: i64, record: i64, group: String) {
    let cat = catalogue.clone();
    let kept = cratarr_core::run::spawn_blocking(move || -> Result<bool> {
        let subject = cratarr_domain::ids::served::record(record);
        if !cat.references_of(&subject)?.is_empty() {
            return Ok(false);
        }
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &subject, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", &group), "search"))
    })
    .await;
    if let Err(e) = kept.map_err(anyhow::Error::from).and_then(|k| k) {
        tracing::warn!("request {id}: its release group was not kept: {e:#}");
    }
}

/// Lidarr's part where it didn't take the record, by what its answer is (K14): out of reach, or failing in itself (a server error,
/// DW6), is away, asked again once it answers (DW5, as a Delete's away: `ask_lidarr_again`), Health hearing of it after an hour (X1);
/// a record it doesn't know by its names is an answer (DW4, N30); anything else it refused. Pure.
fn missed_by_lidarr_with(e: &anyhow::Error) -> Handed {
    let failing = e.downcast_ref::<cratarr_fetchers::lidarr::Answered>().is_some_and(|a| a.0.is_server_error());
    if e.downcast_ref::<reqwest::Error>().is_some() || failing {
        return Handed { lidarr: Lidarr::Away, ..Handed::default() };
    }
    match e.downcast_ref::<cratarr_fetchers::lidarr::NotKnown>() {
        Some(not) => Handed { lidarr: Lidarr::Unknown, said: Some(not.to_string()), ..Handed::default() },
        None => Handed { lidarr: Lidarr::Refused, said: Some(format!("{e:#}")), ..Handed::default() },
    }
}

/// [`missed_by_lidarr_with`]'s part, said: away in the log as a warning and to Health (0.9.6: a Lidarr timeout the owner saw left no trace
/// to follow), one it doesn't know as information, never Lidarr down, a refusal as a warning. Its line, by the one writer (DW1').
fn missed_by_lidarr(id: i64, e: &anyhow::Error) -> String {
    let lidarr = missed_by_lidarr_with(e);
    match lidarr.lidarr {
        Lidarr::Away => lidarr_away(id, e),
        Lidarr::Unknown => lidarr_unknown(id, lidarr.said.as_deref().unwrap_or_default()),
        _ => lidarr_refused(id, e),
    }
    super::handover::handover_line(&lidarr)
}

/// [`missed_by_lidarr`]'s away: Health told Lidarr is down, and a warning.
fn lidarr_away(id: i64, e: &anyhow::Error) {
    fetcher_said("lidarr", false);
    tracing::warn!("request {id}: not handed to Lidarr, away: {e:#}");
}

/// [`missed_by_lidarr`]'s album Lidarr doesn't know: information.
fn lidarr_unknown(id: i64, said: &str) {
    tracing::info!("request {id}: {said}");
}

/// [`missed_by_lidarr`]'s refusal: a warning.
fn lidarr_refused(id: i64, e: &anyhow::Error) {
    tracing::warn!("request {id}: not handed to Lidarr: {e:#}");
}

/// The requests' round (X1), once a minute: an album now out handed to Lidarr; the first arrival stopping the other fetcher; Lidarr
/// asked whether it can be reached; and, at the first 0.17 start, the approved requests no fetcher spoke of handed to Lidarr once.
pub fn start<H: RequestsHost>(app: &Arc<H>) {
    start_on(app.clone())
}

/// [`start`], on its host: a schedule on the runner (SCENARIOS-RN2 RN2.1), the first round at once, then one every `ROUND_EVERY`,
/// a job only where the round has something to do (`domain::rounds::requests_due`). One schedule of its kind.
fn start_on(app: Arc<dyn RequestsHost>) {
    use std::sync::atomic::Ordering::SeqCst;
    /// When Lidarr was last asked whether it can be reached (epoch s).
    static ASKED_AT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    let Some(userdata) = app.userdata().cloned() else { return };
    let due = move || {
        let (app, userdata) = (app.clone(), userdata.clone());
        async move {
            let lidarr = fetcher(&*app).is_some();
            let open = |status| userdata.requests(None, Some(status), 1).is_ok_and(|r| !r.is_empty());
            let (pending, approved) = (open(PENDING), open(APPROVED));
            let stops_owed = userdata.requests(None, Some(CANCELLED), OPEN).is_ok_and(|rs| rs.iter().any(|r| super::handover::stop_owed(r.fetched.as_deref())));
            let at = cratarr_domain::rounds::Requests { lidarr, asked_at: ASKED_AT.load(SeqCst), ask_every: ASK_LIDARR_EVERY, pending, approved, stops_owed };
            cratarr_domain::rounds::requests_due(&at, cratarr_core::app::moment::now_secs()).then(|| (ROUND_KIND.to_string(), app))
        }
    };
    let work = |app: Arc<dyn RequestsHost>, _| async move {
        let Some(stores) = app.own_stores() else { return Ok(()) };
        let mut asked_at = ASKED_AT.load(SeqCst);
        if let Err(e) = round(&*app, stores, &mut asked_at).await {
            tracing::warn!(target: "requests", reason = %format!("{e:#}"), "the requests' round");
        }
        ASKED_AT.store(asked_at, SeqCst);
        Ok(())
    };
    let when = cratarr_runner::When::every(ROUND_EVERY).first(Duration::ZERO);
    if let Err(e) = cratarr_runner::runner().every_with(ROUND_KIND, when, due, work) {
        tracing::debug!(target: "requests", "the requests' round: {e}");
    }
}

/// The requests' round as a schedule on the runner (SCENARIOS-RN2 RN2.1), once a minute.
pub const ROUND_KIND: &str = "requests";
pub const ROUND_EVERY: Duration = Duration::from_secs(60);

/// How often Lidarr is asked whether it can be reached (X1), at most.
const ASK_LIDARR_EVERY: i64 = 300;

/// The migration part that says the first start's hand-over to Lidarr was made (X1).
const HANDED_AT_START: &str = "requests: handed to Lidarr at 0.17's first start";

/// One round of `start`.
async fn round(app: &dyn RequestsHost, stores: &OwnStores, asked_at: &mut i64) -> Result<()> {
    let (lidarr, soulseek) = fetchers(app).await;
    let now = cratarr_core::app::moment::now_secs();
    if let Some(f) = lidarr.as_deref()
        && now - *asked_at >= ASK_LIDARR_EVERY
    {
        *asked_at = now;
        let reached = match app.lidarr() {
            Some(l) => l.version().await.is_ok(),
            None => true,
        };
        fetcher_said("lidarr", reached);
        if reached && !stores.userdata.blocking(move |ud| ud.migration_report()).await?.contains_key(HANDED_AT_START) {
            let handed = hand_over_at_start(f, &stores.library, &stores.catalogue, &stores.userdata).await;
            stores.userdata.blocking({ let value = serde_json::json!({ "handed": handed }); move |ud| ud.file().write_blocking(|ud_tx| ud.set_migration_part(ud_tx, HANDED_AT_START, &value)) }).await?;
        }
    }
    // The requests' round: Cratarr's own work (no request's); each request's part acts as its asker (A4, `for_asker`).
    round_with(&hands(app, lidarr.as_deref(), soulseek), stores, now, &cratarr_domain::serve::who::Acting::Cratarr).await
}

/// The round's own work (X1, AL02, AL03), handed with `h`, at `now`, the disk floor read once for it (`Floor::short`), in this order:
/// - 0.16's pending requests go ahead as any Want does (the owner's answer to OQ-R4: no request is pending from 0.17 on);
/// - the Wants waiting for room whose asker is under now, and those waiting for space once there is space, go by themselves, oldest
///   first (`hand_waiting`);
/// - below the floor, a user's request Lidarr only looks for is told to stop, and waits for space (`pause_for_space`, AL03.2);
/// - a request held whole only in another's own music has its asker's copy made, room and space permitting (`copy_for_askers`, I05:
///   the second asker's copy once the first adds), or waits for an administrator where none can be theirs;
/// - one that waits so whose only copy went is cancelled (`cancel_gone`, WNT-4);
/// - an album now out handed to Lidarr, Soulseek's turn coming with it;
/// - the requests a Delete left while Lidarr was away handed to it now it answers (`ask_lidarr_again`, RF3);
/// - the first arrival stops the other fetcher, and the stops not told yet are told;
/// - then each approved request done for its asker is delivered ((c)), the count in the log.
/// Who a request's work acts as (A4): the account that asked it (`user`), where the work is Cratarr's own (the round's); a request
/// handled by an account (an administrator's approval) acts as that account.
fn for_asker(accounts: &cratarr_accounts::serve::accounts::Accounts, acting: &cratarr_domain::serve::who::Acting, user: &str) -> cratarr_domain::serve::who::Acting {
    match acting {
        cratarr_domain::serve::who::Acting::Cratarr => accounts.users.acting_as_stored(Some(user)),
        account => account.clone(),
    }
}

pub async fn round_with(h: &Hands<'_>, stores: &OwnStores, now: i64, acting: &cratarr_domain::serve::who::Acting) -> Result<()> {
    pending_go_ahead(h, stores, acting).await?;
    let short = h.floor.short(&stores.library, &stores.catalogue, &stores.userdata);
    hand_waiting(h, stores, short, acting).await?;
    if short {
        pause_for_space(h, stores).await?;
    }
    copy_for_askers(h, stores, short, acting).await?;
    cancel_gone(stores, now).await?;
    hand_released(h, stores, now, acting).await?;
    ask_lidarr_again(h.lidarr, h.soulseek, &stores.library, &stores.catalogue, &stores.userdata).await?;
    stop_arrived(h.lidarr, &stores.library, &stores.catalogue, &stores.userdata).await;
    retry_stops(h.lidarr, &stores.library, &stores.catalogue, &stores.userdata).await;
    let delivered = deliver(&stores.library, &stores.catalogue, &stores.userdata).await;
    if !delivered.is_empty() {
        tracing::info!(target: "requests", count = delivered.len(), "requests delivered: their albums are done in a library for their askers");
    }
    Ok(())
}

/// The approved requests waiting for their album's release, handed to Lidarr once it is out (X1), Soulseek's turn coming with it.
async fn hand_released(h: &Hands<'_>, stores: &OwnStores, now: i64, acting: &cratarr_domain::serve::who::Acting) -> Result<()> {
    let approved = stores.userdata.blocking(move |ud| ud.requests(None, Some(APPROVED), OPEN)).await?;
    let of = named(&stores.library, &stores.catalogue, &approved).await;
    for (r, o) in approved.iter().zip(&of) {
        let out = o.as_ref().and_then(|o| o.released.as_deref()).and_then(release_day).is_none_or(|day| day <= now);
        if out && matches!(super::handover::wait_of(r.fetched.as_deref()), Some((cratarr_domain::request::Wait::Release, _))) {
            hand_with(h, &stores.library, &stores.catalogue, &stores.userdata, r, &for_asker(&stores.accounts, acting, r.user.as_str())).await;
        }
    }
    Ok(())
}

/// 0.16's pending requests, gone ahead as any Want of an account with "Request records" (the owner's answer to OQ-R4, 2026-11-17:
/// "go ahead" at the upgrade), oldest first: approved by no one's yes but their asker's, as a Want is, then handed or waiting for
/// room (`go_ahead`). No request is made pending since 0.17 (AL02.1), so this is 0.16's alone, at the first round. Their ids.
async fn pending_go_ahead(h: &Hands<'_>, stores: &OwnStores, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<i64>> {
    let mut pending = stores.userdata.blocking(move |ud| ud.requests(None, Some(PENDING), OPEN)).await?;
    pending.reverse();
    let mut went = Vec::new();
    for r in pending {
        // Answered meanwhile (W6): as it is.
        if !stores.userdata.blocking({ let id = r.id; let user = Some(r.user.to_owned()); move |ud| ud.file().write_blocking(|ud_tx| ud.set_request_status(ud_tx, id, PENDING, APPROVED, None, user.as_ref())) }).await? {
            continue;
        }
        go_ahead(h, stores, &Request { status: APPROVED.into(), ..r.clone() }, &for_asker(&stores.accounts, acting, r.user.as_str())).await;
        went.push(r.id);
    }
    if !went.is_empty() {
        tracing::info!(target: "requests", count = went.len(), "0.16's pending requests went ahead as Wants");
    }
    Ok(went)
}

/// The Wants waiting for room or for space, handed by themselves once they may go (AL02.3, AL03.2), oldest first: their asker under
/// their room, and the server not short of space (`short`, as the round read it) or their asker no user. One whose asker is under but
/// the server short waits for space now, and one waiting for space whose asker went over their room waits for room, each saying so. A
/// copy one of them makes from the house counts at once (its rows read again), so the next of that asker's waits if it filled the room
/// (AL02.5). No yes is asked, and none lets one through. Their ids.
pub(crate) async fn hand_waiting(h: &Hands<'_>, stores: &OwnStores, short: bool, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<i64>> {
    let waits = |r: &Request| waits_for_room(r) || waits_for_space(r);
    let mut waiting: Vec<Request> = stores.userdata.blocking(move |ud| ud.requests(None, Some(APPROVED), OPEN)).await?.into_iter().filter(waits).collect();
    if waiting.is_empty() {
        return Ok(Vec::new());
    }
    waiting.sort_by_key(|r| (r.at, r.id));
    let askers: Vec<String> = waiting.iter().map(|r| r.user.to_string() /* I2: requests next */).collect();
    let mut rooms = rooms_now(stores, &askers).await;
    let mut handed = Vec::new();
    for r in waiting {
        // Read again now (W6): one cancelled meanwhile is not handed.
        let Some(now) = stores.userdata.blocking({ let id = r.id; move |ud| ud.request(id) }).await?.filter(waits) else { continue };
        if rooms.get(r.user.as_str()).is_some_and(|room| room.full) {
            if waits_for_space(&now) {
                wait_for_room(&stores.userdata, &now);
            }
            continue;
        }
        if short && is_user(&stores.accounts, r.user.as_str()) {
            if waits_for_room(&now) {
                wait_for_space(&stores.userdata, &now);
            }
            continue;
        }
        let said = hand_with(h, &stores.library, &stores.catalogue, &stores.userdata, &r, &for_asker(&stores.accounts, acting, r.user.as_str())).await;
        handed.push(r.id);
        if said == COPIED_INTO_OWN {
            rooms = rooms_now(stores, &askers).await;
        }
    }
    Ok(handed)
}

/// Below the floor (AL03.2; OQ-F1 (a)): a user's request Lidarr only looks for, monitored with nothing grabbed, is told to stop and
/// waits for space, handed again once there is (`hand_waiting`); one in Lidarr's queue is left to finish, and an administrator's goes
/// on, as does a user's of an album an administrator asked for too. Lidarr asked once for all of them; one it could not be told of is
/// looked at again at the next round. Their ids.
async fn pause_for_space(h: &Hands<'_>, stores: &OwnStores) -> Result<Vec<i64>> {
    let Some(f) = h.lidarr else { return Ok(Vec::new()) };
    let approved = stores.userdata.blocking(move |ud| ud.requests(None, Some(APPROVED), OPEN)).await?;
    let lidarrs = |r: &Request| super::handover::lidarr_at_it(r.fetched.as_deref());
    let handed: Vec<Request> = approved.iter().filter(|r| is_user(&stores.accounts, r.user.as_str()) && r.release_group.is_some() && lidarrs(r)).cloned().collect();
    if handed.is_empty() {
        return Ok(Vec::new());
    }
    let of = named(&stores.library, &stores.catalogue, &handed).await;
    let handed: Vec<Request> = handed.into_iter().zip(of).filter(|(_, o)| !o.as_ref().is_some_and(RecordOf::had)).map(|(r, _)| r).collect();
    let mut groups: Vec<String> = handed.iter().filter_map(|r| r.release_group.clone()).collect();
    groups.sort();
    groups.dedup();
    // An administrator's request of the album keeps Lidarr at it.
    groups.retain(|g| !approved.iter().any(|o| o.release_group.as_deref() == Some(g.as_str()) && !is_user(&stores.accounts, o.user.as_str())));
    if groups.is_empty() {
        return Ok(Vec::new());
    }
    let progress = match f.statuses(&groups).await {
        Ok(p) => p,
        Err(e) => {
            tracing::warn!(target: "requests", reason = %format!("{e:#}"), "below the floor, Lidarr not asked how far it is: asked again at the next round");
            return Ok(Vec::new());
        }
    };
    let mut paused = Vec::new();
    for g in groups.iter().filter(|g| matches!(progress.get(*g), Some(Progress::Looking))) {
        match f.cancel(g).await {
            Ok(()) => {
                for r in handed.iter().filter(|r| r.release_group.as_deref() == Some(g.as_str())) {
                    wait_for_space(&stores.userdata, r);
                    paused.push(r.id);
                }
            }
            Err(e) => tracing::warn!(target: "requests", group = %g, reason = %format!("{e:#}"), "below the floor, Lidarr not told to stop a user's request: told at the next round"),
        }
    }
    Ok(paused)
}

/// Whether a request's line says the house's copy for its asker was looked at already (C52, T5, AL02): copied, not copied (why),
/// or waiting for room or for space. One that says none of these, held whole only in another's own music, is
/// still to have its asker's copy (`copy_for_askers`).
fn house_said(r: &Request) -> bool {
    super::handover::house_looked(r.fetched.as_deref())
}

/// The second asker's copy (AL02.9, I05, the Want path's taken default: "a copy goes into each other asker's, free when shared"):
/// each approved request whose record is held whole only in another's own music (the first asker added it there), not looked at for
/// its asker's copy yet (`house_said`): its asker over room, it waits, saying so; else their copy is made through C52's path
/// (`App::copy_for`, named by folder: T5), and its request reads done once it is there; a user's while the server is short of space
/// (`short`) only where it shares its blocks, else it waits for space (AL03.1). Where no copy can be theirs, it waits for an
/// administrator (WNT-4), and is looked at again here. Never handed to a fetcher from here: a record held whole
/// is had. Their ids.
pub(crate) async fn copy_for_askers(h: &Hands<'_>, stores: &OwnStores, short: bool, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<i64>> {
    // One with no line yet is being asked for right now: its asking hands it (`ask_for`).
    let approved: Vec<Request> = stores.userdata.blocking(move |ud| ud.requests(None, Some(APPROVED), OPEN)).await?.into_iter().filter(|r| r.fetched.is_some() && !house_said(r)).collect();
    if approved.is_empty() {
        return Ok(Vec::new());
    }
    let of = named(&stores.library, &stores.catalogue, &approved).await;
    let mut asking: Vec<(Request, i64)> =
        approved.into_iter().zip(of).filter_map(|(r, o)| o.filter(|o| o.holding == Holding::Elsewhere).and_then(|o| o.holder).map(|holder| (r, holder))).collect();
    asking.sort_by_key(|(r, _)| (r.at, r.id));
    let mut done = Vec::new();
    for (r, holder) in asking {
        if full(stores, r.user.as_str()).await {
            // One that waits for an administrator waits for no room: a copy in a main library takes none of its asker's (WNT-4).
            if !waits_for_admin(&r) {
                wait_for_room(&stores.userdata, &r);
            }
        } else {
            let copied = h.house.copy_into_own(r.user.as_str(), holder, short && is_user(&stores.accounts, r.user.as_str()), &for_asker(&stores.accounts, acting, r.user.as_str())).await;
            // Still no copy to be made for them: it waits as it said.
            if copied == WantCopy::Nothing && waits_for_admin(&r) {
                continue;
            }
            let copied = match copied {
                // The served holding says the holder's copy is whole, the copy finds none: the served library isn't rebuilt yet
                // (PL2). Passing, until its first rebuild after this was first met: the request waits, saying why, and is tried
                // again at the next round. Still none after that rebuild, it ends with its words.
                WantCopy::NoneWhole => {
                    let built = stores.library.built_at();
                    if built <= passing_since(&stores.userdata, r.id, built) {
                        if let Err(e) = stores.userdata.blocking({ let id = r.id; move |ud| ud.file().write_blocking(|ud_tx| ud.set_request_fetched(ud_tx, id, COPY_WAITS)) }).await {
                            tracing::warn!("request {}: that its copy waits was not kept: {e:#}", r.id);
                        }
                        tracing::info!(target: "requests", request = r.id, "its asker's copy found no copy whole before the library was read again: tried again at the next round");
                        done.push(r.id);
                        continue;
                    }
                    WantCopy::Failed("no copy of it is known whole".into())
                }
                c => c,
            };
            passing().remove(&passing_key(&stores.userdata, r.id));
            hand_after(h.lidarr, h.soulseek, &stores.library, &stores.catalogue, &stores.userdata, &r, copied).await;
        }
        done.push(r.id);
    }
    Ok(done)
}

/// Why a request that waited for an administrator is cancelled by itself (WNT-4), as its reason says.
pub const ONLY_COPY_GONE: &str = "Its only copy here is gone";

/// The requests that wait for an administrator whose record's only copy went for good (`went_for_good`), cancelled by no one, each
/// saying why (WNT-4): nothing is left to answer. Their ids.
async fn cancel_gone(stores: &OwnStores, now: i64) -> Result<Vec<i64>> {
    let waiting: Vec<Request> = stores.userdata.blocking(move |ud| ud.requests(None, Some(APPROVED), OPEN)).await?.into_iter().filter(waits_for_admin).collect();
    if waiting.is_empty() {
        return Ok(Vec::new());
    }
    let of = named(&stores.library, &stores.catalogue, &waiting).await;
    let unheld: Vec<(i64, i64)> = waiting.iter().zip(of).filter_map(|(r, o)| o.filter(|o| o.holding == Holding::None).map(|o| (r.id, o.record))).collect();
    let (cat, records) = (stores.catalogue.clone(), unheld.iter().map(|(_, record)| *record).collect::<Vec<_>>());
    let went = cratarr_core::run::spawn_blocking(move || cat.went_of(&records)).await??;
    let mut cancelled = Vec::new();
    for (id, record) in unheld {
        if !went.get(&record).is_some_and(|files| went_for_good(files, now)) {
            continue;
        }
        if stores.userdata.blocking(move |ud| ud.file().write_blocking(|ud_tx| ud.set_request_status(ud_tx, id, APPROVED, CANCELLED, Some(ONLY_COPY_GONE), None))).await? {
            tracing::info!(target: "requests", request = id, record, "cancelled: it waited for an administrator, and its record's only copy is gone");
            cancelled.push(id);
        }
    }
    Ok(cancelled)
}

/// Whether a record holding no copy lost its last one for good, its files as `Catalogue::went_of` reads them: each in a trash, or gone
/// the day a file may come back in (a folder renamed outside Cratarr is read again under its new name). Never one with a file there
/// still, in a library out of use. Pure.
pub fn went_for_good(files: &[cratarr_discography::discography_catalogue::records::Went], now: i64) -> bool {
    let gone = |f: &cratarr_discography::discography_catalogue::records::Went| f.trashed.is_some() || f.gone.is_some_and(|at| now - at >= cratarr_store::catalogue::parts::identify::GONE_KEEP_SECS);
    !files.is_empty() && files.iter().all(gone)
}

/// What a request whose asker's copy met a passing failure says while it waits to be tried again (PL2).
pub const COPY_WAITS: &str = "Waits for its copy: the library is being read";

/// The asker's copies that met a passing failure (PL2), by the user data and the request: the served library's build then. In memory: a
/// restart tries each again.
fn passing() -> std::sync::MutexGuard<'static, HashMap<(u64, i64), i64>> {
    static PASSING: std::sync::OnceLock<std::sync::Mutex<HashMap<(u64, i64), i64>>> = std::sync::OnceLock::new();
    PASSING.get_or_init(Default::default).lock().unwrap_or_else(|p| p.into_inner())
}

/// A request's place among `passing`: its user data's number (`UserData::id`, never its address) and its own.
fn passing_key(userdata: &Arc<cratarr_store::userdata::UserData>, request: i64) -> (u64, i64) {
    (userdata.id(), request)
}

/// The served library's build at which `request`'s copy first met a passing failure (PL2), `built` where this is the first time.
fn passing_since(userdata: &Arc<cratarr_store::userdata::UserData>, request: i64, built: i64) -> i64 {
    *passing().entry(passing_key(userdata, request)).or_insert(built)
}

/// What a Keep's journal entry keeps the requests it delivered under (OQ-D1), for its Undo (`undeliver`).
pub const DELIVERED_BY_KEEP: &str = "requests-delivered";

/// The approved requests done for their askers now delivered ((c), AL02.8): their album whole in a main library or the asker's own
/// music (`Holding::Done`, I05). Each as it was (`deliver_in`). Who approved it stays; when is the delivery's.
pub(crate) async fn deliver(library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>) -> Vec<Closed> {
    let (cat, ud, kinds) = (catalogue.clone(), userdata.clone(), library.kinds());
    cratarr_core::run::spawn_blocking(move || deliver_in(&ud, &cat, &kinds, None)).await.unwrap_or_else(|e| {
        tracing::warn!(target: "requests", "the requests done were not delivered: {e}");
        Vec::new()
    })
}

/// [`deliver`] in the user data `ud` and the catalogue `cat`, each catalogue folder's library as `kinds` has it; with `record`, only
/// the requests whose record it is or holds (a Keep's: OQ-D1). Never one that waits for room or for space (RF17, the review of run
/// 13, RM1): a Want the house meets waits for its asker's copy, though Music's copy makes the album done for everyone; it is
/// delivered once its copy is made. Each as it was, for an Undo (`undeliver`). Blocking.
pub fn deliver_in(ud: &cratarr_store::userdata::UserData, cat: &cratarr_store::catalogue::Catalogue, kinds: &[(i64, cratarr_domain::settings::LibraryKind)], record: Option<i64>) -> Vec<Closed> {
    let approved = ud.requests(None, Some(APPROVED), usize::MAX).unwrap_or_default();
    let of = match records_held(cat, &approved, kinds) {
        Ok(of) => of,
        Err(e) => {
            tracing::warn!(target: "requests", "the requests done were not read: {e:#}");
            return Vec::new();
        }
    };
    let mut delivered = Vec::new();
    for (r, o) in approved.iter().zip(of) {
        let Some(o) = o.filter(|o| o.holding == Holding::Done) else { continue };
        if waits_for_room(r) || waits_for_space(r) {
            continue;
        }
        if record.is_some_and(|n| o.record != n && o.holder != Some(n)) {
            continue;
        }
        match ud.file().write_blocking(|ud_tx| ud.set_request_status(ud_tx, r.id, APPROVED, DELIVERED, None, r.decided_by.as_deref().map(AccountId::from_raw).as_ref() /* I2: requests next */)) {
            Ok(true) => delivered.push(Closed { id: r.id, status: r.status.clone(), reason: r.reason.clone(), decided_by: r.decided_by.clone(), decided_at: r.decided_at }),
            Ok(false) => {}
            Err(e) => tracing::warn!("request {}: not delivered: {e:#}", r.id),
        }
    }
    delivered
}

/// The requests a Keep delivered, opened again by its Undo (OQ-D1), each as it was, where it still reads delivered: a request of the
/// record its account made since stands (one open request a record, W6). The ids opened. Blocking.
pub fn undeliver(ud: &cratarr_store::userdata::UserData, delivered: &[Closed]) -> Vec<i64> {
    delivered
        .iter()
        .filter(|c| match ud.file().write_blocking(|ud_tx| ud.restore_request_status(ud_tx, c.id, DELIVERED, &c.status, c.reason.as_deref(), c.decided_by.as_deref().map(AccountId::from_raw).as_ref() /* I2: requests next */, c.decided_at)) {
            Ok(opened) => opened,
            Err(e) => {
                tracing::warn!("request {}: not opened again: {e:#}", c.id);
                false
            }
        })
        .map(|c| c.id)
        .collect()
}

/// The approved requests not had that no fetcher has spoken of (none, or "Not handed over"), handed to Lidarr once at the first
/// 0.17 start, one at a time (X1; the owner's GROUCH request is then asked for by its record's group). Their ids.
async fn hand_over_at_start(lidarr: &dyn Fetcher, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>) -> Vec<i64> {
    let approved = userdata.blocking(move |ud| ud.requests(None, Some(APPROVED), OPEN)).await.unwrap_or_default();
    let of = named(library, catalogue, &approved).await;
    let mut handed = Vec::new();
    for (r, o) in approved.iter().zip(&of) {
        if o.as_ref().is_some_and(RecordOf::had) || !no_fetcher_spoke(r) {
            continue;
        }
        hand_to(Some(lidarr), false, library, catalogue, userdata, r).await;
        handed.push(r.id);
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    handed
}

/// The first arrival stops the other (X1, the owner's 6 November order): each approved request whose album arrived or is in the
/// library, handed to Lidarr, has Lidarr told to stop by the group it was asked with; said on the request, once
/// (`STOPPED_ON_ARRIVAL`). Every open request of a record reads it alike, so none still wants one that is had (Y12: no check for
/// one). Soulseek drops its own item (`soulseek::take_requests`). The requests told.
pub async fn stop_arrived(lidarr: Option<&dyn Fetcher>, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>) -> Vec<i64> {
    let Some(f) = lidarr else { return Vec::new() };
    let open: Vec<Request> = userdata.blocking(move |ud| ud.requests(None, None, OPEN)).await.unwrap_or_default().into_iter().filter(|r| r.status == PENDING || r.status == APPROVED).collect();
    let of = named(library, catalogue, &open).await;
    let mut told = Vec::new();
    for (r, o) in open.iter().zip(&of) {
        let Some(o) = o.as_ref().filter(|o| o.had()) else { continue };
        let Some(said) = r.fetched.as_deref().filter(|f| super::handover::lidarr_at_it(Some(f))) else { continue };
        if r.status != APPROVED {
            continue;
        }
        let Some(group) = r.release_group.clone().or_else(|| o.groups.first().cloned()) else { continue };
        match f.cancel(&group).await {
            Ok(()) => {
                let _ = userdata.blocking({ let id = r.id; let text = format!("{said}; {STOPPED_ON_ARRIVAL}"); move |ud| ud.file().write_blocking(|ud_tx| ud.set_request_fetched(ud_tx, id, &text)) }).await;
                told.push(r.id);
            }
            Err(e) => tracing::warn!("request {}: Lidarr not told to stop: {e:#}", r.id),
        }
    }
    told
}

/// A request taken back: the account's own, pending or approved (since 0.17 a Want goes ahead with no one's yes, AL02, so it is its
/// asker's to take back, waiting for room or handed); anyone's by those who answer requests. The fetcher told to stop looking for it
/// (what is there already stays).
pub async fn cancel(lidarr: Option<&dyn Fetcher>, stores: &OwnStores, account: &AccountId, id: i64, acting: &cratarr_domain::serve::who::Acting) -> Result<()> {
    let r = stores.userdata.blocking({ let id = id.to_owned(); move |ud| ud.request(id) }).await?.context("That request is gone")?;
    let manage = rights(&stores.accounts, acting).manage_requests;
    match r.status.as_str() {
        PENDING | APPROVED if r.user == AccountId::from_raw(account.as_str()) /* I2: requests next */ || manage => {}
        PENDING | APPROVED => bail!("That request is another account's"),
        s => bail!("That request is {s} already"),
    }
    // Written first (X2): the fetchers are told after, as far as they can be, and again at the requests' round where they could
    // not be (`retry_stops`). Soulseek, woken, gives its item to another request of the record, or drops it unless it is under way.
    if !stores.userdata.blocking({ let id = id.to_owned(); let status = r.status.to_owned(); let account = Some(account.to_owned()); move |ud| ud.file().write_blocking(|ud_tx| ud.set_request_status(ud_tx, id, &status, CANCELLED, None, account.as_ref())) }).await? {
        bail!("That request was answered meanwhile");
    }
    if r.status == APPROVED {
        tell_stopped(lidarr, &stores.library, &stores.catalogue, &stores.userdata, &r).await;
        super::soulseek::wake();
    }
    Ok(())
}

/// "Ask Lidarr again" (0.19.9, the owner by question; SCENARIOS DW13'' (b)): an open, approved request Lidarr didn't take (didn't
/// know it, was away, refused it) handed to Lidarr alone again, Soulseek's part kept as it is; quiet, no mark. The account's own, or
/// anyone's by those who answer requests (as taking one back). A POST, never a GET (N31). What it says now.
pub async fn ask_lidarr_by_hand(lidarr: Option<&dyn Fetcher>, stores: &OwnStores, account: &AccountId, id: i64, acting: &cratarr_domain::serve::who::Acting) -> Result<String> {
    let r = stores.userdata.blocking(move |ud| ud.request(id)).await?.context("That request is gone")?;
    if &r.user != account && !rights(&stores.accounts, acting).manage_requests {
        bail!("That request is another account's");
    }
    if r.status != APPROVED {
        bail!("That request is {} already", r.status);
    }
    let Some(f) = lidarr else { bail!("Lidarr is not connected") };
    // Lidarr alone asked again: Soulseek's part as it is (searching on, its item kept).
    let soulseek = match super::handover::line_of(r.fetched.as_deref()) {
        super::handover::Line::Handed(h) if matches!(h.lidarr, Lidarr::Unknown | Lidarr::Away | Lidarr::Refused) => h.soulseek,
        _ => bail!("Lidarr has that request already"),
    };
    Ok(hand_to(Some(f), soulseek, &stores.library, &stores.catalogue, &stores.userdata, &r).await)
}

/// Accept as delivered (K7, P37, P40, P44; the owner's ruling by question): a Want whose copy, placed for its record, arrived short
/// (`shorts_in`), delivered by hand: its asker's own, or anyone's by those who answer requests, as the domain's `may_accept` says.
/// Delivered as the round delivers (who approved it stays, when is now), so it pulls no copy, room or Soulseek search any more:
/// Soulseek woken drops its item, and Lidarr is told to stop where it took it (`tell_stopped`). Its undo token (`ACCEPT_UNDO`).
pub async fn accept_short(lidarr: Option<&dyn Fetcher>, stores: &OwnStores, account: &AccountId, id: i64, acting: &cratarr_domain::serve::who::Acting) -> Result<String> {
    use cratarr_domain::request::Accept;
    let r = stores.userdata.blocking(move |ud| ud.request(id)).await?.context("That request is gone")?;
    let short = r.status == APPROVED && shorts(&stores.library, &stores.catalogue, &stores.userdata).await?.iter().any(|s| s.request == id);
    match cratarr_domain::request::may_accept(&r.user == account, rights(&stores.accounts, acting).manage_requests, r.status == APPROVED, short) {
        Accept::Yes => {}
        Accept::NotYours => bail!("That request is another account's"),
        Accept::NotOpen => bail!("That request is {} already", r.status),
        Accept::NotShort => bail!("That request's copy didn't arrive short"),
    }
    let by = r.decided_by.clone();
    if !stores.userdata.blocking(move |ud| ud.file().write_blocking(|ud_tx| ud.set_request_status(ud_tx, id, APPROVED, DELIVERED, None, by.as_deref().map(AccountId::from_raw).as_ref() /* I2: requests next */))).await? {
        bail!("That request was answered meanwhile");
    }
    super::soulseek::wake();
    tell_stopped(lidarr, &stores.library, &stores.catalogue, &stores.userdata, &r).await;
    Ok(format!("{ACCEPT_UNDO}{id}:{}", r.decided_at.map(|at| at.to_string()).unwrap_or_default()))
}

/// Accept as delivered's undo tokens (K7, P39; the one undo, decision 0026): `qu:<id>:<when it was approved>` opens the request
/// again as it was, `qr:<id>` accepts it again. Kept in the token alone, as Discover's are: no row.
pub const ACCEPT_UNDO: &str = "qu:";
const ACCEPT_REDO: &str = "qr:";

/// An Accept undone or redone (P39): undone, the request approved again as it was, where it still reads delivered (an answer since
/// wins), with no notice and no search begun by it (the next round decides); redone, accepted again by its rule. Its asker's own,
/// or anyone's by those who answer requests. The token that reverses it.
pub async fn undo_accept<H: RequestsHost>(app: &Arc<H>, stores: &OwnStores, account: &AccountId, token: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<String> {
    if let Some(id) = token.strip_prefix(ACCEPT_REDO) {
        let id: i64 = id.parse().context("Not an Accept's undo")?;
        return accept_short(fetcher(&**app).as_deref(), stores, account, id, acting).await;
    }
    let (id, at) = token.strip_prefix(ACCEPT_UNDO).and_then(|rest| rest.split_once(':')).context("Not an Accept's undo")?;
    let id: i64 = id.parse().context("Not an Accept's undo")?;
    let at: Option<i64> = if at.is_empty() { None } else { Some(at.parse().context("Not an Accept's undo")?) };
    let r = stores.userdata.blocking(move |ud| ud.request(id)).await?.context("That request is gone")?;
    if &r.user != account && !rights(&stores.accounts, acting).manage_requests {
        bail!("That request is another account's");
    }
    let (reason, by) = (r.reason.clone(), r.decided_by.clone());
    let opened = stores.userdata
        .blocking(move |ud| ud.file().write_blocking(|ud_tx| ud.restore_request_status(ud_tx, id, DELIVERED, APPROVED, reason.as_deref(), by.as_deref().map(AccountId::from_raw).as_ref() /* I2: requests next */, at)))
        .await?;
    if !opened {
        bail!("That request was answered meanwhile");
    }
    Ok(format!("{ACCEPT_REDO}{id}"))
}

/// What a request taken back says once Lidarr was told to stop looking for its album (X2), and while it is still to be told.
pub const LIDARR_TOLD: &str = "Lidarr told to stop";
pub const LIDARR_TO_TELL: &str = "Lidarr to be told to stop";
/// What one says where another open request still wants its record, so Lidarr goes on (X2).
pub const LIDARR_KEPT: &str = "Lidarr goes on for another request";

/// Lidarr told to stop looking for a request's album, taken back (X2): by the group it was asked with (kept on the request, X1),
/// else its record's; only where no other open request names the record. Best effort: one not told says so, and the requests' round
/// tells it again (`retry_stops`). A request Lidarr never took is left as it is.
pub async fn tell_stopped(lidarr: Option<&dyn Fetcher>, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, r: &Request) {
    if !super::handover::lidarr_took(r.fetched.as_deref()) {
        return;
    }
    let of = named(library, catalogue, std::slice::from_ref(r)).await.pop().flatten();
    let open: Vec<Request> = userdata.blocking(move |ud| ud.requests(None, None, OPEN)).await.unwrap_or_default().into_iter().filter(|o| o.id != r.id && (o.status == PENDING || o.status == APPROVED)).collect();
    let others = named(library, catalogue, &open).await;
    let record = of.as_ref().map(|o| o.record).or(r.record);
    let stop = if others.iter().flatten().any(|o| Some(o.record) == record) {
        Lidarr::KeptForAnother
    } else {
        let Some(stop) = stop_by_group(lidarr, r.release_group.clone().or_else(|| of.as_ref()?.groups.first().cloned()), r.id).await else { return };
        stop
    };
    // X2, DW1': the stop in place of any before it, so the line reads again.
    let Some(text) = super::handover::stop_line(r.fetched.as_deref(), stop) else { return };
    let _ = userdata.blocking({ let id = r.id; move |ud| ud.file().write_blocking(|ud_tx| ud.set_request_fetched(ud_tx, id, &text)) }).await;
}

/// Lidarr told to stop looking by `group` (X2): stopped, or still owed where it is away or not connected; none without a group to tell
/// it by.
async fn stop_by_group(lidarr: Option<&dyn Fetcher>, group: Option<String>, id: i64) -> Option<Lidarr> {
    match (lidarr, group) {
        (Some(f), Some(group)) => match f.cancel(&group).await {
            Ok(()) => Some(Lidarr::StoppedTakenBack),
            Err(e) => {
                tracing::warn!("request {id}: Lidarr not told to stop yet: {e:#}");
                Some(Lidarr::StopOwed)
            }
        },
        (None, Some(_)) => Some(Lidarr::StopOwed),
        (_, None) => None,
    }
}

/// The requests taken back whose Lidarr is still to be told to stop, told again (X2, at the requests' round). Their ids.
pub async fn retry_stops(lidarr: Option<&dyn Fetcher>, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>) -> Vec<i64> {
    let waiting: Vec<Request> = userdata.blocking(move |ud| ud.requests(None, Some(CANCELLED), OPEN)).await.unwrap_or_default().into_iter().filter(|r| super::handover::stop_owed(r.fetched.as_deref())).collect();
    for r in &waiting {
        tell_stopped(lidarr, library, catalogue, userdata, r).await;
    }
    waiting.iter().map(|r| r.id).collect()
}

/// The Requests page's lists, each request with its album's state.
pub async fn list(app: &dyn RequestsHost, stores: &OwnStores, account: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<Listing> {
    let sk = app.soulseek();
    let may = rights(&stores.accounts, acting);
    let mine = stores.userdata.blocking({ let account = Some(AccountId::from_raw(account.to_owned()) /* I2: requests next */); move |ud| ud.requests(account.as_ref(), None, LIST) }).await?;
    let waits = waiting_listed(stores).await?;
    let waiting = may.manage_requests.then(|| waits.iter().take(LIST).cloned().collect::<Vec<_>>());
    let f = fetcher(app);
    let mine = views(sk, stores, f.as_deref(), mine).await;
    let waiting = match waiting {
        Some(w) => Some(views(sk, stores, f.as_deref(), w).await),
        None => None,
    };
    let fetchers = connected(sk, f.is_some()).await;
    let administering = cratarr_accounts::serve::access::administering(Some(&*stores.accounts), acting);
    let totals = stores.userdata.blocking({ let account = AccountId::from_raw(account.to_owned()); let manages = may.manage_requests; move |ud| totals(ud, &account, manages, &waits) }).await?;
    Ok(Listing { mine: shown_to(mine, administering), waiting: waiting.map(|w| shown_to(w, administering)), may, fetchers, totals })
}

/// The account's requests by their suggestion's key, for Discover's cards: the newest of each album, with its state.
pub async fn of_suggestions(app: &dyn RequestsHost, stores: &OwnStores, account: &AccountId, keys: &[AlbumKey], acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<(AlbumKey, View)>> {
    let sk = app.soulseek();
    let mut newest: Vec<Request> = Vec::new();
    for r in stores.userdata.blocking({ let account = Some(account.to_owned()); move |ud| ud.requests(account.as_ref(), None, LIST) }).await? {
        if keys.contains(&r.album_key) && !newest.iter().any(|n| n.album_key == r.album_key) {
            newest.push(r);
        }
    }
    // None of these asked for: the library is not read (0.11.1: /api/discover's memory, 2026-10-30).
    if newest.is_empty() {
        return Ok(Vec::new());
    }
    let f = fetcher(app);
    Ok(shown_to(views(sk, stores, f.as_deref(), newest).await, cratarr_accounts::serve::access::administering(Some(&*stores.accounts), acting)).into_iter().map(|v| (v.request.album_key.clone(), v)).collect())
}

/// The account's newest request of a record (C54: the page of a record not had), whatever its status, as the Requests page shows
/// it. None: it asked for none.
pub async fn request_of_record<H: RequestsHost>(app: &Arc<H>, stores: &OwnStores, account: &str, record: i64, acting: &cratarr_domain::serve::who::Acting) -> Result<Option<View>> {
    let sk = app.soulseek();
    let f = fetcher(&**app);
    let newest = newest_of_record(sk, stores, f.as_deref(), account, record).await?;
    Ok(shown_to(newest.into_iter().collect(), cratarr_accounts::serve::access::administering(Some(&*stores.accounts), acting)).pop())
}

/// The account's newest request of an album a view names by its record, else by its release group (G3: a Bandcamp album Discover
/// found by its group, which no record holds by its page): the record that group names. As the Requests page shows it; none where
/// it asked for neither.
pub async fn request_of<H: RequestsHost>(app: &Arc<H>, stores: &OwnStores, account: &str, record: Option<i64>, group: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<Option<View>> {
    let sk = app.soulseek();
    let f = fetcher(&**app);
    let newest = newest_of(sk, stores, f.as_deref(), account, record, group).await?;
    Ok(shown_to(newest.into_iter().collect(), cratarr_accounts::serve::access::administering(Some(&*stores.accounts), acting)).pop())
}

/// A request just asked for as every view shows it (G11): with where it stands (`state`), as the Requests page reads it, so Want's
/// answer needs no second read.
pub async fn as_viewed<H: RequestsHost>(app: &Arc<H>, stores: &OwnStores, account: &AccountId, r: Request, acting: &cratarr_domain::serve::who::Acting) -> View {
    let sk = app.soulseek();
    let f = fetcher(&**app);
    let v = viewed(sk, stores, f.as_deref(), account, &r).await;
    shown_to(vec![v], cratarr_accounts::serve::access::administering(Some(&*stores.accounts), acting)).remove(0)
}

/// `as_viewed`'s view, Lidarr asked as `f`: the account's newest request of its record, where that is it; else the request by the
/// one state rule with nothing held (no record, or its read failing), never a request with no state (G11).
pub async fn viewed(sk: &super::soulseek::Soulseek, stores: &OwnStores, f: Option<&dyn Fetcher>, account: &AccountId, r: &Request) -> View {
    let read = match r.record {
        Some(record) => newest_of_record(sk, stores, f, account.as_str(), record).await.ok().flatten().filter(|v| v.request.id == r.id),
        None => None,
    };
    match read {
        Some(v) => v,
        None => views_read(sk, vec![(r.clone(), Holding::None)], None, on_now(sk, f).await).remove(0),
    }
}

/// `request_of`, Lidarr asked as `f`.
pub async fn newest_of(sk: &super::soulseek::Soulseek, stores: &OwnStores, f: Option<&dyn Fetcher>, account: &str, record: Option<i64>, group: Option<&str>) -> Result<Option<View>> {
    let record = match (record, group) {
        (Some(record), _) => Some(record),
        (None, Some(group)) => stores.catalogue.blocking({ let group = Some(group.to_owned()); move |cat| cat.record_named_by(group.as_deref(), None) }).await?,
        (None, None) => None,
    };
    match record {
        Some(record) => newest_of_record(sk, stores, f, account, record).await,
        None => Ok(None),
    }
}

/// `request_of_record`, Lidarr asked as `f`: the account's requests by the record each asked for, as merged now (`named`).
pub async fn newest_of_record(sk: &super::soulseek::Soulseek, stores: &OwnStores, f: Option<&dyn Fetcher>, account: &str, record: i64) -> Result<Option<View>> {
    let asked: Vec<Request> = stores.userdata.blocking({ let account = Some(AccountId::from_raw(account.to_owned()) /* I2: requests next */); move |ud| ud.requests(account.as_ref(), None, LIST) }).await?.into_iter().filter(|r| r.record.is_some()).collect();
    // None of a record: the catalogue is not read.
    if asked.is_empty() {
        return Ok(None);
    }
    let of = named(&stores.library, &stores.catalogue, &asked).await;
    let Some((r, o)) = asked.into_iter().zip(of).find(|(_, o)| o.as_ref().is_some_and(|o| o.record == record)) else { return Ok(None) };
    Ok(with_rooms(stores, views_of(sk, f, vec![r], &[o]).await).await.pop())
}

/// Each view of a Want waiting for room given its asker's room's numbers (AL02.2), read once for them all.
async fn with_rooms(stores: &OwnStores, mut views: Vec<View>) -> Vec<View> {
    let askers: Vec<String> = views.iter().filter(|v| matches!(v.state, RequestState::WaitingForRoom { .. })).map(|v| v.request.user.to_string() /* I2: requests next */).collect();
    if askers.is_empty() {
        return views;
    }
    let rooms = rooms_now(stores, &askers).await;
    for v in &mut views {
        if let (RequestState::WaitingForRoom { used, room }, Some(r)) = (&mut v.state, rooms.get(v.request.user.as_str())) {
            (*used, *room) = (r.used, r.size);
        }
    }
    views
}

/// A request's story (RQ01, the owner's "a request's sheet tells its whole story"): its row as the Requests page gives it (W5's state,
/// the words `shown_to` lets its viewer read), the record's page it opens (merges followed), when it was asked, when and where its
/// asker's copy came, and where each fetcher is with it. Its asker's and the administrators' alone (`story`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "RequestStory"))]
#[cfg_attr(test, ts(export))]
pub struct Story {
    #[serde(flatten)]
    pub view: View,
    /// The record's page, `al-<n>`, a merge followed; none where it names no record, or one gone.
    pub opens: Option<String>,
    /// When it was asked, epoch seconds.
    pub asked_at: i64,
    /// When its asker's copy came whole where it is (its last file's coming), epoch seconds; for one delivered with no copy left, when
    /// it was delivered.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub delivered_at: Option<i64>,
    /// The library holding its asker's whole copy: Music, an Incoming library, their own music. None where there is none.
    #[serde(rename = "where", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub held_in: Option<Where>,
    /// Where Lidarr is with it, or what it waits for before Lidarr has it: none where Lidarr is not connected or is switched off, the
    /// request is closed, or Lidarr was never its fetcher (Soulseek's alone, had, not answered yet).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub lidarr: Option<LidarrPart>,
    /// Soulseek's item of its record, whole (RQ01.4): none where the record has none, or the request is closed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub soulseek: Option<super::soulseek::Part>,
}

/// The library holding a request's asker's copy (RQ01.6): its catalogue folder, and its name as the viewer reads it ("Your music"
/// for their own).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "StoryWhere"))]
pub struct Where {
    pub library: i64,
    pub name: String,
}

/// Lidarr's part of a story (RQ01.3): where Lidarr is with it, how far (0 to 1) while grabbed, and Lidarr's own words (its queue's
/// warning or error, else what the hand-over said of Lidarr), which name its address and paths: administrators' alone (W6, OQ-RQ1).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "StoryLidarr"))]
pub struct LidarrPart {
    pub step: Step,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub done: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub said: Option<String>,
    /// The day its album comes out, as its release date reads ("2026-12-04", "2026-12", "2026"), while it waits for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub day: Option<String>,
}

/// Where Lidarr is with a request (RQ01.3): looking for it, grabbed and downloading it, importing it (its queue's state says so),
/// imported, stuck (its grab failed or stalls), or not handed over (or no longer known or wanted by it). Not handed to it yet, what it
/// waits for, and told to stop on its album's arrival (PB4, the review of preview 1's fixes: what is true).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "LidarrStep"))]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Looking,
    Grabbed,
    Importing,
    Imported,
    Stuck,
    NotHanded,
    /// Its asker over their room (AL02.2): handed to no fetcher yet.
    WaitsForRoom,
    /// The server short of space (AL03): handed to no fetcher yet, or told to stop till there is.
    WaitsForSpace,
    /// Its album not out yet (X1): Lidarr asked once it is; the day in the part's `day`.
    WaitsForRelease,
    /// Told to stop: its album arrived (X1: the first arrival stops the other).
    Stopped,
    /// Asked how far it is, it didn't answer.
    NotAnswering,
}

/// A request's story for `account` (RQ01): its asker's and the administrators' (OQ-RQ2 (a): "Manage requests" reads one's own alone);
/// none for anyone else, as for a request that does not exist. Lidarr as it is connected; libraries named as the Library names them.
pub async fn story<H: RequestsHost>(app: &Arc<H>, stores: &OwnStores, account: &AccountId, id: i64, acting: &cratarr_domain::serve::who::Acting) -> Result<Option<Story>> {
    let sk = app.soulseek();
    let f = fetcher(&**app);
    let named = |folder: FolderKey| app.library_name(cratarr_core::source::cratarr::KIND.id, folder);
    story_with(sk, stores, f.as_deref(), account, id, &named, acting).await
}

/// [`story`], Lidarr asked as `f`, a catalogue folder's library named by `named`.
pub async fn story_with(sk: &super::soulseek::Soulseek, stores: &OwnStores, f: Option<&dyn Fetcher>, account: &AccountId, id: i64, named: &(dyn Fn(FolderKey) -> String + Sync), acting: &cratarr_domain::serve::who::Acting) -> Result<Option<Story>> {
    let administering = cratarr_accounts::serve::access::administering(Some(&*stores.accounts), acting);
    let Some(r) = stores.userdata.blocking({ let id = id.to_owned(); move |ud| ud.request(id) }).await? else { return Ok(None) };
    // Anyone but its asker and the administrators is answered as for a request that does not exist (RQ01.1).
    if !administering && r.user != AccountId::from_raw(account.as_str()) /* I2: requests next */ {
        return Ok(None);
    }
    let (cat, kinds, asked) = (stores.catalogue.clone(), stores.library.kinds(), r.clone());
    let (of, copy) = cratarr_core::run::spawn_blocking(move || held_for(&cat, &asked, &kinds)).await??;
    let held = of.as_ref().map_or(Holding::None, |o| o.holding);
    let shown = shown(r, of.as_ref());
    let open = shown.status == PENDING || shown.status == APPROVED;
    // Lidarr asked once, for its part and for the state (W5: what the Requests page asks it, read as the page reads it).
    let (for_state, for_part) = (asks_lidarr(&shown, held), open && handed_to_lidarr(&shown));
    let progress = match (f, shown.release_group.clone()) {
        (Some(f), Some(group)) if for_state || for_part => progress_of(f, std::slice::from_ref(&group)).await.remove(&group).map(|p| (group, p)),
        _ => None,
    };
    let lidarr = f.filter(|_| open).and_then(|_| lidarr_part(&shown, progress.as_ref().filter(|_| for_part).map(|(_, p)| p)));
    // Its record's item (RQ01.4, RQ01.5: a second asker of the record reads the first's), for an open request alone (RQ01.7).
    let soulseek = if open { super::soulseek::part_of(sk, shown.id, shown.record, cratarr_core::app::moment::now_secs()) } else { None };
    let read: HashMap<String, Progress> = progress.filter(|_| for_state).into_iter().collect();
    let Some(mut view) = with_rooms(stores, views_read(sk, vec![(shown, held)], Some(&read), on_now(sk, f).await)).await.pop() else { return Ok(None) };
    accept_open(&stores.library, &stores.catalogue, &stores.userdata, std::slice::from_mut(&mut view)).await;
    let held_in = copy.map(|c| Where { library: c.folder.number(), name: if c.own && view.request.user == AccountId::from_raw(account.as_str()) /* I2: requests next */ { cratarr_store::settings::YOUR_MUSIC.to_string() } else { named(c.folder) } });
    let delivered = (view.request.status == DELIVERED).then_some(view.request.decided_at).flatten();
    let story = Story {
        opens: of.as_ref().map(|o| cratarr_domain::ids::served::record(o.record)),
        asked_at: view.request.at,
        delivered_at: copy.and_then(|c| c.came).or(delivered),
        held_in,
        lidarr,
        soulseek,
        view,
    };
    Ok(Some(story_shown_to(story, administering)))
}

/// A story as its viewer may read it (W6, OQ-RQ1 (a)): an administrator all of it; anyone else Cratarr's own words, never Lidarr's,
/// and every why of Soulseek's (held, stuck, set aside) up to where an error's own text begins (`own_words`).
fn story_shown_to(mut s: Story, administering: bool) -> Story {
    if !administering {
        s.view = shown_to(vec![s.view], false).remove(0);
        if let Some(l) = s.lidarr.as_mut() {
            l.said = None;
        }
        if let Some(p) = s.soulseek.as_mut() {
            if let Some(h) = p.held.as_mut() {
                h.why = own_words(&h.why);
            }
            p.stuck = p.stuck.as_deref().map(own_words);
            for f in p.set_aside.iter_mut().flat_map(|a| a.files.iter_mut()) {
                f.why = own_words(&f.why);
            }
        }
    }
    s
}

/// A request's asker's whole copy, as a story tells it (RQ01.6): the catalogue folder holding it, whether that is the asker's own
/// music, and when it came whole there (its last file's coming; none where not known).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AskersCopy {
    folder: FolderKey,
    own: bool,
    came: Option<i64>,
}

/// What a story reads of a request's record (RQ01.6): the record as the views read it (`records_held`), and its asker's whole copy
/// (`copy_folder`), with when it came there (`Catalogue::went_of`: its present files there). Blocking.
fn held_for(cat: &cratarr_store::catalogue::Catalogue, r: &Request, kinds: &[(i64, cratarr_domain::settings::LibraryKind)]) -> Result<(Option<RecordOf>, Option<AskersCopy>)> {
    let of = records_held(cat, std::slice::from_ref(r), kinds)?.pop().flatten();
    let Some((record, holder, holding)) = of.as_ref().and_then(|o| Some((o.record, o.holder?, o.holding))) else { return Ok((of, None)) };
    let places = cratarr_catalogue::serve::library::Places::of(kinds, &cat.folders());
    let Some(copies) = cat.copies_held(&[(record, holder)], &cratarr_catalogue::serve::library::library_of(kinds, &places))?.remove(&record) else { return Ok((of, None)) };
    let own: Vec<i64> = places.own.iter().filter(|(_, account)| *account == r.user.as_str()).map(|(folder, _)| *folder).collect();
    let Some(folder) = copy_folder(&copies, holding, |folder| cratarr_domain::serve::library::kind_in(kinds, FolderKey::of_row(folder)).0, &own) else { return Ok((of, None)) };
    let went = cat.went_of(&[holder])?.remove(&holder).unwrap_or_default();
    let came = went.iter().filter(|w| w.folder == FolderKey::of_row(folder) && w.gone.is_none() && w.trashed.is_none()).filter_map(|w| w.came).max();
    Ok((of, Some(AskersCopy { folder: FolderKey::of_row(folder), own: own.contains(&folder), came })))
}

/// The catalogue folder holding a request's asker's copy whole (RQ01.6), as its holding reads it (W4, I05, HD15): their own music
/// first, else a main library, where it is done for them; an Incoming library where it arrived; none else (partly there, not had, or
/// held only in another's own music). Whole as the holding has it (`holding::whole`). Pure.
fn copy_folder(copies: &cratarr_discography::discography_catalogue::holding::Copies, holding: Holding, kind: impl Fn(i64) -> cratarr_domain::settings::LibraryKind, own: &[i64]) -> Option<i64> {
    use cratarr_domain::settings::LibraryKind;
    let whole = |c: &&cratarr_rules::holding::CopyFacts| cratarr_rules::holding::whole_of(c, copies.kept());
    let first = |pick: &dyn Fn(i64) -> bool| copies.copies.iter().filter(whole).find(|c| pick(c.folder)).map(|c| c.folder);
    match holding {
        Holding::Done => first(&|folder| own.contains(&folder)).or_else(|| first(&|folder| kind(folder) == LibraryKind::Main)),
        Holding::Arrived => first(&|folder| kind(folder) == LibraryKind::Incoming),
        _ => None,
    }
}

/// Whether a request was handed to Lidarr (X1): its line names Lidarr, and not as one Lidarr did not take ("Not handed over").
fn handed_to_lidarr(r: &Request) -> bool {
    super::handover::lidarr_took(r.fetched.as_deref())
}

/// Lidarr's part of a request (RQ01.3; PB4, the review of preview 1's fixes: what is true), from its line and what Lidarr says of
/// its group (`progress`; none: not asked, or no answer). One that waits for its asker's room, for space or for its album's release
/// says that wait: no fetcher was to have it yet. One Lidarr should have had and did not (its line "Not handed over") is not handed
/// over. One handed: where Lidarr is with it; told to stop, its album come, unless Lidarr imported it; not handed over where Lidarr
/// knows or wants it no longer though never told to stop; none where Lidarr said nothing of it. None where Lidarr was never its
/// fetcher: Soulseek's alone, had, not answered yet. Its words: the queue's, else what the request's line says of Lidarr. Pure.
fn lidarr_part(r: &Request, progress: Option<&Progress>) -> Option<LidarrPart> {
    let waits = |step: Step, day: Option<String>| Some(LidarrPart { step, done: None, said: None, day });
    if waits_for_room(r) {
        return waits(Step::WaitsForRoom, None);
    }
    if waits_for_space(r) {
        return waits(Step::WaitsForSpace, None);
    }
    if let Some((cratarr_domain::request::Wait::Release, day)) = super::handover::wait_of(r.fetched.as_deref()) {
        return waits(Step::WaitsForRelease, day);
    }
    let line = super::handover::lidarr_words(r.fetched.as_deref());
    if super::handover::lidarr_missed(r.fetched.as_deref()) {
        return Some(LidarrPart { step: Step::NotHanded, done: None, said: line, day: None });
    }
    if !handed_to_lidarr(r) {
        return None;
    }
    let stopped = !super::handover::lidarr_at_it(r.fetched.as_deref());
    let (step, done, said) = match progress {
        Some(Progress::Fetched { .. }) => (Step::Imported, None, None),
        // Told to stop, its album come (X1: the first arrival stops the other): not at it, as told.
        _ if stopped => (Step::Stopped, None, None),
        None => return None,
        Some(Progress::Looking) => (Step::Looking, None, None),
        Some(Progress::Fetching { done }) => (Step::Grabbed, Some(*done), None),
        Some(Progress::Importing { .. }) => (Step::Importing, None, None),
        Some(Progress::Stuck { said }) => (Step::Stuck, None, said.clone()),
        // It knows the album no longer, or no longer wants it, and was never told to stop: it is not at it.
        Some(Progress::Unknown | Progress::NotWanted) => (Step::NotHanded, None, None),
        Some(Progress::Away) => (Step::NotAnswering, None, None),
    };
    Some(LidarrPart { step, done, said: said.or(line), day: None })
}

/// What Lidarr is looking for and fetching now (the page's "Lidarr is looking for these"); asked while the page is
/// open, not watched.
pub async fn watching<H: RequestsHost>(app: &Arc<H>) -> Result<Option<cratarr_fetchers::lidarr::Watching>> {
    match app.lidarr() {
        Some(l) => Ok(Some(l.watching(WATCHED).await?)),
        None => Ok(None),
    }
}

/// How long the marks are kept: lists ask for them as they open and as search is typed, the fetcher asked once.
pub const MARKS_KEEP: Duration = Duration::from_secs(30);
/// The most requests looked at for them.
pub const OPEN: usize = 1000;

/// A request's album state as its mark; none once it is in the library.
fn mark(state: &Album) -> Option<Mark> {
    match *state {
        Album::InLibrary => None,
        Album::Fetching { done } => Some(Mark { state: "downloading", done: Some(done.clamp(0.0, 1.0)) }),
        // Arrived, not in the library yet (Keep or Replace puts it there): still coming, all of it fetched.
        Album::InIncoming | Album::PartlyThere { .. } => Some(Mark { state: "downloading", done: Some(1.0) }),
        Album::Requested | Album::Looking | Album::Unknown => Some(Mark { state: "wanted", done: None }),
    }
}

/// Every open request's mark (pending or approved, any account's: an album someone asked for comes for the whole server), by
/// its record and by what names its record (C49b, `marks_of`); one coming wins over one only wanted. Kept `MARKS_KEEP`.
pub async fn marks(app: &dyn RequestsHost, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>) -> Result<Arc<Marks>> {
    static KEPT: OnceLock<Arc<KeptMarks>> = OnceLock::new();
    let kept = KEPT.get_or_init(Default::default);
    let sk = app.soulseek();
    let Some(((library2, catalogue2), userdata2)) = app.index().cloned().zip(app.cat().cloned()).zip(app.userdata().cloned()) else { return Ok(Arc::new(marks_now(sk, library, catalogue, userdata, None).await?)) };
    marks_in(kept, sk, &library2, &catalogue2, &userdata2, fetcher(app).map(Arc::from)).await
}

/// The marks kept (`marks`): the last built and when, and whether a build is on its way.
#[derive(Default)]
pub struct KeptMarks {
    pub kept: Mutex<Option<(Instant, Arc<Marks>)>>,
    pub building: std::sync::atomic::AtomicBool,
}

/// What a page's read of the marks does (0.18.4, the owner: "Lidarr wait off the page"; lookups are jobs): kept ones within
/// `MARKS_KEEP` as kept; older ones as kept, a build begun beside; none kept, read from the store at once (no fetcher asked) and a
/// build begun beside. A read never waits on the fetcher. Pure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MarksRead {
    Kept,
    KeptAndBuild,
    StoreAndBuild,
}

fn marks_read(age: Option<Duration>) -> MarksRead {
    match age {
        None => MarksRead::StoreAndBuild,
        Some(a) if a < MARKS_KEEP => MarksRead::Kept,
        Some(_) => MarksRead::KeptAndBuild,
    }
}

/// How long a build of the marks may wait on the fetcher: past it the kept ones stay, and the next read begins another.
const MARKS_BUILD_MOST: Duration = Duration::from_secs(60);

/// `marks` on its kept marks and its fetcher (`marks_read`).
pub async fn marks_in(kept: &Arc<KeptMarks>, sk: &Arc<super::soulseek::Soulseek>, library: &Arc<cratarr_index::serve::library::Library>, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, fetcher: Option<Arc<dyn Fetcher>>) -> Result<Arc<Marks>> {
    let now = kept.kept.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let read = marks_read(now.as_ref().map(|(at, _)| at.elapsed()));
    let m = match now {
        Some((_, m)) => m,
        None => {
            let m = Arc::new(marks_now(sk, library, catalogue, userdata, None).await?);
            let mut k = kept.kept.lock().unwrap_or_else(|p| p.into_inner());
            match &*k {
                // A build came meanwhile: its marks, Lidarr's word in them.
                Some((_, built)) => built.clone(),
                None => {
                    *k = Some((Instant::now(), m.clone()));
                    m
                }
            }
        }
    };
    if read != MarksRead::Kept {
        build_marks(kept, sk, library, catalogue, userdata, fetcher);
    }
    Ok(m)
}

/// The marks built beside the reads, the fetcher asked (`MARKS_BUILD_MOST` at most), and kept; one at a time.
fn build_marks(kept: &Arc<KeptMarks>, sk: &Arc<super::soulseek::Soulseek>, library: &Arc<cratarr_index::serve::library::Library>, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, fetcher: Option<Arc<dyn Fetcher>>) {
    use std::sync::atomic::Ordering::SeqCst;
    if kept.building.compare_exchange(false, true, SeqCst, SeqCst).is_err() {
        return;
    }
    let (kept, sk, library, catalogue, userdata) = (kept.clone(), sk.clone(), library.clone(), catalogue.clone(), userdata.clone());
    cratarr_core::run::spawn(async move {
        match tokio::time::timeout(MARKS_BUILD_MOST, marks_now(&sk, &library, &catalogue, &userdata, fetcher.as_deref())).await {
            Ok(Ok(m)) => *kept.kept.lock().unwrap_or_else(|p| p.into_inner()) = Some((Instant::now(), Arc::new(m))),
            Ok(Err(e)) => tracing::debug!("the requests' marks not built: {e:#}"),
            Err(_) => tracing::info!("the requests' marks not built: the fetcher did not answer within {} s", MARKS_BUILD_MOST.as_secs()),
        }
        kept.building.store(false, SeqCst);
    });
}

/// The records asked for: the open requests' (pending or approved, any account's), as each request names its own.
pub async fn records_asked(userdata: &Arc<cratarr_store::userdata::UserData>) -> Result<Vec<i64>> {
    Ok(open_now(userdata).await?.into_iter().filter_map(|r| r.record).collect())
}

/// Every open request: pending or approved, any account's.
async fn open_now(userdata: &Arc<cratarr_store::userdata::UserData>) -> Result<Vec<Request>> {
    Ok(userdata.blocking(move |ud| ud.requests(None, None, OPEN)).await?.into_iter().filter(|r| r.status == PENDING || r.status == APPROVED).collect())
}

/// The marks read now: the open requests, their records, and the fetcher's word of each where it is asked (`views_of`).
async fn marks_now(sk: &super::soulseek::Soulseek, library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, fetcher: Option<&dyn Fetcher>) -> Result<Marks> {
    let open = open_now(userdata).await?;
    let of = named(library, catalogue, &open).await;
    let views = views_of(sk, fetcher, open, &of).await;
    Ok(marks_of(&views, &of))
}

fn put<K: std::hash::Hash + Eq>(map: &mut HashMap<K, Mark>, key: K, m: Mark) {
    let e = map.entry(key).or_insert(m);
    if e.state == "wanted" && m.state == "downloading" {
        *e = m;
    }
}

/// `views`' marks, each request's record as `records_of` read it (`of`, in the views' order). Pure.
pub fn marks_of(views: &[View], of: &[Option<RecordOf>]) -> Marks {
    let mut marks = Marks::default();
    for (v, o) in views.iter().zip(of) {
        let Some(m) = mark(&v.album_state) else { continue };
        put(&mut marks.by_key, v.request.album_key.clone(), m);
        if let Some(o) = o {
            put(&mut marks.by_record, o.record, m);
            for g in &o.groups {
                put(&mut marks.by_key, AlbumKey::group(g), m);
            }
            put(&mut marks.by_key, AlbumKey::named(&o.artist, &o.title), m);
        }
    }
    marks
}

/// Who asked for what, kept while the server runs (decision 0115 point 7): when it was last read, and after how many of the library's
/// builds.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
pub struct ServedRequesters {
    library: Arc<cratarr_index::serve::library::Library>,
    catalogue: Arc<cratarr_store::catalogue::Catalogue>,
    userdata: Arc<cratarr_store::userdata::UserData>,
    kept: std::sync::Mutex<Option<(Instant, u64, Arc<HashMap<i64, Requester>>)>>,
}

impl ServedRequesters {
    /// Those of `userdata`'s requests, none read yet.
    pub fn new(library: Arc<cratarr_index::serve::library::Library>, catalogue: Arc<cratarr_store::catalogue::Catalogue>, userdata: Arc<cratarr_store::userdata::UserData>) -> Self {
        ServedRequesters { library, catalogue, userdata, kept: std::sync::Mutex::default() }
    }

    /// Who asked for each approved request, by its record (C49b, merges followed) and by the record that holds its files where that
    /// is another (R13: an album that came as a record of its own): an Incoming record goes into its requester's own music by
    /// default, and is theirs to add or delete (0101 point 2), where it came after they asked (R32, `Requester::of_copy`). The first
    /// asker of a record (X5): with two, the default is the first's own music; copies for the others come with C40 and C52. Kept
    /// `MARKS_KEEP`, as the marks are (R30, N15): the Albums page asks at every open, and a read works the had rule out for every
    /// approved request's record. Until the library builds again: an arrival comes by a build, and is its requester's at once (R13;
    /// 0.19.1: its asker was refused Add to for the keep's 30 s).
    pub fn read(&self) -> Arc<HashMap<i64, Requester>> {
        let builds = self.library.builds();
        let kept = self.kept.lock().unwrap_or_else(|p| p.into_inner()).clone();
        if let Some((at, read_at, who)) = kept
            && at.elapsed() < MARKS_KEEP
            && read_at == builds
        {
            return who;
        }
        let who = Arc::new(requesters_now(&self.library, &self.catalogue, &self.userdata));
        *self.kept.lock().unwrap_or_else(|p| p.into_inner()) = Some((Instant::now(), builds, who.clone()));
        who
    }
}

/// As base's port (OWN-1 base tier): the top hands it to Incoming.
impl cratarr_base::app::requests_base::Requesters for ServedRequesters {
    fn requesters(&self) -> Arc<HashMap<i64, Requester>> {
        self.read()
    }
}

/// [`ServedRequesters::read`], read now.
fn requesters_now(library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>) -> HashMap<i64, Requester> {
    requesters_in(catalogue, userdata, &library.kinds())
}

/// Who asked first for each approved request's record (`requesters`), read now from the user data `ud` and the catalogue `cat`,
/// each catalogue folder's library as `kinds` says: what room counts a copy in Incoming for (AL01) as well. Blocking.
pub fn requesters_in(cat: &cratarr_store::catalogue::Catalogue, ud: &cratarr_store::userdata::UserData, kinds: &[(i64, cratarr_domain::settings::LibraryKind)]) -> HashMap<i64, Requester> {
    let approved = ud.requests(None, Some(APPROVED), OPEN).unwrap_or_default();
    let of = records_held(cat, &approved, kinds).unwrap_or_else(|e| {
        tracing::debug!("the requests' records not read: {e:#}");
        vec![None; approved.len()]
    });
    // Newest first: the first to ask is written last, and stands (X5).
    approved.into_iter().zip(of).filter_map(|(r, o)| Some((o?, Requester { user: r.user.to_string(), at: r.at }))).flat_map(|(o, who)| o.holder.into_iter().chain([o.record]).map(move |id| (id, who.clone()))).collect()
}

/// What a request's record says now (C49b): the id it answers by (a merge followed), its release groups, its names, year and
/// cover, and the record that holds its files where it is had (R13: the one rule for "had", `Catalogue::holders`): itself, or an
/// album that came as a record of its own.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecordOf {
    pub record: i64,
    pub groups: Vec<String>,
    pub title: String,
    pub artist: String,
    /// Its credited artists, each by its name (`record_artists`): Soulseek's ladder tries each after the whole credit (F54.4 (5)).
    pub artists: Vec<String>,
    pub year: Option<i32>,
    pub cover: Option<String>,
    pub holder: Option<i64>,
    /// How it is held (W4): partly, arrived (in Incoming alone), or done.
    pub holding: Holding,
    /// When it is first out ("2026-12-04", or a year), as MusicBrainz says: one not out yet waits for it (X1).
    pub released: Option<String>,
    /// Holding no copy, whether its last one went from an Incoming library (U7, T8: `went_from_incoming`): deleted from Incoming, or
    /// removed there outside Cratarr, which lets Soulseek look for it again. One kept into a main library and deleted there months
    /// later is not, nor one that went otherwise.
    pub gone_from_incoming: bool,
    /// Whether a list counts for it (C51a): chosen or worked out. Soulseek's item waiting for its list to be chosen comes back then.
    pub counts: bool,
}

impl RecordOf {
    /// Whether its album is delivered (W4): a whole copy arrived in Incoming, or in a library, anyone's own music too (the house has
    /// it: no fetcher's to fetch). A copy short of its list is not: it is searched and fetched still.
    pub fn had(&self) -> bool {
        matches!(self.holding, Holding::Arrived | Holding::Done | Holding::Elsewhere)
    }
}

/// How a request's record is held (W4, the owner's answers (b) and (d): one "had" for requests and fetchers): no copy there (none,
/// or only in the trash); a copy short of its list ("partly there": searched and fetched still, its request open); a whole copy in
/// Incoming alone ("arrived": delivered, until it is added); a whole copy in a main library or someone's own music ("done"). For a
/// request (`records_held`), "done" is in its asker's view alone (I05, AL02.9): a whole copy in a main library or their own music;
/// one only in other accounts' own music is had by the house but not theirs ("elsewhere"): their copy is made (C52, T5), room
/// permitting, and it reads done once it is there.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Holding {
    #[default]
    None,
    Partly {
        has: u32,
        of: u32,
    },
    Arrived,
    Done,
    Elsewhere,
}

/// How a request's record is held, in its asker's view (HD15): the one had rule, `holding()` (rules), over the record's copies as
/// the one reader gives them (`Catalogue::copies_held`), every library counted (a request never follows a viewer's switch, HD7).
/// Had is done; retired or not had, none. Pure.
pub fn held(copies: &cratarr_discography::discography_catalogue::holding::Copies, asker: &str) -> Holding {
    use cratarr_rules::{holding::Holding as Held, holding::holding_of, holding::On};
    match holding_of(&copies.copies, copies.kept(), asker, &On::all()) {
        Held::Had => Holding::Done,
        Held::Elsewhere => Holding::Elsewhere,
        Held::Arrived => Holding::Arrived,
        Held::Partly { has, of } => Holding::Partly { has: u32::from(has), of: u32::from(of) },
        // Only guesses kept (VR12 rule 6): not known whole, never done or delivered; its words and fetchers are DC2's.
        Held::NotHad | Held::Retired { .. } | Held::Unknown => Holding::None,
    }
}

/// What each catalogue folder's library is, as `library` holds them; none where there is no library (a test), and
/// `kind_in`'s own rule holds: the first folder Music, the others Incoming.
pub fn library_kinds(library: Option<&Arc<cratarr_index::serve::library::Library>>) -> Vec<(i64, cratarr_domain::settings::LibraryKind)> {
    library.map(|library| library.kinds()).unwrap_or_default()
}

/// Each request's record as the catalogue holds it now, in the requests' order: none where it names no record yet (before
/// 0.17's step) or one that is gone. All read at once on one reader, never under the writer's lock (R16,
/// `Catalogue::requested`): the Albums page and the marks ask for every open request while builds run. Blocking.
pub fn records_of_in(library: &Arc<cratarr_index::serve::library::Library>, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, rs: &[Request]) -> Result<Vec<Option<RecordOf>>> {
    records_held(catalogue, rs, &library_kinds(Some(library)))
}

/// Tests: `records_of_in` over a catalogue of their own, no server's libraries (`kind_in`'s own rule: the first folder Music).
#[cfg(any(test, feature = "test-utils"))]
pub fn records_of(cat: &cratarr_store::catalogue::Catalogue, rs: &[Request]) -> Result<Vec<Option<RecordOf>>> {
    records_held(cat, rs, &library_kinds(None))
}

/// `records_of`, each catalogue folder's library as `kinds` has it (`Serve`'s library), for how each record is held (W4), done in
/// its asker's view alone (I05): a record held whole only in another's own music is `Elsewhere` for them. An own-music folder is
/// the account's its name is (as room reads it, `Places`).
pub fn records_held(cat: &cratarr_store::catalogue::Catalogue, rs: &[Request], kinds: &[(i64, cratarr_domain::settings::LibraryKind)]) -> Result<Vec<Option<RecordOf>>> {
    let places = cratarr_catalogue::serve::library::Places::of(kinds, &cat.folders());
    let (read, copies) = cat.requested_held(&rs.iter().filter_map(|r| r.record).collect::<Vec<_>>(), &cratarr_catalogue::serve::library::library_of(kinds, &places))?;
    Ok(rs
        .iter()
        .map(|r| {
            let q = read.get(&r.record?)?;
            let holding = copies.get(&q.row.id).filter(|_| q.holder.is_some()).map_or(Holding::None, |c| held(c, r.user.as_str()));
            Some(RecordOf {
                record: q.row.id,
                groups: q.groups.clone(),
                title: q.row.title.clone(),
                artist: q.row.artist.clone(),
                artists: q.artists.clone(),
                year: q.row.year,
                cover: q.row.cover.clone(),
                holder: q.holder,
                holding,
                released: q.row.released.clone(),
                gone_from_incoming: false,
                counts: q.row.counting.is_some(),
            })
        })
        .collect())
}

/// Where the last copy of each record holding none went (U7, T8, for Soulseek's list): `gone_from_incoming` set on those whose files
/// say it went from an Incoming library (`went_from_incoming`), read once for them all (`Catalogue::went_of`). Blocking.
pub fn mark_gone_from_incoming(cat: &cratarr_store::catalogue::Catalogue, of: &mut [Option<RecordOf>], kinds: &[(i64, cratarr_domain::settings::LibraryKind)]) -> Result<()> {
    // An Incoming library's catalogue folder; a parked one (a negative id) is no library's.
    let incoming = |folder: i64| folder >= 0 && cratarr_domain::serve::library::kind_in(kinds, cratarr_domain::ids::FolderKey::of_row(folder)).0 == cratarr_domain::settings::LibraryKind::Incoming;
    let none: Vec<i64> = of.iter().flatten().filter(|o| o.holding == Holding::None).map(|o| o.record).collect();
    if none.is_empty() {
        return Ok(());
    }
    let went = cat.went_of(&none)?;
    for o in of.iter_mut().flatten().filter(|o| o.holding == Holding::None) {
        o.gone_from_incoming = went.get(&o.record).is_some_and(|files| went_from_incoming(files, &incoming));
    }
    Ok(())
}

/// Whether a record holding no copy saw its last one go from an Incoming library (U7, T8), its files as `Catalogue::went_of` reads
/// them, `incoming` saying which catalogue folders are Incoming libraries': its newest file in a trash lies in one (a Delete from
/// Incoming, U7); or its newest file gone does (removed outside Cratarr, or read as another record since: T8, the review of run 10,
/// finding 8), and no file of it came, went, or went into a trash in a main library or anyone's own music at that time or after.
/// One kept into a main library and deleted there is not. Pure.
pub fn went_from_incoming(files: &[cratarr_discography::discography_catalogue::records::Went], incoming: impl Fn(i64) -> bool) -> bool {
    use cratarr_discography::discography_catalogue::records::Went;
    let newest = |at: &dyn Fn(&Went) -> Option<i64>| files.iter().filter_map(|f| Some((at(f)?, f.folder))).max();
    if newest(&|f| f.trashed).is_some_and(|(_, folder)| incoming(folder.number())) {
        return true;
    }
    let Some((at, folder)) = newest(&|f| f.gone) else { return false };
    incoming(folder.number()) && !files.iter().filter(|f| !incoming(f.folder.number())).any(|f| [f.came, f.gone, f.trashed].into_iter().flatten().any(|t| t >= at))
}

/// `records_of` from an async caller; none for each where the catalogue cannot be read (logged).
pub async fn named(library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, rs: &[Request]) -> Vec<Option<RecordOf>> {
    let (cat, rs2, kinds) = (catalogue.clone(), rs.to_vec(), library.kinds());
    match cratarr_core::run::spawn_blocking(move || records_held(&cat, &rs2, &kinds)).await {
        Ok(Ok(of)) => of,
        Ok(Err(e)) => {
            tracing::debug!("the requests' records not read: {e:#}");
            vec![None; rs.len()]
        }
        Err(e) => {
            tracing::debug!("the requests' records not read: {e}");
            vec![None; rs.len()]
        }
    }
}

/// A request as the pages show it (C49b): its record's names, year, cover and release group in place of those it was asked
/// with (of the record's groups, the one the request names, F15), and the id its record answers by, where it has a record.
pub fn shown(mut r: Request, of: Option<&RecordOf>) -> Request {
    if let Some(o) = of {
        r.album = o.title.clone();
        r.artist = o.artist.clone();
        r.year = o.year.or(r.year);
        // F16.3 (F3): its record's own address, which tries each of the record's pictures; the stored row as it was.
        r.cover = Some(cratarr_records::app::cover_cache::record_address(o.record));
        let own = r.release_group.take();
        r.release_group = own.clone().filter(|g| o.groups.iter().any(|x| x.eq_ignore_ascii_case(g))).or_else(|| o.groups.first().cloned()).or(own);
        r.record = Some(o.record);
    }
    // Only a cover every account may be shown (W6, Y5), the record's or the row's, whenever the row was written.
    r.cover = r.cover.filter(|c| cover_kept(c));
    r
}

/// The requests waiting for an answer (Health and the Requests page, for those who answer them, W5): pending ones, and those that wait for an
/// administrator (WNT-4), whose state says so, each as the pages show it; one whose album the library has meanwhile waits for no one.
pub fn waiting(library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &cratarr_store::userdata::UserData) -> Result<Vec<Request>> {
    let mut asked = userdata.requests(None, Some(PENDING), OPEN)?;
    asked.extend(userdata.requests(None, Some(APPROVED), OPEN)?.into_iter().filter(waits_for_admin));
    let of = records_held(catalogue, &asked, &library.kinds())?;
    Ok(asked
        .into_iter()
        .zip(of)
        .filter(|(r, o)| request_state(r, o.as_ref().map_or(Holding::None, |o| o.holding), None, None) == RequestState::WaitingForApproval)
        .map(|(r, o)| shown(r, o.as_ref()))
        .collect())
}

/// Everyone's requests waiting for an answer ([`waiting`]) in the Requests page's order: the newest first.
async fn waiting_listed(stores: &OwnStores) -> Result<Vec<Request>> {
    let (library, catalogue, userdata) = (stores.library.clone(), stores.catalogue.clone(), stores.userdata.clone());
    let mut waits = cratarr_core::run::spawn_blocking(move || waiting(&library, &catalogue, &userdata)).await??;
    waits.sort_by_key(|r| std::cmp::Reverse((r.at, r.id)));
    Ok(waits)
}

/// Requests as the pages show them, with their albums' states (C49b): each by its record (`shown`), in the library where its
/// record is had; the fetcher asked once, for every approved one not had.
pub async fn views(sk: &super::soulseek::Soulseek, stores: &OwnStores, f: Option<&dyn Fetcher>, rs: Vec<Request>) -> Vec<View> {
    let of = named(&stores.library, &stores.catalogue, &rs).await;
    let mut views = with_rooms(stores, views_of(sk, f, rs, &of).await).await;
    accept_open(&stores.library, &stores.catalogue, &stores.userdata, &mut views).await;
    views
}

/// `views`, each request's record read (`of`, in the requests' order); a Want waiting for room with no numbers yet (`with_rooms`).
pub async fn views_of(sk: &super::soulseek::Soulseek, f: Option<&dyn Fetcher>, rs: Vec<Request>, of: &[Option<RecordOf>]) -> Vec<View> {
    let rs: Vec<(Request, Holding)> = rs.into_iter().zip(of).map(|(r, o)| (shown(r, o.as_ref()), o.as_ref().map_or(Holding::None, |o| o.holding))).collect();
    let asked: Vec<String> = rs.iter().filter(|(r, held)| asks_lidarr(r, *held)).filter_map(|(r, _)| r.release_group.clone()).collect();
    let progress = match f {
        Some(f) if !asked.is_empty() => Some(progress_of(f, &asked).await),
        _ => None,
    };
    views_read(sk, rs, progress.as_ref(), on_now(sk, f).await)
}

/// How far Lidarr is with these groups, asked once for them all. Where it doesn't answer, each says so (`Progress::Away`): a request
/// it took never reads as looked for on its last word.
async fn progress_of(f: &dyn Fetcher, groups: &[String]) -> HashMap<String, Progress> {
    f.statuses(groups).await.unwrap_or_else(|e| {
        tracing::debug!(target: "requests", reason = %format!("{e:#}"), "Lidarr didn't say how far it is");
        groups.iter().map(|g| (g.clone(), Progress::Away)).collect()
    })
}

/// Whether a view asks Lidarr how far it is with a request (W5): approved, not had, and waiting for no room, space or administrator.
fn asks_lidarr(r: &Request, held: Holding) -> bool {
    !matches!(held, Holding::Arrived | Holding::Done | Holding::Elsewhere) && r.status == APPROVED && !waits_for_room(r) && !waits_for_space(r) && !waits_for_admin(r)
}

/// `views_of`'s views, each request as shown with how its record is held, Lidarr's word of each group as it was read (`progress`),
/// Soulseek's read now.
pub fn views_read(sk: &super::soulseek::Soulseek, rs: Vec<(Request, Holding)>, progress: Option<&HashMap<String, Progress>>, on: On) -> Vec<View> {
    let soulseek = super::soulseek::item_words(sk, &rs.iter().map(|(r, _)| (r.id, r.record)).collect::<Vec<_>>());
    rs.into_iter()
        .map(|(r, held)| {
            let lidarr = r.release_group.as_deref().and_then(|g| progress?.get(g));
            // Switched off, nothing of its item moves: its last word is not said, and the line says that it is off.
            let state = request_state(&r, held, lidarr, soulseek.get(&r.id).filter(|_| on.soulseek));
            let wanted = matches!(state, RequestState::Wanted { .. });
            // The hand-over as its one reader reads the stored line (DW1'): what fetches, the line shown, whether Lidarr may be asked
            // again. A line that waits, or that no rule wrote, is shown as stored.
            let handed = match super::handover::line_of(r.fetched.as_deref()) {
                super::handover::Line::Handed(h) => Some(h),
                _ => None,
            };
            let fetches = handed.as_ref().is_some_and(|h| h.fetches(on));
            let line = match (&handed, r.fetched.as_deref()) {
                (_, None) => String::new(),
                (Some(h), Some(_)) => super::handover::shown_line(h, on),
                (None, Some(stored)) => stored.to_owned(),
            };
            let ask_lidarr_again = wanted && on.lidarr && handed.as_ref().is_some_and(|h| matches!(h.lidarr, Lidarr::Unknown | Lidarr::Away | Lidarr::Refused));
            View { album_state: album_state_of(&state), hand_over_again: wanted && !fetches, fetches, line, ask_lidarr_again, accept: false, state, request: r }
        })
        .collect()
}

/// Which fetchers are on now, as a view reads them (DW21): Lidarr connected, Soulseek set up and switched on.
async fn on_now(sk: &super::soulseek::Soulseek, lidarr: Option<&dyn Fetcher>) -> On {
    On { lidarr: lidarr.is_some(), soulseek: super::soulseek::connected(sk).await }
}

/// Of these requests, those whose record is not had yet (the owner, 2026-10-30: "Once something is actually in the library,
/// there's no reason to show it in any of the requested sections except for in the requests control panel"), each as the
/// pages show it (`shown`, C49b).
pub async fn not_in_library(library: &cratarr_index::serve::library::Library, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, rs: Vec<Request>) -> Vec<Request> {
    let of = named(library, catalogue, &rs).await;
    rs.into_iter()
        .zip(of)
        .filter(|(r, o)| !matches!(request_state(r, o.as_ref().map_or(Holding::None, |o| o.holding), None, None), RequestState::Done | RequestState::Delivered))
        .map(|(r, o)| shown(r, o.as_ref()))
        .collect()
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    // Shared with the tests of the crates above (test-utils), and with this crate's: the helpers only its own tests
    // call are idle there.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]
    use super::*;
    use cratarr_domain::app::requests::APPROVED;

    /// A request of bob's, approved, for `record`.
    pub fn asked_for(record: i64) -> Request {
        Request {
            id: 0,
            user: AccountId::from_raw("bob"),
            album_key: cratarr_domain::ids::AlbumKey::from_raw("k"),
            artist_key: "a".into(),
            release_group: None,
            album: "Asked".into(),
            artist: "Asker".into(),
            year: None,
            cover: None,
            at: 1,
            status: APPROVED.into(),
            reason: None,
            decided_by: None,
            decided_at: None,
            fetched: None,
            record: Some(record),
        }
    }

    /// T9's strict Lidarr (`lidarr::fake`) as the fetcher a Delete tells, each call given up after `wait` where given.
    pub fn faked(url: &str, wait: Option<std::time::Duration>) -> cratarr_base::ports::LidarrFetcher {
        let lidarr = match wait {
            Some(wait) => cratarr_fetchers::lidarr::Lidarr::waiting(url, "key", wait),
            None => cratarr_fetchers::lidarr::Lidarr::new(url, "key"),
        };
        cratarr_base::ports::LidarrFetcher { lidarr: lidarr.unwrap(), with: Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_base::{app::requests_base::Album, app::requests_base::mark_of, app::requests_base::Marks, app::requests_base::RequestState, app::requests_base::View};
    use cratarr_domain::app::requests_base::Mark;
    use cratarr_discography::discography_catalogue::records::record_of_album;
    use super::testing::asked_for;
    use super::testing::*;
    use crate::app::requests_data::UserDataRequests;
    use cratarr_domain::app::requests::APPROVED;
    use cratarr_domain::app::requests::PENDING;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueCredits, CatalogueLabels, CatalogueReferences, CatalogueRecordRows};

    /// C49a, S12: a Want from a label's Bandcamp album page, which names the label's own account as the artist and the album
    /// "Artist - Title (Label)", makes the artist's record of that title, the label credited; another Want by its release
    /// group finds the record of the group.
    #[test]
    fn a_want_from_a_labels_album_page_names_the_artist() {
        let cat = cratarr_store::catalogue::Catalogue::open(None).unwrap();
        let record = record_of_album(&cat, None, "Paper Lantern", "Tape Club - After Hours (Paper Lantern)", Some(2020), None).unwrap();
        let row = cat.record(record).unwrap().unwrap();
        assert_eq!((row.artist.as_str(), row.title.as_str(), row.year, row.had), ("Tape Club", "After Hours", Some(2020), false));
        assert_eq!(cat.record_artists(record).unwrap(), [cat.artist_of("Tape Club").unwrap().unwrap()]);
        assert_eq!(cat.label_records(cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Paper Lantern")).unwrap()).unwrap(), [(record, String::new())]);
        assert_eq!(cat.artist_of("Paper Lantern").unwrap(), None, "the account is no artist");
        let mbid = "00000000-0000-4000-8000-000000000130";
        let by_group = record_of_album(&cat, Some(mbid), "Orbit Lane", "Undertow", None, None).unwrap();
        assert_eq!(record_of_album(&cat, Some(mbid), "Orbit Lane", "Undertow (Deluxe)", None, None).unwrap(), by_group, "its group finds it");
    }

    /// R13 (F1): an album that arrived untagged is a record of its own, and its request's record stays not had, until its group
    /// is known on the arrival (its tags since, a match, Lidarr): from then on the request's record is had, by the arrival, and
    /// its album is in the library.
    #[tokio::test]
    async fn an_untagged_arrival_completes_its_request_once_its_group_is_known() {
        let sk = &Arc::new(crate::app::soulseek::Soulseek::without_server());
        let cat = cratarr_store::catalogue::Catalogue::open(None).unwrap();
        let group = "00000000-0000-4000-8000-000000000140";
        let asked = record_of_album(&cat, Some(group), "Orbit Lane", "Undertow", Some(2018), None).unwrap();
        let arrived = cat.record_for_tests("Untitled", 2);
        let rs = vec![asked_for(asked)];
        let holder = |cat: &cratarr_store::catalogue::Catalogue| records_of(cat, &rs).unwrap()[0].as_ref().map(|o| (o.record, o.holder));
        assert_eq!(holder(&cat), Some((asked, None)), "not had");
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(arrived), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", group), "likely")).unwrap());
        assert_eq!(holder(&cat), Some((asked, Some(arrived))), "had, by the arrival");
        let of = records_of(&cat, &rs).unwrap();
        assert_eq!(views_of(sk, None, rs.clone(), &of).await[0].album_state, Album::InLibrary);
    }

    /// F15: a request names the release group it was asked with where its record holds several, not the first in value order;
    /// one the record does not hold gives way to the record's.
    #[test]
    fn a_request_keeps_the_group_it_was_asked_with() {
        let (first, second) = ("00000000-0000-4000-8000-000000000150".to_string(), "00000000-0000-4000-8000-000000000151".to_string());
        let both = [first.clone(), second.clone()];
        assert_eq!(group_asked(Some(second.to_uppercase()), &both), Some(second.clone()));
        assert_eq!(group_asked(None, &both), Some(first.clone()), "none asked: the record's first");
        assert_eq!(group_asked(Some("00000000-0000-4000-8000-000000000159".into()), &both), Some("00000000-0000-4000-8000-000000000159".into()), "the one asked, always (R21)");
        assert_eq!(group_asked(Some(second.clone()), &[]), Some(second), "a record holding none: the one asked");
    }

    /// R21 (N1): a request keeps the release group it was asked for, and its record, holding none, takes it as found by names
    /// (`search`); a record holding another keeps its own, and the request still names the one asked.
    #[test]
    fn a_want_keeps_the_release_group_it_asked_for() {
        let cat = cratarr_store::catalogue::Catalogue::open(None).unwrap();
        let (asked, other) = ("00000000-0000-4000-8000-000000000204", "00000000-0000-4000-8000-000000000205");
        let bare = cat.record_for_tests("Undertow", 0);
        let request = asked_of(&cat, bare, None, Some(asked.to_uppercase())).unwrap();
        assert_eq!((request.release_group.as_deref(), request.key.as_str()), (Some(asked), asked));
        let refs = cat.references_of(&cratarr_domain::ids::served::record(bare)).unwrap();
        assert!(refs.iter().any(|(r, row)| (r.value.as_str(), row.how.as_str()) == (asked, "search")), "{refs:?}");
        let holding = cat.record_for_tests("Quiet Lanes", 0);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(holding), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", other), "link")).unwrap());
        assert_eq!(asked_of(&cat, holding, None, Some(asked.into())).unwrap().release_group.as_deref(), Some(asked));
    }

    /// X1: a fetcher out of reach for over an hour shows on Health. Y12: by a fetcher's name of the test's own, which the tests handing
    /// requests to their stand-in Lidarr never touch, under the one test lock, put back as it was.
    #[test]
    fn a_dead_fetcher_shows_on_health() {
        const FETCHER: &str = "the test's fetcher";
        let _one = cratarr_store::app::switches::TEST_STATE.blocking_write();
        let was = DOWN.lock().unwrap_or_else(|p| p.into_inner()).get(FETCHER).copied();
        fetcher_said_at(FETCHER, false, 1_000);
        fetcher_said_at(FETCHER, false, 2_000);
        let not_yet = fetchers_down(1_000 + DOWN_FOR);
        let down = fetchers_down(1_001 + DOWN_FOR);
        let f = crate::app::health_requests::fetchers_down(&down, 1_001 + DOWN_FOR).unwrap();
        fetcher_said_at(FETCHER, true, 9_000);
        let reached = fetchers_down(99_999);
        if let Some(at) = was {
            fetcher_said_at(FETCHER, false, at);
        }
        assert!(not_yet.is_empty(), "not an hour yet");
        assert_eq!(down, [(FETCHER, 1_000)], "since the first time");
        assert_eq!((f.key.as_str(), f.count), ("requests:fetcher-down", 1));
        assert!(reached.is_empty(), "reached again");
    }

    /// W6 (H): a Want's cover is kept only from Cratarr's own covers and the known image hosts.
    #[test]
    fn a_wants_cover_is_kept_only_from_known_hosts() {
        for kept in ["/api/covers/release-group/00000000-0000-4000-8000-000000000116", "https://coverartarchive.org/release-group/x/front", "https://f4.bcbits.com/img/a1_16.jpg", "https://i.scdn.co/image/ab67", "https://i.discogs.com/x.jpg"] {
            assert!(cover_kept(kept), "{kept}");
        }
        for left in ["https://example.org/a.jpg", "http://coverartarchive.org/x", "javascript:alert(1)", "https://notbcbits.com/a.jpg"] {
            assert!(!cover_kept(left), "{left}");
        }
    }

    /// O3: Cratarr's own cover addresses are kept only in the shapes it makes, a Bandcamp album's included; one that climbs out of
    /// them with `..` is not.
    #[test]
    fn a_want_cover_takes_only_the_shapes_cratarr_makes() {
        let bandcamp = format!("/api/cover/bandcamp/{}", cratarr_outside::bandcamp::track_id("https://glassharbour.bandcamp.com/album/two-rooms", 0));
        assert!(cover_kept(&bandcamp), "{bandcamp}");
        assert!(cover_kept("/api/covers/release-group/00000000-0000-4000-8000-000000000116"));
        for left in ["/api/covers/../stream/bandcamp/bc.x", "/api/covers/release-group/../../players/kitchen/connect", "/api/cover/bandcamp/../x", "/api/covers/", "/api/albums/cratarr/1/cover"] {
            assert!(!cover_kept(left), "{left}");
        }
        let cat = cratarr_store::catalogue::Catalogue::open(None).unwrap();
        let record = record_of_album(&cat, None, "Glass Harbour", "Two Rooms", None, Some("/api/covers/../stream/bandcamp/bc.x".into())).unwrap();
        assert_eq!(cat.requested(&[record]).unwrap()[&record].row.cover, None, "checked on the way to the record");
    }

    /// K7 in the Requests view (the owner, 12-20): Accept is open on a row that arrived short, never on one partly there by another
    /// way, nor on another state.
    #[test]
    fn accept_is_open_on_a_row_that_arrived_short() {
        let view = |id: i64, state: RequestState| View { request: Request { id, ..asked_for(id) }, state, album_state: Album::Unknown, hand_over_again: false, fetches: false, line: String::new(), ask_lidarr_again: false, accept: false };
        let mut views = vec![view(1, RequestState::PartlyThere { has: 9, of: 12 }), view(2, RequestState::PartlyThere { has: 3, of: 12 }), view(3, RequestState::Wanted { lidarr: None, soulseek: None })];
        mark_accept(&mut views, &std::collections::HashSet::from([1, 3]));
        assert_eq!(views.iter().map(|v| v.accept).collect::<Vec<_>>(), [true, false, false]);
    }

    /// W6 (H): an account other than an administrator reads each request's state, never the fetchers' own words (Lidarr's errors
    /// name its address).
    #[test]
    fn others_see_the_state_words_not_lidarrs() {
        let r = Request { fetched: Some("Not handed over to Lidarr: error sending request for url (http://192.168.1.20:8686/api/v1/album)".into()), ..asked_for(1) };
        let v = View { request: r, state: RequestState::Wanted { lidarr: None, soulseek: None }, album_state: Album::Unknown, hand_over_again: true, fetches: false, line: String::new(), ask_lidarr_again: false, accept: false };
        assert_eq!(shown_to(vec![v.clone()], false)[0].request.fetched, None);
        assert_eq!(shown_to(vec![v.clone()], false)[0].state, v.state, "the state stays");
        assert!(shown_to(vec![v], true)[0].request.fetched.is_some(), "an administrator's");
    }

    /// T9.3: whose a deleted Incoming copy is. (a) Its library names Lidarr: Lidarr's whatever the history says (here it imported
    /// elsewhere), its imports read for its grab. (b) Its library names no fetcher (staging's `lidarr-music`) and Lidarr imported into
    /// its folder: Lidarr's, its grab marked. (c) Names none, not in the history: no fetcher's, the one read saying so and nothing
    /// more. (d) Soulseek's library: Soulseek's, Lidarr not asked.
    #[tokio::test]
    async fn a_copy_is_lidarrs_by_its_library_or_its_import() {
        use cratarr_fetchers::lidarr::fake;
        let here = || fake::imports("D1", "/data/music/Salt Meridian/Both Shores (2018)", "2026-11-10");
        let elsewhere = || fake::imports("D1", "/data/music/Salt Meridian/Other Shores (2019)", "2026-11-10");
        let cases = [
            (Some("lidarr"), elsewhere(), Whose::Lidarr { failed: false }, vec!["history 3"], vec![]),
            (None, here(), Whose::Lidarr { failed: true }, vec!["history 3", "history 1"], vec!["failed 50"]),
            (None, elsewhere(), Whose::Nobody, vec!["history 3"], vec![]),
            (Some("soulseek"), here(), Whose::Another, vec![], vec![]),
        ];
        for (fetcher, imports, is, reads, writes) in cases {
            let (url, seen) = fake::lidarr(fake::Mode::Answers, imports).await;
            let copy = DeletedCopy { fetcher: fetcher.map(str::to_string), folder: "Salt Meridian/Both Shores (2018)".into() };
            assert_eq!(whose(Some(&faked(&url, None)), &copy, Some(fake::GROUP)).await, is, "{fetcher:?}");
            assert_eq!(seen.reads(), reads, "{fetcher:?}");
            assert_eq!(seen.writes(), writes, "{fetcher:?}");
            assert!(seen.refused().is_empty(), "{fetcher:?}: {:?}", seen.refused());
        }
    }

    /// V9 (the review of run 8b's nits): an Undo whose request meets a newer open one of the account's of its record leaves it
    /// closed, quietly: no write the one-open-request rule refuses (W6), and the newer one as it is.
    #[test]
    fn an_undo_meeting_a_newer_open_request_leaves_it_closed_quietly() {
        let ud = cratarr_store::userdata::UserData::open(None).unwrap();
        let ask = || {
            let r = Request { user: AccountId::from_raw("ann"), ..asked_for(1) };
            Request { id: ud.file().write_blocking(|ud_tx| ud.add_request(ud_tx, &r)).unwrap(), ..r }
        };
        let old = ask();
        assert!(ud.file().write_blocking(|ud_tx| ud.set_request_status(ud_tx, old.id, APPROVED, REJECTED, Some(REJECTED_WHY), None)).unwrap());
        let newer = ask();
        let restored = ud.file().write_blocking(|ud_tx| ud.restore_request_status(ud_tx, old.id, REJECTED, APPROVED, None, None, None));
        assert!(restored.is_ok_and(|written| !written), "not written, and no error");
        let closed = Closed { id: old.id, status: APPROVED.into(), reason: None, decided_by: None, decided_at: None };
        assert!(reopen(&ud, &[closed]).is_empty());
        let status = |id: i64| ud.request(id).unwrap().unwrap().status;
        assert_eq!((status(old.id), status(newer.id)), (REJECTED.to_string(), APPROVED.to_string()));
    }

    /// W1: a page Bandcamp did not let be read (its bot check) leaves the names sent, sorted out as names alone are.
    #[test]
    fn a_page_not_read_leaves_the_names_sent() {
        let named = cratarr_outside::bandcamp::named_by_page(None, "Paper Lantern", "Tape Club - Harbour Songs");
        assert_eq!((named.artist.as_str(), named.title.as_str(), named.label), ("Paper Lantern", "Tape Club - Harbour Songs", None));
    }

    /// 0.18.4: what a page's read of the marks does, by their age.
    #[test]
    fn a_read_of_the_marks_by_their_age() {
        assert_eq!(marks_read(None), MarksRead::StoreAndBuild, "none kept: the store's at once");
        assert_eq!(marks_read(Some(Duration::ZERO)), MarksRead::Kept);
        assert_eq!(marks_read(Some(MARKS_KEEP - Duration::from_millis(1))), MarksRead::Kept);
        assert_eq!(marks_read(Some(MARKS_KEEP)), MarksRead::KeptAndBuild, "past their keep: as kept, built again beside");
    }

    /// DW6, DW17: Health counts the Wants Lidarr refused on Lidarr's row, the newest's reason said, and lists the Wants nothing fetches
    /// as one item, each saying why; Unknown never shows (Soulseek searches), nor a request closed. Red first: Health said neither.
    #[test]
    fn health_counts_lidarr_refusals_and_the_wants_nothing_fetches() {
        use crate::app::handover::handover_line;
        use cratarr_domain::request::{Handed, House, Lidarr as L, On};
        let line = |lidarr: L, soulseek: bool, said: Option<&str>| handover_line(&Handed { lidarr, soulseek, house: House::Nothing, said: said.map(Into::into) });
        let row = |id: i64, status: &str, at: i64, fetched: String| Request { id, status: status.into(), decided_at: Some(at), fetched: Some(fetched), album: format!("Record {id}"), ..asked_for(id) };
        let open = [
            row(1, APPROVED, 10, line(L::Refused, true, Some("quality profile missing"))),
            row(2, APPROVED, 20, line(L::Refused, true, Some("root folder missing"))),
            row(3, APPROVED, 30, line(L::Unknown, true, Some("Lidarr does not know Record 3 by Rowan Fell"))),
            row(4, APPROVED, 40, line(L::Away, false, None)),
            row(5, CANCELLED, 50, line(L::Refused, false, Some("closed since"))),
        ];
        let both = On { lidarr: true, soulseek: true };
        let f = crate::app::health_requests::lidarr_refused(&open).expect("Lidarr's row says it");
        assert_eq!((f.key.as_str(), f.count, f.thing.as_deref(), f.detail.as_deref()), ("servers:lidarr-refused", 2, Some("Lidarr"), Some("root folder missing")));
        assert_eq!(f.title, "Lidarr · refused 2 Wants");
        let f = crate::app::health_requests::nothing_fetches(&open, both).expect("one item");
        assert_eq!((f.key.as_str(), f.count, f.title.as_str()), ("requests:nothing-fetches", 1, "1 Want nothing fetches"));
        assert_eq!(f.items.iter().map(|i| (i.title.as_str(), i.line.as_deref())).collect::<Vec<_>>(), [("Record 4", Some("Nothing fetches it: Lidarr can't be reached, and Soulseek isn't searching for it"))]);
        let off = crate::app::health_requests::nothing_fetches(&open, On { lidarr: true, soulseek: false }).unwrap();
        assert_eq!(off.count, 4, "Soulseek off: none of the four open fetches");
        assert!(crate::app::health_requests::nothing_fetches(&open[2..3], both).is_none(), "Unknown while Soulseek searches: nothing to say");
        assert!(crate::app::health_requests::lidarr_refused(&open[2..]).is_none(), "a closed refusal: nothing to say");
    }

    /// Issue #2: the page's totals are every request, past the lists' cap of `LIST`: all of the account's, those of them waiting, and
    /// everyone's waiting for one who answers them (none for one who does not). Red first.
    #[test]
    fn the_requests_totals_count_past_the_lists_cap() {
        let ud = cratarr_store::userdata::UserData::open(None).unwrap();
        let r = |user: &str, n: usize, status: &str| Request {
            record: None,
            id: 0,
            user: AccountId::from_raw(user),
            album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("rg-{user}-{n}")),
            artist_key: "air".into(),
            release_group: None,
            album: format!("Album {n}"),
            artist: "Air".into(),
            year: None,
            cover: None,
            at: n as i64,
            status: status.into(),
            reason: None,
            decided_by: None,
            decided_at: None,
            fetched: None,
        };
        let add = |r: Request| ud.file().write_blocking(|tx| ud.add_request(tx, &r)).unwrap();
        for n in 0..LIST + 5 {
            add(r("ann", n, if n % 2 == 0 { PENDING } else { APPROVED }));
        }
        add(r("bob", 0, PENDING));
        let (ann, waits) = (AccountId::from_raw("ann"), ud.requests(None, Some(PENDING), OPEN).unwrap());
        assert_eq!(totals(&ud, &ann, true, &waits).unwrap(), Totals { mine: LIST + 5, mine_waiting: (LIST + 5).div_ceil(2), waiting: Some((LIST + 5).div_ceil(2) + 1) });
        assert_eq!(totals(&ud, &ann, false, &waits).unwrap().waiting, None, "one who answers none: no everyone's");
    }

    #[test]
    fn a_request_marks_its_album_wanted_or_coming_and_none_once_in() {
        assert_eq!(mark(&Album::InLibrary), None);
        assert_eq!(mark(&Album::Looking), Some(Mark { state: "wanted", done: None }));
        assert_eq!(mark(&Album::Unknown), Some(Mark { state: "wanted", done: None }), "no fetcher, or not handed over");
        assert_eq!(mark(&Album::Fetching { done: 0.4 }), Some(Mark { state: "downloading", done: Some(0.4) }));
        assert_eq!(mark(&Album::PartlyThere { tracks: 3, of: 9 }), Some(Mark { state: "downloading", done: Some(1.0) }));
        let marks = Marks {
            by_key: [
                (AlbumKey::group("rg-1"), Mark { state: "wanted", done: None }),
                (AlbumKey::named("Ott", "Skylon"), Mark { state: "downloading", done: Some(0.5) }),
            ]
            .into(),
            by_record: HashMap::new(),
        };
        assert_eq!(mark_of(&marks, Some("rg-1"), "X", "Y").map(|m| m.state), Some("wanted"));
        assert_eq!(mark_of(&marks, Some("rg-2"), "OTT", "Skylon").map(|m| m.state), Some("downloading"), "by its names where its release group has none");
        assert_eq!(mark_of(&marks, None, "Ott", "Mir"), None);
    }
}

#[cfg(test)]
mod passing_tests {
    use super::passing_since;
    use cratarr_store::userdata::UserData;
    use std::sync::Arc;

    /// PL2's passing copies are their own user data's: a request's copy that met a passing failure in a user data then freed; one
    /// opened after it where the freed one lay (its block taken before it is filled, `new_cyclic`, so the allocator gives the freed
    /// one back) has its own request of that number meet it for the first time. Tried until the address comes back: on glibc at
    /// once; another allocator may never give it back, and the test then shows nothing.
    #[test]
    fn a_freed_user_datas_passing_copies_are_never_a_later_ones() {
        for _ in 0..20 {
            let first = Arc::new(UserData::open(None).unwrap());
            assert_eq!(passing_since(&first, 1, 100), 100, "the first's request first met it at build 100");
            assert_eq!(Arc::strong_count(&first), 1, "nothing else holds the first");
            let was = Arc::as_ptr(&first) as usize;
            drop(first);
            let second = Arc::new_cyclic(|_| UserData::open(None).unwrap());
            assert_eq!(passing_since(&second, 1, 200), 200, "the later one's request meets it for the first time, at build 200");
            if Arc::as_ptr(&second) as usize == was {
                return;
            }
            eprintln!("the freed block not given back this time");
        }
    }
}
