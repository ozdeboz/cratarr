//! The served library's covers as a running server knows them, kept with the library (decision 0115 point 7): each album's stamp as of
//! the last build, who is told when one changes, the covers made small before, and the turn of the one being made. Which picture a
//! record's cover is, its owners say; here is what the library shows.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, PoisonError, RwLock};

use anyhow::Result;
use cratarr_media::serve::art;

use cratarr_domain::ids::FolderKey;

use super::library::Library;

/// Each album's cover stamp, by its id; an album without a cover has none.
pub type Stamps = HashMap<String, String>;

/// Covers resized at a time (S4.17 made it two; speed-10 one again: each decode takes tens of MB, and speed-9's gate died with covers
/// resizing beside the reads on a 600 MB floor). The wait is said in the slow line.
const RESIZING: usize = 1;

/// An album's cover changed (0.9.7): its new stamp, none where it has no cover now. The live channel tells the pages
/// (app/events.rs `cover`), which ask for its cover again by the new stamp.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CoverChange {
    pub album: String,
    pub v: Option<String>,
}

/// One library's covers, since it opened.
pub struct Covers {
    /// Each album's stamp, as of the last build; read from the library when first asked.
    stamps: RwLock<Option<Arc<Stamps>>>,
    /// The covers a build changed.
    told: tokio::sync::broadcast::Sender<Arc<Vec<CoverChange>>>,
    /// The covers made small, on disk (`art`).
    small: art::Cache,
    /// The turn to make one: a client asks for hundreds at once, and decoding one takes tens of megabytes.
    turn: tokio::sync::Semaphore,
}

impl Covers {
    /// The covers of a library opened now, its small ones kept in `dir`; none kept in memory.
    pub(super) fn opened(dir: Option<PathBuf>) -> Self {
        Covers {
            stamps: RwLock::default(),
            told: tokio::sync::broadcast::channel(16).0,
            small: art::Cache::new(dir, art::CACHE_BYTES),
            turn: tokio::sync::Semaphore::new(RESIZING),
        }
    }

    /// The stamps as of the last build, where they were read since the library opened.
    fn kept_stamps(&self) -> Option<Arc<Stamps>> {
        self.stamps.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Every change of an album's cover from now on, a build's at once.
    pub fn subscribe(&self) -> tokio::sync::broadcast::Receiver<Arc<Vec<CoverChange>>> {
        self.told.subscribe()
    }

    /// The small cover made under `key` before.
    pub fn small(&self, key: &str) -> Option<Vec<u8>> {
        self.small.get(key)
    }

    /// A small cover kept under `key`.
    pub fn keep_small(&self, key: &str, bytes: &[u8]) {
        self.small.put(key, bytes);
    }

    /// The turn to make one small, waited for in the order asked and held until it goes. Said in the request's slow line (S4.17): a
    /// list's new covers wait here for one another, one CPU's resizes in a row.
    pub async fn turn(&self) -> Result<tokio::sync::SemaphorePermit<'_>> {
        let asked = std::time::Instant::now();
        let turn = self.turn.acquire().await?;
        cratarr_core::run::cost::permit_waited(asked.elapsed());
        Ok(turn)
    }
}

impl Library {
    /// The picture of what lies at (`folder`, `dir`): its cover file, else what is inside `first`, its first file.
    pub fn art_at(&self, folder: FolderKey, dir: &str, first: Option<String>) -> Result<Option<(String, Vec<u8>)>> {
        let Some(root) = self.roots().into_iter().find(|(f, _)| *f == folder).map(|(_, r)| PathBuf::from(r)) else {
            return Ok(None);
        };
        if let Some(file) = art::cover_file(&root.join(dir))
            && std::fs::metadata(&file).is_ok_and(|m| m.len() <= art::MAX_BYTES)
            && let Ok(bytes) = std::fs::read(&file)
        {
            let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let ct = cratarr_media::covers::content_type(name).unwrap_or_else(|| art::sniff(&bytes));
            return Ok(Some((ct.to_string(), bytes)));
        }
        Ok(first.and_then(|rel| art::embedded(&root.join(rel))))
    }

    /// The cover of a record's copy in `library`, as `cover_bytes` has it; none where it has no copy there.
    pub async fn copy_cover_bytes(self: &Arc<Self>, album: &str, library: &str) -> Result<Option<(String, Vec<u8>)>> {
        let (me, album, library) = (self.clone(), album.to_string(), library.to_string());
        cratarr_core::run::spawn_blocking(move || {
            let Some(folder) = me.folder_of_library(&library) else { return Ok(None) };
            let Some(copy) = me.copies_of(&album)?.into_iter().find(|c| c.folder == FolderKey::of_row(folder)) else { return Ok(None) };
            let first = me.first_file_of(&album, FolderKey::of_row(folder), &copy.dir)?;
            me.art_at(FolderKey::of_row(folder), &copy.dir, first)
        })
        .await?
    }

    /// Every album's cover stamp as of the last build (0.9.7): the page puts it on each cover's address, which may then be kept for good.
    /// Blocking where not read yet: a request's own path awaits [`Library::cover_stamps_ready`].
    pub fn cover_stamps(&self) -> Arc<Stamps> {
        if let Some(kept) = self.covers().kept_stamps() {
            return kept;
        }
        let read = Arc::new(self.read_cover_stamps().unwrap_or_else(|e| {
            tracing::warn!(target: "library", reason = %format!("{e:#}"), "cover stamps not read");
            Stamps::default()
        }));
        *self.covers().stamps.write().unwrap_or_else(PoisonError::into_inner) = Some(read.clone());
        read
    }

    /// [`Library::cover_stamps`] for an async path: the kept ones at once, the first read after a start off the runtime's workers.
    pub async fn cover_stamps_ready(self: &Arc<Self>) -> Arc<Stamps> {
        if let Some(kept) = self.covers().kept_stamps() {
            return kept;
        }
        let me = self.clone();
        cratarr_core::run::spawn_blocking(move || me.cover_stamps()).await.unwrap_or_default()
    }

    /// After a build: the stamps read again, and the covers that changed told (none before any page asked for them).
    pub fn covers_built(&self) {
        let now = match self.read_cover_stamps() {
            Ok(s) => Arc::new(s),
            Err(e) => {
                tracing::warn!(target: "library", reason = %format!("{e:#}"), "cover stamps not read");
                return;
            }
        };
        let before = self.covers().stamps.write().unwrap_or_else(PoisonError::into_inner).replace(now.clone());
        let Some(before) = before else { return };
        let changes = changes(&before, &now);
        if !changes.is_empty() {
            let _ = self.covers().told.send(Arc::new(changes));
        }
    }
}

/// The albums whose stamp differs between two builds, by id (none where the cover went).
fn changes(before: &Stamps, now: &Stamps) -> Vec<CoverChange> {
    let mut out: Vec<CoverChange> =
        now.iter().filter(|(id, v)| before.get(*id) != Some(*v)).map(|(id, v)| CoverChange { album: id.clone(), v: Some(v.clone()) }).collect();
    out.extend(before.keys().filter(|id| !now.contains_key(*id)).map(|id| CoverChange { album: id.clone(), v: None }));
    out.sort_by(|a, b| a.album.cmp(&b.album));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_changed_new_or_gone_is_told_an_unchanged_one_is_not() {
        let map = |pairs: &[(&str, &str)]| pairs.iter().map(|(a, v)| (a.to_string(), v.to_string())).collect::<Stamps>();
        let before = map(&[("al-1", "aaaa"), ("al-2", "bbbb"), ("al-3", "cccc")]);
        let now = map(&[("al-1", "aaaa"), ("al-2", "dddd"), ("al-4", "eeee")]);
        let told = changes(&before, &now);
        let one = |album: &str, v: Option<&str>| CoverChange { album: album.into(), v: v.map(Into::into) };
        assert_eq!(told, vec![one("al-2", Some("dddd")), one("al-3", None), one("al-4", Some("eeee"))]);
        assert!(changes(&now, &now).is_empty());
    }
}
