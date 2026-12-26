//! What records' functions read of the app (App's wiring, the app split's phase 1): the services they use, as the app holds
//! them, over what base's functions read (`BaseHost`: the library and Cratarr's own, answered once). The app implements it
//! (`app_records`); a function takes `app: &Arc<H>` with `H: RecordsHost`, so its callers pass the app as before, and records
//! never names `App`. Discover's Lidarr pair is read through `&H`, its callers handing the app itself.

use std::sync::Arc;

pub trait RecordsHost: cratarr_base::app::base_host::BaseHost + Send + Sync + 'static {
    /// The albums of the Music library (`App::collection`).
    fn collection(&self) -> &Arc<cratarr_base::app::collection::CollectionService>;
    /// The artists' pages (`App::artists`).
    fn artists(&self) -> &Option<Arc<super::artists::ArtistInfo>>;
    /// Lidarr's connection as saved (`IncomingService::lidarr_state`).
    fn lidarr_config(&self) -> Option<cratarr_store::settings::LidarrConfig>;
    /// Lidarr's client, where it is connected and switched on (`IncomingService::lidarr_state`).
    fn lidarr(&self) -> Option<cratarr_fetchers::lidarr::Lidarr>;
    /// Records' handle, made with Cratarr's own library (`App::records`).
    fn records(&self) -> &Option<Arc<cratarr_discography::app::discography_db::DiscographyDb>>;
}
