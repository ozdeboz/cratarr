//! An artist's records not had, beside the requests that stand: Discover's list knows no requests, and requests no page.
use std::sync::Arc;

use anyhow::Result;
use cratarr_discover::app::discover::{ArtistMissing, with_asked};
use cratarr_domain::ids::{ArtistId, served};

/// `missing` (the page of `asked`, or of the artist it names itself: another's by A2.2, or one asked by name) with the editions of theirs
/// that are asked for on it, whatever pressing the house has (`discover::with_asked`).
pub async fn with_requests(cat: Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, asked: Option<i64>, missing: ArtistMissing) -> Result<ArtistMissing> {
    match missing.artist.as_deref().and_then(served::artist_number).or(asked) {
        Some(artist) => with_asked(cat, ArtistId::from_raw(artist), missing, cratarr_requests::app::requests::records_asked(userdata).await?).await,
        None => Ok(missing),
    }
}
