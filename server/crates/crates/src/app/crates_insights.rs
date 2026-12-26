//! The crates as insights ask them (`insights_records::InsightsPlaylists`).

use std::collections::HashSet;
use std::sync::Arc;

use cratarr_core::app::error::ToggleError;
use super::crates::CrateService;
use cratarr_playlists::app::insights_records::InsightsPlaylists;
use cratarr_base::app::settings_base::Later;

impl InsightsPlaylists for CrateService {
    fn asking_account(&self, acting: &cratarr_domain::serve::who::Acting) -> Option<String> {
        self.playlists().asking_account(acting)
    }

    fn library(&self) -> Option<Arc<cratarr_index::serve::library::Library>> {
        self.playlists().library()
    }
    fn userdata(&self) -> Option<Arc<cratarr_store::userdata::UserData>> {
        self.playlists().userdata()
    }

    fn store_for(&self, account: Option<&str>) -> Result<Arc<cratarr_playlists::playlists::Store>, ToggleError> {
        self.playlists().stores().store_for(account)
    }

    fn crated_lines<'a>(&'a self, want: Option<&'a str>, without: &'a [String], acting: &'a cratarr_domain::serve::who::Acting) -> Later<'a, Result<HashSet<String>, ToggleError>> {
        Box::pin(CrateService::crated_lines(self, want, without, acting))
    }
}
