//! The app as base's functions read it (`base_host::BaseHost`), and its own library as every host hands it on (`OwnLibrary`).

use std::sync::Arc;

use super::App;
use cratarr_base::app::{base_host::BaseHost, own_library::OwnLibrary, own_library::OwnStores};

/// A server's stores as they are handed on together.
pub fn own_stores(serve: &cratarr_served::serve::Serve) -> OwnStores {
    OwnStores { library: serve.library.clone(), catalogue: serve.catalogue.clone(), userdata: serve.userdata.clone(), accounts: serve.accounts.clone() }
}

impl OwnLibrary for App {
    fn index(&self) -> Option<&Arc<cratarr_index::serve::library::Library>> {
        self.served.as_ref().map(|s| &s.library)
    }

    fn cat(&self) -> Option<&Arc<cratarr_store::catalogue::Catalogue>> {
        self.served.as_ref().map(|s| &s.catalogue)
    }

    fn userdata(&self) -> Option<&Arc<cratarr_store::userdata::UserData>> {
        self.served.as_ref().map(|s| &s.userdata)
    }

    fn accounts(&self) -> Option<&Arc<cratarr_accounts::serve::accounts::Accounts>> {
        self.served.as_ref().map(|s| &s.accounts)
    }

    fn own_stores(&self) -> Option<&OwnStores> {
        self.own_stores.as_ref()
    }

    fn services(&self) -> Option<&Arc<cratarr_outside::app::outside::Outside>> {
        self.served.as_ref().map(|s| &s.outside)
    }

    fn data_folder(&self) -> Option<&Option<std::path::PathBuf>> {
        self.served.as_ref().map(|s| &s.data_dir)
    }
}

impl BaseHost for App {
    fn library(&self) -> &Arc<cratarr_base::app::library::Library> {
        &self.library
    }

    fn settings(&self) -> &cratarr_base::app::settings::SettingsService {
        &self.settings
    }

    fn own_folder(&self, acting: &cratarr_domain::serve::who::Acting) -> String {
        self.playlists.own_folder(acting)
    }

    fn run_busy(&self, what: &str) -> bool {
        cratarr_file_changes::app::file_runs::busy(&self.journal, what)
    }
}
