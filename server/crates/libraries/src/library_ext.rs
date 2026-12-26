//! Libraries's methods on the library, as an extension trait the move made.
use cratarr_index::serve::library::Library;
use cratarr_index::serve::library::Shape;
use cratarr_index::serve::library::Whole;
use cratarr_index::serve::library::release_type_of;
use cratarr_index::serve::library::secondaries_of;

/// Another server's album typed by the owner's rule (0.13, the owner: a record's type is always known): its track
/// count, length and name as its shape (its longest track not known there), nothing said of it.
pub fn type_by_rule(album: &mut cratarr_core::source::Album) {
    if album.release.kind.is_some() {
        return;
    }
    let shape = Shape {
        tracks: album.tracks as usize,
        duration_ms: album.duration_secs.map_or(0, |s| (s.max(0.0) * 1000.0) as u64),
        longest_ms: 0,
        name: &album.title,
        // T-NAMES-9: what "Various Artists" is has one test, `various()`.
        various: album.artist.as_deref().is_some_and(cratarr_rules::crates::various),
        // Another server's album: its titles aren't given, so no type is guessed from them (VER.5).
        titles: &[],
    };
    let (kind, why) = release_type_of(&shape);
    album.release.kind = kind;
    album.release.type_why = why.map(str::to_string);
    album.release.secondary = secondaries_of(None, None, shape.various);
}


/// What libraries asks of the library.
pub trait LibraryExt {
    /// The albums found missing tracks, with their whole release (by album id, 0.13); a change builds the library again.
    /// The whole release of an album the check found missing tracks (`set_incomplete`); none for one not found so (T5, S.1).
    fn whole_of(&self, album: &str) -> Option<Whole>;
}

impl LibraryExt for Library {
    fn whole_of(&self, album: &str) -> Option<Whole> {
        self.incomplete().lock().unwrap_or_else(|p| p.into_inner()).get(album).copied()
    }
}

#[cfg(test)]
#[path = "library_ext_tests.rs"]
mod library_ext_tests;
