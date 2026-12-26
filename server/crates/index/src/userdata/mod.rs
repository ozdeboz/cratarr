//! What each user did with the music (decision 0030): plays, last played, ratings, stars, the saved play queue, and
//! when an album was first added where that is known better than the catalogue does (imported from a media server).
//! Its own SQLite file, never derived from anything: it belongs in backups. Nothing here is removed when a file goes
//! missing; a song comes back to its data by its id, or by its persistent id once the catalogue renumbered its tracks.
//! An import from a media server also keeps what it last brought in per item (`imported`), so the next one adds only
//! what changed on the server since (`serve::import`).
//!
//! The annotation table is Navidrome's (`db/migrations`, `persistence/sql_annotations.go`,
//! https://github.com/navidrome/navidrome, GPL-3.0-or-later, Copyright the Navidrome authors), translated: one row per
//! user and item with plays, last played, rating and star, unique on (user, item, kind). Changed: songs also keep
//! their persistent id; the play queue holds song ids as text. Bookmarks (a position kept in a song) are Navidrome's
//! too (`persistence/sql_bookmarks.go`), one per user and song; changed: they follow the song by its persistent id, as
//! its annotation does.

pub mod moved;
/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {

    /// The clock the user data stamps its rows by, for the tests here and the crates' above.
    pub fn now_ms() -> i64 {
        cratarr_store::userdata::now_ms()
    }
}
