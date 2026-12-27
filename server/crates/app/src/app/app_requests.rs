//! The app as the requests' functions read it (`requests_host::RequestsHost`), and the house's copy as a Want's hands take it
//! (`requests::House`).

use std::sync::Arc;

use anyhow::Result;

use super::App;
use cratarr_incoming::app::intake_card::Waiting;
use cratarr_requests::{app::requests_host::Asked, app::requests_host::RequestsHost};

impl RequestsHost for App {
    fn soulseek(&self) -> &Arc<cratarr_requests::app::soulseek::Soulseek> {
        &self.soulseek
    }

    fn lidarr_add_with(&self) -> cratarr_fetchers::lidarr::AddWith {
        cratarr_discover::app::discover::add_with(self)
    }

    fn house(&self) -> &dyn cratarr_requests::app::requests::House {
        self
    }

    fn made(self: Arc<Self>, kept: std::path::PathBuf, plan: Box<dyn FnOnce(&cratarr_base::turn::Turn) -> Result<cratarr_base::app::file_runs_base::Planned> + Send>, also: Option<cratarr_store::intake::Also>, acting: &cratarr_domain::serve::who::Acting) -> Asked<'static, Result<cratarr_base::app::file_runs_base::Status>> {
        let acting = acting.clone();
        Box::pin(async move { cratarr_file_changes::app::file_runs::made_with(&self, kept, plan, also, &acting).await })
    }

    fn good_copy(&self, job: u64, put: std::result::Result<(), String>) -> Asked<'_, ()> {
        Box::pin(self.incoming.good_copy(job, put))
    }

    fn request_marks<'a>(&'a self, library: &'a cratarr_index::serve::library::Library, catalogue: &'a Arc<cratarr_store::catalogue::Catalogue>, userdata: &'a Arc<cratarr_store::userdata::UserData>) -> Asked<'a, Result<Arc<cratarr_base::app::requests_base::Marks>>> {
        Box::pin(cratarr_requests::app::requests::marks(self, library, catalogue, userdata))
    }
}

impl cratarr_requests::app::requests::House for App {
    fn copy_into_own<'a>(&'a self, account: &'a str, record: i64, sharing: bool, acting: &'a cratarr_domain::serve::who::Acting) -> std::pin::Pin<Box<dyn std::future::Future<Output = cratarr_base::app::albums_base::WantCopy> + Send + 'a>> {
        Box::pin(self.copy_for(account, record, sharing, acting))
    }
}

/// The app as the intake card asks it (OWN-1 S1, base's port): Soulseek's slskd read from Requests' settings here, above both.
impl cratarr_base::app::intake_base::IntakeHost for App {
    fn main_folders(&self) -> Vec<i64> {
        self.library.main_folders()
    }

    fn library_name(&self, source_id: &str, folder: cratarr_domain::ids::FolderKey) -> String {
        self.incoming.library_name(source_id, folder)
    }

    fn lidarr(&self) -> Option<cratarr_fetchers::lidarr::Lidarr> {
        cratarr_discover::app::discover::lidarr(self)
    }

    fn slskd(&self) -> cratarr_base::app::intake_base::Asked<'_, Option<cratarr_fetchers::slskd::Slskd>> {
        Box::pin(async move {
            let ud = self.served.as_ref()?.userdata.clone();
            let set = cratarr_core::run::spawn_blocking(move || cratarr_requests::app::track_fetch::slskd_set(&ud)).await.ok()?.ok()??;
            cratarr_fetchers::slskd::Slskd::new(&set.url, &set.key).ok()
        })
    }
}

impl App {
    /// Every record waiting in an Incoming library of Cratarr's own, as Incoming lists them: no card worked out (a card is asked
    /// for one record; working out the cards of every Incoming library's records, 800 in one, took minutes). The top answers it,
    /// reading Incoming's list (OWN-1 S1: not through Requests' host).
    pub async fn intake_waiting(&self) -> Vec<Waiting> {
        waiting(self, None).await
    }

    /// `album` of Cratarr's own as `intake_waiting` lists it, where it waits: how every other stands is not worked out for it.
    pub(super) async fn intake_waiting_of(&self, album: &str) -> Vec<Waiting> {
        waiting(self, Some(album)).await
    }
}

/// The records waiting (`App::intake_waiting`), or `album` alone where it waits: read from Incoming's list, so here, above it.
async fn waiting(app: &super::App, album: Option<&str>) -> Vec<Waiting> {
    let view = app.incoming.list_of(None, album).await;
    let mut out = Vec::new();
    let mut places = Vec::new();
    for s in view.sources.iter().filter(|s| s.id == cratarr_core::source::cratarr::KIND.id) {
        if let Some(e) = &s.error {
            tracing::warn!(target: "library", reason = %e, "records waiting not listed");
        }
        for a in &s.albums {
            places.push((a.id.clone(), a.copies.first().map(|c| (c.folder, c.dir.clone()))));
            out.push(Waiting { source: s.id.clone(), album: a.id.clone(), title: a.title.clone(), artist: a.artist.clone().unwrap_or_default(), library: a.library.clone(), verdict: None });
        }
    }
    // Each one's stand against a copy kept elsewhere (C37a; RF2: another record's, paired track for track): an upgrade where Replace
    // would take it, else in two libraries.
    if let Some(served) = app.served.clone() {
        use cratarr_index::serve::copies::replaces;
        let mains = app.library.main_folders();
        let stands = cratarr_core::run::spawn_blocking(move || {
            let found: Vec<Option<(String, cratarr_index::serve::copies::Copy)>> = places
                .iter()
                .map(|(id, at)| {
                    let c = served.library.copies_of(id).ok()?.into_iter().find(|c| at.as_ref().is_some_and(|(f, d)| c.folder == *f && &c.dir == d))?;
                    Some((id.clone(), c))
                })
                .collect();
            let asked: Vec<(String, cratarr_index::serve::copies::Copy)> = found.iter().flatten().cloned().collect();
            let mut stood = cratarr_discography::stands::stands_of(&served.library, served.catalogue(), &asked, &mains).unwrap_or_else(|e| {
                tracing::warn!(target: "library", reason = %format!("{e:#}"), "how records waiting stand not read");
                vec![None; asked.len()]
            });
            stood.reverse();
            found
                .iter()
                .map(|f| f.as_ref().and_then(|_| stood.pop().flatten()).map(|(better, kept)| if replaces(better, kept.kind) { "upgrade" } else { "duplicate" }))
                .collect::<Vec<_>>()
        })
        .await
        .unwrap_or_default();
        for (w, v) in out.iter_mut().zip(stands) {
            w.verdict = v;
        }
    }
    out
}
