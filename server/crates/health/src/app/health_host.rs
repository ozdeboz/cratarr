//! What Health's checks read of the app (App's wiring, the app split's phases 1 and 2): the services they use, as the app
//! holds them, over what base's functions read (`BaseHost`: the library, Cratarr's own and the Settings page, answered
//! once), and what the owners on Health's own tier answer (Incoming, Play On, the requests), in Health's own views: the
//! app adapts each owner's answer (OWN-1, code shape's cuts 28-30). The app implements it (`app_health`); Health's checks take
//! it as `&dyn HealthHost` (`health::Checks`), and Health never names `App`.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use cratarr_domain::app::health_findings::Finding;

/// A future a host hands back, as Health awaits it (inside the HTTP handlers: `Send`).
pub type Asked<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The records still short of tracks, by id, each with what it lacks.
pub type RecordsShort = HashMap<String, cratarr_domain::incomplete::Incomplete>;

/// A library as Health's items name it: its id, and its name as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryNamed {
    pub id: String,
    pub name: String,
}

/// A server's albums in Incoming as Health stands them against the kept copies (`App::albums`' sources): its id, its
/// libraries, its albums with their copies.
#[derive(Debug, Clone, Default)]
pub struct Copies {
    pub source: String,
    pub libraries: Vec<LibraryNamed>,
    pub albums: Vec<cratarr_core::source::Album>,
}

/// An Incoming conversion that failed (its queue's job) or a move given up, as Health's item names it: the album it is of, and why.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Failed {
    pub source: String,
    pub album: String,
    pub title: String,
    pub why: Option<String>,
}

/// A record arrived in Incoming, waiting to be added (the intake cards' list), as Health's item names it. `judged`: a
/// verdict names it (an upgrade, a duplicate), so it is on that verdict's item instead.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Arrived {
    pub source: String,
    pub album: String,
    pub title: String,
    pub artist: String,
    pub judged: bool,
}

pub trait HealthHost: cratarr_base::app::base_host::BaseHost + Send + Sync + 'static {
    /// Playlist files, crates and what each account keeps of them (`App::playlists`).
    fn playlists(&self) -> &Arc<cratarr_playlists::app::playlists::PlaylistService>;
    /// The commands' one path, its changes' steps (`App::commands`).
    fn commands(&self) -> &Arc<cratarr_base::app::commands::Commands>;
    /// The outside services Cratarr calls out to, their turns' holds (`App::outside`).
    fn outside(&self) -> &Arc<cratarr_outside::app::outside::Outside>;
    /// Incoming's albums, each server's, with the copies they stand against (the Library's one list, `App::albums`); `only`, a server
    /// and an album of it: that album alone.
    fn incoming_copies<'a>(&'a self, only: Option<(&'a str, &'a str)>, acting: &'a cratarr_domain::serve::who::Acting) -> Asked<'a, Vec<Copies>>;
    /// Incoming's conversions that failed (its queue's jobs).
    fn conversions_failed(&self) -> Vec<Failed>;
    /// The moves a stop cut short that could not begin again (Incoming's, CPY-8).
    fn moves_given_up(&self) -> Asked<'_, anyhow::Result<Vec<Failed>>>;
    /// The conversion queues set aside (each its name and when) and whether the queue is not kept (Incoming's, server outside 7).
    fn conversion_queue_aside(&self) -> (Vec<(String, Option<i64>)>, bool);
    /// Lidarr's settings and client, as Incoming holds them.
    fn lidarr(&self) -> cratarr_base::app::incoming_base::LidarrPair;
    /// Cratarr's players, as `acting` sees them (Play On's list).
    fn players(&self, acting: &cratarr_domain::serve::who::Acting) -> Vec<cratarr_base::app::playon_base::PlayerView>;
    /// The requests' own findings: Soulseek's and the requests' (`health_requests::check_requests`).
    fn requests_findings(&self) -> anyhow::Result<Vec<Finding>>;
    /// The disk floor (AL03): Cratarr's own library short of space, where it is open (`health_requests::short_of_space`).
    fn short_of_space(&self) -> Option<Finding>;
    /// The fetchers out of reach past their hour at `at`, each since when (`requests::fetchers_down`).
    fn fetchers_down(&self, at: i64) -> Vec<(&'static str, i64)>;
    /// The requests' marks on records (`requests::marks`).
    fn request_marks<'a>(&'a self, library: &'a cratarr_index::serve::library::Library, catalogue: &'a Arc<cratarr_store::catalogue::Catalogue>, userdata: &'a Arc<cratarr_store::userdata::UserData>) -> Asked<'a, anyhow::Result<Arc<cratarr_base::app::requests_base::Marks>>>;
    /// The Wants' hand-overs (DW6, DW17): Lidarr's refusals on its row, the Wants nothing fetches (`requests::handover_findings`).
    fn handover_findings<'a>(&'a self, library: &'a cratarr_index::serve::library::Library, catalogue: &'a Arc<cratarr_store::catalogue::Catalogue>, userdata: &'a Arc<cratarr_store::userdata::UserData>) -> Asked<'a, anyhow::Result<Vec<Finding>>>;
    /// The records arrived in Incoming and waiting to be added (the intake cards' list), or that album alone.
    fn arrived<'a>(&'a self, only: Option<&'a str>) -> Asked<'a, Vec<Arrived>>;
    /// The records found missing tracks whose rows still fit them (A3.4), each with its row, by id (OWN-1 health row 9); `only`: that
    /// record's alone.
    fn records_still_short<'a>(&'a self, library: &'a Arc<cratarr_index::serve::library::Library>, userdata: &'a Arc<cratarr_store::userdata::UserData>, only: Option<&'a str>) -> Asked<'a, anyhow::Result<RecordsShort>>;
    /// The records an administrator held complete, by id (Incoming's `album_complete`; OWN-1 health row 10); `only`: that record's alone.
    fn records_held_complete<'a>(&'a self, userdata: &'a Arc<cratarr_store::userdata::UserData>, only: Option<&'a str>) -> Asked<'a, anyhow::Result<HashSet<String>>>;
}
