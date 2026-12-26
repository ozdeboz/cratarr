//! What search reads of the app (App's wiring, the app split's phases 1 and 2), in search's own words (0.20, OWN-1 search
//! rows 11-14: a host trait is its user's): the services it uses, as the app holds them, over what base's functions read
//! (`BaseHost`: the library and Cratarr's own, answered once), and its views of the requests' marks,
//! an account's open requests, its Spotify albums and its crates, each owner's answer adapted by the app (`app_search`). A
//! function takes `app: &Arc<H>` with `H: SearchHost`, so its callers pass the app as before, and search never names `App`,
//! Requests or Crates.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use anyhow::Result;
use cratarr_domain::serve::who::Acting;
use cratarr_domain::ids::AccountId;

/// A future the host hands back, as search awaits it (inside the HTTP handlers and the tasks: `Send`).
pub type Answer<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A crate's id, its name and the tracks in it, as search finds a crate by them.
pub type CrateTracks = (String, String, Vec<String>);

/// A request still open (asked or approved) and not in the library, as search lists it.
#[derive(Clone, Debug)]
pub struct OpenRequest {
    pub id: i64,
    pub release_group: Option<String>,
    pub album: String,
    pub artist: String,
    pub year: Option<i32>,
    pub cover: Option<String>,
    /// The record asked for, the catalogue's, where it names one.
    pub record: Option<i64>,
}

/// An album on an account's Spotify not in the library, as search lists it.
#[derive(Clone, Debug)]
pub struct SpotifyAlbum {
    pub id: String,
    pub release_group: Option<String>,
    pub title: String,
    pub artist: String,
    pub year: Option<i32>,
    pub cover: Option<String>,
}

pub trait SearchHost: cratarr_base::app::base_host::BaseHost + Send + Sync + 'static {
    /// Playlist files, crates and what each account keeps of them (`App::playlists`).
    fn playlists(&self) -> &Arc<cratarr_playlists::app::playlists::PlaylistService>;
    /// The requests' marks (`requests::marks`).
    fn request_marks<'a>(&'a self, library: &'a cratarr_index::serve::library::Library, catalogue: &'a Arc<cratarr_store::catalogue::Catalogue>, userdata: &'a Arc<cratarr_store::userdata::UserData>) -> Answer<'a, Result<Arc<cratarr_base::app::requests_base::Marks>>>;
    /// `account`'s requests still open and not in the library, as the requests keep them.
    fn open_requests<'a>(&'a self, library: &'a cratarr_index::serve::library::Library, catalogue: &'a Arc<cratarr_store::catalogue::Catalogue>, userdata: &'a Arc<cratarr_store::userdata::UserData>, account: &'a AccountId) -> Answer<'a, Result<Vec<OpenRequest>>>;
    /// The albums on `account`'s Spotify not in the library; none without Spotify (G3 (d)), empty where they are not read.
    fn spotify_albums<'a>(&'a self, account: &'a AccountId) -> Answer<'a, Result<Option<Vec<SpotifyAlbum>>>>;
    /// The artists `account` leaves out everywhere, by their names.
    fn left_out_everywhere<'a>(&'a self, catalogue: &'a Arc<cratarr_store::catalogue::Catalogue>, userdata: &'a Arc<cratarr_store::userdata::UserData>, account: &'a AccountId) -> Answer<'a, Result<Vec<cratarr_store::userdata::ExcludedArtist>>>;
    /// The asking account's crates by id and name.
    fn crate_names<'a>(&'a self, acting: &'a Acting) -> Answer<'a, Result<Vec<(String, String)>>>;
    /// The asking account's crates with their tracks, libraries `without` switched off: made apart from the asking, so a task
    /// can make it behind (F45).
    fn crate_members(&self, without: Vec<String>, acting: Acting) -> Answer<'static, Result<Vec<CrateTracks>>>;
}
