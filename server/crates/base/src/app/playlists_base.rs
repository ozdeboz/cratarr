//! `playlists`' telling of the sources, in base: the connected sources told of a playlist file changed, as base's follow
//! and sync tell them; a name as the page compares names, as records' classical orders its works; and where an export finds
//! a track (`PlaceOf`).

use cratarr_rules::names::{name_key, natural_keys};

use cratarr_core::{source::PlaylistChange, source::PlaylistEvent};

use super::library::Library;

/// Best effort, in the background: every connected source hears about changed playlist files, each with the file's
/// path as it sees it.
pub fn tell_sources(lib: &Library, changes: Vec<(String, PlaylistChange)>) {
    let Some(music) = lib.music() else { return };
    for (a, s) in lib.connected() {
        let events: Vec<PlaylistEvent> = changes
            .iter()
            .map(|(name, change)| PlaylistEvent { name: name.clone(), path: crate::placement::playlist_path(&a.placement, &music, name), change: *change })
            .collect();
        cratarr_core::run::spawn(async move {
            if let Err(e) = s.playlists_changed(events).await {
                tracing::warn!("source {}: could not pass on playlist changes: {e:#}", a.cfg.id);
            }
        });
    }
}

/// A name as the page compares names (`localeCompare` at base sensitivity, numeric): case and the common accents
/// aside (`name_key`), each run of digits as its number. Classical's works are ordered by it too (0.12).
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    natural_keys(&name_key(a), &name_key(b))
}

/// Where an export finds a track by its server's id (`source`, `item`): the file that plays for whoever asks, as Served answers it
/// (`Listener::place`). The export's caller hands it in (OWN-1 S5, a port in base: Playlists and Served are peers). Blocking.
pub type PlaceOf = std::sync::Arc<dyn Fn(&cratarr_store::catalogue::Catalogue, &str, &str) -> Option<(i64, String)> + Send + Sync>;
