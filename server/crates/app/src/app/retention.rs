//! RT01 (the owner's decision, "Retention of records not had"): records not had (from discographies, lists and requests, with
//! no tracks) pile up three to one against records had. One that no list showed and nobody opened for six months is forgotten,
//! with its references and credits; a tombstone keeps its id, so an old link answers "no longer known", and no id is given
//! again. In the same daily pass (RT01b), the kept lists of a record not had go after thirty days unopened, read again when
//! asked for, and an artist left with nothing is forgotten as a record is. Before them (RT01c, F3), the library's artists'
//! MusicBrainz and Discogs lists are read again, a month's thirtieth a day, so what is read counts as seen. After them (C56), the
//! labels' rows read thirty days ago go: a cache, not records (Q33).
//!
//! - **Never while something points at it.** The catalogue keeps what it holds itself (`Catalogue::forget_quiet`: a choice or
//!   a reference by hand, a confirmation, a merge, an expected folder, a retired record, a link from before 0.16, a request's
//!   shared name); this gathers the rest: every request's record, whatever its status, every record on Soulseek's list, and
//!   what the user data and the stores in the data folder name, as for an artist (`protected`, Z5). An artist is kept by a
//!   record's credit, a reference by hand or confirmed, an id from before 0.16 (`Catalogue::forget_quiet_artists`), and by a
//!   track's credit, anything the user data names them in (a favourite, plays, a rating, words) and the stores in the data
//!   folder (every account's crates, their seeds and conditions; the queues): `protected_artists`. A track's credit counts its
//!   files out of the library's sight too, in a trash or a parked library (RF16, `credited_aside`): an Undo, or the library brought
//!   back, finds its guests as themselves.
//! - **Artists wait for the library** (W2): a track's credit is held in Cratarr's own library alone, so no artist is forgotten
//!   until it has been built whole at its layout, and while it credits nobody though the catalogue holds live tracks
//!   (`credits_kept`). One of another layout, or library.sqlite deleted as a repair, holds no credit until its first build ends;
//!   a restart with it built waits for nothing. Records not had and kept lists go as ever.
//! - **Records wait for Soulseek's list** (P7): where it could not be read, an empty one stands in its place and names none of what it
//!   kept. While a copy set aside lies in the data folder, a restart later too, or the list is frozen, no record not had is forgotten
//!   and no kept list let go of (`SoulseekList::lacks`); the file put back or removed, as Health says, the next pass forgets as ever.
//!   Artists and labels wait for nothing here: that list keeps none.
//! - **Seen** is a list read: each sees what it lists (`Catalogue::keep_listing`), Bandcamp's too (Z4, the owner's rule: an
//!   artist page's reads refresh what they show), and MusicBrainz's or Discogs' the artist's records only Bandcamp knows
//!   (`Catalogue::bandcamp_only_seen`), as Bandcamp's lists only its search box's first answers (O4). A page showing a record sees
//!   nothing; opening it does (C54). The paced re-read (`reread`) comes to each library artist once a month, never to Bandcamp's
//!   list: a library artist neither MusicBrainz nor Discogs knows has their records only Bandcamp knows seen instead (Z4); a list
//!   it cannot read (an outage, a switch, a pause) keeps that artist's records not had seen instead.
//! - **Once a day:** looked at hourly, run where the catalogue's note says the last pass is a day old or more (`pass`), so a
//!   restart does not run it again.
//! - **After a long gap** (Z9: an outage, a clock that jumped forward): a pass more than three days after the last re-reads as
//!   ever, but forgets no record until a whole month of re-reads has passed (`forgetting_waits`), as what the re-read has not
//!   come to again would look unseen.
//! - **A clock that ran ahead and was put right** (U9): a pass or a wait noted more than a day ahead of now is no reason to wait for
//!   it. The pass runs, and the forgetting waits a month from now at most.

use cratarr_domain::ids::ArtistId;
use cratarr_domain::ids::FolderKey;
use std::collections::BTreeSet;
use std::sync::Arc;

use anyhow::Result;

use cratarr_discover::{app::discover::ArtistAsked, app::discover::ArtistList, app::discover::BegunFor};
use cratarr_store::catalogue::Catalogue;
use cratarr_served::serve::Serve;
use cratarr_store::userdata::UserData;

/// When the pass last ran, in the catalogue's notes (`meta`): at most once a day, across restarts.
const RAN_AT: &str = "retention_at";
const DAY: i64 = 86_400;
/// Until when the forgetting of records waits (Z9), in the catalogue's notes: across restarts.
const WAITS_UNTIL: &str = "retention_waits_until";
/// How long after the last pass a pass is late (Z9): the re-read, a thirtieth of the artists a day, has fallen behind.
const LATE: i64 = 3 * DAY;
/// A whole month of the paced re-read (RT01c): each library artist come to again.
const REREAD_MONTH: i64 = 30 * DAY;

use cratarr_requests::{app::retention_protected::protected_here, app::retention_protected::stores_name, app::soulseek_list::SoulseekList};
use crate::app::app_library::AppLibrary;
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueTags, CatalogueTracks};
use crate::app::app_data::AppData;
use cratarr_discography::app::discography_db::DiscographyDb;
use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueArtistLists, CatalogueForgetting};
use cratarr_catalogue::catalogue_folder_rules::CatalogueFolderRules;

/// Whether the pass is due at `now`: never run, last run a day ago or more, or noted more than a day ahead of now (U9: a clock that
/// ran ahead, put right since, would hold every pass off till it caught up).
fn due(cat: &Catalogue, now: i64) -> bool {
    cat.meta(RAN_AT).and_then(|v| v.parse::<i64>().ok()).is_none_or(|at| now - at >= DAY || at - now > DAY)
}

/// Whether the forgetting of records waits at `now` (Z9): a pass more than `LATE` after the last makes it wait a whole month of
/// re-reads from now (`REREAD_MONTH`), as the re-read has fallen behind and what it has not come to again would look unseen; a
/// wait already there is lengthened, never cut short, but to a month from now at most (U9: one noted by a clock that ran ahead
/// would otherwise hold for as long as it ran ahead). Noted in the catalogue (`WAITS_UNTIL`). Before the pass is noted. Blocking.
fn forgetting_waits(cat: &Catalogue, now: i64) -> bool {
    let noted = |key: &str| cat.meta(key).and_then(|v| v.parse::<i64>().ok());
    let was = noted(WAITS_UNTIL).unwrap_or(0);
    let mut until = was.min(now + REREAD_MONTH);
    if noted(RAN_AT).is_some_and(|at| now - at > LATE) {
        until = until.max(now + REREAD_MONTH);
    }
    if until != was {
        cat.set_meta(WAITS_UNTIL, &until.to_string());
    }
    now < until
}

/// What keeps a record not had from outside the catalogue, however long nobody saw it: every request's record, whatever its
/// status (`UserData::request_records`), every record on Soulseek's list, and, as an artist is kept (`protected_artists`, Z5),
/// anything the user data names it in (`UserData::records_named`: a heart, plays, a rating, words, tags) and the stores in the
/// data folder `data` (`stores_name`). Blocking.
pub fn protected(ud: &UserData, data: Option<&std::path::Path>, soulseek: &SoulseekList) -> Result<BTreeSet<i64>> {
    let mut kept = protected_here(ud, data)?;
    kept.extend(soulseek.item_records());
    Ok(kept)
}

/// The artists Cratarr's own library credits (`Library::artists_credited`: a track's credit is held there alone), where they can
/// be trusted to keep every artist a track credits (W2): the library built whole at its layout (`Library::built`), and crediting
/// someone while the catalogue holds live tracks (a build that read no rows, every library off at that moment, credits nobody).
/// None: no artist is forgotten this pass. Blocking.
fn credits_kept(library: &cratarr_index::serve::library::Library, catalogue: &Catalogue) -> Result<Option<BTreeSet<i64>>> {
    if !library.built() {
        return Ok(None);
    }
    let credited = library.artists_credited()?;
    Ok((!credited.is_empty() || !catalogue.holds_live_tracks()?).then_some(credited))
}

/// What keeps a record not had, as Records' handle reads it (`services::Protected`): `protected`, of one server's user data, data
/// folder and Soulseek list. Made once by the top, with the list Soulseek's fetching changes.
pub struct Kept {
    userdata: Arc<UserData>,
    data: Option<std::path::PathBuf>,
    soulseek: Arc<SoulseekList>,
}

impl Kept {
    /// What keeps a record on `served`, `soulseek` its list.
    pub fn of(served: &Serve, soulseek: Arc<SoulseekList>) -> Arc<Self> {
        Arc::new(Self { userdata: served.userdata.clone(), data: served.data_dir.clone(), soulseek })
    }
}

impl cratarr_discography::serve::services::Protected for Kept {
    fn protected_records(&self) -> Result<BTreeSet<i64>> {
        protected(&self.userdata, self.data.as_deref(), &self.soulseek)
    }

    /// Soulseek's list alone can lack what it held (`SoulseekList::lacks`): a store that cannot be read is an error.
    fn protects_more(&self) -> Option<&'static str> {
        self.soulseek.lacks()
    }
}

/// What keeps an artist with no record from outside the catalogue (RT01b): a track's credit (`credited`, what Cratarr's own library
/// credits, and what a live track's files out of its sight credit, `credited_aside`), anything the user data names them in
/// (`UserData::artists_named`), and the stores in the data folder (`stores_name`). Blocking.
fn protected_artists(catalogue: &Catalogue, userdata: &UserData, data_dir: Option<&std::path::Path>, credited: BTreeSet<i64>) -> Result<BTreeSet<i64>> {
    let mut kept = userdata.artists_named()?;
    kept.extend(credited);
    kept.extend(credited_aside(catalogue)?);
    kept.extend(stores_name(data_dir, |text| cratarr_domain::ids::served::artists_named(text).collect())?);
    Ok(kept)
}

/// The labels kept by what names them by their id (LBL.9, T-DC3-33): the user data (a heart, an Out entry, a crate condition, a
/// preference) and the stores beside it (a kept item, a playlist's crate). The references a label holds keep nothing. Blocking.
fn protected_labels(userdata: &UserData, data_dir: Option<&std::path::Path>) -> Result<BTreeSet<i64>> {
    let mut kept = userdata.labels_named()?;
    kept.extend(stores_name(data_dir, |text| cratarr_domain::ids::served::labels_named(text).collect())?);
    Ok(kept)
}

/// The artists a live track's files out of the library's sight credit (RF16, the review of run 13, SA1): in a trash (an Undo can bring
/// them back), in a parked library (it comes back as itself, A3), or gone a while; a build leaves them out, so the library's credits
/// lack their guests. Each file's artists as the library credits them (`artists` else `artist`, `albumartists` else `albumartist`,
/// through the rules' values), by their key. Blocking.
fn credited_aside(catalogue: &Catalogue) -> Result<BTreeSet<i64>> {
    let files = catalogue.artist_tags_set_aside()?;
    if files.is_empty() {
        return Ok(BTreeSet::new());
    }
    let (rules, known) = (catalogue.folder_rules(), catalogue.artist_ids()?);
    let mut kept = BTreeSet::new();
    for (folder, tags) in &files {
        let all = |key: &str| tags.iter().filter(|(k, _)| k == key).map(|(_, v)| v.clone()).collect::<Vec<String>>();
        for (list, one) in [("artists", "artist"), ("albumartists", "albumartist")] {
            let from = if all(list).is_empty() { one } else { list };
            for name in rules.values(FolderKey::of_row(*folder), from, &all(from)) {
                if let Some(id) = known.get(&cratarr_domain::identity::artist_key(&name)) {
                    kept.insert(*id);
                }
            }
        }
    }
    Ok(kept)
}

/// What the day's re-read came to (RT01c), by (artist, source): the lists read, and those it could not read (failed, switched
/// off, the background paused), whose artist's records not had it kept seen instead.
#[derive(Debug, Default, PartialEq)]
pub struct Reread {
    pub read: Vec<(i64, &'static str)>,
    pub kept_seen: Vec<(i64, &'static str)>,
}

/// What a pass came to: the day's re-read (RT01c), whether the forgetting of records waited (Z9), and what it let go of: the
/// records not had (RT01), their kept lists and the artists left with nothing (RT01b), and the labels' rows read thirty days ago
/// (C56); and whether the artists waited for the library (W2, `credits_kept`).
#[derive(Debug, Default, PartialEq)]
pub struct Passed {
    pub reread: Reread,
    pub waits: bool,
    /// Why the records and their kept lists waited for Soulseek's list, where they did (P7).
    pub list_waits: Option<&'static str>,
    pub records: Vec<i64>,
    pub lists: usize,
    pub artists: Vec<ArtistId>,
    pub artists_wait: bool,
    pub label_rows: usize,
    /// The artists' list rows their lists last named six months ago, let go of (ENT.14 (e), RT01).
    pub artist_rows: usize,
    /// The labels kept by nothing, forgotten (LBL.9).
    pub labels: Vec<i64>,
}

/// What the day's pass reads and writes, of one server.
#[derive(Clone)]
pub struct Forgetting {
    library: Arc<cratarr_index::serve::library::Library>,
    catalogue: Arc<Catalogue>,
    userdata: Arc<UserData>,
    /// The data folder, whose stores name records and artists too.
    data_dir: Option<std::path::PathBuf>,
    outside: Arc<cratarr_outside::app::outside::Outside>,
    /// Records' handle: it says what may not be let go of, and is told the re-reads' ends.
    records: Arc<DiscographyDb>,
}

impl Forgetting {
    pub fn of(served: &Serve, records: Arc<DiscographyDb>) -> Self {
        let (library, catalogue, userdata) = (served.library.clone(), served.catalogue().clone(), served.userdata.clone());
        Self { library, catalogue, userdata, data_dir: served.data_dir.clone(), outside: served.outside.clone(), records }
    }
}

/// The day's re-read of the library artists' lists (RT01c, F3), paced: the thirtieth of them come to longest ago
/// (`Catalogue::rereads_due`), one artist at a time, each due source in turn, behind any page's question to MusicBrainz
/// (`musicbrainz::behind`) and in the source's one turn (`discover::reread_one`). A list it cannot read (the read fails or runs
/// past the cut, the source is switched off or not among `sources`, the background is paused) keeps the artist's records not
/// had seen at `now` instead, so an outage, a switch or a pause never makes an album forgotten. A library artist that the lists
/// read now do not know (Z4: one only Bandcamp knows, whose list it never reads) has their records only Bandcamp knows seen at
/// `now`, as a list that knows them sees them (`discover::read_one`). Each is come to again a month later, whatever came of it.
/// One re-read at a time in the process.
#[allow(clippy::await_holding_invalid_type, reason = "retention: one pass at a time")]
async fn reread(parts: &Forgetting, sources: &[Arc<dyn ArtistList>], paused: fn() -> bool, now: i64, by: cratarr_outside::app::outside::By) -> Result<Reread> {
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one = ONE.lock().await;
    let cat = &parts.catalogue;
    let c = cat.clone();
    let batch = cratarr_core::run::spawn_blocking(move || c.rereads_due(now)).await??;
    let begun_for = BegunFor { userdata: parts.userdata.clone(), records: parts.records.clone() };
    let mut done = Reread::default();
    for (artist, due_at) in batch {
        let c = cat.clone();
        let Some((name, refs)) = cratarr_core::run::spawn_blocking(move || c.artist_known(ArtistId::from_raw(artist))).await?? else { continue };
        let asked = ArtistAsked::of(artist, name, refs);
        // Whether a list read now knew them, and whether one did not (Z4).
        let (mut known, mut unknown) = (false, false);
        for source in due_at {
            let readable = sources.iter().find(|s| s.source() == source).filter(|s| s.on() && !paused());
            let read = match readable {
                Some(s) => match cratarr_discover::app::discover::reread_one(cat, Some(&begun_for), &asked, s.as_ref(), by.clone()).await {
                    Ok(true) => {
                        known = true;
                        true
                    }
                    Ok(false) => {
                        unknown = true;
                        true
                    }
                    Err(e) => {
                        tracing::info!(target: "discover", artist, source, "an artist's list not read again: {e:#}");
                        false
                    }
                },
                None => false,
            };
            let c = cat.clone();
            cratarr_core::run::spawn_blocking(move || -> Result<()> {
                if !read {
                    c.file().write_blocking(|cat_tx| c.artist_records_seen(cat_tx, ArtistId::from_raw(artist), now))?;
                }
                c.file().write_blocking(|cat_tx| c.reread_tried(cat_tx, ArtistId::from_raw(artist), source, now))
            })
            .await??;
            if read { done.read.push((artist, source)) } else { done.kept_seen.push((artist, source)) }
        }
        // Z4: no list read now knows them: their records only Bandcamp knows (or no source) seen all the same, so a library artist
        // only Bandcamp knows keeps what their page's Bandcamp list showed. One a list knows had them seen by it.
        if unknown && !known {
            let c = cat.clone();
            cratarr_core::run::spawn_blocking(move || c.file().write_blocking(|cat_tx| c.bandcamp_only_seen(cat_tx, ArtistId::from_raw(artist), now))).await??;
        }
    }
    Ok(done)
}

/// The day's pass at `now`, where due (`due`): the library artists' lists read again first (`reread`, RT01c), so what it reads
/// counts as seen; then what keeps a record and an artist gathered, the records nothing keeps forgotten (but while the forgetting
/// waits after a long gap, `forgetting_waits`, Z9), the kept lists let go of, the artists left with nothing forgotten (but while
/// Cratarr's own library's credits cannot be trusted, `credits_kept`, W2), the labels' rows read thirty days ago let go of (C56),
/// and the pass's time written. What it came to; None: not due.
pub async fn pass(parts: Forgetting, now: i64, job: cratarr_core::run::job::Job) -> Result<Option<Passed>> {
    let discogs = cratarr_records::app::discogs::Discogs::with(parts.userdata.clone());
    pass_reading(parts, now, &cratarr_discover::app::discover::reread_sources(&discogs), cratarr_store::app::switches::background_paused, job).await
}

/// `pass`, reading by `sources` and pausing by `paused`: the server's own, or a test's.
async fn pass_reading(parts: Forgetting, now: i64, sources: &[Arc<dyn ArtistList>], paused: fn() -> bool, job: cratarr_core::run::job::Job) -> Result<Option<Passed>> {
    let cat = parts.catalogue.clone();
    let c = cat.clone();
    if !cratarr_core::run::spawn_blocking(move || due(&c, now)).await? {
        return Ok(None);
    }
    let c = cat.clone();
    let waits = cratarr_core::run::spawn_blocking(move || {
        // ART-5: the artists their records name are linked before their lists are read again, by the ids.
        match c.link_by_records(None) {
            Ok(0) => {}
            Ok(ids) => tracing::info!(target: "library", ids, "artists linked by the records here"),
            Err(e) => tracing::warn!(target: "library", "the artists' records not read for who they are: {e:#}"),
        }
        forgetting_waits(&c, now)
    })
    .await?;
    // Background work: the pause holds its questions (OS2).
    let reread = reread(&parts, sources, paused, now, cratarr_outside::app::outside::By::background(&parts.outside, &job)).await?;
    let done = cratarr_core::run::spawn_blocking(move || -> Result<Passed> {
        let Forgetting { library, userdata, data_dir, records: handle, .. } = parts;
        // What keeps a record, as the top gathers it (Records' handle), Soulseek's list among it: where it cannot be read, nothing goes.
        let kept = handle.protected_records()?;
        // An empty answer is not the whole of it: while Soulseek's list lacks what it held (P7), no record goes, nor a kept list, which
        // its items are judged by.
        let list_waits = handle.protects_more();
        let records = if waits || list_waits.is_some() { Vec::new() } else { cat.file().write_blocking(|cat_tx| cat.forget_quiet(cat_tx, now, &kept))? };
        let lists = if list_waits.is_some() { 0 } else { cat.file().write_blocking(|cat_tx| cat.forget_quiet_lists(cat_tx, now, &kept))? };
        let credited = credits_kept(&library, &cat)?;
        let artists_wait = credited.is_none();
        let artists = match credited {
            Some(credited) => {
                let artists_kept = protected_artists(&cat, &userdata, data_dir.as_deref(), credited)?;
                cat.file().write_blocking(|cat_tx| cat.forget_quiet_artists(cat_tx, now, &artists_kept))?.into_iter().map(ArtistId::from_raw).collect()
            }
            None => Vec::new(),
        };
        if !artists.is_empty() {
            // The library's names without theirs: a name credited again is given a new id, never one forgotten.
            library.set_artists(cat.artist_ids()?);
        }
        let label_rows = cat.file().write_blocking(|cat_tx| cat.forget_label_rows(cat_tx, now))?;
        let artist_rows = cat.forget_quiet_rows(now, &job)?;
        // LBL.9 (T-DC3-33): a label kept by nothing (no record tied, nothing the user data or a store names by its id) a day on.
        let labels_kept = protected_labels(&userdata, data_dir.as_deref())?;
        let labels = cat.file().write_blocking(|cat_tx| cat.forget_quiet_labels(cat_tx, now, &labels_kept))?;
        cat.set_meta(RAN_AT, &now.to_string());
        Ok(Passed { reread, waits, list_waits, records, lists, artists, artists_wait, label_rows, artist_rows, labels })
    })
    .await??;
    if done.waits {
        tracing::info!(target: "library", "records not had: none forgotten until a month of re-reads has passed, the last pass long ago");
    }
    if let Some(why) = done.list_waits {
        tracing::info!(target: "library", "records not had: none forgotten while {why}");
    }
    if done.artists_wait {
        tracing::info!(target: "library", "artists: none forgotten until the library is built");
    }
    if !done.reread.read.is_empty() || !done.reread.kept_seen.is_empty() {
        tracing::info!(target: "library", read = done.reread.read.len(), kept_seen = done.reread.kept_seen.len(), "the library's artists' lists read again, a month's share");
    }
    if !done.records.is_empty() {
        tracing::info!(target: "library", count = done.records.len(), "records not had that no list showed and nobody opened for six months forgotten");
    }
    if done.lists > 0 {
        tracing::info!(target: "library", count = done.lists, "kept lists of records not had, unopened for thirty days, let go of");
    }
    if !done.artists.is_empty() {
        tracing::info!(target: "library", count = done.artists.len(), "artists left with nothing forgotten");
    }
    if done.label_rows > 0 {
        tracing::info!(target: "library", count = done.label_rows, "labels' rows read thirty days ago let go of");
    }
    if done.artist_rows > 0 {
        tracing::info!(target: "library", count = done.artist_rows, "artists' list rows no list named for six months let go of");
    }
    if !done.labels.is_empty() {
        tracing::info!(target: "library", count = done.labels.len(), "labels kept by nothing forgotten");
    }
    Ok(Some(done))
}

/// The pass as a schedule on the runner (SCENARIOS-RN2 RN2.1): looked at hourly, from ten minutes after the start.
pub const KIND: &str = "retention";
pub const EVERY: std::time::Duration = std::time::Duration::from_secs(3600);

/// The pass looked at hourly, from ten minutes after the start (the start's own work first), run where due: a schedule on the
/// runner (SCENARIOS-RN2 RN2.1), its round a job only where the pass is due (`due`). Started once Soulseek's list is read
/// (`soulseek::start`), whose items keep their records, and the catalogue attached; one schedule of its kind, so there is one
/// re-reader.
pub fn start(parts: Forgetting) {
    let round_due = move || {
        let parts = parts.clone();
        async move {
            let (cat, now) = (parts.catalogue.clone(), cratarr_core::app::moment::now_secs());
            cratarr_core::run::spawn_blocking(move || due(&cat, now)).await.ok()?.then(|| (KIND.to_string(), parts))
        }
    };
    let work = |parts: Forgetting, running: Arc<cratarr_runner::Running>| async move {
        if let Err(e) = pass(parts, cratarr_core::app::moment::now_secs(), *running.job()).await {
            tracing::warn!(target: "library", "records not had: the forgetting did not run: {e:#}");
        }
        Ok(())
    };
    let when = cratarr_runner::When::every(EVERY).first(std::time::Duration::from_secs(600));
    if let Err(e) = cratarr_runner::runner().every_with(KIND, when, round_due, work) {
        tracing::debug!(target: "library", "records not had: {e}");
    }
}

/// Test helpers, for this module's tests and those moved up to the crates above (SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use cratarr_requests::app::retention::testing::NOW;
    use cratarr_discography::serve::served_library::ServedLibrary;
    use cratarr_catalogue::catalogue_ext::CatalogueTracks;
    use cratarr_discography::discography_catalogue::CatalogueArtists;

    pub const MONTH: i64 = 30 * 86_400;

    /// A record not had of `title`, last seen seven months before `NOW`.
    pub fn unseen(cat: &Catalogue, title: &str) -> i64 {
        let record = cat.record_for_tests(title, 0);
        cat.db_for_tests().execute("UPDATE records SET seen_at = ?2 WHERE id = ?1", rusqlite::params![record, NOW - 7 * MONTH]).unwrap();
        record
    }

    /// Cratarr's own library built from its catalogue, as a start's check builds it (`Library::change`, `settle_and_build`).
    pub fn build(served: &Serve) {
        let rules = cratarr_store::catalogue::normalise::FolderRules::default();
        let (_, print) = served.library.change(served.catalogue(), &rules).unwrap();
        crate::app::app_catalogue::record_glue::settle_and_build(&served.library, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()), served.catalogue(), &rules, &print).unwrap();
    }

    /// `quiet_pass` on a runtime of its own, on this thread, and what it logged (`diagnostics::logged_lines`).
    pub fn logged_pass(served: &Arc<Serve>, now: i64) -> (Passed, Vec<String>) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let mut done = None;
        let lines = cratarr_core::diagnostics::testing::logged_lines(|| done = runtime.block_on(quiet_pass(served, now)));
        (done.expect("due"), lines)
    }

    /// A pass that reads no list (no source given, nothing paused): what is due to be read again keeps its records seen.
    pub async fn quiet_pass(served: &Arc<Serve>, now: i64) -> Option<Passed> {
        pass_reading(Forgetting::of(served, crate::app::discography_db::testing::of(served)), now, &[], || false, cratarr_core::run::job::Job::for_tests()).await.unwrap()
    }

    pub fn shores(dir: &std::path::Path, floor: i64) -> Shores {
        rusqlite::Connection::open(dir.join("library.sqlite"))
            .unwrap()
            .execute_batch("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL); INSERT INTO meta VALUES ('built_from', 'an older layout'); PRAGMA user_version = 1;")
            .unwrap();
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![std::path::PathBuf::from("/music")]).unwrap());
        cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, floor)).unwrap();
        cat.execute_for_tests(&format!(
            "INSERT INTO files (folder, rel, size, mtime, state, format, bitrate, duration_ms, came) VALUES
               (0, '{}', 24000000, 1760000000, 1, 'FLAC', 900, 200000, 1760000000), (0, '{}', 24001000, 1760000000, 1, 'FLAC', 900, 210000, 1760000000)",
            SHORES[0], SHORES[1]
        ));
        let album = [("album", "Both Shores"), ("albumartist", "Salt Meridian")];
        cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), SHORES[0], &[("title", "Low Bank"), ("artist", "Salt Meridian"), ("tracknumber", "1"), album[0], album[1]]);
        cat.tag_for_tests(
            cratarr_domain::ids::FolderKey::of_row(0),
            SHORES[1],
            &[("title", "Far Bank"), ("artist", "Salt Meridian feat. Ferro Lane"), ("artists", "Salt Meridian"), ("artists", "Ferro Lane"), ("tracknumber", "2"), album[0], album[1]],
        );
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let [salt, ferro, nobody, old] = ["Salt Meridian", "Ferro Lane", "Nobody", "Old Lane"].map(|n| cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, n)).unwrap());
        {
            let db = cat.db_for_tests();
            db.execute("UPDATE artists SET born = ?1", [BORN]).unwrap();
            db.execute("UPDATE artists SET born = ?2 WHERE id = ?1", rusqlite::params![old, NOW - MONTH]).unwrap();
            db.execute("INSERT INTO artists_bare (artist, since) VALUES (?1, ?2)", rusqlite::params![old, NOW - DAY]).unwrap();
        }
        let quiet = unseen(&cat, "Undertow");
        let served = Serve::open_on(Some(dir), &|_| None, cat.clone()).unwrap();
        Shores { served, cat, salt, ferro, nobody, old, quiet }
    }

    /// P2's library (W2): Music holds Both Shores by Salt Meridian, its second track featuring Ferro Lane; Salt Meridian, Ferro Lane
    /// and Nobody (credited nowhere, named by nothing) born three days before `NOW`, and Old Lane whose last credit went the day
    /// before `NOW`; none credited on a record (before P3); a record not had unseen for seven months, nothing keeping it. Cratarr's
    /// own library in `dir`, where one of another layout was built (a layout change: its tables dropped at open), not built since.
    pub struct Shores {
        pub served: Arc<Serve>,
        pub cat: Arc<Catalogue>,
        pub salt: i64,
        pub ferro: i64,
        pub nobody: i64,
        pub old: i64,
        pub quiet: i64,
    }

    /// Both Shores' two files in Music.
    pub const SHORES: [&str; 2] = ["Salt Meridian/Both Shores (2020)/01 Low Bank.flac", "Salt Meridian/Both Shores (2020)/02 Far Bank.flac"];

    /// P2's day: three days before `NOW`.
    pub const BORN: i64 = NOW - 3 * DAY;
}

#[cfg(test)]
mod tests {
    use cratarr_domain::ids::AccountId;
    use super::*;
    use super::testing::*;
    use cratarr_domain::ids::served as ids;
            use cratarr_base::app::retention_base::unknown_artist;
    use super::testing::{BORN, SHORES, Shores, build, logged_pass, quiet_pass, shores};
    use crate::app::discography_db::testing::of as handle_of;
    use cratarr_requests::app::retention::testing::data_dir;
    use cratarr_requests::app::retention::testing::references;
    use cratarr_requests::app::retention::testing::tide_tables;
    use cratarr_requests::app::retention::testing::FERRO_ID;
    use cratarr_requests::app::requests_data::UserDataRequests;
    use cratarr_requests::app::retention::testing::NOW;
    use crate::app::app_library::AppLibrary;
    use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueTracks};
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueArtistLists, CatalogueLabels, CatalogueReferences, CatalogueTracklists, CatalogueRecordRows, CatalogueForgetting};
    use cratarr_discography::serve::served_library::ServedLibrary;
    use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
    use crate::app::app_data::AppData;
    use cratarr_listening::app::listening_data::UserDataAnnotations;

    /// Cratarr's own library, in `dir` where given (else in memory), its catalogue in memory with ids of its own above `floor`:
    /// Soulseek's list is one to the process, other tests' items on it.
    fn served(dir: Option<&std::path::Path>, floor: i64) -> Arc<Serve> {
        let cat = Arc::new(cratarr_discography::discography_catalogue::testing::open_with_owed(None, Vec::new()).unwrap());
        cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, floor)).unwrap();
        let served = Serve::open_on(dir, &|_| None, cat).unwrap();
        served
    }

    /// Every artist made so far born a month before `NOW`, whatever the real clock says (Z7: `artist_for` gives them its now, and
    /// from mid-January 2027 that is within a day of `NOW`).
    fn born_a_month_before(cat: &Catalogue) {
        cat.db_for_tests().execute("UPDATE artists SET born = ?1", [NOW - MONTH]).unwrap();
    }

    /// What the pass says while the artists wait for the library (W2).
    const ARTISTS_WAIT: &str = "library: artists: none forgotten until the library is built";

    fn count(cat: &Catalogue, sql: &str) -> i64 {
        cat.db_for_tests().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn bare(cat: &Catalogue) -> Vec<(i64, i64)> {
        let db = cat.db_for_tests();
        let mut st = db.prepare("SELECT artist, since FROM artists_bare ORDER BY artist").unwrap();
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect()
    }

    /// P2.1 (W2): Cratarr's own library of another layout, its tables dropped at open and not built since: the pass forgets no
    /// artist (no tombstone, no row gone, no day's grace changed) and says so once, while the record not had goes as RT01 says and
    /// the pass is noted: only the artists wait.
    #[test]
    fn an_unbuilt_library_forgets_no_artist() {
        let dir = data_dir("unbuilt");
        let s = shores(&dir, 95_100);
        assert!(!s.served.library.built(), "a layout change: not built");
        let (before, was_bare) = (count(&s.cat, "SELECT count(*) FROM artists"), bare(&s.cat));
        let (done, lines) = logged_pass(&s.served, NOW);
        assert!(done.artists.is_empty() && done.artists_wait, "{done:?}");
        assert_eq!(count(&s.cat, "SELECT count(*) FROM artists"), before, "every artist's row kept");
        assert_eq!(count(&s.cat, "SELECT count(*) FROM forgotten WHERE subject LIKE 'ar-%'"), 0, "no artist's tombstone");
        assert_eq!(bare(&s.cat), was_bare, "no day's grace changed");
        assert_eq!(lines.iter().filter(|l| *l == ARTISTS_WAIT).count(), 1, "said once: {lines:#?}");
        assert_eq!(done.records, [s.quiet], "the records not had go as before");
        assert_eq!(s.cat.meta(RAN_AT), Some(NOW.to_string()), "the pass noted");
        drop(s);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// P2.2 (W2): P2.1's library built after its pass: a day on, a track's credit keeps Ferro Lane, Salt Meridian is kept, and
    /// Nobody goes, his day counted from when he was made (the pass that waited gave him none), with Old Lane, whose last credit went
    /// two days before.
    #[test]
    fn after_the_build_the_credits_keep_and_the_rest_go() {
        let dir = data_dir("built-after");
        let s = shores(&dir, 95_200);
        assert!(logged_pass(&s.served, NOW).0.artists_wait);
        build(&s.served);
        assert!(s.served.library.built());
        let (done, lines) = logged_pass(&s.served, NOW + DAY);
        assert!(!done.artists_wait && !lines.iter().any(|l| l == ARTISTS_WAIT), "{lines:#?}");
        assert_eq!(done.artists, [s.nobody, s.old].map(ArtistId::from_raw), "those with nothing");
        assert_eq!(s.cat.forgotten_at(&ids::artist(s.nobody)).unwrap(), Some(NOW + DAY), "his tombstone");
        for kept in [s.ferro, s.salt] {
            assert_eq!(count(&s.cat, &format!("SELECT count(*) FROM artists WHERE id = {kept}")), 1, "{kept} kept");
        }
        assert!(s.served.library.artists_credited().unwrap().contains(&s.ferro), "a track's credit");
        drop(s);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Both Shores' two files in catalogue folder `folder`, tagged as `shores` tags them: its second track featuring Ferro Lane.
    fn both_shores_in(cat: &Catalogue, folder: i64) {
        cat.execute_for_tests(&format!(
            "INSERT INTO files (folder, rel, size, mtime, state, format, bitrate, duration_ms, came) VALUES
               ({folder}, '{}', 24000000, 1760000000, 1, 'FLAC', 900, 200000, 1760000000), ({folder}, '{}', 24001000, 1760000000, 1, 'FLAC', 900, 210000, 1760000000)",
            SHORES[0], SHORES[1]
        ));
        let album = [("album", "Both Shores"), ("albumartist", "Salt Meridian")];
        cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(folder), SHORES[0], &[("title", "Low Bank"), ("artist", "Salt Meridian"), ("tracknumber", "1"), album[0], album[1]]);
        cat.tag_for_tests(
            cratarr_domain::ids::FolderKey::of_row(folder),
            SHORES[1],
            &[("title", "Far Bank"), ("artist", "Salt Meridian feat. Ferro Lane"), ("artists", "Salt Meridian"), ("artists", "Ferro Lane"), ("tracknumber", "2"), album[0], album[1]],
        );
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
    }

    /// RF16 (SA1), a parked library (A3: it comes back as itself): Both Shores lies in a second library, taken out of use (out of
    /// Settings, or not there at a start with its mount not up); Music, still built, credits Glass Harbour. The day's pass keeps Ferro
    /// Lane and Salt Meridian, and the library brought back credits them as themselves, Ferro Lane's reference kept.
    #[test]
    fn a_guest_of_a_parked_library_is_kept_for_its_return() {
        let dir = data_dir("guest-parked");
        let (music, second) = (std::path::PathBuf::from("/music"), std::path::PathBuf::from("/second-rf16"));
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![music.clone(), second.clone()]).unwrap());
        cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, 95_700)).unwrap();
        tide_tables(&cat, 0);
        both_shores_in(&cat, 1);
        let [salt, ferro, nobody] = ["Salt Meridian", "Ferro Lane", "Nobody"].map(|n| cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, n)).unwrap());
        cat.db_for_tests().execute("UPDATE artists SET born = ?1", [BORN]).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::artist(ferro), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", FERRO_ID), "files")).unwrap();
        let served = Serve::open_on(Some(&dir), &|_| None, cat.clone()).unwrap();
        served.library.set_kinds(vec![(0, cratarr_domain::settings::LibraryKind::Main), (1, cratarr_domain::settings::LibraryKind::Main)]);
        build(&served);
        assert!(served.library.artists_credited().unwrap().contains(&ferro));
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![music.clone()])).unwrap();
        build(&served);
        let credited = served.library.artists_credited().unwrap();
        assert!(!credited.contains(&ferro) && !credited.is_empty(), "parked: left out of the build, which credits Glass Harbour: {credited:?}");
        let (done, _) = logged_pass(&served, NOW);
        assert!(!done.artists_wait && done.artists.contains(&ArtistId::from_raw(nobody)), "the pass forgets: {done:?}");
        for (artist, name) in [(ferro, "Ferro Lane"), (salt, "Salt Meridian")] {
            assert!(!done.artists.contains(&ArtistId::from_raw(artist)), "{name} kept: {done:?}");
            assert!(cat.forgotten_at(&ids::artist(artist)).unwrap().is_none(), "{name}: no tombstone");
        }
        assert_eq!(references(&cat, ferro), 1, "no reference deleted");
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![music, second])).unwrap();
        build(&served);
        let credited = served.library.artists_credited().unwrap();
        assert!(credited.contains(&ferro) && credited.contains(&salt), "back, credited as themselves: {credited:?}");
        assert_eq!((cat.artist_of("Ferro Lane").unwrap(), cat.artist_of("Salt Meridian").unwrap()), (Some(ferro), Some(salt)), "the same ids");
        drop((served, cat));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// P2.3 (W2): a restart with the library built before and no file changed builds nothing, and the pass forgets all the same:
    /// "no build in this start" is not "not built".
    #[test]
    fn a_restart_with_the_library_built_lets_the_pass_forget() {
        let dir = data_dir("restarted");
        let Shores { served, cat, salt, ferro, nobody, .. } = shores(&dir, 95_300);
        build(&served);
        drop(served);
        let served = Serve::open_on(Some(&dir), &|_| None, cat.clone()).unwrap();
        assert_eq!(served.library.change(&cat, &cratarr_store::catalogue::normalise::FolderRules::default()).unwrap().0, cratarr_index::serve::library::Change::None, "nothing to build");
        let (done, _) = logged_pass(&served, NOW);
        assert!(!done.artists_wait);
        assert!(done.artists.contains(&ArtistId::from_raw(nobody)), "Nobody forgotten: {done:?}");
        assert!(!done.artists.contains(&ArtistId::from_raw(ferro)) && !done.artists.contains(&ArtistId::from_raw(salt)), "{done:?}");
        drop((served, cat));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// P2.4 (W2): built, but crediting nobody (a build that read no rows: every library off at that moment) while the catalogue
    /// holds live tracks: no artist forgotten, and the pass says so; a new install, no live track and no credit: forgotten as RT01
    /// says, nothing to keep them.
    #[test]
    fn empty_credits_with_live_tracks_forget_no_artist() {
        let off = served(None, 95_400);
        let cat = off.catalogue().clone();
        cat.record_for_tests("Two Rooms", 2);
        let nobody = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Nobody")).unwrap();
        born_a_month_before(&cat);
        build(&off);
        assert!(off.library.built() && off.library.artists_credited().unwrap().is_empty() && cat.holds_live_tracks().unwrap());
        let (done, lines) = logged_pass(&off, NOW);
        assert!(done.artists.is_empty() && done.artists_wait, "{done:?}");
        assert_eq!(lines.iter().filter(|l| *l == ARTISTS_WAIT).count(), 1, "{lines:#?}");
        assert!(cat.forgotten_at(&ids::artist(nobody)).unwrap().is_none());

        let new = served(None, 95_500);
        let cat = new.catalogue().clone();
        let nobody = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Nobody")).unwrap();
        born_a_month_before(&cat);
        build(&new);
        let (done, lines) = logged_pass(&new, NOW);
        assert_eq!((done.artists, done.artists_wait), (vec![ArtistId::from_raw(nobody)], false), "nothing to keep them");
        assert!(!lines.iter().any(|l| l == ARTISTS_WAIT), "{lines:#?}");
    }

    /// P2.5 (W2, W3): day one: 0.16's data, its had records' files tagged in production's shapes, one track crediting a guest, and
    /// Nobody, on FX18 (a data folder as 0.18.12 leaves it), its records credited; no library.sqlite. The first pass, before any build,
    /// forgets no artist: the album artists are credited on their records (P3), the guest kept by the guard. Built, a pass a day on
    /// forgets those with nothing alone, Nobody among them and the guest not.
    #[test]
    fn day_one_forgets_no_artist_of_the_library() {
        let d = data_dir("day-one");
        cratarr_discography::discography_catalogue::records::data_0_18(&d).unwrap();
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(Some(&d.join("catalogue.sqlite")), vec![std::path::PathBuf::from("/music"), std::path::PathBuf::from(cratarr_base::fixtures_base::BOB_OWN)]).unwrap());
        cratarr_base::fixtures_base::tag_0_16_shapes(&cat);
        let own = cat.folders().id_of(std::path::Path::new(cratarr_base::fixtures_base::BOB_OWN)).unwrap();
        let kinds = vec![(0, cratarr_domain::settings::LibraryKind::Main), (own.number(), cratarr_domain::settings::LibraryKind::Own)];
        let [guest, nobody] = ["Ferro Lane", "Nobody"].map(|n| cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, n)).unwrap());
        born_a_month_before(&cat);
        let glass = cat.artist_of("Glass Harbour").unwrap().unwrap();
        assert_eq!(count(&cat, &format!("SELECT count(*) FROM record_artists WHERE record = 1 AND artist = {glass} AND position = 0")), 1, "P3: credited");
        assert!(!d.join("library.sqlite").exists());
        let served = Serve::open_on(Some(&d), &|_| None, cat.clone()).unwrap();
        served.library.set_kinds(kinds);

        let (done, _) = logged_pass(&served, NOW);
        assert!(done.artists.is_empty() && done.artists_wait, "{done:?}");
        assert_eq!(count(&cat, "SELECT count(*) FROM forgotten WHERE subject LIKE 'ar-%'"), 0, "no artist's tombstone on day one");

        build(&served);
        let credited = served.library.artists_credited().unwrap();
        assert!(credited.contains(&guest), "the guest's track credits them");
        let named = served.userdata.artists_named().unwrap();
        let nothing: Vec<i64> = {
            let db = cat.db_for_tests();
            let mut st = db
                .prepare(
                    "SELECT a.id FROM artists a WHERE NOT EXISTS (SELECT 1 FROM record_artists r WHERE r.artist = a.id)
                       AND NOT EXISTS (SELECT 1 FROM \"references\" f WHERE f.subject = 'ar-' || a.id AND (f.how = 'hand' OR f.confirmed = 1))
                       AND a.id NOT IN (SELECT id FROM artist_moved) ORDER BY a.id",
                )
                .unwrap();
            st.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).filter(|a| !credited.contains(a) && !named.contains(a)).collect()
        };
        assert!(nothing.contains(&nobody) && !nothing.contains(&guest), "{nothing:?}");
        let (done, _) = logged_pass(&served, NOW + DAY);
        assert_eq!(done.artists, nothing.iter().copied().map(ArtistId::from_raw).collect::<Vec<_>>(), "those with nothing, and no other");
        let gone: Vec<String> = {
            let db = cat.db_for_tests();
            let mut st = db.prepare("SELECT subject FROM forgotten WHERE subject LIKE 'ar-%' ORDER BY subject").unwrap();
            st.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
        };
        let mut expected: Vec<String> = nothing.iter().map(|a| ids::artist(*a)).collect();
        expected.sort();
        assert_eq!(gone, expected);
        drop((served, cat));
        std::fs::remove_dir_all(&d).ok();
    }

    /// `count` library artists (`Artist <n>`), each credited first on a had record of their own.
    fn library_artists(cat: &Catalogue, count: usize) -> Vec<i64> {
        (0..count)
            .map(|n| {
                let (artist, record) = (cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, &format!("Artist {n}"))).unwrap(), cat.record_for_tests(&format!("Album {n}"), 1));
                cat.db_for_tests().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", rusqlite::params![record, artist]).unwrap();
                artist
            })
            .collect()
    }

    /// A list source of the test's own: who it was asked for, in turn; it knows nobody, or it fails.
    struct Stub {
        source: &'static str,
        fails: bool,
        asked: std::sync::Mutex<Vec<i64>>,
    }

    impl ArtistList for Stub {
        fn source(&self) -> &'static str {
            self.source
        }

        fn read<'a>(&'a self, a: &'a ArtistAsked, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, cratarr_discover::app::discover::ListRead> {
            self.asked.lock().unwrap().push(a.id);
            let answer: Result<cratarr_discover::app::discover::ListRead> = if self.fails { Err(anyhow::anyhow!("out of reach")) } else { Ok(None) };
            Box::pin(async move { answer })
        }
    }

    fn stub(source: &'static str, fails: bool) -> Arc<Stub> {
        Arc::new(Stub { source, fails, asked: Default::default() })
    }

    /// A request for `record`, cancelled long ago.
    fn asked_for(record: i64) -> cratarr_store::userdata::parts::requests::Request {
        cratarr_store::userdata::parts::requests::Request {
            id: 0,
            user: AccountId::from_raw("me"),
            album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("glass harbour|{record}")),
            artist_key: "glass harbour".into(),
            release_group: None,
            album: "Undertow".into(),
            artist: "Glass Harbour".into(),
            year: None,
            cover: None,
            at: 1,
            status: "cancelled".into(),
            reason: None,
            decided_by: None,
            decided_at: Some(2),
            fetched: None,
            record: Some(record),
        }
    }

    /// RT01: a request keeps its record, whatever its status: one cancelled long ago too.
    #[test]
    fn a_requested_record_is_never_forgotten() {
        let (cat, ud) = (Catalogue::open(None).unwrap(), UserData::open(None).unwrap());
        // Ids of its own: Soulseek's list is one to the process, other tests' items on it.
        cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, 83_000)).unwrap();
        let (asked, other) = (unseen(&cat, "Undertow"), unseen(&cat, "Open Water"));
        ud.file().write_blocking(|ud_tx| ud.add_request(ud_tx, &asked_for(asked))).unwrap();
        let protects = protected(&ud, None, &cratarr_requests::app::soulseek::Soulseek::without_server().list).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_quiet(cat_tx, NOW, &protects)).unwrap(), [other]);
    }

    /// RT01: a record on Soulseek's list keeps it, as the pass gathers what keeps a record.
    #[test]
    fn a_soulseek_item_keeps_its_record() {
        let (cat, ud) = (Catalogue::open(None).unwrap(), UserData::open(None).unwrap());
        cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, 81_000)).unwrap();
        let (listed, other) = (unseen(&cat, "Undertow"), unseen(&cat, "Open Water"));
        let sk = cratarr_requests::app::soulseek::Soulseek::without_server();
        cratarr_requests::app::soulseek::list_for_tests(&sk, "ss-rt01a", listed);
        let protects = protected(&ud, None, &sk.list).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_quiet(cat_tx, NOW, &protects)).unwrap(), [other]);
    }

    /// Z5: a record not had that the user data names (a heart, a rating) or a store in the data folder names (a queue) is never
    /// forgotten, as an artist so named is not; one nothing names goes.
    #[test]
    fn a_hearted_record_not_had_is_never_forgotten() {
        let dir = data_dir("records-named");
        let (cat, ud) = (Catalogue::open(None).unwrap(), UserData::open(None).unwrap());
        cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, 92_000)).unwrap();
        let [hearted, rated, queued, other] = ["Undertow", "Open Water", "Two Rooms", "Tide Tables"].map(|t| unseen(&cat, t));
        ud.file().write_blocking(|ud_tx| ud.set_starred(ud_tx, &AccountId::from_raw("ann"), cratarr_store::userdata::parts::annotations::Kind::Album, &[ids::record(hearted)], true)).unwrap();
        ud.file().write_blocking(|ud_tx| ud.set_rating(ud_tx, &AccountId::from_raw("ann"), cratarr_store::userdata::parts::annotations::Kind::Album, &ids::record(rated), 4)).unwrap();
        std::fs::write(dir.join("queues.json"), format!("{{\"ann\":[\"{}/1.1\"]}}", ids::record(queued))).unwrap();
        let protects = protected(&ud, Some(dir.as_path()), &cratarr_requests::app::soulseek::Soulseek::without_server().list).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_quiet(cat_tx, NOW, &protects)).unwrap(), [other]);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// RT01: the pass runs once a day, by the catalogue's note of when it ran: never run, it runs; an hour later it does not; a
    /// day later it does again.
    #[tokio::test]
    async fn the_pass_runs_once_a_day() {
        let served = served(None, 82_000);
        let cat = served.catalogue().clone();
        let records = |done: Option<Passed>| done.map(|f| f.records);
        let first = unseen(&cat, "Undertow");
        assert_eq!(records(quiet_pass(&served, NOW).await), Some(vec![first]), "never run: due");
        let second = unseen(&cat, "Open Water");
        assert_eq!(records(quiet_pass(&served, NOW + 3600).await), None, "an hour later: not due");
        assert!(cat.record(second).unwrap().is_some());
        assert_eq!(records(quiet_pass(&served, NOW + DAY).await), Some(vec![second]), "a day later");
    }

    /// ART-5: the day's pass links the artists their own records name, before it reads a list: one credited on a record had whose Discogs
    /// release names them by an id holds it then, one no record names stays as they are. Red first: both stay a name.
    #[tokio::test]
    async fn the_pass_links_the_artists_their_records_name() {
        use cratarr_records::app::records_catalogue::RecordsCatalogue;
        let served = served(None, 83_000);
        let cat = served.catalogue().clone();
        let [named, other] = library_artists(&cat, 2)[..] else { panic!("two artists") };
        let record: i64 = cat.db_for_tests().query_row("SELECT record FROM record_artists WHERE artist = ?1", [named], |r| r.get(0)).unwrap();
        let said = cratarr_catalogue::catalogue::credits::CreditRow { person: Some("3909".into()), name: "Artist 0".into(), word: "artist".into(), ..Default::default() };
        cat.file().write_blocking(|cat_tx| cat.keep_credits(cat_tx, record, "discogs", "release:5390", Some(&[said]), false, 1)).unwrap();
        quiet_pass(&served, NOW).await.expect("due");
        let held = |artist: i64| cat.references_of(&ids::artist(artist)).unwrap().into_iter().map(|(r, _)| (r.source, r.value)).collect::<Vec<_>>();
        assert_eq!(held(named), [("discogs".to_string(), "3909".to_string())]);
        assert_eq!(held(other), []);
    }

    /// A data folder's store that cannot be read (a folder in the queues' place): it may name any record.
    fn unreadable_queues(dir: &std::path::Path) -> std::path::PathBuf {
        let queues = dir.join("queues.json");
        std::fs::create_dir(&queues).unwrap();
        queues
    }

    /// RT01 (Z5): where what keeps a record cannot be read, the day's pass stops with that error and nothing is forgotten; read again,
    /// it forgets as ever.
    #[tokio::test]
    async fn a_pass_that_cannot_read_what_keeps_a_record_forgets_none() {
        let dir = data_dir("keeps-unread");
        let served = served(Some(&dir), 82_500);
        let cat = served.catalogue().clone();
        let quiet = unseen(&cat, "Undertow");
        let queues = unreadable_queues(&dir);
        let passed = pass_reading(Forgetting::of(&served, handle_of(&served)), NOW, &[], || false, cratarr_core::run::job::Job::for_tests()).await;
        assert!(format!("{:#}", passed.unwrap_err()).contains("queues.json cannot be read"));
        assert!(cat.record(quiet).unwrap().is_some(), "nothing forgotten");
        std::fs::remove_dir(&queues).unwrap();
        assert_eq!(quiet_pass(&served, NOW).await.expect("due still: the pass did not run").records, [quiet]);
        drop((cat, served));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A record not had nobody saw for seven months, its kept list read forty-five days before and unopened since: a pass forgets both.
    fn quiet_with_a_list(cat: &Catalogue) -> i64 {
        let record = unseen(cat, "Undertow");
        let list = [cratarr_domain::facts::RefTrack { side: None, disc: 1, position: 1, title: "Neap".into(), length_ms: Some(180_000), recording: None }];
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, record, "musicbrainz", &list)).unwrap();
        cat.db_for_tests().execute("UPDATE reference_tracks SET at = ?1", [NOW - 45 * DAY]).unwrap();
        record
    }

    /// `record` and its kept list are there still, and the pass said once that it waits, and for what.
    fn waited(cat: &Catalogue, record: i64, (done, lines): (Passed, Vec<String>), why: &str) {
        assert_eq!((done.records, done.lists), (Vec::new(), 0), "nothing Soulseek's list may hold is let go of");
        assert!(cat.record(record).unwrap().is_some());
        assert_eq!(cat.reference_tracks(record).unwrap().len(), 1);
        assert_eq!(lines.iter().filter(|l| **l == format!("library: records not had: none forgotten while {why}")).count(), 1, "{lines:#?}");
    }

    const LIES_ASIDE: &str = "Soulseek's list, which keeps its records, lies set aside in the data folder";

    /// RT01, P7: Soulseek's list could not be read, was set aside, and an empty one stands in its place: what only the old one holds
    /// is not known, so no record not had is forgotten.
    #[test]
    fn no_record_is_forgotten_while_soulseeks_list_is_set_aside() {
        let dir = data_dir("list-aside");
        std::fs::write(dir.join("soulseek.json"), b"{\"next\": 3, \"items\": [ not json").unwrap();
        let served = served(Some(&dir), 82_100);
        let cat = served.catalogue().clone();
        let quiet = quiet_with_a_list(&cat);
        waited(&cat, quiet, logged_pass(&served, NOW), LIES_ASIDE);
        assert!(!dir.join("soulseek.json").exists(), "set aside by this pass's own read of it");
        drop((cat, served));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// RT01, P7: a start later the new list reads fine, the old one still set aside beside it: none is forgotten yet.
    #[test]
    fn no_record_is_forgotten_a_restart_after_soulseeks_list_was_set_aside() {
        let dir = data_dir("list-aside-restart");
        std::fs::write(dir.join("soulseek.json.unreadable-1766000000"), b"{\"next\": 3, \"items\": [ not json").unwrap();
        std::fs::write(dir.join("soulseek.json"), br#"{"next":0,"items":[]}"#).unwrap();
        let served = served(Some(&dir), 82_200);
        let cat = served.catalogue().clone();
        let quiet = quiet_with_a_list(&cat);
        waited(&cat, quiet, logged_pass(&served, NOW), LIES_ASIDE);
        drop((cat, served));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// RT01, P7: dealt with as Health says, the file set aside removed or put back, the next pass forgets as ever, but what the list
    /// put back holds.
    #[test]
    fn soulseeks_list_put_back_or_removed_lets_the_pass_forget() {
        let aside = "soulseek.json.unreadable-1766000000";
        for (name, floor, put_back) in [("list-removed", 82_350, false), ("list-put-back", 82_400, true)] {
            let dir = data_dir(name);
            std::fs::write(dir.join(aside), b"[ not json").unwrap();
            let first = served(Some(&dir), floor);
            let cat = first.catalogue().clone();
            let quiet = quiet_with_a_list(&cat);
            assert_eq!(logged_pass(&first, NOW).0.records, Vec::<i64>::new(), "{name}: it waits first");
            drop(first);
            std::fs::remove_file(dir.join(aside)).unwrap();
            if put_back {
                let k = cratarr_requests::app::soulseek::Kept { next: 1, items: vec![cratarr_requests::app::soulseek::found_item_for_tests("ss-1", quiet)], ..Default::default() };
                std::fs::write(dir.join("soulseek.json"), serde_json::to_vec(&k).unwrap()).unwrap();
            }
            let again = Serve::open_on(Some(&dir), &|_| None, cat.clone()).unwrap();
            let (done, _) = logged_pass(&again, NOW + DAY);
            assert_eq!((done.list_waits, done.records), (None, if put_back { vec![] } else { vec![quiet] }), "{name}");
            drop((cat, again));
            std::fs::remove_dir_all(&dir).ok();
        }
    }

    /// RT01, P7: the list could be neither read nor set aside (`frozen`): no file set aside says so, the list itself does.
    #[test]
    fn no_record_is_forgotten_while_soulseeks_list_is_frozen() {
        let served = served(None, 82_300);
        let cat = served.catalogue().clone();
        let quiet = quiet_with_a_list(&cat);
        let list = SoulseekList::of(&served.outside, &served.data_dir);
        list.kept(|k| k.frozen = true);
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let mut done = None;
        let lines = cratarr_core::diagnostics::testing::logged_lines(|| {
            let pass = pass_reading(Forgetting::of(&served, crate::app::discography_db::testing::with_list(&served, list)), NOW, &[], || false, cratarr_core::run::job::Job::for_tests());
            done = runtime.block_on(pass).unwrap();
        });
        waited(&cat, quiet, (done.expect("due"), lines), "Soulseek's list, which keeps its records, can be neither read nor set aside");
    }

    /// Discogs' list of an artist, these rows of it, known by a reference of theirs.
    struct DiscogsLists(fn() -> Vec<cratarr_discography::discography_catalogue::records::Listing>);

    impl ArtistList for DiscogsLists {
        fn source(&self) -> &'static str {
            "discogs"
        }
        fn read<'a>(&'a self, _: &'a ArtistAsked, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, cratarr_discover::app::discover::ListRead> {
            Box::pin(async { Ok(Some((cratarr_catalogue::catalogue::identity::Ref::new("discogs", "artist", "7"), None, (self.0)()))) })
        }
    }

    /// A1.1, P7: a record an earlier read of Discogs' list credited to an artist, which the list leaves out now (a row of no type), keeps
    /// that credit while Soulseek's list lies set aside, as it may be on it; the file dealt with, the next read lets go of it.
    #[tokio::test]
    async fn a_discogs_list_lets_go_of_no_credit_while_soulseeks_list_is_set_aside() {
        use cratarr_catalogue::catalogue::identity::Ref;
        let dir = data_dir("credit-aside");
        let aside = dir.join("soulseek.json.unreadable-1766000000");
        std::fs::write(&aside, b"[ not json").unwrap();
        let served = served(Some(&dir), 82_800);
        let cat = served.catalogue().clone();
        let artist = library_artists(&cat, 1)[0];
        let record = cat.record_for_tests("Undertow", 0);
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &Ref::new("discogs", "release", "500"), "listing")).unwrap();
        cat.db_for_tests().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'listing')", rusqlite::params![record, artist]).unwrap();
        let single = || {
            vec![cratarr_discography::discography_catalogue::records::Listing {
                title: "Undertow".into(),
                artist: "Artist 0".into(),
                year: None,
                kind: None,
                released: None,
                genres: Vec::new(),
                cover: None,
                refs: vec![Ref::new("discogs", "release", "500")],
                says: Vec::new(),
            }]
        };
        let begun_for = BegunFor { userdata: served.userdata.clone(), records: handle_of(&served) };
        let (asked, source) = (ArtistAsked::of(artist, "Artist 0".into(), Vec::new()), DiscogsLists(single));
        let read = || cratarr_discover::app::discover::reread_one(&cat, Some(&begun_for), &asked, &source, cratarr_outside::app::outside::By::for_tests());
        let credited = || count(&cat, &format!("SELECT count(*) FROM record_artists WHERE record = {record} AND artist = {artist}"));
        assert!(read().await.unwrap());
        assert_eq!(credited(), 1, "it may be on the list set aside: its credit stays");
        std::fs::remove_file(&aside).unwrap();
        assert!(read().await.unwrap());
        assert_eq!(credited(), 0, "nothing keeps it: left out, as ever");
        drop((cat, served));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A1.1: Discogs' list of an artist read while what keeps a record cannot be: the read fails and nothing of it is kept, as the
    /// list lets go of the credits it no longer holds; read again, it is kept.
    #[tokio::test]
    async fn a_discogs_list_is_not_kept_where_what_keeps_a_record_cannot_be_read() {
        let dir = data_dir("list-unread");
        let served = served(Some(&dir), 82_700);
        let cat = served.catalogue().clone();
        let artist = library_artists(&cat, 1)[0];
        let asked = ArtistAsked::of(artist, "Artist 0".into(), Vec::new());
        let begun_for = BegunFor { userdata: served.userdata.clone(), records: handle_of(&served) };
        let read = || cratarr_discover::app::discover::reread_one(&cat, Some(&begun_for), &asked, &DiscogsLists(Vec::new), cratarr_outside::app::outside::By::for_tests());
        let queues = unreadable_queues(&dir);
        assert!(format!("{:#}", read().await.unwrap_err()).contains("queues.json cannot be read"));
        assert_eq!(count(&cat, "SELECT count(*) FROM artist_list_reads"), 0, "nothing kept");
        std::fs::remove_dir(&queues).unwrap();
        assert!(read().await.unwrap());
        assert_eq!(count(&cat, "SELECT count(*) FROM artist_list_reads"), 1, "kept once it can be read");
        drop((cat, served));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// RT01b: the kept list of a record not had nothing keeps goes thirty days after it was read where nobody opened the record
    /// since; one opened since stays, one read since stays, and a requested record's stays (Soulseek judges by it).
    #[test]
    fn a_kept_list_unopened_for_30_days_goes() {
        let (cat, ud) = (Catalogue::open(None).unwrap(), UserData::open(None).unwrap());
        cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, 84_000)).unwrap();
        let [quiet, opened, fresh, asked] = ["Undertow", "Open Water", "Two Rooms", "Tide Tables"].map(|t| cat.record_for_tests(t, 0));
        let list = [cratarr_domain::facts::RefTrack { side: None, disc: 1, position: 1, title: "Neap".into(), length_ms: Some(180_000), recording: None }];
        for record in [quiet, opened, fresh, asked] {
            cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, record, "musicbrainz", &list)).unwrap();
        }
        {
            let db = cat.db_for_tests();
            db.execute("UPDATE reference_tracks SET at = ?1", [NOW - 45 * DAY]).unwrap();
            db.execute("UPDATE reference_tracks SET at = ?2 WHERE record = ?1", rusqlite::params![fresh, NOW - 10 * DAY]).unwrap();
            db.execute("UPDATE records SET opened_at = ?2 WHERE id = ?1", rusqlite::params![opened, NOW - 10 * DAY]).unwrap();
        }
        ud.file().write_blocking(|ud_tx| ud.add_request(ud_tx, &asked_for(asked))).unwrap();
        let protects = protected(&ud, None, &cratarr_requests::app::soulseek::Soulseek::without_server().list).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_quiet_lists(cat_tx, NOW, &protects)).unwrap(), 1);
        assert!(cat.reference_tracks(quiet).unwrap().is_empty(), "unopened thirty days: let go of");
        assert!(cat.record(quiet).unwrap().is_some(), "the record stays");
        for kept in [opened, fresh, asked] {
            assert_eq!(cat.reference_tracks(kept).unwrap().len(), 1, "{kept} keeps its list");
        }
    }

    /// RT01b: an artist whose only record was forgotten goes a day later (Z10: their day counts from when their last credit went,
    /// not from their birth), their tombstone written, and their id answers "no longer known"; one a track credits stays, and so
    /// does one a kept record credits. Named again, they are a new artist. The library built first (W2).
    #[tokio::test]
    async fn an_artist_left_with_nothing_is_forgotten() {
        let served = served(None, 85_000);
        build(&served);
        let cat = served.catalogue().clone();
        let [lonely, featured, listed] = ["Orbit Lane", "Tape Club", "Glass Harbour"].map(|n| cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, n)).unwrap());
        born_a_month_before(&cat);
        let listing = |title: &str| cratarr_discography::discography_catalogue::records::Listing { title: title.into(), kind: Some("album".into()), ..Default::default() };
        let gone = cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(lonely)), &[listing("Undertow")], "link")).unwrap()[0];
        let kept = cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(listed)), &[listing("Two Rooms")], "link")).unwrap()[0];
        cat.db_for_tests().execute("UPDATE records SET seen_at = ?2 WHERE id = ?1", rusqlite::params![gone, NOW - 7 * MONTH]).unwrap();
        cat.db_for_tests().execute("UPDATE records SET seen_at = ?2 WHERE id = ?1", rusqlite::params![kept, NOW - MONTH]).unwrap();
        // Tape Club, credited on a track of the library and on no record.
        served.library.writer_for_tests().execute("INSERT INTO song_artists (song_id, artist_id, name, position) VALUES ('tr-1', ?1, 'Tape Club', 0)", [ids::artist(featured)]).unwrap();
        let done = quiet_pass(&served, NOW).await.expect("due");
        assert_eq!((done.records, done.artists), (vec![gone], vec![]), "their last credit went now: kept the day");
        let done = quiet_pass(&served, NOW + DAY).await.expect("due");
        assert_eq!(done.artists, [ArtistId::from_raw(lonely)], "a day on, still with nothing");
        assert_eq!(cat.forgotten_at(&ids::artist(lonely)).unwrap(), Some(NOW + DAY), "their tombstone");
        let answer = unknown_artist(&cat, &ids::artist(lonely)).expect("no longer known");
        assert_eq!(answer.to_string(), "This artist is no longer known.");
        assert!(unknown_artist(&cat, &ids::artist(featured)).is_none(), "known: answered as before");
        assert!(cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Orbit Lane")).unwrap() > lonely, "named again: a new id, never theirs");
    }

    /// RT01b: an artist someone hearted is never forgotten, though nothing credits them.
    #[test]
    fn a_favourite_artist_is_never_forgotten() {
        let served = served(None, 86_000);
        let cat = served.catalogue().clone();
        let [hearted, other] = ["Kite Theory", "Noor Field"].map(|n| cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, n)).unwrap());
        born_a_month_before(&cat);
        served.userdata.file().write_blocking(|ud_tx| served.userdata.set_starred(ud_tx, &AccountId::from_raw("ann"), cratarr_store::userdata::parts::annotations::Kind::Artist, &[ids::artist(hearted)], true)).unwrap();
        let protects = protected_artists(served.catalogue(), &served.userdata, served.data_dir.as_deref(), served.library.artists_credited().unwrap()).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_quiet_artists(cat_tx, NOW, &protects)).unwrap(), [other]);
    }

    /// LBL.9 (T-DC3-33, P7): a label somebody put Out is never forgotten, though no record is tied to it: kept, it keeps its id, so
    /// its Out entry still names it when its music comes back. The quiet label beside it goes.
    #[tokio::test]
    async fn a_label_put_out_is_never_forgotten() {
        use cratarr_crates::app::crates_data::CratesData;
        use cratarr_catalogue::catalogue::identity::Ref;
        let served = served(None, 96_000);
        let cat = served.catalogue().clone();
        let warp = Ref::new("discogs", "label", "500");
        let out = cat.file().write_blocking(|cat_tx| cat.open_label(cat_tx, &warp, "Warp Films", true)).unwrap();
        let quiet = cat.file().write_blocking(|cat_tx| cat.open_label(cat_tx, &Ref::new("discogs", "label", "4"), "Leaving Records", true)).unwrap();
        cat.db_for_tests().execute("UPDATE labels SET born = ?1", [NOW - MONTH]).unwrap();
        served.userdata.file().write_blocking(|ud_tx| served.userdata.set_label_out(ud_tx, &AccountId::from_raw("ann"), &ids::label(out), true)).unwrap();
        let done = quiet_pass(&served, NOW).await.expect("due");
        assert_eq!(done.labels, [quiet], "a month without a record: the quiet label goes, the one put Out stays");
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.open_label(cat_tx, &warp, "Warp Films", true)).unwrap(), out, "the same id: its Out entry still names it");
    }

    /// RT01b: an artist a crate is seeded by (Sounds like them), in any account's crates, is never forgotten.
    #[tokio::test]
    async fn a_crate_seed_keeps_its_artist() {
        let dir = data_dir("crate-seed");
        let served = served(Some(&dir), 87_000);
        let cat = served.catalogue().clone();
        let [seeded, other] = ["Kite Theory", "Noor Field"].map(|n| cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, n)).unwrap());
        born_a_month_before(&cat);
        let like: cratarr_rules::crates::Condition =
            serde_json::from_value(serde_json::json!({ "axis": "like", "value": { "kind": "like", "of": [ids::artist(seeded)], "count": 20 } })).unwrap();
        cratarr_crates::crates::CrateStore::of_account(dir.to_str(), &AccountId::from_raw("ann")).save(None, "Like Kite Theory", vec![like]).await.unwrap();
        let protects = protected_artists(served.catalogue(), &served.userdata, served.data_dir.as_deref(), served.library.artists_credited().unwrap()).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_quiet_artists(cat_tx, NOW, &protects)).unwrap(), [other]);
        drop((cat, served));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// RT01c (F3): with sixty library artists all due, a day's pass reads two of them, a thirtieth, the oldest first (never read
    /// before read longest ago), at each source due; the next day's pass reads the next two.
    #[tokio::test]
    async fn the_reread_spreads_over_the_month() {
        let served = served(None, 88_000);
        let cat = served.catalogue().clone();
        let artists = library_artists(&cat, 60);
        // Every list read 31 days ago, but the 41st artist's never and the 11th's 45 days ago.
        {
            let db = cat.db_for_tests();
            for (n, artist) in artists.iter().enumerate().filter(|(n, _)| *n != 40) {
                let read_at = if n == 10 { NOW - 45 * DAY } else { NOW - 31 * DAY };
                for source in ["musicbrainz", "discogs"] {
                    db.execute(
                        "INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, ?2, 'artist', ?3, 1, 'files')",
                        rusqlite::params![ids::artist(*artist), source, format!("{source}-{artist}")],
                    )
                    .unwrap();
                    // ENT.14 (e): when a list was read is kept with the artist's rows.
                    db.execute("INSERT INTO artist_list_reads (artist, source, at) VALUES (?1, ?2, ?3)", rusqlite::params![*artist, source, read_at]).unwrap();
                }
            }
        }
        let (musicbrainz, discogs) = (stub("musicbrainz", false), stub("discogs", false));
        let sources: Vec<Arc<dyn ArtistList>> = vec![musicbrainz.clone(), discogs.clone()];
        let done = pass_reading(Forgetting::of(&served, handle_of(&served)), NOW, &sources, || false, cratarr_core::run::job::Job::for_tests()).await.unwrap().expect("due");
        let first = vec![artists[40], artists[10]];
        assert_eq!(*musicbrainz.asked.lock().unwrap(), first, "a thirtieth, the oldest first");
        assert_eq!(*discogs.asked.lock().unwrap(), first);
        assert_eq!(done.reread.read.len(), 4);
        pass_reading(Forgetting::of(&served, handle_of(&served)), NOW + DAY, &sources, || false, cratarr_core::run::job::Job::for_tests()).await.unwrap().expect("due");
        assert_eq!(*musicbrainz.asked.lock().unwrap(), [artists[40], artists[10], artists[0], artists[1]], "the next day, the next two");
    }

    /// RT01c: a list the re-read cannot read (its source fails) keeps the artist's records not had seen at the pass's now, so the
    /// same pass's forgetting keeps them; the artist is come to again a month later, not the next day.
    #[tokio::test]
    async fn a_failed_reread_keeps_records_seen() {
        let served = served(None, 89_000);
        let cat = served.catalogue().clone();
        let artist = library_artists(&cat, 1)[0];
        let listing = cratarr_discography::discography_catalogue::records::Listing { title: "Undertow".into(), kind: Some("album".into()), ..Default::default() };
        let quiet = cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[listing], "link")).unwrap()[0];
        cat.db_for_tests().execute("UPDATE records SET seen_at = ?2 WHERE id = ?1", rusqlite::params![quiet, NOW - 7 * MONTH]).unwrap();
        let (musicbrainz, discogs) = (stub("musicbrainz", true), stub("discogs", true));
        let sources: Vec<Arc<dyn ArtistList>> = vec![musicbrainz.clone(), discogs.clone()];
        let done = pass_reading(Forgetting::of(&served, handle_of(&served)), NOW, &sources, || false, cratarr_core::run::job::Job::for_tests()).await.unwrap().expect("due");
        assert_eq!(done.reread.kept_seen, [(artist, "musicbrainz"), (artist, "discogs")]);
        assert!(done.records.is_empty(), "not forgotten by the same pass");
        let seen: Option<i64> = cat.db_for_tests().query_row("SELECT seen_at FROM records WHERE id = ?1", [quiet], |r| r.get(0)).unwrap();
        assert_eq!(seen, Some(NOW), "seen at the pass's now");
        pass_reading(Forgetting::of(&served, handle_of(&served)), NOW + DAY, &sources, || false, cratarr_core::run::job::Job::for_tests()).await.unwrap().expect("due");
        assert_eq!(musicbrainz.asked.lock().unwrap().len(), 1, "come to again a month later, not the next day");
    }

    /// Z4: a library artist neither MusicBrainz nor Discogs knows (one only Bandcamp knows, whose list the re-read never reads):
    /// both read, their record only Bandcamp knows is seen at the pass's now and stays; their record Discogs names, which no list
    /// showed, goes.
    #[tokio::test]
    async fn a_library_artists_bandcamp_only_records_stay() {
        use cratarr_discography::discography_catalogue::records::Listing;
        use cratarr_catalogue::catalogue::identity::Ref;
        let served = served(None, 91_000);
        let cat = served.catalogue().clone();
        let artist = library_artists(&cat, 1)[0];
        let listing = |title: &str, r: Ref| Listing { title: title.into(), kind: Some("album".into()), refs: vec![r], ..Default::default() };
        let kept = cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[listing("Night Walks", Ref::new("bandcamp", "album", "https://kitetheory.bandcamp.com/album/night-walks"))], "link")).unwrap()[0];
        let gone = cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[listing("Paper Kites", Ref::new("discogs", "master", "3001"))], "link")).unwrap()[0];
        cat.db_for_tests().execute("UPDATE records SET seen_at = ?1 WHERE id IN (?2, ?3)", rusqlite::params![NOW - 7 * MONTH, kept, gone]).unwrap();
        let sources: Vec<Arc<dyn ArtistList>> = vec![stub("musicbrainz", false), stub("discogs", false)];
        let done = pass_reading(Forgetting::of(&served, handle_of(&served)), NOW, &sources, || false, cratarr_core::run::job::Job::for_tests()).await.unwrap().expect("due");
        assert_eq!(done.reread.read, [(artist, "musicbrainz"), (artist, "discogs")], "both read: neither knows them");
        assert_eq!(done.records, [gone], "the record only Bandcamp knows stays");
        let seen: Option<i64> = cat.db_for_tests().query_row("SELECT seen_at FROM records WHERE id = ?1", [kept], |r| r.get(0)).unwrap();
        assert_eq!(seen, Some(NOW), "seen at the pass's now");
    }

    /// Z9: a pass more than three days after the last (an outage, a clock that jumped forward) re-reads as ever, but forgets no
    /// record until a whole month of re-reads has passed, the daily passes meanwhile too; then it forgets, and a pass three days
    /// after the last is not late.
    #[tokio::test]
    async fn a_late_pass_rereads_but_waits_a_month_to_forget() {
        let served = served(None, 93_000);
        let cat = served.catalogue().clone();
        let artists = library_artists(&cat, 2);
        let musicbrainz = stub("musicbrainz", false);
        let sources: Vec<Arc<dyn ArtistList>> = vec![musicbrainz.clone(), stub("discogs", false)];
        assert!(pass_reading(Forgetting::of(&served, handle_of(&served)), NOW, &sources, || false, cratarr_core::run::job::Job::for_tests()).await.unwrap().is_some_and(|p| !p.waits), "the first pass");
        let quiet = unseen(&cat, "Undertow");
        let late = NOW + 10 * DAY;
        let done = pass_reading(Forgetting::of(&served, handle_of(&served)), late, &sources, || false, cratarr_core::run::job::Job::for_tests()).await.unwrap().expect("due");
        assert_eq!((done.waits, done.records.len()), (true, 0), "ten days on: it waits");
        assert_eq!(*musicbrainz.asked.lock().unwrap(), artists, "and re-reads as ever: the next artist");
        for day in 1..30 {
            let done = pass_reading(Forgetting::of(&served, handle_of(&served)), late + day * DAY, &sources, || false, cratarr_core::run::job::Job::for_tests()).await.unwrap().expect("due");
            assert!(done.waits && done.records.is_empty(), "day {day}: still waits");
        }
        assert!(cat.record(quiet).unwrap().is_some());
        let done = pass_reading(Forgetting::of(&served, handle_of(&served)), late + 30 * DAY, &sources, || false, cratarr_core::run::job::Job::for_tests()).await.unwrap().expect("due");
        assert_eq!((done.waits, done.records), (false, vec![quiet]), "a month of re-reads on: forgotten");
        let next = unseen(&cat, "Open Water");
        let done = pass_reading(Forgetting::of(&served, handle_of(&served)), late + 33 * DAY, &sources, || false, cratarr_core::run::job::Job::for_tests()).await.unwrap().expect("due");
        assert_eq!((done.waits, done.records), (false, vec![next]), "three days after the last: not late");
    }

    /// U9 (the review of 8c/8d, finding 9): a pass noted seven months ahead, and a wait noted from that clock (it ran ahead, and was
    /// put right): the pass runs, the wait is cut to a month from now, and a month of daily passes on it forgets again.
    #[tokio::test]
    async fn a_pass_noted_in_the_future_runs_and_waits_a_month() {
        let served = served(None, 94_000);
        let cat = served.catalogue().clone();
        library_artists(&cat, 2);
        let sources: Vec<Arc<dyn ArtistList>> = vec![stub("musicbrainz", false), stub("discogs", false)];
        cat.set_meta(RAN_AT, &(NOW + 7 * MONTH).to_string());
        cat.set_meta(WAITS_UNTIL, &(NOW + 8 * MONTH).to_string());
        let quiet = unseen(&cat, "Undertow");
        let done = pass_reading(Forgetting::of(&served, handle_of(&served)), NOW, &sources, || false, cratarr_core::run::job::Job::for_tests()).await.unwrap().expect("due: noted in the future");
        assert!(done.waits && done.records.is_empty(), "it waits");
        assert_eq!(cat.meta(WAITS_UNTIL), Some((NOW + REREAD_MONTH).to_string()), "a month from now, not from the clock that ran ahead");
        for day in 1..30 {
            let done = pass_reading(Forgetting::of(&served, handle_of(&served)), NOW + day * DAY, &sources, || false, cratarr_core::run::job::Job::for_tests()).await.unwrap().expect("due");
            assert!(done.waits && done.records.is_empty(), "day {day}: still waits");
        }
        let done = pass_reading(Forgetting::of(&served, handle_of(&served)), NOW + 30 * DAY, &sources, || false, cratarr_core::run::job::Job::for_tests()).await.unwrap().expect("due");
        assert_eq!((done.waits, done.records), (false, vec![quiet]), "a month on: forgotten");
    }

    /// RT01c: with the background paused, the re-read reads nothing, and keeps the artist's records not had seen instead.
    #[tokio::test]
    async fn a_paused_reread_reads_nothing_and_keeps_records_seen() {
        let served = served(None, 90_000);
        let cat = served.catalogue().clone();
        let artist = library_artists(&cat, 1)[0];
        let listing = cratarr_discography::discography_catalogue::records::Listing { title: "Undertow".into(), kind: Some("album".into()), ..Default::default() };
        let quiet = cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[listing], "link")).unwrap()[0];
        cat.db_for_tests().execute("UPDATE records SET seen_at = ?2 WHERE id = ?1", rusqlite::params![quiet, NOW - 7 * MONTH]).unwrap();
        let musicbrainz = stub("musicbrainz", false);
        let sources: Vec<Arc<dyn ArtistList>> = vec![musicbrainz.clone()];
        let done = pass_reading(Forgetting::of(&served, handle_of(&served)), NOW, &sources, || true, cratarr_core::run::job::Job::for_tests()).await.unwrap().expect("due");
        assert!(musicbrainz.asked.lock().unwrap().is_empty(), "paused: nothing asked");
        assert_eq!(done.reread.kept_seen, [(artist, "musicbrainz"), (artist, "discogs")], "Discogs' not given: kept seen too");
        assert!(done.records.is_empty(), "kept seen, not forgotten");
    }
}
