//! Playlists follow album actions (decisions 0011 §6, 0012, 0013): the journal's "playlists" handler.
//!
//! - Keep and Replace move files into Music: every playlist line naming a moved file names its new place. Undo puts
//!   the lines back.
//! - Delete leaves them: each entry is its track's (decision 0101 point 11), kept as missing until a file of it is
//!   there again (its Undo, an upgrade); nothing is taken out, so nothing is put back. Where another copy of the track
//!   stays it is not missing at all: it reads and plays from there (`Store::led_entries`), and the line follows
//!   (`follow_tracks`).
//!
//! Safe to repeat: what is done (and undone) is recorded per event in the journal.

use cratarr_domain::ids::FolderKey;
use std::collections::HashMap;
use std::sync::Arc;

use anyhow::Result;

use cratarr_base::app::library::Library;
use cratarr_core::app::library::epoch_now;
use cratarr_store::catalogue::parts::folders::InUse;
use cratarr_store::{journal::Entry, journal::Event, journal::Journal};
use crate::playlists::Store;
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use cratarr_catalogue::catalogue_ext::CatalogueFolders;

/// The handler name in the journal; its result is the playlists it changed.
pub const PLAYLISTS: &str = "playlists";
/// The lines are back after an Undo.
const PLAYLISTS_UNDONE: &str = "playlists-undone";

/// A catalogue file as a playlist line: relative to the Music folder (the first in use), "../" for files outside it.
fn line_of(folders: &InUse, (folder, rel): &(i64, String)) -> Option<String> {
    let folder = folders.get(FolderKey::of_row(*folder))?;
    cratarr_domain::playlists::relative_to(folders.first()?.1, &folder.join(rel))
}

/// The lines an album action renames, `back` for its Undo. Empty for a Delete.
fn renames(event: &Event, folders: &InUse, back: bool) -> HashMap<String, String> {
    let line = |at: &(i64, String)| line_of(folders, at);
    let mut out = HashMap::new();
    let mut add = |from: Option<String>, to: Option<String>| {
        if let (Some(f), Some(t)) = (from, to)
            && f != t
        {
            out.insert(f, t);
        }
    };
    match event {
        // A copy renames nothing: the original stays where it was (C40).
        Event::AlbumRejected { .. } | Event::AlbumCopied { .. } => {}
        Event::AlbumAdopted { moves, from_dir, converted, .. } => {
            for m in moves {
                // A converted file that was renamed (a WAV became FLAC): its lines may still name the original.
                let original = converted.iter().find(|c| c.converted == m.from.1).map(|c| (from_dir.0, c.original.clone()));
                let (f, t) = (line(original.as_ref().unwrap_or(&m.from)), line(&m.to));
                if back {
                    add(t, f)
                } else {
                    add(line(&m.from), t.clone());
                    add(f, t)
                }
            }
        }
        // The old files' lines go to the new file that inherited their track; back, a new file's line goes to the
        // old file it replaced (else to where it came from).
        Event::AlbumReplaced { moves, replaced, from_dir, converted, .. } => {
            for m in moves {
                let old = replaced.iter().find(|r| r.track.is_some() && r.track == m.track);
                let original = converted.iter().find(|c| c.converted == m.from.1).map(|c| (from_dir.0, c.original.clone()));
                let from = original.unwrap_or_else(|| m.from.clone());
                if back {
                    add(line(&m.to), old.map_or_else(|| line(&from), |r| line(&r.from)));
                } else {
                    add(line(&from), line(&m.to));
                    add(line(&m.from), line(&m.to));
                    if let Some(r) = old {
                        add(line(&r.from), line(&m.to));
                    }
                }
            }
        }
        // From someone's own music (RY01): the old files' lines go to the copy on their track; the own copy's lines stay its own.
        Event::AlbumReplacedFromCopy { copies, replaced, .. } => {
            for c in copies {
                let Some(old) = replaced.iter().find(|r| r.track.is_some() && r.track == c.track) else { continue };
                if back {
                    add(line(&c.to), line(&old.from));
                } else {
                    add(line(&old.from), line(&c.to));
                }
            }
        }
    }
    out
}

/// `entries` with the renamed lines renamed; `None` when none are there.
fn renamed(entries: &[String], map: &HashMap<String, String>) -> Option<Vec<String>> {
    entries.iter().any(|e| map.contains_key(e)).then(|| entries.iter().map(|e| map.get(e).unwrap_or(e).clone()).collect())
}

/// `edit` on every account's playlists (by key); the keys of those it changed.
async fn edit_all(stores: &[&Store], edit: impl Fn(&str, &[String]) -> Option<Vec<String>>) -> Result<Vec<String>> {
    let mut changed = Vec::new();
    for store in stores {
        let done = store.edit_all(|name, entries| edit(store.key(name).as_str(), entries)).await?;
        changed.extend(done.iter().map(|name| store.key(name).as_str().to_string()));
    }
    Ok(changed)
}

/// React to an album action in every account's playlists. Returns the playlists that changed, by key (none when it
/// was already handled).
pub async fn apply(stores: &[&Store], folders: &InUse, journal: &Journal, entry: &Entry) -> Result<Vec<String>> {
    if journal.result(entry.id, PLAYLISTS)?.is_some() {
        return Ok(Vec::new());
    }
    let changed = match &entry.event {
        // Its tracks stay, missing (decision 0101 point 11); a copy's original stays where it was (C40).
        Event::AlbumRejected { .. } | Event::AlbumCopied { .. } => Vec::new(),
        event => {
            let map = renames(event, folders, false);
            edit_all(stores, |_, entries| renamed(entries, &map)).await?
        }
    };
    journal.write_blocking(|tx| journal.done(tx, entry.id, PLAYLISTS, epoch_now(), &serde_json::json!(changed)))?;
    Ok(changed)
}

/// Put back what `apply` did, once the action is undone. Returns the playlists that changed.
pub async fn undo(stores: &[&Store], folders: &InUse, journal: &Journal, entry: &Entry) -> Result<Vec<String>> {
    if journal.result(entry.id, PLAYLISTS_UNDONE)?.is_some() {
        return Ok(Vec::new());
    }
    let changed = match &entry.event {
        // Nothing was taken out: its tracks play again as their files come back; a copy renamed nothing.
        Event::AlbumRejected { .. } | Event::AlbumCopied { .. } => Vec::new(),
        event => {
            if journal.result(entry.id, PLAYLISTS)?.is_none() {
                return Ok(Vec::new()); // nothing was renamed
            }
            let map = renames(event, folders, true);
            edit_all(stores, |_, entries| renamed(entries, &map)).await?
        }
    };
    journal.write_blocking(|tx| journal.done(tx, entry.id, PLAYLISTS_UNDONE, epoch_now(), &serde_json::json!(changed)))?;
    Ok(changed)
}

pub(super) struct Follow {
    lib: Arc<Library>,
    /// The playlists the lines follow in (the owner's decision A: the stores' own holder, never the Library).
    stores: Arc<crate::playlists::Stores>,
    journal: Arc<Journal>,
}

impl Follow {
    pub(super) fn new(lib: Arc<Library>, stores: Arc<crate::playlists::Stores>, journal: Arc<Journal>) -> Self {
        Self { lib, stores, journal }
    }

    pub(super) fn journal(&self) -> &Arc<Journal> {
        &self.journal
    }

    /// React to one event, or put it back when it was undone. Without a Music folder it waits (stays pending).
    pub(super) async fn handle(&self, entry: &Entry) {
        let stores = self.stores.all_stores();
        if stores.is_empty() {
            return;
        }
        let stores: Vec<&Store> = stores.iter().map(|s| s.as_ref()).collect();
        let folders = self.lib.catalogue().folders();
        let mut done = apply(&stores, &folders, &self.journal, entry).await;
        // Undone while it was being handled, or before: put it back at once.
        if done.is_ok() && self.journal.get(entry.id).ok().flatten().is_some_and(|e| e.undone) {
            done = undo(&stores, &folders, &self.journal, entry).await;
        }
        self.after(entry, done);
    }

    pub(super) async fn handle_undo(&self, entry: &Entry) {
        let stores = self.stores.all_stores();
        if stores.is_empty() {
            return;
        }
        let stores: Vec<&Store> = stores.iter().map(|s| s.as_ref()).collect();
        let done = undo(&stores, &self.lib.catalogue().folders(), &self.journal, entry).await;
        self.after(entry, done);
    }

    fn after(&self, entry: &Entry, done: Result<Vec<String>>) {
        match done {
            Ok(changed) if !changed.is_empty() => {
                let (title, _) = entry.event.album();
                tracing::info!("playlists: {} changed with {title}", changed.len());
                // The first administrator's are kept in step with other servers (their keys are their names).
                let theirs = changed.into_iter().filter(|k| !k.contains('/'));
                cratarr_base::app::playlists_base::tell_sources(&self.lib, theirs.map(|n| (n, cratarr_core::source::PlaylistChange::Edited)).collect());
            }
            Ok(_) => {}
            Err(e) => tracing::warn!("playlists: could not follow event {}: {e:#}", entry.id),
        }
    }

    /// Handle what the journal shows as not done, or not put back (a restart, a failed write).
    pub(super) async fn catch_up(&self) {
        if self.stores.store_opt().is_none() {
            return;
        }
        match self.journal.pending(PLAYLISTS, 0) {
            Ok(list) => {
                for e in &list {
                    self.handle(e).await;
                }
            }
            Err(e) => tracing::warn!("journal: {e:#}"),
        }
        match self.journal.undone_since(PLAYLISTS, PLAYLISTS_UNDONE, 0) {
            Ok(list) => {
                for e in &list {
                    self.handle_undo(e).await;
                }
            }
            Err(e) => tracing::warn!("journal: {e:#}"),
        }
    }

    /// Whether an album action is under way or its lines not yet followed: the playlist files may name files that
    /// moved, which the sync must not take for removed tracks.
    pub(super) fn busy(&self) -> bool {
        let intents = self.journal.intents().map(|l| !l.is_empty()).unwrap_or(true);
        intents || self.journal.pending(PLAYLISTS, 0).map(|l| !l.is_empty()).unwrap_or(true)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use cratarr_base::app::follow::testing::mv;

    #[test]
    fn a_replacement_takes_over_the_old_files_lines_and_undo_gives_them_back() {
        let folders: InUse = [(cratarr_domain::ids::FolderKey::of_row(0), PathBuf::from("/m/Music")), (cratarr_domain::ids::FolderKey::of_row(1), PathBuf::from("/m/incoming"))].into_iter().collect();
        let event = Event::AlbumReplaced {
            source: "jellyfin".into(),
            album_id: "a".into(),
            title: "Up".into(),
            from_dir: (1, "X/Up".into()),
            to_dir: (0, "X - Up".into()),
            moves: vec![mv(7, (1, "X/Up/01.flac"), (0, "X - Up/01.flac")), mv(9, (1, "X/Up/99.flac"), (0, "X - Up/99.flac"))],
            replaced: vec![mv(7, (0, "X - Up/01.mp3"), (1, ".trash/X - Up/01.mp3"))],
            token: "t".into(),
            release_group: None,
            converted: Vec::new(),
        };
        let forward = renames(&event, &folders, false);
        assert_eq!(forward.get("X - Up/01.mp3").map(String::as_str), Some("X - Up/01.flac"));
        assert_eq!(forward.get("../incoming/X/Up/01.flac").map(String::as_str), Some("X - Up/01.flac"));
        let back = renames(&event, &folders, true);
        assert_eq!(back.get("X - Up/01.flac").map(String::as_str), Some("X - Up/01.mp3"), "to the old file");
        assert_eq!(back.get("X - Up/99.flac").map(String::as_str), Some("../incoming/X/Up/99.flac"), "a new track goes back to Incoming");
    }
}
