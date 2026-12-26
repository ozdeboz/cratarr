//! A record's picture (COU.11, FA14): its kept cover where one was chosen, else its files', else a service's as it first answered; as it
//! is, or made small. Read from the served library's files and the catalogue's store together; made one at a time, at the library's own
//! turn.

use std::sync::Arc;

use anyhow::Result;
use cratarr_catalogue::catalogue_ext::CatalogueExt;
use cratarr_core::serve::now;
use cratarr_domain::ids::FolderKey;
use cratarr_domain::ids::served as ids;
use cratarr_index::serve::library::Library;
use cratarr_media::serve::art;
use cratarr_store::catalogue::Catalogue;

use crate::discography_catalogue::DiscographyCatalogue;

/// An album's art as it is: (content type, bytes, its fingerprint), by the record's one picture resolver (COU.11, FA14): its
/// kept cover where chosen (Cratarr's store, no file); else the folder's cover file, else the picture in its first track; else
/// a service's picture kept as it first answered. Blocking.
fn art_of(library: &Library, catalogue: &Catalogue, album: &str) -> Result<Option<(String, Vec<u8>, String)>> {
    let Some((folder, dir, cover, first)) = library.album_art(album)? else { return Ok(None) };
    let print = cover.as_deref().and_then(|c| c.split_once('_')).map(|(_, p)| p.to_string()).unwrap_or_default();
    let kept = match ids::record_number(album) {
        Some(record) => catalogue.kept_cover(record)?,
        None => None,
    };
    if let Some(k) = kept.as_ref().filter(|k| k.chosen()) {
        return Ok(Some((k.mime.clone(), k.bytes.clone(), print)));
    }
    // T-COU-22: the cover file, else the picture inside its files that speak, in track order (a file Cratarr placed, as placed,
    // says nothing).
    if let Some((ct, bytes)) = library.art_at(folder, &dir, None)? {
        return Ok(Some((ct, bytes, print)));
    }
    let placed = catalogue.placed_as_placed(folder)?;
    let mut files = library.art_files(album, folder, &dir)?;
    if files.is_empty() {
        files.extend(first);
    }
    for rel in files.into_iter().filter(|rel| !placed.contains(rel)) {
        if let Some((ct, bytes)) = library.art_at(folder, &dir, Some(rel))? {
            return Ok(Some((ct, bytes, print)));
        }
    }
    Ok(kept.map(|k| (k.mime, k.bytes, print)))
}

/// A file about to go to the trash (a better copy's replaced file, T-COU-15): where it gives its record's picture now (no cover
/// chosen, no cover file beside, the first of its copy's files that speak with a picture inside), that picture is kept in Cratarr's
/// store as the record's (`kept`, by `by`), so the record never loses it with the trash. Whether it was. Blocking.
pub fn keep_picture_of(library: &Library, catalogue: &Catalogue, album: &str, folder: FolderKey, rel: &str, by: &str) -> Result<bool> {
    let (Some(record), cat) = (ids::record_number(album), catalogue) else { return Ok(false) };
    if cat.kept_cover(record)?.is_some_and(|k| k.chosen()) {
        return Ok(false);
    }
    let Some((at, dir, _, first)) = library.album_art(album)? else { return Ok(false) };
    if at != folder || library.art_at(folder, &dir, None)?.is_some() {
        return Ok(false);
    }
    let placed = cat.placed_as_placed(folder)?;
    let mut files = library.art_files(album, folder, &dir)?;
    if files.is_empty() {
        files.extend(first);
    }
    for f in files.into_iter().filter(|f| !placed.contains(f)) {
        let Some((mime, bytes)) = library.art_at(folder, &dir, Some(f.clone()))? else { continue };
        if f != rel {
            return Ok(false);
        }
        let how = crate::discography_catalogue::covers::KEPT.to_string();
        let cover = crate::discography_catalogue::covers::Cover { mime, bytes, source: by.to_string(), who: None, at: now(), how, run: None, change: None };
        cat.file().write_blocking(|tx| cat.keep_cover(tx, record, &cover))?;
        return Ok(true);
    }
    Ok(false)
}

/// Whether a record shows a cover chosen in Cratarr's store (COU.11): what a track's own picture gives way to on its row and in
/// the media notification. Blocking.
pub fn has_chosen_cover(catalogue: &Catalogue, album: &str) -> Result<bool> {
    match ids::record_number(album) {
        Some(record) => Ok(catalogue.kept_cover(record)?.is_some_and(|k| k.chosen())),
        None => Ok(false),
    }
}

/// An album's cover image as it is: (content type, bytes); `None` when it has none.
pub async fn cover_bytes(library: &Arc<Library>, catalogue: &Arc<Catalogue>, album: &str) -> Result<Option<(String, Vec<u8>)>> {
    let (library, catalogue, album) = (library.clone(), catalogue.clone(), album.to_string());
    Ok(cratarr_core::run::spawn_blocking(move || art_of(&library, &catalogue, &album)).await??.map(|(ct, bytes, _)| (ct, bytes)))
}

/// A record's cover made small for a device (`art::jpeg_at`), a decode at a time as `cover`'s are; none where it has none or
/// it cannot be read.
pub async fn small_cover(library: &Arc<Library>, catalogue: &Arc<Catalogue>, album: &str, side: u32, quality: u8) -> Result<Option<Vec<u8>>> {
    let Some((_, bytes)) = cover_bytes(library, catalogue, album).await? else { return Ok(None) };
    // The picture read, counted for the background item it is part of, where it is one (the device covers' maker: SCENARIOS-AN1).
    cratarr_core::run::pace::read(bytes.len() as u64);
    let _turn = library.covers().turn().await?;
    Ok(cratarr_core::run::spawn_blocking(move || art::jpeg_at(&bytes, side, quality)).await?.ok())
}

/// A record's cover at most `size` pixels on its longer side, for a list or a grid (finding 86; the player and a panel keep the
/// whole one): made once, then from the disk cache, which a Subsonic client's sizes share. Its print is the library's word, so
/// a size made before costs no read of the picture, and the original is read only at the resizer's turn: a grid's asks waiting
/// for it hold nothing (finding 87). A record with no print yet is made each time, as nothing could tell its cache entry stale.
pub async fn sized_cover(library: &Arc<Library>, catalogue: &Arc<Catalogue>, album: &str, size: u32) -> Result<Option<(String, Vec<u8>)>> {
    let key = library.cover_stamps_ready().await.get(album).map(|print| format!("{album}:{print}:{size}"));
    if let Some(small) = key.as_deref().and_then(|k| library.covers().small(k)) {
        return Ok(Some(("image/jpeg".to_string(), small)));
    }
    let _turn = library.covers().turn().await?;
    // Made while this one waited.
    if let Some(small) = key.as_deref().and_then(|k| library.covers().small(k)) {
        return Ok(Some(("image/jpeg".to_string(), small)));
    }
    let (library, catalogue, album) = (library.clone(), catalogue.clone(), album.to_string());
    cratarr_core::run::spawn_blocking(move || -> Result<Option<(String, Vec<u8>)>> {
        let Some((ct, bytes, _)) = art_of(&library, &catalogue, &album)? else { return Ok(None) };
        // A picture the resizer cannot read, or one small enough already, goes as it is.
        Ok(Some(match art::resize(&bytes, size).ok().flatten() {
            Some(small) => {
                if let Some(key) = &key {
                    library.covers().keep_small(key, &small);
                }
                ("image/jpeg".to_string(), small)
            }
            None => (ct, bytes),
        }))
    })
    .await?
}
