//! What insights ask of the playlists, below them (the app split's phase 1): whose report it is, Cratarr's own library, and
//! the tracks in the asking account's crates. `CrateService` implements it (`crates_insights`); `InsightsService` holds
//! it as this.

use std::collections::HashSet;
use std::sync::Arc;

use cratarr_core::app::error::ToggleError;
use cratarr_base::app::settings_base::Later;

pub trait InsightsPlaylists: Send + Sync {
    fn asking_account(&self, acting: &cratarr_domain::serve::who::Acting) -> Option<String>;
    fn library(&self) -> Option<Arc<cratarr_index::serve::library::Library>>;
    fn userdata(&self) -> Option<Arc<cratarr_store::userdata::UserData>>;
    /// One account's playlists (`None`: the first administrator's), as the report reads them.
    fn store_for(&self, account: Option<&str>) -> Result<Arc<crate::playlists::Store>, cratarr_core::app::error::ToggleError>;
    fn crated_lines<'a>(&'a self, want: Option<&'a str>, without: &'a [String], acting: &'a cratarr_domain::serve::who::Acting) -> Later<'a, Result<HashSet<String>, ToggleError>>;
}
