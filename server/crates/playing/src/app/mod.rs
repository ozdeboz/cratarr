//! The app's playing (SP2-MOVE-NIGHT.md): Play On, the queue, devices, radio, home, playlists and crates, the visuals.
//! The app's other parts are below it and above it.

pub mod apps_playing;
pub mod describe;
pub mod kodi;
pub mod playing;
pub mod playing_host;
pub mod play;
pub mod playon;
pub mod queue;
#[cfg(test)]
mod labels_playing_tests;
pub mod library;
pub mod playing_catalogue;
pub mod playing_data;
pub mod queue_requests;
#[cfg(test)]
mod queue_cases;
pub mod radio;
pub mod similar;
pub mod together;
pub mod visuals;
pub mod playon_players;

pub use playing::{AlbumMore, AlbumView, ArtistView, FromQueue, PlayingService, StateView, TrackStateView};
pub use playon::{PlayOn, PlayOnSettings, PlayOnSettingsView, QueueTracks, Report as PlayerReport};
