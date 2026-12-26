//! What the intake card asks of the app (OWN-1 S1, a port in base, in the card's own words: 0115 point 6): the main libraries'
//! folders, a library's name, Lidarr and slskd. The app implements it; the card takes it beside its server, so it never names
//! Requests' host or reads Requests' settings itself.

use std::future::Future;
use std::pin::Pin;

/// A future the host hands back, as the card awaits it (inside the HTTP handlers: `Send`).
pub type Asked<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The app, as the intake card asks it.
pub trait IntakeHost: Send + Sync {
    /// The catalogue folders of the main libraries (`Library::main_folders`).
    fn main_folders(&self) -> Vec<i64>;
    /// A catalogue folder's library, as Incoming names it (`IncomingService::library_name`).
    fn library_name(&self, source_id: &str, folder: cratarr_domain::ids::FolderKey) -> String;
    /// Lidarr's client, where it is set up.
    fn lidarr(&self) -> Option<cratarr_fetchers::lidarr::Lidarr>;
    /// slskd's client, where Soulseek is set up for the server (Requests' settings); none where it is not, or they cannot be read.
    fn slskd(&self) -> Asked<'_, Option<cratarr_fetchers::slskd::Slskd>>;
}
