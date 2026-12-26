//! Cratarr as its own source (decision 0032): the library it serves over OpenSubsonic (decision 0030) seen through the
//! Source trait, so the pages, the Android app and the playlist and Incoming features work without a media server.
//! Tracks are `tr-<n>` and albums `al-…`, as the OpenSubsonic API hands them out; paths are the files' own, as the
//! container sees them. Favourites, plays and ratings are the owner account's (the first Subsonic account).
//!
//! Its libraries are the folders chosen in Settings (decision 0044, as the *arr apps' root folders), in their order:
//! `values["folders"]`. A library's id is its folder's path. The music folders found under the mounts (decision 0009:
//! within a mount that holds other mounts, each folder with audio; any other mount with audio, itself; see
//! `library_folders`) are what an install from before had, and what Settings suggests (`found_folders`,
//! `suggested_folders`).
//!
//! The player side (what plays, the controls, Play On) is decision 0031's and not here.

use cratarr_core::source::Album;

/// An album's artists as its card and list row carry them (MORE.1): each by its catalogue id and its one name, in order, one artist
/// too.
pub fn chips(artists: &[crate::serve::api::ArtistRef]) -> Vec<cratarr_core::source::AlbumArtist> {
    artists.iter().map(|r| cratarr_core::source::AlbumArtist { id: Some(r.id.clone()), name: r.name.clone() }).collect()
}

/// One of the library's albums as an album card, without what only a listing reads (its folder, format, bitrate,
/// length and tags): an artist's albums, Home's New for you before the lists were read again.
pub fn card(a: crate::serve::api::Album) -> Album {
    Album {
        added: a.created.as_deref().and_then(cratarr_domain::timestamp::parse_iso_epoch),
        title: a.name,
        artist: Some(a.artist),
        year: a.year,
        path: None,
        tracks: a.song_count,
        format: None,
        bitrate_kbps: None,
        duration_secs: None,
        tags: Vec::new(),
        library: None,
        copies: Vec::new(),
        artists: chips(&a.artists),
        editions: None,
        release: a.release,
        id: a.id,
    }
}
