//! Who a stream is for, and the file that plays for them (`copies::copy_for`). Made once per request, before any blocking
//! work (a task handed work does not carry the request, `who`), and held through it: a stream, its waveform, its beats
//! and its gain are five requests a track, and a wind asks for up to 64 tracks at once.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;

use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueLinks, CatalogueFiles};
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use cratarr_domain::ids::FolderKey;
use cratarr_index::serve::api::Song;
use cratarr_index::serve::library::Library;
use cratarr_index::serve::listener::Listener;
use cratarr_store::catalogue::Catalogue;

/// The file a server's item is for this listener: Cratarr's own id names a track, and they hear its copy that plays;
/// another server's item names one file. Blocking.
pub fn place(listener: &Listener, cat: &Catalogue, source: &str, item: &str) -> Option<(i64, String)> {
    if source != cratarr_core::source::CRATARR {
        return cat.place_of_source(source, item);
    }
    let track = cat.track_of_source(source, item)?;
    listener.among(track, cat.files_of(track))
}

/// Which file of a song plays for `who`: the copy `copy_for` chose, else the row copy. Blocking.
pub fn file_for(library: &Library, cat: &Catalogue, song: &str, who: &Listener) -> Result<Option<(i64, String)>> {
    let files = cratarr_rules::ids::track_of(song).map(|t| cat.files_of(cratarr_domain::ids::TrackId::from_raw(t))).unwrap_or_default();
    library.file_for(song, &files, who)
}

/// The file of a song, as it plays for `who`.
pub async fn song_path(library: &Arc<Library>, cat: &Arc<Catalogue>, song: &str, who: Listener) -> Result<Option<PathBuf>> {
    let (library, read, id) = (library.clone(), cat.clone(), song.to_string());
    let found = cratarr_core::run::spawn_blocking(move || file_for(&library, &read, &id, &who)).await??;
    let folders = cat.folders();
    Ok(found.and_then(|(folder, rel)| folders.get(FolderKey::of_row(folder)).map(|root| root.join(rel))))
}

/// A track as the library serves it, with the numbers of the file that plays for this listener: its gains, tempo and
/// format are that file's, not the row copy's. Blocking.
pub fn song(listener: &Listener, cat: &Catalogue, source: &str, item: &str) -> Option<Song> {
    let library = listener.library.as_ref()?;
    // An id a take retired names the track that took it: a queue can hold one.
    let id = if source == cratarr_core::source::CRATARR { cat.track_of_source(source, item).map_or(item.to_string(), cratarr_domain::ids::TrackId::served) } else { library.song_ids(cat.track_of_source(source, item)?).ok()??.song_id };
    let mut song = library.songs_by_id(&[id]).ok()?.into_iter().next()?;
    if let Some((folder, rel)) = place(listener, cat, source, item)
        && let Err(e) = library.as_played(&mut song, FolderKey::of_row(folder), &rel)
    {
        tracing::warn!(target: "library", song = %song.id, reason = %format!("{e:#}"), "the numbers of the file that plays not read");
    }
    Some(song)
}
