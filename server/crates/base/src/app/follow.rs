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

/// Test helpers, for this module's tests and those moved up with what they test.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {

    use cratarr_store::journal::TrackMove;

    pub fn mv(track: i64, from: (i64, &str), to: (i64, &str)) -> TrackMove {
        TrackMove { track: Some(track), from: (from.0, from.1.into()), to: (to.0, to.1.into()), was: None }
    }
}
