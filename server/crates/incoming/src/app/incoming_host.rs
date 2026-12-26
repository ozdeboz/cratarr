//! What incoming's functions read of the app (App's wiring, the app split's phase 1): the services they use, as the app
//! holds them, and what they ask of functions that still take the app (the requests' fetcher). The
//! app implements it (`app_incoming`); a function takes `app: &Arc<H>` with `H: IncomingHost`, so its callers pass the app
//! as before, and incoming never names `App`. It is a runs host too (`RunsHost`, the journal among it): Incoming's sheets
//! start runs on the one path (OWN-1 S3).

use std::sync::Arc;

pub trait IncomingHost: cratarr_file_changes::runs_host::RunsHost + cratarr_base::app::own_library::OwnLibrary {
    /// The servers in use, the folders behind their libraries, the catalogue (`App::library`).
    fn library(&self) -> &Arc<cratarr_base::app::library::Library>;
    /// The albums of the Music library (`App::collection`).
    fn collection(&self) -> &Arc<cratarr_base::app::collection::CollectionService>;
    /// What reads its records' sources; none where Cratarr's own library is not open (`App::record_reader`).
    fn record_reader(&self) -> Option<&cratarr_records::app::reader::RecordReader>;
    /// New music, verdicts, Delete and Undo, Lidarr (`App::incoming`).
    fn incoming(&self) -> &Arc<super::incoming::IncomingService>;
}
