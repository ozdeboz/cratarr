//! Cratarr's own library as the app opened it, part by part: what every host below the app hands on of it. One trait under them
//! all (`BaseHost`, `IncomingHost`, `RequestsHost`), so the app answers it once and a function asks for the part it reads. None of
//! a part: the app has no library of its own (a test's).

use std::sync::Arc;

pub trait OwnLibrary: Send + Sync + 'static {
    /// The library as it was last built.
    fn index(&self) -> Option<&Arc<cratarr_index::serve::library::Library>>;
    /// The catalogue.
    fn cat(&self) -> Option<&Arc<cratarr_store::catalogue::Catalogue>>;
    /// The user data.
    fn userdata(&self) -> Option<&Arc<cratarr_store::userdata::UserData>>;
    /// Who may sign in and who is who.
    fn accounts(&self) -> Option<&Arc<cratarr_accounts::serve::accounts::Accounts>>;
    /// The four stores above as one, for what hands them on together.
    fn own_stores(&self) -> Option<&OwnStores>;
    /// The outside services it asks by.
    fn services(&self) -> Option<&Arc<cratarr_outside::app::outside::Outside>>;
    /// Its data folder; none inside: all of it in memory.
    fn data_folder(&self) -> Option<&Option<std::path::PathBuf>>;
}

/// Its stores handed on as one: what is had (the library), what is known (the catalogue), what the accounts made and asked for (the
/// user data) and what an account may (the accounts). One server's, held together by whoever opened them.
#[derive(Clone)]
pub struct OwnStores {
    pub library: Arc<cratarr_index::serve::library::Library>,
    pub catalogue: Arc<cratarr_store::catalogue::Catalogue>,
    pub userdata: Arc<cratarr_store::userdata::UserData>,
    pub accounts: Arc<cratarr_accounts::serve::accounts::Accounts>,
}
