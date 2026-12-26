//! The app's playlists (SP3-SCAN.md): the playlist service. The app's other parts are below it and above it.


pub mod follow;
pub mod insights_records;
pub mod library;
pub mod playlists;
pub mod playlists_catalogue;
pub mod playlists_data;
pub mod playlists_serve;
pub mod playlists_settings;
pub mod refind;
pub mod sync;

pub use playlists::{ByName, OpsAnswer, PlaylistOps, PlaylistService, PlaylistStats};
