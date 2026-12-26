//! The app as incoming's functions read it (`incoming_host::IncomingHost`).

use std::sync::Arc;

use super::App;
use cratarr_incoming::app::incoming_host::IncomingHost;

impl IncomingHost for App {
    fn record_reader(&self) -> Option<&cratarr_records::app::reader::RecordReader> {
        self.record_reader.as_ref()
    }

    fn library(&self) -> &Arc<cratarr_base::app::library::Library> {
        &self.library
    }

    fn collection(&self) -> &Arc<cratarr_base::app::collection::CollectionService> {
        &self.collection
    }

    fn incoming(&self) -> &Arc<cratarr_incoming::app::incoming::IncomingService> {
        &self.incoming
    }
}
