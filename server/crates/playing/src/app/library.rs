//! The library (decision 0011): the servers in use and where their music lies, the folders behind the libraries in
//! use, the Music folder's playlist store and the catalogue. The other services read it; changes to the servers go
//! through `switch_to`, one at a time.
use std::path::Path;

use anyhow::Result;
use cratarr_base::app::library::CATALOGUE_KEY;
use cratarr_base::app::library::FreshIds;
use cratarr_base::app::library::Library;
use cratarr_base::app::library::TOP_KEY;
use cratarr_base::app::library::top_in_stores;
use crate::app::playing_data::PlayingData;
use cratarr_catalogue::catalogue_ext::CatalogueScan;

/// Starts the ids afresh after they were lost (the owner's choice for a lost catalogue.sqlite, 0101): the new
/// catalogue's tracks and records become the truth, numbered from the next million above every old id the user data
/// remembers or names, in its tables and its JSON stores (an old id then names something missing, never something
/// else). The maps of ids that moved went with the lost file, so nothing leads an old id to its new one. What names an
/// old track is counted. Blocking; the administrators' (the API's guard).
pub fn fresh_track_ids(library: &Library) -> Result<FreshIds> {
    let ud = &library.playlists_db();
    let (references, named) = ud.track_references()?;
    let remembered: i64 = ud.meta(TOP_KEY)?.and_then(|v| v.parse().ok()).unwrap_or(0);
    let stores = library.data_dir_field().as_deref().map_or(0, |d| top_in_stores(Path::new(d)));
    let floor = (remembered.max(named).max(ud.top_named()?).max(stores) / 1_000_000 + 1) * 1_000_000;
    library.catalogue_field().file().write_blocking(|cat_tx| library.catalogue_field().number_above(cat_tx, floor))?;
    ud.file().write_blocking(|ud_tx| ud.set_meta(ud_tx, CATALOGUE_KEY, &library.catalogue_field().generation()))?;
    ud.file().write_blocking(|ud_tx| ud.set_meta(ud_tx, TOP_KEY, &floor.to_string()))?;
    library.catalogue_field().set_ids_lost(false);
    library.catalogue_field().poke();
    tracing::warn!("catalogue: track ids started afresh from {}", floor + 1);
    Ok(FreshIds { from: floor + 1, references: references.into_iter().map(|(table, rows)| (table.to_string(), rows)).collect() })
}
