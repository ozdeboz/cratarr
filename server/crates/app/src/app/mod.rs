//! Wiring (decision 0011): builds the feature services, answers the navigation header, and runs the background pass.
//! The HTTP handlers call the services directly; nothing here decides anything.
//!
//! - `library`: the servers in use, the folders behind their libraries, the playlist store, the catalogue;
//! - `playing`: what plays, the controls, adding it to a playlist;
//! - `playlists`: playlist files, edits, repairs, Play;
//! - `crates`: crates, Sounds like, the fits and the taste, Home's crates, what is excluded everywhere;
//! - `incoming`: new music, verdicts, Delete and Undo, Lidarr;
//! - `collection`: the albums of the Music library;
//! - `shelf`: reading album lists, shared by Incoming and Collection;
//! - `insights`: figures about the library and the playlists;
//! - `sync`: the user's own server playlists, kept in step with the files;
//! - `settings`: the Settings page.

use cratarr_base::{app::collection::CollectionService, app::commands, app::library::Library, app::library::SourceTab, app::settings::SettingsService, app::settings_base, app::shelf, app::VERSION};
use cratarr_crates::app::crates::CrateService;
use cratarr_incoming::app::incoming::IncomingService;
use cratarr_analyses::app::beat_this;
use cratarr_listening::app::plays::Plays;
use cratarr_playing::{app::playing::PlayingService, app::playon::PlayOn, app::visuals};
use cratarr_playlists::app::playlists::PlaylistService;
use cratarr_records::app::discogs;
use crate::app::insights::InsightsService;
use cratarr_requests::{app::soulseek, app::spotify};
use cratarr_analyses::app::audiomuse;

mod app_albums;
pub mod capabilities;
// The record as one object, read for its views (DC1a: OBJECT-MAP-2 §2.1).
pub mod core;
pub mod app_served;

/// Where what a read taught is written, the top's (OWN-1 records row 20): handed to Records' handle, and to a read with none.
pub fn learner() -> Arc<dyn cratarr_discography::serve::services::Learn> {
    Arc::new(crate::serve::told::RecordGlueLearns)
}
mod app_base;
mod app_records;
mod events;
pub mod filter;
mod app_health;
mod app_incoming;
mod app_runs;
pub mod kept;
pub mod missing;
mod app_playing;
mod app_home;
pub mod import_files;
#[cfg(test)]
mod every_copy;
#[cfg(test)]
mod file_words_tests;
#[cfg(test)]
mod facts_once_tests;
#[cfg(test)]
mod held_tests;
// GEN's tests on the whole app (lane C's run 2): Bandcamp's tags from a record's own page.
#[cfg(test)]
mod gen_words_tests;
#[cfg(test)]
mod search_missing_tests;
#[cfg(test)]
mod hs01_issues_tests;
// One record's own health: the whole library's answer about it, read of that record alone.
#[cfg(test)]
mod one_record_health_tests;
// The server's start: every loop that asks an outside source, begun in one place (LK.S1).
pub mod start;
#[cfg(test)]
mod start_tests;
// LK.S1: every schedule a moved lookup hangs on, begun by the server's start (run by name, in a process of its own).
#[cfg(test)]
mod lookups_schedules;
mod app_search;
mod app_requests;
mod app_undo;
// Incoming's tests that run the one path on the whole app, moved up (the app split's phase 2).
#[cfg(test)]
mod incoming_tests_top;
// Playing's test that runs on the whole app, moved up (the app split's phase 2).
#[cfg(test)]
mod playing_tests_top;
// The proof that moving the rules changes no answer (decision 0101 point 27), above every area it reads.
#[cfg(test)]
mod radio_proof;
#[cfg(test)]
mod radio_index_tests;
#[cfg(test)]
mod library_ids_tests;
#[cfg(test)]
mod crate_rows_tests;
#[cfg(test)]
mod filter_builds_tests;
#[cfg(test)]
mod facts_build_tests;
#[cfg(test)]
mod acting_guards_tests;
pub mod app_catalogue;
pub mod app_data;
pub(crate) mod app_facts_writes;
pub mod app_library;
pub mod app_moved;
pub mod app_serve;
// SCENARIOS-F53's app half: the arrival's row as read, its job, its Confirm.
#[cfg(test)]
mod arrival_row_tests;
pub mod artists;
pub mod covers;
pub mod crates;
#[cfg(test)]
mod tag_rules_tests;
#[cfg(test)]
mod credit_rule_tests;
// A record's card (Incoming's intake card) on the whole app, its one host.
#[cfg(test)]
mod intake_card_tests;
pub mod device_covers;
pub mod device_index;
pub mod discography_db;
pub mod discogs_facts;
#[cfg(test)]
mod discover_playing_tests;
pub mod facts_job;
pub mod file_facts;
pub mod file_runs;
pub mod file_words;
pub mod fix_plans;
pub mod follow;
pub mod health;
pub mod home;
pub mod incoming;
pub(crate) mod incoming_catalogue;
#[cfg(test)]
mod incoming_event_reads_tests;
#[cfg(test)]
mod incoming_s2_tests;
pub mod insights;
pub mod intake_card;
pub mod kodi;
#[cfg(test)]
mod labels_playing_tests;
pub mod library;
pub mod listenbrainz;
pub mod matching;
#[cfg(test)]
mod o7_tests;
pub mod playlists;
pub mod playon;
pub mod references;
pub mod references_door;
#[cfg(test)]
mod references_playing_tests;
pub mod related;
#[cfg(test)]
mod requests_event_reads_tests;
#[cfg(test)]
mod requests_s2_tests;
// Records not had that nobody sees, forgotten (RT01).
pub mod retention;
// What counts against each user's room (AL01).
pub mod room;
#[cfg(test)]
mod served_tests_listening;
#[cfg(test)]
mod served_tests_requests;
pub mod sync;
pub mod track_intake;
pub mod track_intake_base;
#[cfg(test)]
mod turn_tests;
#[cfg(test)]
mod u1_tests_incoming;
pub mod words;

use std::sync::Arc;

use anyhow::Result;
use serde::Serialize;

pub use events::connect as events;

use cratarr_core::config::Config;
use cratarr_store::{settings::Origin, settings::Saved};
use cratarr_playing::app::playing_data::PlayingData;
pub use cratarr_playing::app::playing::AlbumMore;
pub use cratarr_playing::app::playing::AlbumView;
pub use cratarr_playing::app::playing::ArtistView;
pub use cratarr_playing::app::playing::FromQueue;
pub use cratarr_playing::app::playing::StateView;
pub use cratarr_playing::app::playing::TrackStateView;

/// How often the background pass runs (see `App::sync`).
pub const SYNC_SECS: u64 = 30;

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct StatusView {
    pub connected: bool,
    /// A Music library is set and its folder found: playlists can be read and made.
    pub music: bool,
    /// Some enabled server has an Incoming library: the page shows incoming-music features.
    pub incoming: bool,
    /// Connected sources, for the source picker (`playing` is not checked here and always false).
    pub sources: Vec<SourceTab>,
    /// The server's name with one source; "n of m sources" with several.
    pub server_name: Option<String>,
    pub version: &'static str,
    /// What is wrong with the servers, one line each (a server that stopped processing changes).
    pub problems: Vec<String>,
}

pub struct App {
    pub library: Arc<Library>,
    /// The user's own server playlists, in step with the files (decision 0012).
    pub sync: Arc<cratarr_playlists::app::sync::SyncService>,
    pub playing: PlayingService,
    pub playlists: Arc<PlaylistService>,
    /// Crates over the playlists (decision 0024).
    pub crates: Arc<CrateService>,
    pub incoming: Arc<IncomingService>,
    pub collection: Arc<CollectionService>,
    pub insights: InsightsService,
    /// Artists' descriptions and photos from TheAudioDB, built slowly (Home's Artists to explore); none without a data
    /// folder.
    pub artists: Option<Arc<cratarr_records::app::artists::ArtistInfo>>,
    /// Spotify's lists (0073), this Cratarr's own (G3 (d) brought forward: never another App's): set where it has a data folder,
    /// none without; a test sets one in its own folder.
    pub spotify: std::sync::OnceLock<Arc<spotify::Spotify>>,
    pub settings: SettingsService,
    /// What happened to albums (decision 0011); the live channel tells the pages.
    pub journal: Arc<cratarr_store::journal::Journal>,
    /// The one command path and its one Undo (GF): its kinds registered here, its Changes in the journal's file.
    pub commands: Arc<commands::Commands>,
    /// Notices when a player changes, for the live channel.
    pub events: events::PlayerWatch,
    /// The players Cratarr commands itself: the Android app (decision 0031).
    pub play_on: Arc<PlayOn>,
    /// Plays the players tell, late too, each counted once (decision 0033, step 4).
    pub plays: Plays,
    /// Imports from media servers into the user data, one at a time (decision 0030, amended 2026-10-15): the job, and the sources
    /// `main` connects.
    pub importer: Arc<cratarr_listening::serve::import_job::Importer>,
    /// The visuals each sync group shares (decision 0046, amended).
    pub visuals: Arc<visuals::GroupVisuals>,
    /// The Opus copies kept for the app's streams on mobile data and smaller downloads; none without a data folder.
    pub opus_copies: Option<Arc<cratarr_playing::opus_copies::OpusCopies>>,
    /// Cratarr's own library (decision 0030), opened before the app: `main` always hands it; a test may not.
    pub served: Option<Arc<cratarr_served::serve::Serve>>,
    /// The stores of Cratarr's own library as they are handed on together; none without it.
    pub own_stores: Option<cratarr_base::app::own_library::OwnStores>,
    /// What reads its records' sources; none without Cratarr's own library.
    pub record_reader: Option<cratarr_records::app::reader::RecordReader>,
    /// Cratarr's own library as the crates' facts read it, owned here: their job holds it weakly (`start::loops`).
    pub facts_view: Option<Arc<app_served::FactsView>>,
    /// The library's builder, made with Cratarr's own library: owned here, told through Records' handle (`app_serve::ToBuilder`).
    pub builder: Option<Arc<app_serve::LibraryBuilder>>,
    /// Records' handle (0115 point 2): the hooks the top hands Records, made with Cratarr's own library (OWN-1 S6).
    pub records: Option<Arc<cratarr_discography::app::discography_db::DiscographyDb>>,
    /// Soulseek's fetching for this App's server (G2.3: one a server, never a locator): its round, its downloads, single-track fetch.
    pub soulseek: Arc<soulseek::Soulseek>,
    /// The bulk queue of this App's server (G2.3), Soulseek's handle in it; its worker's schedule holds it (`start::loops`).
    pub bulk_queue: Arc<cratarr_requests::app::track_intake::BulkQueue>,
    /// The sync play server, once it listens (`main`, decision 0037).
    pub snapcast: std::sync::OnceLock<Arc<cratarr_playing::snapcast::Snapcast>>,
    /// The filter's builds: an account's one at a time, a newer ask from a place stopping its older (FB1-FB3).
    pub builds: cratarr_core::run::builds::Builds,
    /// What the Subsonic apps report playing (`getNowPlaying`).
    pub apps_playing: Arc<cratarr_playing::app::apps_playing::Sessions>,
    /// Who asked for what, as last read; none without Cratarr's own library.
    pub requesters: Option<Arc<cratarr_requests::app::requests::ServedRequesters>>,
    /// The records whose files differ from what Cratarr holds, as last counted.
    pub differ: Arc<cratarr_record_writes::app::file_facts::Differ>,
}

/// The Library opened, the records following its catalogue's tracks, then the playlists' stores over it (`open_stores`), as one wait: App::new reads as its steps.
async fn with_stores(
    library: impl std::future::Future<Output = Result<Arc<Library>>>,
    served: Option<&Arc<cratarr_served::serve::Serve>>,
    playlists_db: &Arc<cratarr_store::userdata::UserData>,
) -> Result<(Arc<Library>, Arc<cratarr_playlists::playlists::Stores>)> {
    let library = library.await?;
    // Records follow the catalogue's tracks in its own writes (decision 0115 point 4): attached here, the writes before caught up.
    cratarr_core::run::Blocking::blocking(&library.catalogue(), |c| c.file().write_blocking(|cat_tx| c.attach_follow(cat_tx, Arc::new(cratarr_discography::records::Follow)))).await?;
    let stores = open_stores(served, playlists_db, &library).await;
    Ok((library, stores))
}

/// The playlists' stores, told the lines folder by the Library and opened over it at once, before anything reads them (the
/// owner's decision A): their changes logged by this server (decision 0087).
async fn open_stores(
    served: Option<&Arc<cratarr_served::serve::Serve>>,
    playlists_db: &Arc<cratarr_store::userdata::UserData>,
    library: &Arc<Library>,
) -> Arc<cratarr_playlists::playlists::Stores> {
    let users = served.map(|s| s.accounts.users.clone());
    let hook = cratarr_playlists::app::playlists_serve::playlist_hook(playlists_db.clone(), users.clone());
    let opening = crate::playlists::music_opening(playlists_db.clone(), library.catalogue(), library.playlist_copies(), hook.clone());
    let stores = Arc::new(cratarr_playlists::playlists::Stores::new(
        playlists_db.clone(),
        library.catalogue(),
        library.playlist_copies(),
        hook,
        opening,
        Box::new(move || users.as_ref().and_then(|u| u.owner())),
    ));
    library.tell_lines_to(stores.clone()).await;
    stores
}

impl App {
    /// Its outside services (G4's seam): its server's, which every question its work asks goes by; with no server, its own.
    pub fn outside(&self) -> Arc<cratarr_outside::app::outside::Outside> {
        self.soulseek.outside().clone()
    }

    /// `catalogue`: the catalogue its libraries are in, as the top opened it (its server's, but where a test keeps the two apart);
    /// `userdata_steps`: the user data file's open steps in order, as the top lists them (decision 0115 point 3), which open its own in
    /// memory when there is no server (with one, the server's user data is used).
    #[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
    pub async fn new(
        cfg: Config,
        saved: Saved,
        origin: Origin,
        served: Option<Arc<cratarr_served::serve::Serve>>,
        catalogue: Arc<cratarr_store::catalogue::Catalogue>,
        userdata_steps: Vec<cratarr_core::db::step::Step>,
    ) -> Result<Arc<Self>> {
        let last_music = saved.music_folder.or_else(|| cfg.playlist_dir.clone());
        // The playlists are kept in Cratarr's own library's user data (decision 0101); a test without one keeps them in
        // memory.
        let playlists_db = match &served {
            Some(s) => s.userdata.clone(),
            None => Arc::new(cratarr_store::userdata::UserData::open_with(None, &userdata_steps)?),
        };
        // Whether the user data names track ids: a catalogue that never gave one beside it was lost, not new (0101).
        let named = playlists_db.clone();
        let ids_named = move || named.track_references().map(|(rows, _)| !rows.is_empty());
        let library = Library::new(cfg.data_dir.clone(), last_music, saved.sources, saved.tag_rules, saved.naming, playlists_db.clone(), served.as_ref().map(|s| s.library.clone()), catalogue, ids_named, crate::source::cratarr::own_source(served.as_ref()));
        let (library, stores) = with_stores(library, served.as_ref(), &playlists_db).await?;
        let sync_file = cfg.data_dir.as_ref().map(|d| std::path::PathBuf::from(d).join("playlist-sync.sqlite"));
        // The one journal: its server's, opened before it, and the runner's jobs' (`main` attaches it there); an app with no server opens
        // its own.
        let journal = match &served {
            Some(s) => s.journal.clone(),
            None => Arc::new(cratarr_store::journal::Journal::open(cfg.data_dir.as_ref().map(|d| std::path::Path::new(d).join("journal.sqlite")).as_deref())?),
        };
        let sync_state = cratarr_playlists::sync_state::SyncState::open(sync_file.as_deref())?;
        // Its rows kept by the first administrator's playlists' ids, each read by its name now (SCENARIOS-DC1b UG3, DC1b.6).
        sync_state.key_by(cratarr_playlists::playlists::OwnerKeys::root(playlists_db.clone()));
        let sync = Arc::new(cratarr_playlists::app::sync::SyncService::new(library.clone(), stores, sync_state, journal.clone()));
        sync.listen();
        // The one turn over the libraries' files (0092's one lock): made once, handed to every writer of them.
        let turns = cratarr_file_changes::app::file_runs::turns(journal.clone());
        let playlists = Arc::new(PlaylistService::new(library.clone(), sync.clone(), journal.clone(), served.as_deref().map(crate::app::app_served::open_library)));
        let crates = Arc::new(CrateService::new(playlists.clone()));
        // What 0.15 kept by a playlist's key in Crates' suggestions follows it to its id, told once now (OWN-1 S4).
        playlists.tell_playlists_moved(crates.clone());
        // An account's plays, as Listening keeps them: what the playlists' table and rows show (base's `AccountPlays`, OWN-1 S5).
        if let Some(s) = &served {
            playlists.hear_plays(Arc::new(cratarr_listening::app::plays::KeptPlays(s.userdata.clone())));
        }
        // The change log's writer, one for the builder and for the commands' own rows (decision 0115 point 7).
        let log = served.as_ref().map(|s| Arc::new(cratarr_discography::log::RecordLog::new(library.catalogue(), s.userdata.clone(), s.library.clone())));
        // The library's builder, made here with the crates and the libraries a build needs (decision 0115 point 7): the app's own.
        let builder = served.as_ref().zip(log.as_ref()).map(|(s, log)| Arc::new(app_serve::LibraryBuilder::new(s.clone(), log.clone(), crates.clone(), library.clone())));
        // Soulseek's list, one for its fetching, which changes it, and for what keeps a record not had, which reads it (Records' handle
        // is handed that): made first, its file read at its first use.
        let soulseek_list = served.as_deref().map(|s| cratarr_requests::app::soulseek_list::SoulseekList::of(&s.outside, &s.data_dir));
        // Records' handle, the top's hooks on it (OWN-1 S6): the library's changes told to its builder, what was heard read as Requests keeps it, what a read taught written as the top writes it, what keeps a record not had as the top gathers it, its questions by the outside services
        // attached above. Made once the libraries, the playlists and the crates are, which ask for none of it, and before Soulseek, which holds it.
        let records = served.as_ref().zip(builder.as_ref()).zip(soulseek_list.as_ref()).map(|((s, b), list)| Arc::new(cratarr_discography::app::discography_db::DiscographyDb::new(Arc::new(app_serve::ToBuilder::of(b)), Arc::new(cratarr_incoming::app::intake_card::HeardOfRecords), learner(), crate::app::retention::Kept::of(s, list.clone()), s.outside.clone())));
        // Soulseek's fetching, this server's (G2.3); with no server, every read of it finds none. Made before Incoming, whose Delete
        // changes its list.
        let own_stores = served.as_deref().map(app_base::own_stores);
        let soulseek = Arc::new(match (&served, &own_stores, &records, &soulseek_list) {
            (Some(s), Some(stores), Some(r), Some(list)) => soulseek::Soulseek::of(stores, &s.outside, &s.journal, &s.data_dir, r, list.clone()),
            _ => soulseek::Soulseek::without_server(),
        });
        let files = cratarr_file_changes::ports::disk();
        let shelves = Arc::new(shelf::Shelves::new(library.clone(), cfg.data_dir.as_deref()));
        let collection = Arc::new(CollectionService::new(library.clone(), shelves.clone()));
        let incoming = Arc::new(IncomingService::new(
            library.clone(),
            served.as_ref().map(|s| s.accounts.users.clone()),
            files.clone(),
            journal.clone(),
            saved.lidarr,
            saved.trash_days,
            cfg.data_dir.as_deref(),
            shelves,
            turns,
        ));
        incoming.hear_arrivals(Arc::new(cratarr_requests::app::arrivals::LibraryArrivals { lib: library.clone(), journal: journal.clone(), soulseek: soulseek.clone() }));
        incoming.listen();
        let commands = Self::commands_of(&journal, served.as_ref(), log, records.as_ref(), &incoming).await;
        let playing = PlayingService::new(library.clone(), playlists.clone());
        let differ: Arc<cratarr_record_writes::app::file_facts::Differ> = Arc::default();
        if let Some(s) = &served {
            let (library, catalogue, userdata) = (s.library.clone(), s.catalogue().clone(), s.userdata.clone());
            playing.set_file_facts(Arc::new(app_playing::AppFileFacts { library, catalogue, userdata, differ: differ.clone() }));
        }
        let settings = SettingsService::new(
            library.clone(),
            files,
            playlists.clone(),
            incoming.clone(),
            cfg.bind,
            cfg.data_dir.as_deref(),
            origin,
        );
        let insights = InsightsService::new(library.clone(), crates.clone());
        let play_on = PlayOn::new(library.clone(), playlists.clone(), served.as_ref().map(|s| s.accounts.clone()), cfg.data_dir.as_deref());
        incoming.hear_queues(play_on.queues());
        let requesters = served.as_ref().map(|s| Arc::new(cratarr_requests::app::requests::ServedRequesters::new(s.library.clone(), s.catalogue.clone(), s.userdata.clone())));
        if let Some(r) = &requesters {
            incoming.hear_requesters(r.clone());
        }
        let plays = Plays::new(cfg.data_dir.as_deref(), served.as_ref().map(|s| s.userdata.clone()));
        // Its store opened: the loops that read the outside world (the artist builder, originals, Discogs' round, harvest, Spotify's
        // look) begin at the server's start (`start::loops`, LK.S1), never in the boot a test makes (LK.0's harness 3).
        // Discogs for its photos as App's server asks it (none: an App a test made with no server).
        let artist_discogs = served.as_ref().map_or_else(discogs::Discogs::anonymous, |s| discogs::Discogs::with(s.userdata.clone()));
        let artists = cratarr_records::app::artists::ArtistInfo::open(cfg.data_dir.as_deref(), artist_discogs);
        // Spotify's lists (0073): its store, and Discogs' `sources` provider: the boot's setups (R-N3).
        let its_spotify = std::sync::OnceLock::new();
        if let Some(s) = spotify::Spotify::open(cfg.data_dir.as_deref(), served.as_ref().map(|s| &s.library), served.as_ref().map(|s| &s.catalogue), served.as_ref().map(|s| &s.userdata), served.as_ref().map(|s| &s.outside)) {
            let _ = its_spotify.set(s);
        }
        if let Some(s) = &served {
            discogs::provide(s.outside.clone());
        }
        // Cratarr's own library (0032) built anew (a first start, a new layout): what was read from it while it was
        // empty is read again.
        if let Some(served) = &served {
            let mut built = served.library.subscribe_built();
            let (collection, incoming) = (collection.clone(), incoming.clone());
            cratarr_core::run::spawn(async move {
                while built.changed().await.is_ok() {
                    incoming.forget_lists().await;
                    collection.refresh().await;
                }
            });
        }
        // Shared visuals go with what they are shared by: a group's while a player is in it, a player's while it is
        // known.
        let visuals = Arc::new(visuals::GroupVisuals::new());
        {
            let (visuals, play_on) = (visuals.clone(), play_on.clone());
            let mut changed = play_on.subscribe();
            cratarr_core::run::spawn(async move {
                loop {
                    // Begun with the app: Cratarr's own work, every account's players (as its task had: no request).
                    let groups = play_on.list(&cratarr_domain::serve::who::Acting::Cratarr).into_iter().flat_map(|p| [Some(p.name), p.group]).flatten().collect();
                    visuals.keep_only(&groups);
                    if let Err(tokio::sync::broadcast::error::RecvError::Closed) = changed.recv().await {
                        return;
                    }
                }
            });
        }
        let opus_copies = cratarr_playing::opus_copies::OpusCopies::open(cfg.data_dir.as_deref());
        // The bulk queue, this server's (G2.3), Soulseek's handle in it.
        let bulk_queue = Arc::new(cratarr_requests::app::track_intake::BulkQueue::of(soulseek.clone()));
        incoming.hear_good_copies(Arc::new(cratarr_requests::app::track_intake::Mender(bulk_queue.clone())));
        // Only now: a Keep that meets a damaged track asks for a good copy of it.
        incoming.work();
        let app = Arc::new(Self {
            library,
            sync,
            playing,
            playlists,
            crates,
            incoming,
            collection,
            insights,
            artists,
            spotify: its_spotify,
            settings,
            journal,
            commands,
            events: Default::default(),
            play_on,
            plays,
            importer: Default::default(),
            visuals,
            opus_copies,
            facts_view: served.as_deref().map(app_served::FactsView::of),
            record_reader: served.as_deref().map(app_served::record_reader),
            own_stores,
            served,
            builder,
            records,
            soulseek,
            bulk_queue,
            snapcast: Default::default(),
            builds: Default::default(),
            apps_playing: Arc::default(),
            requesters,
            differ,
        });
        // What a Play On play names is chosen through app::play, as every play.
        app.play_on.set_app(&app);
        Ok(app)
    }

    /// The one path's commands (SE1b): the file kinds' window the trash's days as Settings has them now, each kind's Undo
    /// registered, and what a stop left between a Change's intent and its end settled by what its store shows.
    async fn commands_of(journal: &Arc<cratarr_store::journal::Journal>, served: Option<&Arc<cratarr_served::serve::Serve>>, log: Option<Arc<cratarr_discography::log::RecordLog>>, records: Option<&Arc<cratarr_discography::app::discography_db::DiscographyDb>>, incoming: &Arc<IncomingService>) -> Arc<commands::Commands> {
        let trash_days = {
            let incoming = incoming.clone();
            Arc::new(move || i64::from(settings_base::SettingsIncoming::trash_days(&*incoming)))
        };
        let changes = log.map(|l| l as Arc<dyn cratarr_core::serve::changes::ChangeLog>);
        let commands = Arc::new(commands::Commands::new(journal.clone(), changes, trash_days));
        // Records' handle is made with the server: both, or neither.
        if let (Some(s), Some(r)) = (served, records) {
            commands.register(Arc::new(cratarr_crates::app::crates::out::OutKind { catalogue: s.catalogue.clone(), userdata: s.userdata.clone() }));
            // Change cover's Undo (COU.11): the cover shown before, from Cratarr's store.
            commands.register(Arc::new(cratarr_records::app::covers::CoverKind { catalogue: s.catalogue.clone(), records: r.clone() }));
            // An artist's name by hand, and its Reset (NAMES.6): the hand's name before it back.
            commands.register(Arc::new(core::artists::RenameKind { serve: s.clone(), notices: r.notices().clone() }));
            // Two artists joined by hand (MATCH.8): everything the join moved back.
            commands.register(Arc::new(core::artists::JoinKind { serve: s.clone(), notices: r.notices().clone() }));
            // Artists kept apart by hand (class 1's Keep apart): listed again as perhaps one.
            commands.register(Arc::new(core::artists::KeepApartKind { serve: s.clone() }));
            // A label's Out everywhere (LBL.7, LBL.8) and two labels joined by hand (MATCH.8 (e)): each back as it was.
            commands.register(Arc::new(core::labels::LabelOutKind { serve: s.clone() }));
            commands.register(Arc::new(core::labels::LabelJoinKind { serve: s.clone(), notices: r.notices().clone() }));
            // A record's hand credit (MATCH.11's split, MATCH.12's change and Reset): every record it moved back.
            for kind in [cratarr_domain::change::ChangeKind::ArtistSplit, cratarr_domain::change::ChangeKind::RecordArtist] {
                commands.register(Arc::new(core::credit_hand::HandKind { serve: s.clone(), notices: r.notices().clone(), kind }));
            }
        }
        // What a stop left between a Change's intent and its end, settled by what its store shows.
        if let Err(e) = commands.settle().await {
            tracing::warn!(reason = %format!("{e:#}"), "the changes a stop left were not settled");
        }
        commands
    }

    /// For the navigation header.
    pub async fn status(&self) -> StatusView {
        let sources = self.library.connected();
        let mut statuses = Vec::new();
        for (_, s) in &sources {
            statuses.push(s.status().await.unwrap_or_default());
        }
        let up = statuses.iter().filter(|s| s.connected).count();
        let server_name = match statuses.as_slice() {
            [] => None,
            [one] => one.server_name.clone(),
            many => Some(format!("{up} of {} sources", many.len())),
        };
        let sources =
            sources.iter().map(|(a, _)| SourceTab { id: a.cfg.id.clone(), label: cratarr_base::app::library::label_of(&a.cfg), playing: false }).collect();
        StatusView {
            connected: up > 0,
            music: self.library.music().is_some(),
            incoming: self.library.incoming_on(),
            sources,
            server_name,
            version: VERSION,
            problems: self.library.problems(),
        }
    }

    /// AudioMuse's file taken in when it changed (decision 0054); a note in the log of what it brought.
    async fn audiomuse(&self) {
        let Some(dir) = self.library.data_dir() else { return };
        let (cat, path) = (self.library.catalogue(), std::path::Path::new(&dir).join(audiomuse::FILE));
        match cratarr_core::run::spawn_blocking(move || audiomuse::import_if_changed(&cat, &path)).await {
            Ok(Ok(Some(c))) => tracing::info!("audiomuse: {} tracks taken in, {} not in the library, {} unreadable lines", c.kept, c.unknown, c.bad),
            Ok(Ok(None)) => {}
            Ok(Err(e)) => tracing::warn!("audiomuse: {e:#}"),
            Err(e) => tracing::warn!("audiomuse: {e}"),
        }
    }

    /// Beat this!'s beats from the PC taken in, and the list of files still without them written for it, when it
    /// changed (decision 0049, amended); a note in the log of what came.
    async fn beat_this(&self) {
        let Some(dir) = self.library.data_dir() else { return };
        let (cat, dir) = (self.library.catalogue(), std::path::Path::new(&dir).to_path_buf());
        let done = cratarr_core::run::spawn_blocking(move || {
            let counts = beat_this::import_waiting(&cat, &dir)?;
            let wanted = beat_this::write_wanted(&cat, &dir)?;
            anyhow::Ok((counts, wanted))
        })
        .await;
        match done {
            Ok(Ok((counts, wanted))) => {
                if let Some(c) = counts {
                    tracing::info!("beats: {} files from the PC: {} tracks taken in, {} changed since, {} not in the library, {} unreadable lines", c.files, c.stored, c.stale, c.unknown, c.bad);
                }
                if let Some(n) = wanted {
                    tracing::info!("beats: {n} files listed for the PC");
                }
            }
            Ok(Err(e)) => tracing::warn!("beats: {e:#}"),
            Err(e) => tracing::warn!("beats: {e}"),
        }
    }

    /// The one background pass that keeps Cratarr in step with its sources and the library, run every
    /// `SYNC_SECS`. Sources offer no reliable change notifications (webhooks are optional plugins), so it looks:
    /// incoming lists every pass; dead playlist entries and sources still missing their libraries every other pass;
    /// the Music library's albums every quarter of an hour (reading them takes the server half a minute); the Incoming
    /// trash every hour.
    pub async fn sync(&self, pass: u64) {
        self.incoming.refresh().await;
        self.sync.pass().await;
        if pass.is_multiple_of(2) {
            self.incoming.catch_up().await;
            self.playlists.refresh_dead().await;
            self.library.retry_placement().await;
            self.settings.infer_naming().await;
            self.library.watch_servers().await;
        }
        if pass.is_multiple_of(30) {
            // On its own: half a minute of reading must not hold up the pass.
            let collection = self.collection.clone();
            cratarr_core::run::spawn(async move { collection.refresh().await });
        }
        if pass.is_multiple_of(120) {
            self.incoming.purge_trash().await;
        }
        // AudioMuse's analysis from the PC (decision 0054), when its file changed: every five minutes.
        if pass.is_multiple_of(10) {
            self.audiomuse().await;
        }
        // Beat this!'s, from the PC and for it (decision 0049, amended): as often, a pass apart.
        if pass % 10 == 5 {
            self.beat_this().await;
        }
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod app_app_testing {
    use std::path::{Path, PathBuf};
    use cratarr_catalogue::catalogue_ext::CatalogueCrateFacts;
    use crate::app::app_catalogue::AppCatalogue;

    /// The tests' watcher (OWN-1: with no watcher nothing builds the facts), as the crates' facts job builds them: woken by a
    /// read of `cat`, it builds them there and then where they are due, so the read that woke it takes them. Set once, as the
    /// job's is. They are `server`'s, held weakly as the job holds it (a server holds its catalogue).
    pub fn watched_at_once(cat: &cratarr_store::catalogue::Catalogue, server: std::sync::Weak<dyn cratarr_index::serve::view::ServeView>) {
        cat.set_facts_hook(Box::new(move |cat| built_where_due(cat, &server)));
    }

    /// [`watched_at_once`] for a server of the test's own, with the app's view of it (`FactsView`) made at each look: the server
    /// held weakly, as it holds its catalogue.
    pub fn served_at_once(cat: &cratarr_store::catalogue::Catalogue, serve: &std::sync::Arc<cratarr_served::serve::Serve>) {
        let serve = std::sync::Arc::downgrade(serve);
        cat.set_facts_hook(Box::new(move |cat| {
            let Some(serve) = serve.upgrade() else { return };
            let view: std::sync::Arc<dyn cratarr_index::serve::view::ServeView> = crate::app::app_served::FactsView::of(&serve);
            built_where_due(cat, &std::sync::Arc::downgrade(&view));
        }));
    }

    /// `cat`'s facts built there and then where they are due.
    fn built_where_due(cat: &cratarr_store::catalogue::Catalogue, server: &std::sync::Weak<dyn cratarr_index::serve::view::ServeView>) {
        use anyhow::Context as _;
        // Either failure in one warning, its words before its cause: each warn! scores the branches it expands to (0114).
        let built = cat.facts_due(server, cratarr_core::now()).context("the crate facts are not looked at").and_then(|due| match due {
            Some(why) => cat.build_crate_facts(server, &cratarr_core::run::job::Job::for_tests(), why).map(drop).context("the crate facts not built"),
            None => Ok(()),
        });
        if let Err(e) = built {
            tracing::warn!(target: "library", "{e:#}");
        }
    }

    /// `Serve::with_catalogue_for_tests`, its facts built by [`served_at_once`].
    pub fn with_catalogue_watched(catalogue: std::sync::Arc<cratarr_store::catalogue::Catalogue>) -> std::sync::Arc<cratarr_served::serve::Serve> {
        let serve = crate::app::app_serve::with_catalogue_for_tests(catalogue.clone());
        served_at_once(&catalogue, &serve);
        serve
    }

    /// The served `testing::on_two_folders`, its facts built by [`served_at_once`].
    pub fn on_two_folders_watched(name: &str) -> ([PathBuf; 2], std::sync::Arc<cratarr_store::catalogue::Catalogue>, std::sync::Arc<cratarr_served::serve::Serve>) {
        let (roots, cat, serve) = crate::app::app_serve::testing::on_two_folders(name);
        served_at_once(&cat, &serve);
        (roots, cat, serve)
    }

    /// A FLAC in `dir`, `name`, with these tags.
    pub fn tagged(dir: &Path, name: &str, tags: &[(lofty::tag::ItemKey, &str)]) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let path = cratarr_catalogue::tags::fixtures::flac(dir, name);
        let set = |t: &mut lofty::tag::Tag| {
            for (key, value) in tags {
                t.insert_text(*key, value.to_string());
            }
        };
        cratarr_file_changes::retag::rewrite(&cratarr_base::turn::Turn::for_tests(), &path, set, |_| Ok(())).unwrap();
        path
    }

    /// A fake Bandcamp's album page as its schema.org description lists its keywords, read by the client's own parser and kept as if
    /// just read: every read below is served it, and none asks Bandcamp.
    pub fn page(url: &str, keywords: &[&str]) -> cratarr_outside::bandcamp::Album {
        let data = r#"{"artist":"Quay","current":{"title":"Quay Lights"},"trackinfo":[{"track_num":1,"title":"One","duration":100.0}]}"#;
        let esc = data.replace('"', "&quot;");
        let ld = serde_json::json!({ "@type": "MusicAlbum", "keywords": keywords }).to_string();
        let html = format!(r#"<script type="application/ld+json">{ld}</script><script data-tralbum="{esc}"></script>"#);
        cratarr_outside::bandcamp::parse_album(&html, url).unwrap()
    }

    pub fn path(p: &Path) -> String {
        p.display().to_string()
    }

    /// Three libraries (MUSIC, IN, ARCHIVE), an account's own music, and a library since removed whose folder the catalogue
    /// still holds, each a folder with one file: (root, the folders in that order).
    pub fn folders(name: &str) -> (PathBuf, [PathBuf; 5]) {
        let root = cratarr_catalogue::tags::fixtures::dir(name);
        let all = [root.join("music"), root.join("in"), root.join("archive"), root.join("own").join("ann"), root.join("gone")];
        for d in &all {
            std::fs::create_dir_all(d.join("A")).unwrap();
            std::fs::write(d.join("A/01.flac"), "a").unwrap();
        }
        (root, all)
    }

    pub fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod incoming_app_testing {
    use std::sync::Arc;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_domain::ids::served as ids;
    use cratarr_domain::facts::{RefTrack, Reference};
    use cratarr_incoming::app::intake_card::{Row, which_release_row};
    use cratarr_catalogue::catalogue_ext::CatalogueFolders;
    #[cfg(test)]
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueTracks};
    #[cfg(test)]
    use crate::app::app_serve::AppServe;
    use cratarr_discography::discography_catalogue::{CatalogueReferences, CatalogueTracklists, CatalogueHoldings};

    pub struct Fx {
        pub served: Arc<cratarr_served::serve::Serve>,
    }

    /// A folder `A` holding one file, in a temporary folder named for `what`, its catalogue read and a test server
    /// built over it: the served library holds that one song. The folder is the caller's to remove. The file plans'
    /// tests share it (file_facts, file_words).
    #[cfg(test)]
    pub(crate) fn one_file_served(what: &str) -> (std::path::PathBuf, Arc<cratarr_served::serve::Serve>) {
        let dir = std::env::temp_dir().join(format!("cratarr-{what}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("A")).unwrap();
        std::fs::write(dir.join("A/1.mp3"), b"x").unwrap();
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![dir.clone()]).unwrap());
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let serve = cratarr_served::serve::Serve::open_on(None, &|_| None, cat).unwrap();
        serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        (dir, serve)
    }

    pub fn new() -> Fx {
        Fx { served: arrival_row_served() }
    }

    pub fn cat(fx: &Fx) -> &Arc<cratarr_store::catalogue::Catalogue> {
        fx.served.catalogue()
    }

    pub fn record(fx: &Fx, title: &str) -> i64 {
        crate::app::testing::cat(fx).record_for_tests(title, 0)
    }

    /// A copy of `record` in `folder`: each file (its place, its TITLE, its length) on a track of its own.
    pub fn copy(fx: &Fx, record: i64, folder: i64, files: &[(u32, String, i64)]) {
        for (n, title, ms) in files {
            let track = crate::app::testing::cat(fx).track_for_tests(record, *n);
            let number = n.to_string();
            crate::app::testing::cat(fx).file_for_tests(cratarr_domain::ids::FolderKey::of_row(folder), &format!("r{record}/{folder}/{n:02} {title}.mp3"), track, *ms, &[("title", title.as_str()), ("tracknumber", number.as_str())]);
        }
    }

    pub fn refer(fx: &Fx, record: i64, source: &str, kind: &str, value: &str, how: &str) {
        assert!({ let cat = crate::app::testing::cat(fx); cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &Ref::new(source, kind, value), how)) }.unwrap(), "{source} {value} kept");
    }

    pub fn keep(fx: &Fx, record: i64, source: &str, kind: &str, value: &str, tracks: &[(String, Option<i64>)]) {
        let list: Vec<RefTrack> = tracks.iter().zip(1..).map(|((title, ms), position)| RefTrack { side: None, disc: 1, position, title: title.clone(), length_ms: *ms, recording: Some(format!("{value}-rec-{position}")) }).collect();
        { let cat = crate::app::testing::cat(fx); cat.file().write_blocking(|cat_tx| cat.keep_list(cat_tx, record, &Reference::new(source, kind, value), &list, 1)) }.unwrap();
    }

    pub fn row(fx: &Fx, record: i64, folder: i64) -> Row {
        which_release_row(&crate::app::app_served::record_reader(&fx.served), &ids::record(record), Some(&(folder, String::new()))).unwrap()
    }

    /// The copy in `folder`'s holding: whether it is whole, as the holding reads it (HD1, HD2).
    pub fn whole(fx: &Fx, record: i64, folder: i64) -> bool {
        let kinds = fx.served.library.kinds();
        let places = cratarr_catalogue::serve::library::Places::of(&kinds, &crate::app::testing::cat(fx).folders());
        let copies = crate::app::testing::cat(fx).copies_of(&[record], &cratarr_catalogue::serve::library::library_of(&kinds, &places)).unwrap().remove(&record).unwrap_or_default();
        copies.copies.iter().find(|c| c.folder == folder).is_some_and(|c| cratarr_rules::holding::whole_of(c, copies.kept()))
    }

    pub fn by(row: &Row) -> Vec<&str> {
        row.release.by.iter().map(String::as_str).collect()
    }

    /// Track n's length: 200 s and n s.
    pub fn ms(n: u32) -> i64 {
        200_000 + i64::from(n) * 1_000
    }

    /// S1–S`n`, each its length (`ms`), as a list gives them.
    pub fn salt(n: u32) -> Vec<(String, Option<i64>)> {
        (1..=n).map(|i| (format!("S{i}"), Some(ms(i)))).collect()
    }

    /// Bandcamp's ten: S1–S10, each 0.6 s longer (agreeing with MusicBrainz's within the slack).
    pub fn salt_bandcamp() -> Vec<(String, Option<i64>)> {
        (1..=10).map(|i| (format!("S{i}"), Some(ms(i) + 600))).collect()
    }

    /// S1–S`n` as files, each its length.
    pub fn salt_files(n: u32) -> Vec<(u32, String, i64)> {
        (1..=n).map(|i| (i, format!("S{i}"), ms(i))).collect()
    }

    /// Salt Lines (F53's fixtures) with its three sure references: MusicBrainz's release read by its group, Bandcamp's page by
    /// MusicBrainz's link, Discogs' release by its master.
    pub fn salt_lines(fx: &Fx) -> i64 {
        salt_lines_as(fx, "")
    }

    /// Salt Lines as another record of its shape: its references' values end in `also` (a release is one record's alone).
    pub fn salt_lines_as(fx: &Fx, also: &str) -> i64 {
        let r = crate::app::testing::record(fx, &format!("Salt Lines{also}"));
        crate::app::testing::refer(fx, r, "musicbrainz", "release", &format!("R70{also}"), "group");
        crate::app::testing::refer(fx, r, "bandcamp", "album", &format!("P70{also}"), "link");
        crate::app::testing::refer(fx, r, "discogs", "release", &format!("D70{also}"), "link");
        r
    }

    /// A server of the tests' own, its catalogue in memory.
    pub fn arrival_row_served() -> Arc<cratarr_served::serve::Serve> {
        crate::app::app_serve::testing::with_empty_catalogue()
    }

}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod playing_app_testing {
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;
    use std::sync::atomic::Ordering::SeqCst;
    use anyhow::Result;
    use cratarr_playing::app::playing::RecordPage;
    use crate::app::app_catalogue::testing::open_at;
    use cratarr_records::app::references::testing::list;
    use cratarr_records::app::references::Read;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_catalogue::catalogue::identity::Ref;

    /// Waits for a gated reader's first question (its read begun), then a beat for any other.
    pub async fn first_asked(asked: &AtomicUsize) {
        for _ in 0..1_000 {
            if asked.load(SeqCst) > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("nothing was asked");
    }

    /// A reader held at a gate until the test opens it, then answering any reference with one track; it counts its questions.
    pub fn gated(gate: &Arc<tokio::sync::Semaphore>, asked: &Arc<AtomicUsize>) -> impl Fn(Ref) -> Asking + Clone + Send + Sync + 'static {
        let (gate, asked) = (gate.clone(), asked.clone());
        move |_: Ref| -> Asking {
            asked.fetch_add(1, SeqCst);
            Box::pin(lamplight_once_open(gate.clone()))
        }
    }

    /// What `gated`'s reads answer once `gate` lets them: one track, "Lamplight".
    pub async fn lamplight_once_open(gate: Arc<tokio::sync::Semaphore>) -> Result<Option<Read>> {
        let _open = gate.acquire().await;
        Ok(Some((list(&[("Lamplight", Some(200_000))]), None, Default::default())))
    }

    /// A record not had's page as the server answers it at `now`, its list asked for through `read`. The read's answers are held
    /// until the page is drawn (asked at once, answered after): an answer at once could otherwise land before the page reads the
    /// catalogue, which then shows its rows, not its read under way (2026-12-10: once, in 0.20's first landing gate's loaded run).
    pub async fn opened<R, F>(cat: &Arc<Catalogue>, record: i64, now: i64, read: R) -> cratarr_playing::app::playing::AlbumView
    where
        R: Fn(Ref) -> F + Send + Sync + 'static,
        F: std::future::Future<Output = Result<Option<Read>>> + Send + 'static,
    {
        let drawn = Arc::new(tokio::sync::Semaphore::new(0));
        let gate = drawn.clone();
        let held = move |r: Ref| {
            let (answer, gate) = (read(r), gate.clone());
            async move {
                // Closed once the page is drawn: the wait then ends at once.
                let _ = gate.acquire().await;
                answer.await
            }
        };
        let page = open_at(cat, record, now, held).await.unwrap();
        drawn.close();
        match page {
            Some(RecordPage::NotHad(v)) => *v,
            _ => panic!("al-{record} is no page of a record not had"),
        }
    }

    /// The titles of a page's rows.
    pub fn titles(v: &cratarr_playing::app::playing::AlbumView) -> Vec<String> {
        v.rows.iter().map(|r| r.name.clone().unwrap_or_default()).collect()
    }

    pub type Asking = std::pin::Pin<Box<dyn std::future::Future<Output = Result<Option<Read>>> + Send>>;
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod requests_app_testing {
    use std::sync::Arc;
    use std::time::Duration;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_domain::ids::served as ids;
    use std::collections::HashMap;
    use cratarr_core::app::reach::stand_ins::{Asked, StandIns};
    use cratarr_discography::discography_catalogue::CatalogueReferences;

    /// A record `title` with `files` files in folder `folder`, each tagged its title and number and `tags`, its files naming
    /// release `release` (a reference by its files).
    pub fn record_filed(served: &cratarr_served::serve::Serve, title: &str, files: u32, folder: i64, release: &str, tags: &[(&str, &str)]) -> i64 {
        let cat = served.catalogue();
        let record = cat.record_for_tests(title, 0);
        for n in 1..=files {
            let track = cat.track_for_tests(record, n);
            let number = n.to_string();
            let mut all = vec![("title", "Part"), ("tracknumber", number.as_str())];
            all.extend_from_slice(tags);
            cat.file_for_tests(cratarr_domain::ids::FolderKey::of_row(folder), &format!("{title}/{n:02} Part {n}.flac"), track, 200_000, &all);
        }
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &Ref::new("musicbrainz", "release", release), "files")).unwrap(), "{title}'s release by its files");
        record
    }

    /// An arrival: a record `title` with `files` files in Incoming, its files naming release `release` (a reference by its files).
    pub fn arrival(served: &cratarr_served::serve::Serve, title: &str, files: u32, release: &str) -> i64 {
        record_filed(served, title, files, IN2, release, &[])
    }

    /// The runner's job of the record's own reads, begun or kept its hour; none where none was begun.
    pub fn reads_job(record: i64) -> Option<cratarr_runner::Task> {
        cratarr_runner::runner().follow(cratarr_records::app::references::READS_KIND, &ids::record(record), "")
    }

    /// A release's id of the test's own (MusicBrainz' shape).
    pub fn release_id(n: u32) -> String {
        format!("7c1a2b3c-0000-4000-8000-{n:012}")
    }

    /// MusicBrainz' release `id`: one track, its recording a performance of a work whose composer is named (what the classical
    /// confirmation reads), and its group an album of 2019.
    pub fn release_json(id: &str) -> String {
        serde_json::json!({
            "id": id,
            "title": "Nightfall",
            "media": [{ "position": 1, "tracks": [{ "position": 1, "recording": { "id": format!("{id}-rec"), "title": "Nightfall, op. 3",
                "relations": [{ "type": "performance", "work": { "id": format!("{id}-work"), "title": "Nightfall, op. 3",
                    "relations": [{ "type": "composer", "artist": { "id": "5a0e5c3c-0000-4000-8000-000000000001", "name": "Ada Composer", "sort-name": "Composer, Ada" } }] } }] } }] }],
            "release-group": { "id": format!("{id}-group"), "primary-type": "Album", "first-release-date": "2019-03-01" },
        })
        .to_string()
    }

    /// Waits for the record's reads to end (a minute at most).
    pub async fn settled(record: i64) {
        for _ in 0..600 {
            if reads_job(record).is_some_and(|t| t.finished.is_some()) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("the reads of al-{record} never ended");
    }

    /// MusicBrainz' answers for `releases` (each its `release_json`), Discogs' an empty object, every other ask 404.
    pub async fn answering(releases: &[String]) -> StandIns {
        let paths: HashMap<String, String> = releases.iter().map(|r| (format!("/ws/2/release/{r}"), release_json(r))).collect();
        StandIns::set(Arc::new(move |a: &Asked| {
            Some(match (a.source, paths.get(&a.path)) {
                ("musicbrainz", Some(json)) => (200, json.clone()),
                ("discogs", _) => (200, "{}".to_string()),
                _ => (404, String::new()),
            })
        }))
        .await
    }

    /// How many times MusicBrainz was asked about release `r`, whatever its query.
    pub fn asked_of(stand_ins: &StandIns, r: &str) -> usize {
        stand_ins.asked().iter().filter(|a| a.source == "musicbrainz" && a.path == format!("/ws/2/release/{r}")).count()
    }

    /// The record's own reads, begun as an arrival begins them, and ended.
    pub async fn read(served: &Arc<cratarr_served::serve::Serve>, record: i64) {
        let task = cratarr_records::app::references::event_reads(&crate::app::app_served::record_reader(&served), record, cratarr_domain::event_reads::Event::Arrival).await;
        assert!(task.is_some(), "its reads begun");
        settled(record).await;
    }

    /// A server of the tests' own, its catalogue in memory with ids above `floor`, folder 1 its Incoming library.
    pub fn served(floor: i64) -> Arc<cratarr_served::serve::Serve> {
        served_in(floor, Vec::new())
    }

    pub const IN2: i64 = 1;

    /// `served`, its catalogue knowing its libraries' folders (`folders`, by their numbers), so Cratarr's own library built from it holds
    /// a record whose files lie in one (as retention's tests open theirs).
    pub fn served_in(floor: i64, folders: Vec<std::path::PathBuf>) -> Arc<cratarr_served::serve::Serve> {
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, folders).unwrap());
        cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, floor)).unwrap();
        let serve = cratarr_served::serve::Serve::open_on(None, &|_| None, cat).unwrap();
        serve.library.set_kinds(vec![(0, cratarr_domain::settings::LibraryKind::Main), (IN2, cratarr_domain::settings::LibraryKind::Incoming)]);
        serve
    }

}

/// Test support: each source's, as it was named.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    pub use super::app_app_testing::*;
    pub use super::incoming_app_testing::*;
    pub use super::playing_app_testing::*;
    pub use super::requests_app_testing::*;
}
