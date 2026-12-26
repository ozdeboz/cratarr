//! Who a stream is for, and the file that plays for them (`copies::copy_for`). Made once per request, before any blocking
//! work (a task handed work does not carry the request, `who`), and held through it: a stream, its waveform, its beats
//! and its gain are five requests a track, and a wind asks for up to 64 tracks at once.

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    // Shared with the tests of the crates above (test-utils): the helpers only its own tests call are idle there.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]

    pub const FLAC: &str = "A/01 One.flac";
    pub const MP3: &str = "B/01 One.mp3";

    pub fn at(folder: i64) -> Option<(i64, String)> {
        Some((folder, if folder == 0 { FLAC } else { MP3 }.to_string()))
    }
}
