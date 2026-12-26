//! The app as search reads it (`search_host::SearchHost`, over `app_base`'s `BaseHost`): each owner's answer in search's words
//! (OWN-1 search rows 11-14).

use std::sync::Arc;

use super::App;
use anyhow::Result;
use cratarr_domain::serve::who::Acting;
use cratarr_domain::ids::AccountId;
use cratarr_search::app::search_host::{Answer, CrateTracks, OpenRequest, SearchHost, SpotifyAlbum};
use cratarr_requests::app::requests_data::UserDataRequests;

impl SearchHost for App {
    fn playlists(&self) -> &Arc<cratarr_playlists::app::playlists::PlaylistService> {
        &self.playlists
    }

    fn request_marks<'a>(&'a self, library: &'a cratarr_index::serve::library::Library, catalogue: &'a Arc<cratarr_store::catalogue::Catalogue>, userdata: &'a Arc<cratarr_store::userdata::UserData>) -> Answer<'a, Result<Arc<cratarr_base::app::requests_base::Marks>>> {
        cratarr_requests::app::requests_host::RequestsHost::request_marks(self, library, catalogue, userdata)
    }

    fn open_requests<'a>(&'a self, library: &'a cratarr_index::serve::library::Library, catalogue: &'a Arc<cratarr_store::catalogue::Catalogue>, userdata: &'a Arc<cratarr_store::userdata::UserData>, account: &'a AccountId) -> Answer<'a, Result<Vec<OpenRequest>>> {
        use cratarr_requests::app::requests::not_in_library;
        use cratarr_domain::app::requests::APPROVED;
        use cratarr_domain::app::requests::PENDING;
        Box::pin(async move {
            let (userdata2, a) = (userdata.clone(), account.clone());
            let open: Vec<cratarr_store::userdata::Request> =
                cratarr_core::run::spawn_blocking(move || userdata2.requests(Some(&a), None, 1000)).await??.into_iter().filter(|r| r.status == PENDING || r.status == APPROVED).collect();
            let open = not_in_library(library, catalogue, open).await;
            Ok(open
                .into_iter()
                .map(|r| OpenRequest { id: r.id, release_group: r.release_group, album: r.album, artist: r.artist, year: r.year, cover: r.cover, record: r.record })
                .collect())
        })
    }

    fn spotify_albums<'a>(&'a self, account: &'a AccountId) -> Answer<'a, Result<Option<Vec<SpotifyAlbum>>>> {
        use cratarr_requests::app::spotify;
        Box::pin(async move {
            let Some(sp) = self.spotify.get().cloned() else { return Ok(None) };
            let a = account.clone();
            let albums = cratarr_core::run::spawn_blocking(move || spotify::albums(&sp, a.as_str(), None, &[], None)).await?.unwrap_or_default();
            Ok(Some(
                albums
                    .into_iter()
                    .filter(|x| x.status != spotify::marks::IN)
                    .map(|x| SpotifyAlbum { id: x.id, release_group: x.release_group, title: x.title, artist: x.artist, year: x.year, cover: x.cover })
                    .collect(),
            ))
        })
    }

    fn left_out_everywhere<'a>(&'a self, catalogue: &'a Arc<cratarr_store::catalogue::Catalogue>, userdata: &'a Arc<cratarr_store::userdata::UserData>, account: &'a AccountId) -> Answer<'a, Result<Vec<cratarr_store::userdata::ExcludedArtist>>> {
        Box::pin(async move {
            let (catalogue, userdata, a) = (catalogue.clone(), userdata.clone(), account.clone());
            cratarr_core::run::spawn_blocking(move || cratarr_crates::app::crates::out::named_list(&catalogue, &userdata, a.as_str())).await?
        })
    }

    fn crate_names<'a>(&'a self, acting: &'a Acting) -> Answer<'a, Result<Vec<(String, String)>>> {
        Box::pin(async move { Ok(self.crates.crate_names(acting).await?) })
    }

    fn crate_members(&self, without: Vec<String>, acting: Acting) -> Answer<'static, Result<Vec<CrateTracks>>> {
        let crates = self.crates.clone();
        Box::pin(async move { Ok(crates.crate_members(&without, &acting).await?) })
    }
}
