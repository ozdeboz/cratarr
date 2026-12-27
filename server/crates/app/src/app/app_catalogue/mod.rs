//! App's methods on the catalogue, as an extension trait the move made.

pub(crate) mod identify;
#[cfg(test)]
#[path = "incoming_catalogue_tests.rs"]
mod incoming_catalogue_tests;
pub mod record_glue;
mod records;
use cratarr_core::db::file::CatalogueTx;

use anyhow::Result;
use rusqlite::{OptionalExtension, params};

use cratarr_store::catalogue::Catalogue;
use cratarr_catalogue::catalogue_ext::{CatalogueExt, CatalogueChanges, CatalogueFolders, CatalogueMoves, CatalogueCrateFacts};
use std::collections::BTreeMap;
use cratarr_catalogue::index_log::log_one;
use cratarr_catalogue::index_log::logged_in;
use cratarr_catalogue::index_log::settle;
use std::sync::atomic::Ordering;
use anyhow::Context;
use cratarr_store::catalogue::PRESENT;
use cratarr_core::now;
use cratarr_store::catalogue::parts::identify::REMEMBER;
use cratarr_catalogue::files::taken_by;
use std::collections::HashMap;
use std::collections::HashSet;
use rusqlite::Connection;
use cratarr_store::catalogue::Place;
use cratarr_catalogue::catalogue::identity;
use cratarr_catalogue::catalogue::provenance;
use cratarr_domain::dir_of;
use cratarr_catalogue::catalogue_ext::served::AlbumCopy;
use cratarr_catalogue::catalogue_ext::folders::Held;
use cratarr_store::catalogue::parts::identify::GONE_KEEP_SECS;
use cratarr_catalogue::catalogue_ext::identify::Take;
use std::sync::Arc;
use cratarr_catalogue::catalogue_ext::served::served_fingerprint;
use cratarr_catalogue::catalogue_ext::identify::tracks_of_several;
use cratarr_store::catalogue::parts::record_glue::KeptFacts;
use cratarr_discography::serve::served_library::OwnWrite;
use cratarr_discography::discography_data::UserDataOverrides;
use crate::app::app_library::AppLibrary;
use cratarr_listening::app::listening_data::ListeningData;
use crate::app::app_facts_writes::AppFactsWrites;
use cratarr_discography::discography_catalogue::CatalogueLabels;
pub use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_discography::discography_catalogue::records::merge_records_in;
#[cfg(test)]
use cratarr_domain::ids::ArtistId;
#[cfg(test)]
use cratarr_domain::ids::FolderKey;
#[cfg(test)]
use cratarr_domain::ids::served as ids;
#[cfg(test)]
use cratarr_domain::facts::RefTrack;

/// The server the facts are handed (G3: what they read of it, never a locator), still there; else `CATALOGUE_UNSERVED`.
fn server_there(server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>) -> Result<Arc<dyn cratarr_index::serve::view::ServeView>> {
    server.upgrade().ok_or_else(|| anyhow::anyhow!(cratarr_store::catalogue::CATALOGUE_UNSERVED))
}

/// Each file's credited artists its song's, as the library serves them (`song_credits`, by song): each artist's id and one name,
/// main and featured, in order, each once. A file of a song the library has not built credits no one yet.
pub fn with_credits(facts: &mut [cratarr_rules::crates::Facts], credits: &HashMap<String, Vec<(String, String)>>) {
    for f in facts {
        let Some(of) = f.track.and_then(|t| credits.get(&cratarr_rules::ids::song(t))) else { continue };
        let (mut ids, mut names): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        for (id, name) in of {
            if !ids.contains(id) {
                ids.push(id.clone());
                names.push(name.clone());
            }
        }
        (f.credits, f.credit_names) = (cratarr_rules::crates::word_list(&ids), cratarr_rules::crates::word_list(&names));
    }
}

/// The titles as `served` reads them, into the facts (`with_titles`); a read that fails leaves them without and is logged.
fn titles_served(facts: &mut [cratarr_rules::crates::Facts], served: Option<&dyn cratarr_index::serve::view::ServeView>) {
    let Some(s) = served else { return };
    match s.library().song_titles() {
        Ok(titles) => crate::app::app_catalogue::with_titles(facts, &titles),
        Err(e) => tracing::warn!("crates: the titles not read: {e:#}"),
    }
}

/// Each file's own title and its record's (`song_titles`, by song; issue #5), the record's one copy shared by its tracks. A file
/// of a song the library has not built has neither.
pub fn with_titles(facts: &mut [cratarr_rules::crates::Facts], titles: &HashMap<String, (String, String)>) {
    let mut records: HashMap<&str, Arc<str>> = HashMap::new();
    for f in facts {
        let Some((title, record)) = f.track.and_then(|t| titles.get(&cratarr_rules::ids::song(t))) else { continue };
        f.title = Some(Arc::from(title.as_str()));
        f.record_title = Some(records.entry(record.as_str()).or_insert_with(|| Arc::from(record.as_str())).clone());
    }
}

/// Each file's year its record's, as the library resolves it (`song_years`, by song): one year for similarity, a crate's year
/// and Radio's era (SIM.21, T-SIM-17). A file of a song the library has no year for keeps its own.
pub fn with_record_years(facts: &mut [cratarr_rules::crates::Facts], years: &HashMap<String, u32>) {
    for f in facts {
        if let Some(&y) = f.track.and_then(|t| years.get(&cratarr_rules::ids::song(t))) {
            f.year = Some(f64::from(y));
        }
    }
}

/// What app asks of the catalogue.
pub trait AppCatalogue {
    /// The items of each kind written after `after`, up to and with `upto`. Blocking.
    fn index_logged(&self, after: i64, upto: i64) -> Result<BTreeMap<String, Vec<i64>>>;

    /// `kind`'s `item` changed, in what has no trigger to say so: a small cover made. Blocking.
    fn index_note(&self, tx: &CatalogueTx, kind: &str, item: i64) -> Result<()>;

    /// The index as it stands now, each kind's rows as (id, print): every row that says something else than when last told, or
    /// has left, or is new, joins the log. `read_at` is where the log stood before these were read. Where it stood so still, the
    /// rows hold all that is logged, and the rev answered is the log's, past what this logged, so a device given these rows is not
    /// sent them again. Where something was written meanwhile, `read_at`: what the rows may lack comes by the feed. The first time
    /// there is nothing to compare with and no device told anything, so no row is logged, and none goes on from before. Blocking.
    fn index_settle(&self, tx: &CatalogueTx, read_at: i64, rows: &[(&str, &[(i64, u64)])]) -> Result<i64>;

    fn told(&self) -> u64;

    /// How much the passes have done since the server started (`worked`): it moves while a pass does.
    fn worked(&self) -> u64;

    /// A person says a track on Health's Missing list is `stays` (A5): what no rule could pair, a retag and a rename at once, say. It
    /// goes as a take goes, for good, so what names it follows it at the next check. Refused for what still has a file to play, what
    /// went already, and a track that is itself missing: a person's word is for the track in front of them. Blocking.
    fn reconnect(&self, tx: &CatalogueTx, goes: i64, stays: i64) -> Result<()>;

    /// `assign_in`, `moving` saying these albums may be half way through an action, so none of them leaves.
    fn assign(&self, tx: &Connection, albums: &[AlbumCopy], now: i64, moving: bool) -> Result<(usize, Vec<Option<i64>>)>;

    /// What the facts are read from as it stands now, as stamps (SCENARIOS-S3.1): `server`'s among them, it gone answering
    /// `CATALOGUE_UNSERVED` (never stamps of nothing, which would read as changed or as never built).
    fn facts_inputs(&self, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>) -> Result<cratarr_domain::facts_due::Stamps>;

    /// Whether the facts are due a rebuild at `now`, and why (`domain::facts_due::due`): none built yet, an input changed, or the
    /// catalogue written to and quiet since (SCENARIOS-S3.1, S3.2).
    fn facts_due(&self, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>, now: i64) -> Result<Option<cratarr_domain::facts_due::Why>>;

    /// The job's waits before the build just kept (for room, for the whole-library turn), counted in how long it took (issue #12):
    /// what spaces the next build is the whole job's time, never the build's alone.
    fn facts_waited(&self, secs: i64);

    /// What the facts are read from as it stands now, as stamps: the job keeps them beside a build that fails (SCENARIOS-FB FB3).
    fn facts_stamps(&self, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>) -> Result<cratarr_domain::facts_due::Stamps>;

    /// The facts kept, where they stand though they are due for `why` (`facts_as_they_stand`): the job asks this before it asks for a
    /// build's room. None where they are to be built. Blocking.
    fn facts_that_stand(&self, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>, why: cratarr_domain::facts_due::Why) -> Result<Option<Arc<Vec<cratarr_rules::crates::Facts>>>>;

    /// The facts built (the job's, SCENARIOS-S3.1), `why` they were due said in the log with their size; the version before served
    /// to readers until this one is swapped in. One build at a time (`facts_building`): 0.9.7's double read cannot come back, as at
    /// most the kept version and this one are held. Blocking. A request has no `Job` to hand it:
    ///
    /// ```compile_fail
    /// # use cratarr_app::app::app_catalogue::AppCatalogue;
    /// fn a_request_builds(cat: &cratarr_store::catalogue::Catalogue, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>) {
    ///     let _ = cat.build_crate_facts(server, cratarr_domain::facts_due::Why::ByHand);
    /// }
    /// ```
    ///
    /// Its twin compiles, so the path above is right: a job builds them.
    ///
    /// ```no_run
    /// # use cratarr_app::app::app_catalogue::AppCatalogue;
    /// fn a_job_builds(cat: &cratarr_store::catalogue::Catalogue, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>, job: &cratarr_core::run::job::Job) {
    ///     let _ = cat.build_crate_facts(server, job, cratarr_domain::facts_due::Why::ByHand);
    /// }
    /// ```
    fn build_crate_facts(&self, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>, _job: &cratarr_core::run::job::Job, why: cratarr_domain::facts_due::Why) -> Result<Arc<Vec<cratarr_rules::crates::Facts>>>;

    /// `build_crate_facts`' work: the job's, and app's tests' watcher's (`testing::watched_at_once`, OWN-1).
    fn build_facts(&self, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>, why: cratarr_domain::facts_due::Why) -> Result<Arc<Vec<cratarr_rules::crates::Facts>>>;

    /// Give these albums their records (0100, docs/explanation/records-and-copies.md), every album there is. An album is the record
    /// more than half of its tracks hold, or the one nothing else holds ([`Held::vote`]), where it holds the same tracks as
    /// the largest album that says so; else it is held against the others as a new one is: a copy of the record it is the
    /// same as (`identity::same_record`), or a record of its own. A new track joins its album's record. A track keeps its
    /// record for life, unless its only file now sits in another record's album, where it moves: a retired id handed to a
    /// file of a best-of must not take that album with it.
    ///
    /// A copy takes the record's tracks (0101), place by place: its files go to the record's track, and the id they held
    /// retires for good, with what it became in `track_moved`, for what names it to follow (`Serve::built_now`). Copies of
    /// one record always hold the same tracks (Q8, the owner): one that no longer can leaves the record to the first by kind,
    /// then the largest (CR18), and takes tracks of its own, as what points at them stays with the record. What each album's
    /// files name at MusicBrainz becomes its record's `files` references (`records::files_references`), and whom and which labels
    /// they credit its `record_artists` and `record_labels` (`records::record_credits`). The tracks given a
    /// record, taken or let go of. Blocking.
    fn assign_records(&self, albums: &[AlbumCopy]) -> Result<usize>;

    /// `assign_records`, and what it did to the print (a build's: a copy's tracks taken move the files' part, a holder's artist
    /// reference the ids').
    fn assign_records_own(&self, tx: &CatalogueTx, albums: &[AlbumCopy]) -> Result<(usize, OwnWrite)>;

    /// What these albums' files name and credit, kept for the records their tracks hold (`records::files_references`,
    /// `records::record_credits`), where no album needed a record (`assign_records` did not run): a retag shows at the next
    /// build. A library as it was writes nothing. Blocking.
    fn keep_files_names(&self, albums: &[AlbumCopy]) -> Result<()>;

    /// `keep_files_names`, and what it did to the print (a holder's artist reference moves the ids' part).
    fn keep_files_names_own(&self, tx: &CatalogueTx, albums: &[AlbumCopy]) -> Result<OwnWrite>;

    /// `from` merged into `into`, as `merge` decides and does it (`merge_records_in`). Blocking.
    fn merge_records(&self, tx: &CatalogueTx, from: i64, into: i64) -> Result<()>;

    /// The editions downloads placed for a record with no files were made into, joined to that record (P23-P28, K8): where the
    /// domain's `split_joins` says so, each in a transaction of its own (`join_split_in`), one that fails left whole and said in the
    /// log, to be tried at the next start. Run at each start: what joined holds no link any more, so a second run joins nothing.
    /// (edition, record) each. Blocking.
    fn join_placed_splits(&self) -> Result<Vec<(i64, i64)>>;

    /// F11.1 as a copy arrives (the owner: "One record, two copies"): of the had records `a` and `b`, the newer joined to the older
    /// where they are one record's two copies (`join_had_in`). The two, (the record that went, the one it went into); none where they
    /// are not; each catalogue folder's library as `kinds` has it (RG2: the fold's one rule). Blocking.
    fn join_copies(&self, tx: &CatalogueTx, a: i64, b: i64, kinds: &[(i64, cratarr_domain::settings::LibraryKind)]) -> Result<Option<(i64, i64)>>;
}

impl AppCatalogue for Catalogue {

    fn index_logged(&self, after: i64, upto: i64) -> Result<BTreeMap<String, Vec<i64>>> {
        self.beside(|db| logged_in(db, after, upto))
    }

    fn index_note(&self, tx: &CatalogueTx, kind: &str, item: i64) -> Result<()> {
        // SE1: the item's old row and its new one, in one transaction.
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        log_one(tx, kind, item)
    }

    fn index_settle(&self, tx: &CatalogueTx, read_at: i64, rows: &[(&str, &[(i64, u64)])]) -> Result<i64> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        settle(tx, read_at, rows)
    }

    fn told(&self) -> u64 {
        self.told_field().load(Ordering::SeqCst)
    }

    fn worked(&self) -> u64 {
        self.worked_field().load(std::sync::atomic::Ordering::Relaxed)
    }

    fn reconnect(&self, tx: &CatalogueTx, goes: i64, stays: i64) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        anyhow::ensure!(goes != stays, "A track can't be itself");
        let (retired, record): (bool, Option<i64>) = tx.query_row("SELECT retired_at IS NOT NULL, record FROM tracks WHERE id = ?1", [goes], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.context("That track is not known")?;
        anyhow::ensure!(taken_by(tx, goes)? == goes, "That track was taken already");
        let here = |track: i64| -> Result<bool> { Ok(tx.prepare_cached(&format!("SELECT 1 FROM files WHERE track = ?1 AND {PRESENT}"))?.exists([track])?) };
        anyhow::ensure!(!here(goes)?, "That track has a file");
        anyhow::ensure!(here(stays)?, "That track has no file to take it");
        cratarr_catalogue::files::track_taken(tx, goes, retired, now())?;
        identify::taken_for_good(tx, goes, stays)?;
        cratarr_discography::records::retire_left(tx, record, now())?;
        // A record whose other tracks are retired rows follows them too (the zero-track line above is for none at all).
        self.tracks_changed(tx, now())?;
        self.told_after_commit(tx);
        Ok(())
    }

    #[expect(clippy::too_many_lines, clippy::excessive_nesting, reason = "over the limit when it was set (decision 0117)")]
    fn assign(&self, tx: &Connection, albums: &[AlbumCopy], now: i64, moving: bool) -> Result<(usize, Vec<Option<i64>>)> {
        // SE2: the catalogue's tables written here, made as the catalogue.
        let _catalogue = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        let mut held = Held::read(tx)?;
        held.ranked(albums);
        // Who to hold a new album against: the albums that have a record, by name and by release, then the new ones as
        // they get theirs.
        let (mut by_name, mut by_release) = (HashMap::new(), HashMap::new());
        type ByName = HashMap<(String, String), Vec<(usize, i64)>>;
        type ByRelease = HashMap<String, Vec<(usize, i64)>>;
        fn note(i: usize, a: &AlbumCopy, record: i64, by_name: &mut ByName, by_release: &mut ByRelease) {
            by_name.entry((a.facts.artist.clone(), a.facts.title.clone())).or_default().push((i, record));
            if let Some(r) = &a.facts.release {
                by_release.entry(r.clone()).or_default().push((i, record));
            }
        }
        let mut records: Vec<Option<i64>> = albums.iter().map(|a| held.vote(a)).collect();
        // Each album's tracks as this pass leaves them.
        let mut tracks: Vec<Vec<i64>> = albums.iter().map(|a| a.tracks.iter().map(|t| t.0).collect()).collect();
        let mut take = Take::default();
        // Those told here to leave: what they join below is a record they are the same as, never one they are short of.
        let mut leaving: HashSet<usize> = HashSet::new();
        // The tracklists must match, always, so albums voting one record hold one set of tracks. Where the ids alone differ, a
        // file replaced outside Cratarr, the track is taken. Where the tracks do, a track added to one or one disc of a double
        // album retagged, the first by kind keeps the record, then the largest, then the first met (CR18: nobody has checked an
        // Incoming copy, and one account's own is no one else's), and the others are held against the rest as a new album is:
        // two albums, as a deluxe edition is its own record. What the ids hold together stays together whatever the tags say,
        // or a length fix in one copy would split it. A file gone for now splits nothing, nor a copy an album action is moving.
        let mut voting: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
        for (i, r) in records.iter().enumerate() {
            if let Some(r) = r {
                voting.entry(*r).or_default().push(i);
            }
        }
        for (record, list) in voting.iter().filter(|(_, l)| l.len() > 1) {
            let Some(keeps) = list.iter().copied().max_by_key(|i| (albums[*i].rank, albums[*i].tracks.len(), std::cmp::Reverse(*i))) else { continue };
            for i in list.iter().copied().filter(|i| *i != keeps) {
                if identity::same_record(&albums[i].facts, &albums[keeps].facts) {
                    take.place_by_place(&held, *record, &tracks[i], &tracks[keeps]);
                    continue;
                }
                // A take cannot be undone, so one by name stands only where it leaves the two one set of tracks, but for what
                // either lacks for now: a title two discs share is two tracks, and those discs go their own ways.
                let mut named = take.clone();
                named.by_name(&held, *record, (&tracks[i], &albums[i].facts.tracks), (&tracks[keeps], &albums[keeps].facts.tracks));
                let (mine, theirs) = (named.all(&tracks[i]), named.all(&tracks[keeps]));
                let (lacking, more): (Vec<i64>, Vec<i64>) = (theirs.difference(&mine).copied().collect(), mine.difference(&theirs).copied().collect());
                // Of the very same release a copy can be short of what the record has (the owner, 2026-11-07), arriving or for good,
                // and its ids hold it there whatever the tags say since. A track new to the record is no such thing: there the
                // other copy grew, and the one that holds all the record ever had leaves as any other, by Q8.
                let of_the_record = |list: &[i64]| list.iter().any(|t| held.record.get(t) == Some(record));
                let short = identity::same_release(&albums[i].facts, &albums[keeps].facts) && ((more.is_empty() && of_the_record(&lacking)) || (lacking.is_empty() && of_the_record(&more)));
                if short || (held.lacks_for_now(&albums[i], &lacking) && held.lacks_for_now(&albums[keeps], &more)) {
                    take = named;
                } else if !moving {
                    records[i] = None;
                    leaving.insert(i);
                }
            }
        }
        // CR19, the owner: a folder arriving file by file is short of a record you hold at every pass, so it is a record of its own
        // until its last file. A record less than a day old, alone in one folder, with no track shared with anything, is held
        // against the others as a new album is. Older ones never merge, so nothing played or favourited moves by this.
        let young: HashSet<i64> = {
            // SE2: the records' table read here, made as the records.
            let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
            tx.prepare("SELECT id FROM records WHERE born >= ?1")?.query_map([now - GONE_KEEP_SECS], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
        };
        let alone_in_a_folder = |a: &AlbumCopy, record: i64| {
            let held_here = a.tracks.iter().filter(|t| held.record.contains_key(&t.0)).count();
            held.files.get(&record) == Some(&held_here) && a.tracks.iter().all(|t| !held.shared.contains(&t.0))
        };
        let mut arriving: Vec<usize> = Vec::new();
        for (i, a) in albums.iter().enumerate() {
            match records[i] {
                Some(r) if young.contains(&r) && alone_in_a_folder(a, r) => arriving.push(i),
                Some(r) => note(i, a, r, &mut by_name, &mut by_release),
                None => {}
            }
        }
        // Of two that are one, the first by kind stands for them.
        arriving.sort_by_key(|i| std::cmp::Reverse(albums[*i].rank));
        for i in arriving {
            let (a, Some(r)) = (&albums[i], records[i]) else { continue };
            let named = by_name.get(&(a.facts.artist.clone(), a.facts.title.clone())).into_iter().flatten();
            let released = a.facts.release.iter().flat_map(|r| by_release.get(r)).flatten();
            if named.chain(released).any(|(j, _)| identity::same_record(&a.facts, &albums[*j].facts)) {
                records[i] = None;
            } else {
                note(i, a, r, &mut by_name, &mut by_release);
            }
        }
        // Each track a copy of its record lists: an album going elsewhere cannot take it along, and a file of it there lets go.
        let mut home: HashMap<i64, i64> = HashMap::new();
        for (list, record) in tracks.iter().zip(&records) {
            let Some(record) = record else { continue };
            home.extend(list.iter().map(|t| take.now(*t)).filter(|t| held.record.get(t) == Some(record)).map(|t| (t, *record)));
        }
        // Folders a fetcher placed for a record not had (C50): their albums are those records.
        let expected = cratarr_discography::discography_catalogue::records::expected_in(tx, now)?;
        // Copies Cratarr placed (COU.18): an arrival under one is judged against its record first (WM.8, T-WM-3).
        let placed = cratarr_discography::discography_catalogue::records::placed_in(tx)?;
        let mut not_had = None;
        let mut given = 0;
        // The records a track moved out of.
        let mut left = std::collections::HashSet::new();
        {
            // SE2: a record made here is the records' (the check asks as a statement is prepared).
            let mut born = {
                let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
                tx.prepare_cached("INSERT INTO records (born, title, artist, year) VALUES (?1, ?2, ?3, ?4)")?
            };
            let mut give = tx.prepare_cached("UPDATE tracks SET record = ?2, disc = ?3, number = ?4 WHERE id = ?1 AND (record IS NULL OR (?5 AND record != ?2))")?;
            let mut of_its_own = tx.prepare_cached("INSERT INTO tracks (born, disc, number) SELECT born, disc, number FROM tracks WHERE id = ?1")?;
            let mut let_go = tx.prepare_cached("UPDATE files SET track = ?3 WHERE folder = ?1 AND rel = ?2")?;
            for (i, a) in albums.iter().enumerate() {
                let record = match records[i] {
                    Some(r) => r,
                    None => {
                        // WM.8 (T-WM-3): the placement's record, the strongest evidence, read before any name or release. Only an
                        // album no record holds yet: a hand's split or join, and every album already settled, go by their tracks.
                        let provenance = match cratarr_discography::catalogue::provenance::placed_for(&placed, &a.files) {
                            Some(record) => cratarr_discography::catalogue::provenance::judged_in(tx, &a.files, a.facts.release.as_deref(), &a.facts.artist, record)?,
                            None => None,
                        };
                        let named = by_name.get(&(a.facts.artist.clone(), a.facts.title.clone())).into_iter().flatten();
                        let released = a.facts.release.iter().flat_map(|r| by_release.get(r)).flatten();
                        let same: Option<(usize, i64)> = named.chain(released).find(|(j, _)| identity::same_record(&a.facts, &albums[*j].facts)).copied();
                        // A folder of the very same release joins at once, short of the record or not yet held by it and more than
                        // it has (the owner, 2026-11-07). Held by it already and longer, it is a copy that grew, which is Q8's. Held against
                        // the longest there is, as a copy short of it says less of what its tracks are.
                        let arrives = |(j, r): &&(usize, i64)| {
                            let other = &albums[*j];
                            !leaving.contains(&i) && identity::short_of(&a.facts, &other.facts) && (a.tracks.len() < other.tracks.len() || !a.tracks.iter().any(|t| held.record.get(&t.0) == Some(r)))
                        };
                        let same = same.or_else(|| a.facts.release.iter().flat_map(|r| by_release.get(r)).flatten().filter(arrives).max_by_key(|(j, _)| albums[*j].tracks.len()).copied());
                        // Nothing here can take a record: every track stays with a file elsewhere, gone a while or in a trash.
                        // One with no record has nowhere to stay, and a row with no record is not served.
                        let stays = |t: &i64| {
                            let t = take.now(*t);
                            held.shared.contains(&t) && held.record.contains_key(&t) && !home.contains_key(&t)
                        };
                        if same.is_none() && tracks[i].iter().all(stays) {
                            continue;
                        }
                        // What another record keeps, its files here let go of, or they would be files of a track of that record in
                        // an album of this one, and never listed. A track of its own for each, as old as the file.
                        let elsewhere = |kept: &i64| home.get(kept).is_some_and(|r| Some(*r) != same.map(|s| s.1));
                        let mut own: HashMap<i64, i64> = HashMap::new();
                        let mut own_of = |kept: i64| -> rusqlite::Result<i64> {
                            if let Some(fresh) = own.get(&kept) {
                                return Ok(*fresh);
                            }
                            of_its_own.execute([kept])?;
                            own.insert(kept, tx.last_insert_rowid());
                            Ok(tx.last_insert_rowid())
                        };
                        for (at, track) in tracks[i].iter_mut().enumerate() {
                            let kept = take.now(*track);
                            if !elsewhere(&kept) {
                                continue;
                            }
                            let Some((folder, rel)) = a.files.get(at) else { continue };
                            let fresh = own_of(kept)?;
                            let_go.execute(params![folder, rel, fresh])?;
                            *track = fresh;
                            given += 1;
                        }
                        // A take goes by every row of a track, and so does this: a file beside these gone a while or not read is in
                        // no list, and left on the track it would come back a file of that record, in an album going by its own
                        // vote, and never be listed.
                        let beside = |(at, rel): &Place| a.files.iter().any(|(folder, file)| folder == at && dir_of(file) == dir_of(rel));
                        for (track, places) in held.gone.iter().filter(|(track, _)| elsewhere(&take.now(**track))) {
                            for (folder, rel) in places.iter().filter(|place| beside(place)) {
                                let_go.execute(params![folder, rel, own_of(take.now(*track))?])?;
                                given += 1;
                            }
                        }
                        let r = match (provenance, same) {
                            // Its record's copy (WM.10, WM.11): each file takes the record's track it pairs with.
                            (Some(provenance::Placed::Copy { record, takes }), _) => {
                                for (f, theirs) in takes {
                                    if let Some(ours) = tracks[i].get(f).copied() {
                                        take.pair(&held, record, ours, theirs);
                                    }
                                }
                                if let Some(((folder, dir), _)) = cratarr_discography::discography_catalogue::records::expected_of(&expected, &a.files) {
                                    // SE2: the records' table written here, made as the records.
                                    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
                                    tx.execute("DELETE FROM expected WHERE folder = ?1 AND dir = ?2", params![folder, dir])?;
                                }
                                record
                            }
                            // Another record, its edition, named by the rule from the record it was fetched for (WM.12, OQ-WM-3 (a)), the
                            // link and the names stored at the join so they outlive the item and the week.
                            (Some(provenance::Placed::Edition { of, title, artist }), _) => {
                                born.execute(params![now, title, artist, a.year])?;
                                let r = tx.last_insert_rowid();
                                {
                                    // SE2: the records' table written here, made as the records.
                                    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
                                    tx.execute("INSERT OR REPLACE INTO edition_links (record, of, how, at) VALUES (?1, ?2, 'placement', ?3)", params![r, of, now])?;
                                }
                                r
                            }
                            (None, Some((j, r))) if identity::same_record(&a.facts, &albums[j].facts) => {
                                take.place_by_place(&held, r, &tracks[i], &tracks[j]);
                                r
                            }
                            // By name and length, as place by place a file would take a track it is not.
                            (None, Some((j, r))) => {
                                take.by_name(&held, r, (&tracks[i], &a.facts.tracks), (&tracks[j], &albums[j].facts.tracks));
                                r
                            }
                            // A record not had that this album is (C50: expected here, else by its references, else by its
                            // list), else a new record.
                            (None, None) => {
                                let at = cratarr_discography::discography_catalogue::records::expected_of(&expected, &a.files);
                                match cratarr_discography::discography_catalogue::records::wanted_record(tx, a, at.as_ref().map(|(_, record)| *record), &mut not_had)? {
                                    Some(r) => {
                                        if let Some(((folder, dir), _)) = &at {
                                            // SE2: the records' table written here, made as the records.
                                            let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
                                            tx.execute("DELETE FROM expected WHERE folder = ?1 AND dir = ?2", params![folder, dir])?;
                                        }
                                        r
                                    }
                                    None => {
                                        born.execute(params![now, a.title, a.artist, a.year])?;
                                        tx.last_insert_rowid()
                                    }
                                }
                            }
                        };
                        // Those it lists are given it below, with their places.
                        for fresh in own.values().filter(|fresh| !tracks[i].contains(fresh)) {
                            tx.execute("UPDATE tracks SET record = ?2 WHERE id = ?1", params![fresh, r])?;
                        }
                        records[i] = Some(r);
                        note(i, a, r, &mut by_name, &mut by_release);
                        r
                    }
                };
                for (track, (_, disc, number)) in tracks[i].iter().zip(&a.tracks) {
                    let track = take.now(*track);
                    let changed = give.execute(params![track, record, disc, number, !held.shared.contains(&track)])?;
                    given += changed;
                    if changed > 0 {
                        left.extend(held.record.get(&track).copied());
                    }
                }
            }
            // Held against their albums now, they count as any other track from here.
            let mut settled = tx.prepare_cached("UPDATE tracks SET back = NULL WHERE id = ?1")?;
            for (track, _, _) in albums.iter().flat_map(|a| &a.tracks).filter(|(track, _, _)| held.back.contains(track)) {
                settled.execute([track])?;
            }
        }
        // What was taken goes for good, all its files to the track that stays, gone ones and those in a trash too. Remembered
        // first: what it was is read from those files. The user data follows at the next `Serve::built_now`. By id: of two
        // taken by one track the first keeps its AudioMuse row, the same one every run.
        let mut taken: Vec<i64> = take.to.keys().copied().collect();
        taken.sort_unstable();
        for goes in taken {
            let stays = take.now(goes);
            tx.execute(&format!("UPDATE tracks SET retired_at = ?2, record = NULL, back = NULL, {REMEMBER} WHERE id = ?1"), params![goes, now])?;
            identify::taken_for_good(tx, goes, stays)?;
            left.extend(held.record.get(&goes).copied());
            given += 1;
        }
        self.tracks_changed(tx, now)?;
        // Every track moved on, none retired: nothing in the rows now tells this record from one not had, so it goes here,
        // while the pass still knows it had them. Where their files lay goes with it (RF4): those rows are another record's now, and
        // a request of it reads where its copy went from this (`went_of`).
        let mut lay_in: HashMap<i64, std::collections::BTreeSet<i64>> = HashMap::new();
        for ((track, ..), (folder, _)) in albums.iter().flat_map(|a| a.tracks.iter().zip(&a.files)) {
            if let Some(record) = held.record.get(track).filter(|r| left.contains(*r)) {
                lay_in.entry(*record).or_default().insert(*folder);
            }
        }
        // SE2: the records' table written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        for record in &left {
            let lay = lay_in.get(record).map(serde_json::to_string).transpose()?;
            tx.execute(
                "UPDATE records SET retired_at = ?2, was_folders = ?3, was_gone = ?2 WHERE id = ?1 AND retired_at IS NULL AND NOT EXISTS (SELECT 1 FROM tracks t WHERE t.record = records.id)",
                params![record, now, lay],
            )?;
        }
        Ok((given, records))
    }

    fn facts_inputs(&self, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>) -> Result<cratarr_domain::facts_due::Stamps> {
        let served = Some(crate::app::app_catalogue::server_there(server)?);
        // The library its server's facts read (`ServeView::facts_library`): its credits and albums, none for a test's stand-in.
        let library = served.as_ref().and_then(|s| s.facts_library().cloned());
        Ok(cratarr_domain::facts_due::Stamps {
            folders: record_glue::stamp_of(&self.folders()),
            rules: record_glue::stamp_of(&self.folder_rules()),
            built: served.as_ref().map_or(0, |s| s.facts_changed_at()),
            marks: served.as_ref().map_or(0, |s| s.userdata().marks_stamp().unwrap_or(0)),
            credited: library.as_ref().map_or(0, |l| l.builds().saturating_sub(l.builds_for_genres())),
            genres: library.as_ref().map_or(0, |l| l.builds_for_genres()),
            by_hand: library.as_ref().map_or(0, |l| l.builds_by_hand()),
            written: self.facts_written().load(Ordering::Relaxed),
            words: served.as_ref().map_or(0, |s| record_glue::said_stamp(s)),
            // A person's own words: at once (the owner, 2026-12-07), apart from the services' (`said_stamp`, spaced).
            hand_words: served.as_ref().map_or(0, |s| s.userdata().hand_words_stamp().unwrap_or(0)),
        })
    }

    fn facts_due(&self, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>, now: i64) -> Result<Option<cratarr_domain::facts_due::Why>> {
        // Not before its library's first check since it opened: read from a library not yet built, every file's facts would
        // hold none of its credits or release types, and be served until their rebuild (a device's first index with them).
        if server.upgrade().is_some_and(|s| s.facts_library().is_some_and(|l| !l.checked_once())) {
            return Ok(None);
        }
        let kept = self.facts().lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|k| k.kept);
        let failed = self.facts_failure().lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|(f, _)| *f);
        Ok(cratarr_domain::facts_due::due(kept.as_ref(), &self.facts_inputs(server)?, self.facts_writes().since(), failed.as_ref(), now))
    }

    fn facts_waited(&self, secs: i64) {
        if let Some(kept) = self.facts().lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
            kept.kept.took = kept.kept.took.saturating_add(secs.max(0));
        }
    }

    fn facts_stamps(&self, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>) -> Result<cratarr_domain::facts_due::Stamps> {
        self.facts_inputs(server)
    }

    fn facts_that_stand(&self, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>, why: cratarr_domain::facts_due::Why) -> Result<Option<Arc<Vec<cratarr_rules::crates::Facts>>>> {
        let _one = self.facts_building().lock().unwrap_or_else(|p| p.into_inner());
        facts_as_they_stand(self, server, why)
    }

    fn build_crate_facts(&self, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>, _job: &cratarr_core::run::job::Job, why: cratarr_domain::facts_due::Why) -> Result<Arc<Vec<cratarr_rules::crates::Facts>>> {
        self.build_facts(server, why)
    }

    #[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
    fn build_facts(&self, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>, why: cratarr_domain::facts_due::Why) -> Result<Arc<Vec<cratarr_rules::crates::Facts>>> {
        let _one = self.facts_building().lock().unwrap_or_else(|p| p.into_inner());
        if let Some(facts) = facts_as_they_stand(self, server, why)? {
            return Ok(facts);
        }
        let began = std::time::Instant::now();
        // Its memory part by part (S4.0 by phase, the owner 2026-11-29): said with its size at the end.
        let mut steps = cratarr_core::memwatch::Steps::of("crate facts build");
        // What they are built from, read first: a write while they are built counts toward the next build.
        let inputs = self.facts_inputs(server)?;
        self.facts_writes().cleared();
        // (b): the version before let go first, so only one is ever held; readers answer "being prepared" until this one is in.
        if !record_glue::HOLD_OLD_WHILE_BUILDING {
            let old = self.facts().lock().unwrap_or_else(|p| p.into_inner()).take();
            drop(old);
            self.tell_facts_swapped();
        }
        let served = Some(crate::app::app_catalogue::server_there(server)?);
        let folders = self.folders();
        let rules = self.folder_rules();
        // The library its server's facts read (`ServeView::facts_library`): its credits and albums, none for a test's stand-in.
        let library = served.as_ref().and_then(|s| s.facts_library().cloned());
        // Beside the catalogue, not under its one lock: a play starting and every writer would wait out the whole read.
        let reader = self.reader()?;
        let shared = tracks_of_several(&reader)?;
        // Asked first, as nothing here may wait on the library with the catalogue held.
        let mut several: HashMap<i64, Option<Place>> = shared.iter().map(|t| (*t, None)).collect();
        if let Some(s) = served.as_ref().filter(|_| !shared.is_empty()) {
            let songs: Vec<String> = shared.iter().map(|t| cratarr_rules::ids::song(*t)).collect();
            for (song, place) in s.library().song_places(&songs)? {
                if let Some(t) = cratarr_rules::ids::track_of(&song) {
                    several.insert(t, Some(place));
                }
            }
        }
        steps.at("places");
        let mut facts = cratarr_analyses::analyses_catalogue::read_crate_facts(&reader, &folders, &rules, &several)?;
        drop(reader);
        steps.at("read");
        // One year, the record's (SIM.21): what similarity, a crate's year and Radio's era read.
        if let Some(s) = &served {
            match s.library().song_years() {
                Ok(years) => crate::app::app_catalogue::with_record_years(&mut facts, &years),
                Err(e) => tracing::warn!("crates: the records' years not read: {e:#}"),
            }
        }
        // Each track's own title and its record's, as served (issue #5: the crates' title axes).
        crate::app::app_catalogue::titles_served(&mut facts, served.as_deref());
        steps.at("years");
        // Its credited artists, the catalogue's credit by id as the library serves it (NAMES.11, NAMES.17, CRED.26; DC3a 3a-3).
        if let Some(l) = &library {
            match l.song_credits() {
                Ok(credits) => crate::app::app_catalogue::with_credits(&mut facts, &credits),
                Err(e) => tracing::warn!("crates: the tracks' credits not read: {e:#}"),
            }
        }
        steps.at("credits");
        if let Some(s) = &served
            && let Ok(types) = s.library().song_release_types()
        {
            for f in &mut facts {
                if let Some(t) = f.track.and_then(|t| types.get(&cratarr_rules::ids::song(t))) {
                    f.release_types = cratarr_rules::crates::word_list(t);
                }
            }
        }
        // And Classical where its album is one (0.10): a Type value of every list and crate.
        if let Some(s) = &served
            && let Err(e) = s.add_classical(&mut facts)
        {
            tracing::warn!("crates: Classical not read: {e:#}");
        }
        steps.at("types and classical");
        // Each song's album, its own server's library's (`facts_library`, as its credits: 3a-3), else the server's.
        let albums = match &library {
            Some(l) => l.song_album_map().inspect_err(|e| tracing::warn!("crates: the albums not read: {e:#}")).ok(),
            None => None,
        };
        steps.at("albums");
        if let (Some(s), Some(albums)) = (&served, &albums) {
            // Each file with its record's words and its own, from the one store (decision 0097): every source.
            if let Err(e) = s.add_words(albums, &mut facts) {
                tracing::warn!("crates: the words not read: {e:#}");
            }
        }
        steps.at("words");
        if let Some(albums) = &albums {
            // And with its album's id (0.11, quick crates: the Album axis, an album seed; an Out entry kept as its own list, NAMES.17),
            // one copy for all its tracks; its labels Discogs' for its album where its tags name none, as kept (never asked for here).
            let labels = match served.as_ref().map(|s| s.kept_labels()) {
                Some(Ok(labels)) => labels,
                Some(Err(e)) => {
                    tracing::warn!("crates: the labels not read: {e:#}");
                    Default::default()
                }
                None => Default::default(),
            };
            // Its record's labels by id (LBL.7, UPG.10): what a label's Out and "Label is" kept by id match, as the device's index says.
            let tied = self.labels_by_record().inspect_err(|e| tracing::warn!("crates: the records' labels not read: {e:#}")).unwrap_or_default();
            let mut shared: HashMap<&str, Arc<str>> = HashMap::new();
            for f in &mut facts {
                let Some(album) = f.track.and_then(|t| albums.get(&cratarr_rules::ids::song(t))) else { continue };
                f.album = Some(shared.entry(album.as_str()).or_insert_with(|| Arc::from(album.as_str())).clone());
                if let Some(of) = cratarr_domain::ids::served::record_number(album).and_then(|r| tied.get(&r)) {
                    f.label_ids = of.iter().map(|l| cratarr_domain::ids::served::label(*l).into()).collect();
                }
                if f.labels.is_empty()
                    && let Some(l) = labels.get(album)
                {
                    f.labels = cratarr_rules::crates::word_list(l);
                }
            }
        }
        steps.at("labels");
        // Each file's facts copied to their exact size, one at a time, the grown copy let go (S4.9: they keep ~150 MB for the 82
        // they say; a list grown by pushes keeps room for more). Said as its own step, so the harness shows what it gives back.
        // The list too: collected by pushes it doubled (0.19 memory, stage C: 65,536 places for 36,066 files, ~18 MB empty).
        facts.shrink_to_fit();
        // Each word one copy the files point at (0.19 memory, stage C: ~60 MB of the same words copied per file); after the
        // words' step, which sets them last.
        cratarr_rules::crates::share_words(&mut facts);
        for f in facts.iter_mut() {
            *f = f.clone();
        }
        cratarr_core::memwatch::give_back();
        steps.at("exact");
        let facts = Arc::new(facts);
        // Their core with them (a2): readers get both of the version before until both of this one are in.
        let core = Arc::new(cratarr_rules::crates::AlikeCore::of(&facts, &HashMap::new()));
        cratarr_core::memwatch::kept("alike", core.bytes() as u64);
        steps.at("core");
        let old = self.facts().lock().unwrap_or_else(|p| p.into_inner()).replace(KeptFacts { kept: cratarr_domain::facts_due::Kept { stamps: inputs, at: now(), took: began.elapsed().as_secs() as i64 }, facts: facts.clone(), core: core.clone() });
        // Who still holds the version before as it goes (S4.0): none, and what stays resident after is the allocator's.
        let old_held = old.as_ref().map_or(0, |k| Arc::strong_count(&k.facts) - 1);
        drop(old);
        // What keeps results over the version before lets go of it now (its layers, the radio's index), not at its next ask.
        self.tell_facts_swapped();
        steps.at("swapped");
        // What the build and the version before let go, handed back (the allocator keeps it otherwise: S4.0, 2026-11-29).
        cratarr_core::memwatch::give_back();
        steps.at("given back");
        self.facts_need_mb_field().store(steps.grew_mb(), Ordering::Relaxed);
        let (files, ms, mb, alike_mb) = (facts.len(), began.elapsed().as_millis() as u64, record_glue::facts_megabytes(&facts), core.bytes() / (1 << 20));
        tracing::info!(target: "library", files, ms, why = why.word(), facts_mb = mb, alike_mb, old_held, memory = %steps.line(), "crate facts built");
        // Its size in the memory's minute line (S0.2, SCENARIOS-S4 S4.0).
        cratarr_core::memwatch::kept("crate facts", mb << 20);
        Ok(facts)
    }

    fn assign_records(&self, albums: &[AlbumCopy]) -> Result<usize> {
        Ok(self.catalogue_file().write_blocking(|cat_tx| self.assign_records_own(cat_tx, albums))?.0)
    }

    fn assign_records_own(&self, tx: &CatalogueTx, albums: &[AlbumCopy]) -> Result<(usize, OwnWrite)> {
        let before = served_fingerprint(tx)?;
        let read_half_way = self.read_half_way().swap(false, Ordering::SeqCst);
        let (given, records) = self.assign(tx, albums, now(), read_half_way || self.copies_are_moving())?;
        let own = record_glue::keep_names(tx, albums, &records, before)?;
        Ok((given, own))
    }

    fn keep_files_names(&self, albums: &[AlbumCopy]) -> Result<()> {
        self.catalogue_file().write_blocking(|cat_tx| self.keep_files_names_own(cat_tx, albums)).map(|_| ())
    }

    fn keep_files_names_own(&self, tx: &CatalogueTx, albums: &[AlbumCopy]) -> Result<OwnWrite> {
        let before = served_fingerprint(tx)?;
        let records = {
            let mut st = tx.prepare_cached("SELECT record FROM tracks WHERE id = ?1")?;
            let mut records = Vec::with_capacity(albums.len());
            for a in albums {
                let mut of = None;
                for (track, ..) in &a.tracks {
                    if let Some(record) = st.query_row([track], |r| r.get::<_, Option<i64>>(0)).optional()?.flatten() {
                        of = Some(record);
                        break;
                    }
                }
                records.push(of);
            }
            records
        };
        record_glue::keep_names(tx, albums, &records, before)
    }

    fn merge_records(&self, tx: &CatalogueTx, from: i64, into: i64) -> Result<()> {
        merge_records_in(tx, from, into)?;
        Ok(())
    }

    fn join_placed_splits(&self) -> Result<Vec<(i64, i64)>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let links: Vec<(i64, i64, String)> = self.catalogue_file().write_blocking(|tx| {
            Ok(tx.prepare("SELECT record, of, how FROM edition_links ORDER BY record")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?)
        })?;
        let mut joined = Vec::new();
        for (split, of, how) in links {
            match self.catalogue_file().write_blocking(|tx| records::join_split_in(tx, split, of, &how)) {
                Ok(Some(pair)) => joined.push(pair),
                Ok(None) => {}
                Err(e) => tracing::warn!(target: "library", split, of, "a download's edition not joined to the record it was placed for: {e:#}"),
            }
        }
        Ok(joined)
    }

    fn join_copies(&self, tx: &CatalogueTx, a: i64, b: i64, kinds: &[(i64, cratarr_domain::settings::LibraryKind)]) -> Result<Option<(i64, i64)>> {
        let (from, into) = (a.max(b), a.min(b));
        let joined = records::join_had_in(tx, from, into, now(), kinds)?;
        Ok(joined.then_some((from, into)))
    }
}

#[cfg(any(test, feature = "test-utils"))]
mod tests;

/// Test support of the trait's sources, beside their tests: as each source named its own.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    pub use super::tests::testing::*;
    #[allow(unused_imports, reason = "its crate's tests read it; the test helpers' build alone reads none")]
    pub(crate) use super::tests::playing_testing::*;
    pub use super::tests::discover_testing::*;
    pub use super::tests::requests_testing::*;
    pub use super::tests::soulseek_testing::*;
    pub use super::tests::catalogue_labels_testing::*;
    pub use super::tests::catalogue_testing::*;
}

/// The facts kept, where the library's genres are all that moved since and no file's Classical with them (`Why::Genres`): what a
/// build would make again, noted as read with those genres. None where they are to be built.
fn facts_as_they_stand(cat: &Catalogue, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>, why: cratarr_domain::facts_due::Why) -> Result<Option<Arc<Vec<cratarr_rules::crates::Facts>>>> {
    if why != cratarr_domain::facts_due::Why::Genres {
        return Ok(None);
    }
    let genres = cat.facts_inputs(server)?.genres;
    let Some(facts) = cat.facts().lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|k| k.facts.clone()) else { return Ok(None) };
    if !server_there(server)?.classical_stands(&facts)? {
        return Ok(None);
    }
    if let Some(kept) = cat.facts().lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
        kept.kept.stamps.genres = genres;
    }
    tracing::info!(target: "library", files = facts.len(), "the crate facts stand: of the library only the words' genres moved, and no file's Classical");
    Ok(Some(facts))
}
