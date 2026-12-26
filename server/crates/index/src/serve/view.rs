//! The server as the stores below it see it (SPLIT-PLAN P4, P5): `Serve` sits above the catalogue, whose facts are handed
//! theirs by the top (`Catalogue::build_crate_facts`, G3: no process-wide copy), and MusicBrainz' status, handed it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;

use cratarr_store::catalogue::Catalogue;
use crate::serve::library::Library;
use cratarr_store::userdata::UserData;

/// What of the server the stores below it read, and what the crates' facts take from above (`build_crate_facts`).
pub trait ServeView: Send + Sync {
    fn userdata(&self) -> &Arc<UserData>;
    fn library(&self) -> &Arc<Library>;
    /// The library the crates' facts read each track's credits and album, and the builds, from (DC3a 3a-3): beside `library`, as
    /// it is the server's own library for a server, and None for a test's stand-in, whose library they do not read (its credits
    /// read as with none). One view hands both, so no facts read one server with another's library.
    fn facts_library(&self) -> Option<&Arc<Library>>;
    /// Cratarr's data folder.
    fn data_dir(&self) -> Option<PathBuf>;
    /// When the library was last built, epoch seconds.
    fn built_at(&self) -> i64;
    /// When a build last built something (a folder, or the whole library) as the crate facts read it, epoch seconds: a build of no
    /// folder changes nothing of them (issue #12), nor does one for the words store's genres alone, but for Classical
    /// (`Library::builds_for_genres`).
    fn facts_changed_at(&self) -> i64;
    fn catalogue(&self) -> &Arc<Catalogue>;
    /// What the library's words are made from, cheaply (`app::words::stamp`).
    fn words_stamp(&self) -> i64;
    /// What Classical is made of, cheaply (`app::classical::stamp`).
    fn classical_stamp(&self) -> i64;
    /// Classical where its album is one (`app::classical::add_kind`).
    fn add_classical(&self, facts: &mut [cratarr_rules::crates::Facts]) -> Result<()>;
    /// Whether each of these files is Classical, or not, as its album is now: nothing of `add_classical`'s to change.
    fn classical_stands(&self, facts: &[cratarr_rules::crates::Facts]) -> Result<bool>;
    /// Each file with its record's words and its own (`app::words::build`).
    fn add_words(&self, album_of: &HashMap<String, String>, facts: &mut [cratarr_rules::crates::Facts]) -> Result<()>;
    /// Every album's labels as kept from Discogs, by its id (`app::discogs_facts::kept_labels`).
    fn kept_labels(&self) -> Result<HashMap<String, Vec<String>>>;
}

/// Tests: a server of the store's own for a catalogue, as `Serve` lies above the store: its user data and a library in memory,
/// nothing classical, no words, no labels; its library not read by the facts (`facts_library`: its credits read as with none).
/// Held by the test, which hands it weakly to the catalogue's facts (`server`).
#[cfg(any(test, feature = "test-utils"))]
pub struct StandInForTests {
    userdata: Arc<UserData>,
    library: Arc<Library>,
    catalogue: Arc<Catalogue>,
}

#[cfg(any(test, feature = "test-utils"))]
impl ServeView for StandInForTests {
    fn userdata(&self) -> &Arc<UserData> {
        &self.userdata
    }
    fn library(&self) -> &Arc<Library> {
        &self.library
    }
    fn facts_library(&self) -> Option<&Arc<Library>> {
        None
    }
    fn data_dir(&self) -> Option<PathBuf> {
        None
    }
    fn built_at(&self) -> i64 {
        0
    }
    fn facts_changed_at(&self) -> i64 {
        0
    }
    fn catalogue(&self) -> &Arc<Catalogue> {
        &self.catalogue
    }
    fn words_stamp(&self) -> i64 {
        0
    }
    fn classical_stamp(&self) -> i64 {
        0
    }
    fn add_classical(&self, _facts: &mut [cratarr_rules::crates::Facts]) -> Result<()> {
        Ok(())
    }
    fn classical_stands(&self, _facts: &[cratarr_rules::crates::Facts]) -> Result<bool> {
        Ok(true)
    }
    fn add_words(&self, _album_of: &HashMap<String, String>, _facts: &mut [cratarr_rules::crates::Facts]) -> Result<()> {
        Ok(())
    }
    fn kept_labels(&self) -> Result<HashMap<String, Vec<String>>> {
        Ok(HashMap::new())
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    impl StandInForTests {
        /// A stand-in server, for the test to hold while the catalogue's facts read it (app's `testing::watched_at_once`).
        pub fn server() -> Arc<dyn ServeView> {
            Arc::new(Self {
                userdata: Arc::new(UserData::open(None).expect("an in-memory user data")),
                library: Arc::new(Library::open(None).expect("an in-memory library")),
                catalogue: Arc::new(Catalogue::open(None).expect("an in-memory catalogue")),
            })
        }

    }
}
