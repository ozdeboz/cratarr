//! Playlist sync (decisions 0012, 0014): each playlist is kept in Cratarr's own database (decision 0101), out of the
//! media server's reach, and has an editable copy in accounts on the server, each kept in step both ways. Nothing is set per playlist but whether it is shared:
//! - **your account** (per server: its setting, else the server's administrator) has every playlist, and every
//!   playlist made there (in Finamp) comes into Cratarr;
//! - **a shared playlist** is in every account; someone else taking it out of their account takes it out for them
//!   only. Other accounts' own playlists stay theirs.
//!
//! The engine below (`sync_server`) keeps one account's copies in step: a pass compares each copy with the list both
//! last agreed on and merges (`playlist_merge`). When both sides changed the order or the name between two passes, the
//! server's leads: it does not say when it saved its copy, so which change came last cannot be told.
//!
//! Every step is safe to repeat and to interrupt (the next pass finishes or undoes it, never guesses):
//! - a link is matched by the server copy's id, and remembers both agreed names, so a rename made on either side is
//!   told apart from a deletion even when the pass that carried it out was cut short;
//! - a rename made in Cratarr is recorded before the playlist is renamed;
//! - a listing on either side that suddenly lacks most linked playlists is not believed (no mass deletion);
//! - a playlist edited while a pass merged is left for the next pass;
//! - a server copy made but not yet remembered is found again by its name, not made twice;
//! - a playlist deleted because its server copy went can be restored in Cratarr;
//! - one playlist's problem is its own: the others go on, and the page shows it on that playlist's copy.

/// Test helpers, for this module's tests and those moved up with what they test.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    // Shared with the tests of the crates above (test-utils): idle where no test calls it.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]

    pub fn lines(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }
}
