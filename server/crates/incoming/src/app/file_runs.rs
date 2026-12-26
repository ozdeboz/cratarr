//! One way to change the library's files (decision 0092), the same for every writer:
//!
//! - **A proposal** (`Proposal`): each file's fields before and after, where each new value comes from, by record. The
//!   page shows it as the review sheet (`PlanView`: per record its fields old → new, a field the same in every file once).
//! - **The gate:** a run starts only from an administrator's apply of the ticked records (the routes are theirs).
//! - **Applied one way:** one album at a time under one lock; each file read again first and set aside where it no
//!   longer holds what was planned ("changed since it was planned"); written through `retag::rewrite` (only what
//!   changes, the audio compared byte for byte); a failure set aside with its reason, the rest still written.
//! - **Recorded once:** one journal entry per run (`Journal::record_run`, kept as long as the trash keeps), in before its
//!   first file and kept up as it goes (`RunEntry`: a stop loses nothing, and what a stop cut off is held to what it wrote
//!   before anything writes again, `settle`), its Undo per run or per album, putting back only files that still hold what
//!   the run wrote.
//! - **Told once:** one status for every run (`Status`), and each record's state (`FilesState`), on the live channel.
//!
//! Its writers so far: types, years and Classical into the files (`file_facts`). Health's fixes, Renumber, the tempo,
//! the covers, the length fixes and single-track intake move here in that order (0092).
//!
//! The album actions (Keep, a move between libraries, Replace, Delete) are on the one list too (the owner, 2026-11-02:
//! a move "was hard to see … Health activity had no listing of this"): a Keep, a move and a Replace told as they go
//! (`Tracked`: moving, then adding while the library reads it), then from the journal, each with its own Undo (`m…`).
use std::sync::Arc;

/// The runs a stop cut off, at start: a turn alone would leave them for the next, and what writes outside the one turn (a
/// person's tagger, a fix) could write the same meanwhile.
pub async fn settle_cut_off(incoming: Arc<super::incoming::IncomingService>) {
    drop(incoming.turn().await);
}
