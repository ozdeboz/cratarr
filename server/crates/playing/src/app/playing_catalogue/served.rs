//! What the trait's methods from `store`'s `catalogue::parts::served` read of their own file, as it held it.
use cratarr_domain::ids::FolderKey;
use rusqlite::Connection;
use cratarr_catalogue::catalogue_ext::served::duration_of_in;
use cratarr_catalogue::catalogue_ext::served::place_of_source_in;
/// See `Catalogue::place_of_source`.
pub(super) fn place_of_source(db: &Connection, source: &str, item: &str) -> Option<(i64, String)> {
    place_of_source_in(db, source, item).ok().flatten()
}

/// See `Catalogue::duration_of`.
pub(super) fn duration_of(db: &Connection, folder: FolderKey, rel: &str) -> Option<u64> {
    duration_of_in(db, folder, rel).ok().flatten()
}
