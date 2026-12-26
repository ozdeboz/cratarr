//! App's methods on the library, as an extension trait the move made.

#[cfg(any(test, feature = "test-utils"))]
use cratarr_domain::ids::FolderKey;
#[cfg(test)]
use std::collections::BTreeMap;
use std::collections::HashMap;
#[cfg(any(test, feature = "test-utils"))]
use std::path::Path;

#[cfg(any(test, feature = "test-utils"))]
use anyhow::Result;

#[cfg(any(test, feature = "test-utils"))]
use cratarr_domain::settings::LibraryKind as Kind;
#[cfg(test)]
use cratarr_domain::ids::served as ids;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_store::catalogue::normalise::FolderRules;
#[cfg(test)]
use cratarr_catalogue::catalogue_ext::served::ServedRow;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_index::serve::library::Change;
use cratarr_index::serve::library::HandFacts;
use cratarr_index::serve::library::Kept;
use cratarr_index::serve::library::Library;
use cratarr_index::serve::library::PRINT_PARTS;
use cratarr_index::serve::library::Whole;
use cratarr_index::serve::library::print_parts;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_discography::serve::served_library::ServedLibrary;

/// The names of the parts of `now` that differ from `was` (what the library was built from): every part where it was never built.
/// What a build of no folder says in the log, so its cause is seen (0.19).
fn print_parts_differ(was: Option<&str>, now: &str) -> Vec<&'static str> {
    let Some(was) = was else { return PRINT_PARTS.iter().map(|p| p.1).collect() };
    let (was, now) = (print_parts(was), print_parts(now));
    let part = |parts: &[(&'static str, &str)], name: &str| parts.iter().find(|p| p.0 == name).map(|p| p.1.to_string());
    PRINT_PARTS.iter().map(|p| p.1).filter(|name| part(&was, name) != part(&now, name)).collect()
}

/// What app asks of the library.
pub trait AppLibrary {
    /// Of its builds, those a request did (a person's own change; a lookup is a job, never a request's work).
    fn builds_by_hand(&self) -> u64;

    /// Whether its first check since it opened has ended (built or not): before it, what it serves may be empty, so facts read
    /// from it would credit no one and carry no release type.
    fn checked_once(&self) -> bool;

    /// The added dates known better than the catalogue's (by album id); a change builds the library again.
    fn set_added(&self, added: HashMap<String, i64>);

    /// The artists' ids for life, by `ids::artist_key`.
    fn set_artists(&self, artists: HashMap<String, i64>);

    /// The original years known from MusicBrainz (by MusicBrainz release); a change builds the library again.
    fn set_originals(&self, originals: HashMap<String, u32>);

    /// The tracks a work names (decision 0110), song → title; a change builds their folders again.
    fn set_work_titles(&self, titles: HashMap<String, String>);

    fn set_release_types(&self, types: HashMap<String, Kept>);

    /// The records' facts set by hand as the build reads them, and a print of each record's others (by record, 0.13; OWN-1 S7:
    /// Records translates them as it fills them); a change to either builds the library again.
    fn set_hand_facts(&self, hand: HashMap<String, HandFacts>, others: HashMap<String, String>);

    fn set_incomplete(&self, albums: HashMap<String, Whole>);

    /// Discogs' genres for albums whose files carry none (by album id); a change builds the library again.
    fn set_extra_genres(&self, genres: HashMap<String, Vec<String>>);

    /// The parts of `print` (from `change`) that moved since the library was built, by name (`print_parts_differ`): read before a build
    /// notes it. Blocking.
    fn print_differs(&self, print: &str) -> Vec<&'static str>;

    /// Whether the library has been built whole at its layout (W2): what it was built from is noted as a build ends, and one of
    /// another layout (its tables dropped at open) or a new one (library.sqlite deleted, a repair) has none until its first build
    /// ends. Kept across restarts. One that cannot be read is not. Blocking.
    fn built(&self) -> bool;
}

impl AppLibrary for Library {
    fn builds_by_hand(&self) -> u64 {
        self.builds_by_hand_field().load(std::sync::atomic::Ordering::Relaxed)
    }

    fn checked_once(&self) -> bool {
        self.checked().load(std::sync::atomic::Ordering::Acquire)
    }

    fn set_added(&self, added: HashMap<String, i64>) {
        *self.added().lock().unwrap_or_else(|p| p.into_inner()) = added;
    }

    fn set_artists(&self, artists: HashMap<String, i64>) {
        *self.artists().lock().unwrap_or_else(|p| p.into_inner()) = artists;
    }

    fn set_originals(&self, originals: HashMap<String, u32>) {
        *self.originals().lock().unwrap_or_else(|p| p.into_inner()) = originals;
    }

    fn set_work_titles(&self, titles: HashMap<String, String>) {
        *self.work_titles().lock().unwrap_or_else(|p| p.into_inner()) = titles;
    }

    fn set_release_types(&self, types: HashMap<String, Kept>) {
        *self.release_types().lock().unwrap_or_else(|p| p.into_inner()) = types;
    }

    fn set_hand_facts(&self, hand: HashMap<String, HandFacts>, others: HashMap<String, String>) {
        *self.hand().lock().unwrap_or_else(|p| p.into_inner()) = hand;
        *self.hand_others().lock().unwrap_or_else(|p| p.into_inner()) = others;
    }

    fn set_incomplete(&self, albums: HashMap<String, Whole>) {
        *self.incomplete().lock().unwrap_or_else(|p| p.into_inner()) = albums;
    }

    fn set_extra_genres(&self, genres: HashMap<String, Vec<String>>) {
        *self.extra_genres().lock().unwrap_or_else(|p| p.into_inner()) = genres;
    }

    fn print_differs(&self, print: &str) -> Vec<&'static str> {
        print_parts_differ(self.built_from().as_deref(), print)
    }

    fn built(&self) -> bool {
        self.built_from().is_some()
    }
}

/// Builds the library again from the catalogue when its files changed (a cheap check first), reading through a
/// connection of its own so the catalogue is not held up meanwhile (a full read takes seconds). Returns whether it
/// was built. Blocking. The server does it in its two steps (`change`, then `settle_and_build`), to tell new analyses from
/// changed songs; this is the timing test's.
#[cfg(any(test, feature = "test-utils"))]
pub fn refresh_from(library: &Library, cat: &cratarr_store::catalogue::Catalogue, rules: &FolderRules) -> Result<bool> {
    let (change, print) = library.change(cat, rules)?;
    if change == Change::None {
        return Ok(false);
    }
    crate::app::app_catalogue::record_glue::settle_and_build(library, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()), cat, rules, &print)?;
    Ok(true)
}

#[cfg(any(test, feature = "test-utils"))]
#[path = "app_library_tests.rs"]
mod app_library_tests;

/// Test support of the trait's sources, beside their tests: as each source named its own.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    pub use super::app_library_tests::testing::*;
}
