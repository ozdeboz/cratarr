//! What Incoming tells Requests of its arrivals (OWN-1 base tier, row 18, a notice): a Keep, its Undo, a Delete's Undo, an
//! Incoming copy deleted. Requests implements it; the top hands it to Incoming once. Incoming awaits each where it happens, so
//! X1's order holds: a Delete's Undo opens its requests again before Lidarr fetches again.

use std::future::Future;
use std::pin::Pin;

use cratarr_store::journal::EventId;

/// A notice told and awaited.
pub type Told<'a> = Pin<Box<dyn Future<Output = ()> + Send + 'a>>;

/// Incoming's arrivals, as Requests hears them.
pub trait Arrivals: Send + Sync {
    /// A Keep of a copy of `record`, journal entry `id`: the requests it made done for their askers delivered at once ((c),
    /// AL02.8), named on its entry for its Undo (OQ-D1).
    fn kept(&self, id: EventId, record: i64) -> Told<'_>;
    /// A Keep's Undo, entry `id`: the requests it delivered open again as they were (OQ-D1).
    fn keep_undone(&self, id: EventId) -> Told<'_>;
    /// A Delete's Undo, entry `id`: the requests it closed (Y4) open again as they were.
    fn delete_undone(&self, id: EventId) -> Told<'_>;
    /// An Incoming copy of `record` deleted (V1, U3): no Placed Soulseek item stands for a copy of it any more.
    fn copy_deleted(&self, record: i64);
}
