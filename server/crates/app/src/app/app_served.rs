//! The app's own over Cratarr's own library: the library as the crates' facts read it (`FactsView`), and the artists' pictures.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::Result;

use cratarr_discography::discography_data::{UserDataOverrides, UserDataWorks};
use cratarr_index::index_data::IndexData;
use cratarr_index::serve::device::ArtistPictures;
use cratarr_index::serve::library::Library;
use cratarr_index::serve::view::ServeView;
use cratarr_served::serve::Serve;
use cratarr_store::catalogue::Catalogue;
use cratarr_store::userdata::UserData;

/// A server's own library as the playlists read it.
pub fn open_library(serve: &Serve) -> cratarr_playlists::app::playlists::OpenLibrary {
    cratarr_playlists::app::playlists::OpenLibrary { stores: crate::app::app_base::own_stores(serve), outside: serve.outside.clone() }
}

/// What reads a server's records' sources.
pub fn record_reader(serve: &Serve) -> cratarr_records::app::reader::RecordReader {
    let (library, catalogue, userdata, outside) = (serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone(), serve.outside.clone());
    cratarr_records::app::reader::RecordReader { library, catalogue, userdata, outside }
}

/// The server as the crates' facts read it (`view::ServeView`; G3): the parts they read of it, and what stands above it, Classical, the
/// words and Discogs' labels. The app owns it and hands it to their job weakly (`facts_job::watch`), as their catalogue is the
/// server's. Their library is this server's (`facts_library`, DC3a 3a-3), never another's.
pub struct FactsView {
    library: Arc<Library>,
    catalogue: Arc<Catalogue>,
    userdata: Arc<UserData>,
    data_dir: Option<std::path::PathBuf>,
}

impl FactsView {
    pub fn of(serve: &Serve) -> Arc<Self> {
        Arc::new(Self { library: serve.library.clone(), catalogue: serve.catalogue().clone(), userdata: serve.userdata.clone(), data_dir: serve.data_dir.clone() })
    }
}

impl ServeView for FactsView {
    fn library(&self) -> &Arc<Library> {
        &self.library
    }
    fn facts_library(&self) -> Option<&Arc<Library>> {
        Some(&self.library)
    }
    fn built_at(&self) -> i64 {
        self.library.built_at()
    }
    fn facts_changed_at(&self) -> i64 {
        self.library.facts_changed_at()
    }
    fn catalogue(&self) -> &Arc<Catalogue> {
        &self.catalogue
    }
    fn userdata(&self) -> &Arc<UserData> {
        &self.userdata
    }
    fn data_dir(&self) -> Option<std::path::PathBuf> {
        self.data_dir.clone()
    }
    /// What the merge of the words is made from, cheaply: when a build last built something (a build of no folder changes no word, issue
    /// #12, nor does one for the genres the merge itself gave), and the words and the album tags as kept.
    fn words_stamp(&self) -> i64 {
        let words = self.userdata.words_stamp().unwrap_or(0);
        self.library.facts_changed_at().wrapping_mul(1_000_003).wrapping_add(words)
    }
    /// What Classical's index is made from, cheaply: the crates' facts read again when it moves (their Type axis has Classical).
    fn classical_stamp(&self) -> i64 {
        let marks = self.userdata.marks_stamp().unwrap_or(0);
        let facts = self.userdata.works_stamp().unwrap_or(0);
        marks.wrapping_mul(1_000_003).wrapping_add(facts)
    }
    fn add_classical(&self, facts: &mut [cratarr_rules::crates::Facts]) -> Result<()> {
        cratarr_records::app::classical::add_kind(&self.library, &self.userdata, facts)
    }
    fn classical_stands(&self, facts: &[cratarr_rules::crates::Facts]) -> Result<bool> {
        cratarr_records::app::classical::kind_stands(&self.library, &self.userdata, facts)
    }
    fn add_words(&self, album_of: &HashMap<String, String>, facts: &mut [cratarr_rules::crates::Facts]) -> Result<()> {
        cratarr_records::app::words::build(&self.library, &self.catalogue, &self.userdata, album_of, facts)
    }
    fn kept_labels(&self) -> Result<HashMap<String, Vec<String>>> {
        cratarr_records::app::discogs_facts::kept_labels(&self.userdata)
    }
}

impl crate::app::App {
    /// Each artist's picture as a device's index is handed it (PIC.2): the artist store's, as the pages read it; none without one.
    pub fn pictures(&self) -> Option<Arc<dyn ArtistPictures>> {
        self.artists.clone().map(|a| a as Arc<dyn ArtistPictures>)
    }
}
