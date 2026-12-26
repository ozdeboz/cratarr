//! A record's words into its files (0.15, decision 0097's controls): for each kind the Catalogue sheet sets to Write
//! (genre by default; style, mood and tags where chosen), Health lists the records whose files' field differs from
//! Cratarr's words (`words:<kind>`), and the review sheet (`fix:words:<kind>`) offers each file's field as it has it
//! and as Cratarr has it, with where it comes from; a run on the one path (`file_runs`) writes the ticked, one Undo.
//!
//! - **The fields:** genre as Genre, style as STYLE (Vorbis; ID3v2 `TXXX:STYLE`), mood as MOOD, tags as Grouping.
//! - **A track's words** are its own where it has them, else its record's (`words::store::Words::of_track`).
//! - **Never emptied:** where Cratarr has no word of a kind for a track, its file keeps what it has.
//!
//! Nothing is written by itself (decision 0092): Write only decides what Health lists.
#[cfg(any(test, feature = "test-utils"))]
use cratarr_records::app::words::store::Source;

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    // Shared with the tests of the crates above (test-utils): idle where no test calls it.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]
    use super::*;
    use cratarr_records::app::words::store::Word;

    pub fn w(word: &str, sources: &[Source]) -> Word {
        Word { word: word.into(), sources: sources.to_vec() }
    }
}
