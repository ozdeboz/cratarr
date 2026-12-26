//! Who a stream is for, and the file that plays for them (`copies::copy_for`). Made once per request, before any blocking
//! work (a task handed work does not carry the request, `who`), and held through it: a stream, its waveform, its beats
//! and its gain are five requests a track, and a wind asks for up to 64 tracks at once.
use cratarr_store::catalogue::Catalogue;
use cratarr_index::serve::listener::Listener;

/// Whether what this listener hears of a server's item is one of `files`: a record's copies hold one track, so the
/// track alone cannot say. Not known counts as yes, which stops a player and never leaves one on a file that goes.
/// Blocking.
pub fn hears_one_of(listener: &Listener, cat: &Catalogue, source: &str, item: &str, files: &[(i64, String)]) -> bool {
    cratarr_discography::serve::listener::place(listener, cat, source, item).is_none_or(|heard| files.contains(&heard))
}
