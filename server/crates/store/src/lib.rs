//! Cratarr's stores: the catalogue, the user data, the journal, crates and playlists, the served library (split from the server crate: SPLIT-PLAN.md).


pub mod albums;
pub mod app;
pub mod artists;
pub mod catalogue;
pub mod data_file;
pub mod entries;
pub mod files;
pub mod intake;
pub mod journal;
pub mod moved;
pub mod old_files;
pub mod opening;
pub mod placement;
pub mod schema;
pub mod serve;
pub mod settings;
pub mod tags;
pub mod triggers;
pub mod userdata;

/// The store's mark (SE2): a statement on a table the store's own file keeps for itself (the user data's `meta`) is the store's.
pub struct Mark;

impl cratarr_core::db::Owns for Mark {
    const OWNER: cratarr_domain::owners::Owner = cratarr_domain::owners::Owner::Store;
}
