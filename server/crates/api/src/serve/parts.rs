//! What the routes over Cratarr's own library work on: their parts of the App (decision 0115 point 7), handed by the top as the
//! router is made, none found back by its type. A route takes the part it uses (axum's substates, by `FromRef`).

use std::sync::Arc;

use axum::extract::FromRef;

use cratarr_app::app::App;
use cratarr_base::app::library::Library;
use cratarr_crates::app::crates::CrateService;
use cratarr_incoming::app::incoming::IncomingService;
use cratarr_index::serve::listener::Listener;
use cratarr_listening::serve::import_job::Importer;
use cratarr_playing::app::apps_playing::Sessions;
use cratarr_playing::app::playon::PlayOn;
use cratarr_requests::app::requests::ServedRequesters;
use cratarr_served::serve::Serve;

#[derive(Clone)]
pub struct Parts {
    pub serve: Arc<Serve>,
    /// The libraries, for whose switches a stream is heard by: none only for a test's server without an app.
    pub library: Option<Arc<Library>>,
    /// The crates, and the playlists through them; the players; Incoming: none only for a test's server without an app.
    pub crates: Option<Arc<CrateService>>,
    pub play_on: Option<Arc<PlayOn>>,
    pub incoming: Option<Arc<IncomingService>>,
    /// What the Subsonic apps report playing.
    pub apps_playing: Arc<Sessions>,
    /// Who asked for what, as last read.
    pub requesters: Arc<ServedRequesters>,
    /// The import's job, and the sources it reads.
    pub importer: Arc<Importer>,
}

impl Parts {
    /// `app`'s, over its own library `serve`.
    pub fn of(app: &App, serve: Arc<Serve>) -> Self {
        Parts {
            library: Some(app.library.clone()),
            crates: Some(app.crates.clone()),
            play_on: Some(app.play_on.clone()),
            incoming: Some(app.incoming.clone()),
            apps_playing: app.apps_playing.clone(),
            requesters: app.requesters.clone().unwrap_or_else(|| Arc::new(ServedRequesters::new(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone()))),
            importer: app.importer.clone(),
            serve,
        }
    }

    /// Who a stream for `account` is for, by their switches (`Library::listener`).
    pub fn listener(&self, account: Option<&str>) -> Listener {
        self.library.as_ref().map_or_else(|| Listener::of(&self.serve.library, account, Vec::new()), |l| l.listener(account))
    }

    /// Tests: a server's without an app, so with no crates, players or Incoming.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn without_app(serve: Arc<Serve>) -> Self {
        Parts { library: None, crates: None, play_on: None, incoming: None, apps_playing: Arc::default(), requesters: Arc::new(ServedRequesters::new(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone())), importer: Arc::default(), serve }
    }
}

impl FromRef<Parts> for Arc<Serve> {
    fn from_ref(parts: &Parts) -> Self {
        parts.serve.clone()
    }
}

impl FromRef<Parts> for super::import::Importing {
    fn from_ref(parts: &Parts) -> Self {
        let serve = &parts.serve;
        super::import::Importing { library: serve.library.clone(), userdata: serve.userdata.clone(), accounts: serve.accounts.clone(), importer: parts.importer.clone(), serve: serve.clone() }
    }
}
