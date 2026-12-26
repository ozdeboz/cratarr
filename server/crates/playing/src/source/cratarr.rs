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
use cratarr_domain::ids::AccountId;
use cratarr_core::run::Blocking;

use anyhow::{Context, Result, bail};

use cratarr_core::source::AlbumTrack;
use cratarr_store::userdata::parts::annotations::Kind as Item;
use cratarr_core::source::cratarr::blocking;
use cratarr_index::source::cratarr::card;
use cratarr_listening::app::listening_data::ListeningData;
use cratarr_discography::discography_catalogue::DiscographyCatalogue;
use cratarr_index::index_data::IndexData;

/// An artist's works by their id for life (`ar-<n>`; C55: an artist page asks by id, so one of two artists of a name is that
/// one): the albums crediting them, those they appear on, and the songs crediting them, with `account`'s plays and heart. One
/// with no albums here has none.
pub async fn artist_works_of(library: &std::sync::Arc<cratarr_index::serve::library::Library>, userdata: &std::sync::Arc<cratarr_store::userdata::UserData>, account: &AccountId, id: &str) -> Result<cratarr_core::source::ArtistWorks> {
    let (lib, aid) = (library.clone(), id.to_string());
    let (own, on, songs) = blocking(move || lib.artist_works(&aid)).await?;
    let ids: Vec<String> = songs.iter().map(|t| t.id.clone()).collect();
    let seen = userdata.blocking({ let account = account.to_owned(); let ids = ids.to_owned(); move |ud| ud.get(&account, Item::Song, &ids) }).await?;
    let favorite = artist_favorite_of(userdata, account.as_str(), id)?;
    let tracks = songs
        .into_iter()
        .map(|t| {
            let a = seen.get(&t.id);
            cratarr_core::source::ArtistTrack {
                plays: a.map_or(0, |a| a.play_count),
                played: a.and_then(|a| a.play_date),
                album_id: t.album_id.clone(),
                track: AlbumTrack {
                    id: t.id,
                    title: t.title,
                    artist: Some(t.artist).filter(|a| !a.is_empty()),
                    album: Some(t.album),
                    album_artist: Some(t.display_album_artist).filter(|a| !a.is_empty()),
                    year: t.year,
                    path: Some(t.path),
                    duration_secs: Some(t.duration as f64),
                    disc: t.disc_number,
                    number: t.track,
                },
            }
        })
        .collect();
    Ok(cratarr_core::source::ArtistWorks { albums: own.into_iter().map(card).collect(), appears_on: on.into_iter().map(card).collect(), tracks, favorite: Some(favorite) })
}

/// Whether an artist is `account`'s favourite, by their id for life (C55). Blocking.
pub fn artist_favorite_of(userdata: &cratarr_store::userdata::UserData, account: &str, id: &str) -> Result<bool> {
    Ok(userdata.get(&AccountId::from_raw(account) /* I2: base next */, Item::Artist, &[id.to_string()])?.get(id).is_some_and(|a| a.starred_at.is_some()))
}

/// An artist made `account`'s favourite or not by their id for life (C55): one the catalogue knows, though another has the name.
/// Blocking.
pub fn set_artist_favorite_of(catalogue: &cratarr_store::catalogue::Catalogue, userdata: &cratarr_store::userdata::UserData, account: &str, id: &str, on: bool) -> Result<bool> {
    let artist = cratarr_domain::ids::served::artist_number(id).context("That is not an artist")?;
    // An artist joined into another since (MATCH.9: an offline heart replayed after the join): the heart lands on that one.
    let artist = catalogue.merged_artists()?.get(&artist).copied().unwrap_or(artist);
    if catalogue.artist_named(cratarr_domain::ids::ArtistId::from_raw(artist))?.is_none() {
        bail!("This artist is no longer known");
    }
    let id = cratarr_domain::ids::served::artist(artist);
    userdata.file().write_blocking(|ud_tx| userdata.set_starred(ud_tx, &AccountId::from_raw(account) /* I2: base next */, Item::Artist, std::slice::from_ref(&id), on))?;
    // LVA.1: their view changed for this account alone.
    userdata.file().write_blocking(|ud_tx| userdata.artist_changed_for(ud_tx, &AccountId::from_raw(account) /* I2: base next */, &id))?;
    Ok(on)
}
