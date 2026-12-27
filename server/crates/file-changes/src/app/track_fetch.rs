//! Single-track replacement (0.9.8, the owner): a track an album lacks, or one to replace, fetched on its own when the
//! whole album cannot be had. One track at a time, never bulk (the March 2026 lesson):
//! 1. the album's release from MusicBrainz, each of its tracks with the file that holds it, or none (`release`);
//! 2. one slskd search for one of them, from MusicBrainz's artist, title and length (`search`); the admin picks a file;
//! 3. the file fetched into its own folder under slskd's, moved out to Cratarr's staging at once, and gated (`fetch`):
//!    decoded whole without a damaged frame, within [`cratarr_assign::LENGTH_SLACK_MS`] of the recording or, further off,
//!    of its length by its sound (`cratarr_rules::length`), its sound
//!    without flaws (`analysis::flaws`, 0.10: lossless or of its bitrate by where its highs stop, no clicks, no pop at
//!    the end, not clipped), and named that recording by AcoustID at [`cratarr_outside::acoustid::SURE`] or more;
//! 4. "Add to album" (`add`): tagged from MusicBrainz and the album's own tags, named as its neighbours are, the cover
//!    inside, into the album's folder; a track it replaces goes to the trash. Undo (the run's, `undo_at`) puts it all back.
//!
//! A track can come from a file already on the server instead of a search (0.9.19, the owner: tracks found on old
//! drives): one in Cratarr's own folder under slskd's (`files`), copied into staging with the original left where it is
//! (`fetch_file`), then the same gate, the same Add to album, the same Undo. Its place on the album is the recording's
//! on the release, never its own tags'.
//!
//! The searches and fetches are kept on rows in the journal's file (DI-Q3 (a), RN's DQ5; `rows`): a restart answers a search made
//! before it, follows a fetch under way again by its batch, and keeps a staged file a fetch names; the percent stays in memory.
use std::path::Path;

use anyhow::Result;

/// Whether an Add a stop cut off reached its album, by what its Undo keeps (`kept`), written before anything changed: none kept,
/// nothing changed; the track it replaces in the trash, or the new one in its place where it replaces none, it did. Its run keeps
/// it then, and its Undo puts the album back.
pub fn reached(kept: &Path) -> Result<bool> {
    let a: crate::track_undo::Added = match std::fs::read(kept) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    Ok(match &a.trashed {
        Some(token) => crate::trash::holds_file(&a.root, token),
        None => a.root.join(&a.added).is_file(),
    })
}
