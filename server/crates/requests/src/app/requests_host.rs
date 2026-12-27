//! What the requests' functions read of the app (App's wiring, the app split's phase 1): what they use of the services it holds,
//! and what they ask of functions that still take the app (Lidarr as Discover reads it, the house's copy, a fetched track's run, the
//! requests' marks). The app implements it (`app_requests`); a function takes `app: &Arc<H>` with `H: RequestsHost`, so
//! its callers pass the app as before, and requests never names `App`. Health's and search's hosts take it as a supertrait, so none
//! of its methods is named as one of theirs.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use anyhow::Result;

/// A future a host hands back, as requests await it (inside the HTTP handlers and the workers: `Send`).
pub type Asked<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Base's `IntakeHost` is its supertrait (a catalogue folder's library name, Lidarr's client, as the intake card asks them): the app
/// answers each once, for the intake card and the requests alike.
pub trait RequestsHost: cratarr_base::app::intake_base::IntakeHost + cratarr_base::app::own_library::OwnLibrary {
    /// Soulseek's fetching for that server (`App::soulseek`, G2.3).
    fn soulseek(&self) -> &Arc<super::soulseek::Soulseek>;
    /// What Lidarr adds an album with: the profiles and root folder chosen on its page in Connections (`discover::add_with`).
    fn lidarr_add_with(&self) -> cratarr_fetchers::lidarr::AddWith;
    /// The house's copy of a record into an account's own music, as a Want's hands take it (`App::copy_for`).
    fn house(&self) -> &dyn super::requests::House;
    /// A passed fetch's change made a run on the one path (`file_runs::made`): kept before its file changes, taken up where a run
    /// names `kept` (what its Undo keeps) already; `also` written in its run's own transaction, given its Undo (RN's R2).
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn made(self: Arc<Self>, kept: std::path::PathBuf, plan: Box<dyn FnOnce(&cratarr_base::turn::Turn) -> Result<cratarr_base::app::file_runs_base::Planned> + Send>, also: Option<cratarr_store::intake::Also>, acting: &cratarr_domain::serve::who::Acting) -> Asked<'static, Result<cratarr_base::app::file_runs_base::Status>>;
    /// What became of the good copy a queued Keep waits for (`IncomingService::good_copy`): in the damaged file's place, or why none is.
    fn good_copy(&self, job: u64, put: std::result::Result<(), String>) -> Asked<'_, ()>;
    /// The requests' marks (`requests::marks`).
    fn request_marks<'a>(&'a self, library: &'a cratarr_index::serve::library::Library, catalogue: &'a Arc<cratarr_store::catalogue::Catalogue>, userdata: &'a Arc<cratarr_store::userdata::UserData>) -> Asked<'a, Result<Arc<cratarr_base::app::requests_base::Marks>>>;
}
