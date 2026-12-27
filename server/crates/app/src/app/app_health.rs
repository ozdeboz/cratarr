//! Health as the app answers it: its checks are Health's (`health::Checks`), on the app as their host (`health_host::HealthHost`,
//! over `app_base`'s `BaseHost`).

use std::sync::Arc;

use super::App;
use cratarr_health::app::health_host::{Arrived, Asked, Copies, Failed, HealthHost, LibraryNamed};
use cratarr_requests::app::requests_host::RequestsHost;
use cratarr_health::{app::health::Checks, app::health::RecordHealth, app::health::Report};
use cratarr_domain::app::health_findings::IssuePage;
use cratarr_discography::discography_data::UserDataReleaseMatches;

impl App {
    /// Every domain's findings now (decision 0063), worst first, the most recent first among equals.
    pub async fn health_report(&self, acting: &cratarr_domain::serve::who::Acting) -> Report {
        Checks(self).health_report(acting).await
    }

    /// An issue's own read (`Checks::issue`, RI.3): every subject of the finding `key`, paged and searched; none where the report
    /// holds no such finding now.
    pub async fn health_issue(&self, key: &str, offset: usize, limit: usize, q: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Option<IssuePage> {
        Checks(self).issue(key, offset, limit, q, acting).await
    }

    /// One record's Health (`Checks::record_health`).
    pub async fn record_health(&self, source: &str, album: &str, acting: &cratarr_domain::serve::who::Acting) -> anyhow::Result<RecordHealth> {
        Checks(self).record_health(source, album, acting).await
    }
}

impl HealthHost for App {
    fn playlists(&self) -> &Arc<cratarr_playlists::app::playlists::PlaylistService> {
        &self.playlists
    }

    fn commands(&self) -> &Arc<cratarr_base::app::commands::Commands> {
        &self.commands
    }

    fn outside(&self) -> &Arc<cratarr_outside::app::outside::Outside> {
        self.soulseek().outside()
    }

    fn incoming_copies<'a>(&'a self, only: Option<(&'a str, &'a str)>, acting: &'a cratarr_domain::serve::who::Acting) -> Asked<'a, Vec<Copies>> {
        Box::pin(async move {
            let view = match only {
                Some((source, album)) => self.album_listed(source, album, acting).await,
                None => App::albums(self, None, acting).await,
            };
            let named = |l: &cratarr_libraries::app::albums::LibraryView| LibraryNamed { id: l.id.clone(), name: l.name.clone() };
            view.sources.into_iter().map(|s| Copies { source: s.id.to_string(), libraries: s.library_info.iter().map(named).collect(), albums: s.albums }).collect()
        })
    }

    fn conversions_failed(&self) -> Vec<Failed> {
        let failed = |j: &cratarr_incoming::app::incoming::JobView| serde_json::to_value(j.state).ok().and_then(|v| v.as_str().map(|s| s == "failed")) == Some(true);
        self.incoming.jobs().into_iter().filter(failed).map(|j| Failed { source: j.source, album: j.album_id, title: j.title, why: j.why }).collect()
    }

    fn moves_given_up(&self) -> Asked<'_, anyhow::Result<Vec<Failed>>> {
        let incoming = self.incoming.clone();
        Box::pin(async move {
            let given_up = cratarr_core::run::spawn_blocking(move || incoming.moves_given_up()).await??;
            let failed = |(entry, why): (cratarr_store::journal::Entry, String)| match entry.event {
                cratarr_store::journal::Event::AlbumAdopted { source, album_id, title, .. } => Some(Failed { source, album: album_id, title, why: Some(why) }),
                _ => None,
            };
            Ok(given_up.into_iter().filter_map(failed).collect())
        })
    }

    fn conversion_queue_aside(&self) -> (Vec<(String, Option<i64>)>, bool) {
        (self.incoming.conversion_queues_set_aside(), self.incoming.conversion_queue_frozen())
    }

    fn lidarr(&self) -> cratarr_base::app::incoming_base::LidarrPair {
        self.incoming.lidarr_state()
    }

    fn players(&self, acting: &cratarr_domain::serve::who::Acting) -> Vec<cratarr_base::app::playon_base::PlayerView> {
        self.play_on.list(acting)
    }

    fn requests_findings(&self) -> anyhow::Result<Vec<cratarr_domain::app::health_findings::Finding>> {
        cratarr_requests::app::health_requests::check_requests(self.soulseek(), self.served.as_ref().map(|s| &s.library), self.served.as_ref().map(|s| &s.catalogue), self.served.as_ref().map(|s| &s.userdata), self.served.as_ref().map(|s| &s.data_dir))
    }

    fn short_of_space(&self) -> Option<cratarr_domain::app::health_findings::Finding> {
        self.served.as_deref().and_then(|s| cratarr_requests::app::health_requests::short_of_space(&s.library, &s.catalogue, &s.userdata, &cratarr_requests::app::room::Floor { data_dir: s.data_dir.as_deref(), disks: &cratarr_requests::app::room::TheDisks }))
    }

    fn fetchers_down(&self, at: i64) -> Vec<(&'static str, i64)> {
        cratarr_requests::app::requests::fetchers_down(at)
    }

    fn request_marks<'a>(&'a self, library: &'a cratarr_index::serve::library::Library, catalogue: &'a Arc<cratarr_store::catalogue::Catalogue>, userdata: &'a Arc<cratarr_store::userdata::UserData>) -> Asked<'a, anyhow::Result<Arc<cratarr_base::app::requests_base::Marks>>> {
        RequestsHost::request_marks(self, library, catalogue, userdata)
    }

    fn handover_findings<'a>(&'a self, library: &'a cratarr_index::serve::library::Library, catalogue: &'a Arc<cratarr_store::catalogue::Catalogue>, userdata: &'a Arc<cratarr_store::userdata::UserData>) -> Asked<'a, anyhow::Result<Vec<cratarr_domain::app::health_findings::Finding>>> {
        Box::pin(cratarr_requests::app::requests::handover_findings(self, library, catalogue, userdata))
    }

    fn arrived<'a>(&'a self, only: Option<&'a str>) -> Asked<'a, Vec<Arrived>> {
        Box::pin(async move {
            let waiting = match only {
                Some(album) => self.intake_waiting_of(album).await,
                None => self.intake_waiting().await,
            };
            waiting.into_iter().map(|w| Arrived { judged: w.verdict.is_some(), source: w.source, album: w.album, title: w.title, artist: w.artist }).collect()
        })
    }

    fn records_still_short<'a>(&'a self, library: &'a Arc<cratarr_index::serve::library::Library>, userdata: &'a Arc<cratarr_store::userdata::UserData>, only: Option<&'a str>) -> Asked<'a, anyhow::Result<cratarr_health::app::health_host::RecordsShort>> {
        let (library, userdata, only) = (library.clone(), userdata.clone(), only.map(str::to_string));
        Box::pin(async move { cratarr_core::run::spawn_blocking(move || Ok(cratarr_discography::facts::still_short(&library, &userdata, only.as_deref())?.into_iter().collect())).await? })
    }

    fn records_held_complete<'a>(&'a self, userdata: &'a Arc<cratarr_store::userdata::UserData>, only: Option<&'a str>) -> Asked<'a, anyhow::Result<std::collections::HashSet<String>>> {
        let (userdata, only) = (userdata.clone(), only.map(str::to_string));
        Box::pin(async move { cratarr_core::run::spawn_blocking(move || Ok(userdata.album_complete_at(only.as_deref())?.into_keys().collect())).await? })
    }
}
