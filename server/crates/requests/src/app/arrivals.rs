//! Incoming's arrivals as Requests hears them (base's `Arrivals`, OWN-1 base tier row 18): a Keep delivers the requests it made
//! done, an Undo opens again what its Keep delivered or its Delete closed, a deleted copy's Placed Soulseek items are forgotten.

use std::sync::Arc;

use cratarr_base::app::arrivals_base::{Arrivals, Told};
use cratarr_base::app::library::Library;
use cratarr_core::app::library::epoch_now;
use cratarr_store::journal::{EventId, Journal};

use super::requests::{CLOSED_BY_DELETE, Closed, DELIVERED_BY_KEEP};
use super::soulseek::Soulseek;

/// Requests over Incoming's library, the journal its entries are in and Soulseek's fetching: handed to Incoming at the top.
pub struct LibraryArrivals {
    pub lib: Arc<Library>,
    pub journal: Arc<Journal>,
    pub soulseek: Arc<Soulseek>,
}

impl Arrivals for LibraryArrivals {
    /// In the user data the requests are in (the library's, the server's); each catalogue folder's library as the running server
    /// has it (none: `kind_in`'s own rule). The requests' round delivers the others.
    fn kept(&self, id: EventId, record: i64) -> Told<'_> {
        Box::pin(async move {
            let (ud, c, kinds) = (self.lib.playlists_db().clone(), self.lib.catalogue(), self.lib.index().map(|i| i.kinds()).unwrap_or_default());
            let delivered = match cratarr_core::run::spawn_blocking(move || super::requests::deliver_in(&ud, &c, &kinds, Some(record))).await {
                Ok(d) => d,
                Err(e) => {
                    tracing::warn!("the requests a Keep made done were not delivered: {e}");
                    return;
                }
            };
            if !delivered.is_empty()
                && let Err(e) = self.journal.write_blocking(|tx| self.journal.done(tx, id, DELIVERED_BY_KEEP, epoch_now(), &serde_json::json!(delivered)))
            {
                tracing::warn!("the requests a Keep delivered were not kept for its Undo: {e:#}");
            }
        })
    }

    fn keep_undone(&self, id: EventId) -> Told<'_> {
        Box::pin(async move {
            let delivered: Vec<Closed> =
                self.journal.result(id, DELIVERED_BY_KEEP).ok().flatten().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
            if delivered.is_empty() {
                return;
            }
            let ud = self.lib.playlists_db().clone();
            if let Err(e) = cratarr_core::run::spawn_blocking(move || super::requests::undeliver(&ud, &delivered)).await {
                tracing::warn!("the requests a Keep delivered were not opened again: {e}");
            }
        })
    }

    /// In the user data the requests are in (the library's, the server's); kept on its entry by `requests::reject`.
    fn delete_undone(&self, id: EventId) -> Told<'_> {
        Box::pin(async move {
            let closed: Vec<Closed> =
                self.journal.result(id, CLOSED_BY_DELETE).ok().flatten().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
            if closed.is_empty() {
                return;
            }
            let ud = self.lib.playlists_db().clone();
            if let Err(e) = cratarr_core::run::spawn_blocking(move || super::requests::reopen(&ud, &closed)).await {
                tracing::warn!("the requests a Delete closed were not opened again: {e}");
            }
        })
    }

    fn copy_deleted(&self, record: i64) {
        super::soulseek::forget_placed(&self.soulseek, record);
    }
}
