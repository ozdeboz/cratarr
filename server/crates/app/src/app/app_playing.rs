//! The app as playing's functions read it (`playing_host::PlayingHost`, over `app_base`'s `BaseHost`).

use std::sync::Arc;

use super::App;
use cratarr_playing::{app::playing_host::Asked, app::playing_host::FileFacts, app::playing_host::PlayingHost};

impl PlayingHost for App {
    fn playlists(&self) -> &Arc<cratarr_playlists::app::playlists::PlaylistService> {
        &self.playlists
    }

    fn crates(&self) -> &Arc<cratarr_crates::app::crates::CrateService> {
        &self.crates
    }

    fn playing(&self) -> &cratarr_playing::app::playing::PlayingService {
        &self.playing
    }

    fn play_on(&self) -> &Arc<cratarr_playing::app::playon::PlayOn> {
        &self.play_on
    }

    fn visuals(&self) -> &Arc<cratarr_playing::app::visuals::GroupVisuals> {
        &self.visuals
    }

    fn album_moved_to<'a>(&'a self, source: &'a str, id: &'a str) -> Asked<'a, Option<String>> {
        Box::pin(async move {
            match self.incoming.album_fate(source, id).await {
                Some(cratarr_incoming::app::incoming::AlbumFate::Moved(now)) => Some(now),
                _ => None,
            }
        })
    }
}

/// The records' files' state as Incoming tells it (`file_facts::tell`), for the artist view (`PlayingService`'s slot).
/// Set where App has a server, of which it holds the parts the state is worked out from (G2.2: handed when App makes it).
pub struct AppFileFacts {
    pub library: Arc<cratarr_index::serve::library::Library>,
    pub catalogue: Arc<cratarr_store::catalogue::Catalogue>,
    pub userdata: Arc<cratarr_store::userdata::UserData>,
    /// The records whose files differ, as last counted.
    pub differ: Arc<cratarr_record_writes::app::file_facts::Differ>,
}

impl FileFacts for AppFileFacts {
    fn tell(&self, source: &str, albums: &mut [cratarr_core::source::Album]) {
        cratarr_record_writes::app::file_facts::tell(&self.library, &self.catalogue, &self.userdata, &self.differ, source, albums);
    }
}
