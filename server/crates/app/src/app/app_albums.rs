//! The Library page's one list and the album actions as the app answers them: the Library's records (`albums::Albums`) on the
//! parts the app holds, Incoming as base's port (OWN-1 S2); a Delete here, across Incoming and Requests.

use super::App;
use cratarr_libraries::{app::albums::Albums, app::albums::AlbumsView, app::albums::ReplaceAsk};
use cratarr_base::app::albums_base::WantCopy;
use cratarr_incoming::{
    app::incoming::CopySheet, app::incoming::DeleteResult, app::incoming::KeepPreview, app::incoming::KeepResult,
    app::ReplacePreview,
};
use cratarr_core::app::error::ToggleError;

impl App {
    /// The Library's records on what the app holds.
    fn records(&self) -> Albums<'_> {
        Albums::new(&self.library, &self.collection, self.served.as_ref().map(|s| &s.library), self.served.as_ref().map(|s| &s.catalogue), self.served.as_ref().map(|s| &s.userdata), self.served.as_ref().map(|s| &s.accounts), self.incoming.clone())
    }

    /// Every server with used libraries (or only `want`): all their albums in one list, with their facts. Cratarr's own are said
    /// with their files' state here, record writes' answer put beside Libraries' list at the top (OWN-1 S2).
    pub async fn albums(&self, want: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> AlbumsView {
        let mut view = self.records().albums(want, acting).await;
        for s in &mut view.sources {
            if let Some(served) = &self.served {
                cratarr_record_writes::app::file_facts::tell(&served.library, served.catalogue(), &served.userdata, &self.differ, &s.id, &mut s.albums);
            }
        }
        view
    }

    /// One record of that list, `album` of the server `source`, its copies and how each stands (`Albums::album`): for what asks about one
    /// record, which copies no whole library.
    pub(super) async fn album_listed(&self, source: &str, album: &str, acting: &cratarr_domain::serve::who::Acting) -> AlbumsView {
        self.records().album(source, album, acting).await
    }

    /// Delete a copy the viewer may, into its library's trash (decision 0034). The record stays while another copy does. The Library's
    /// records say which copy and whether the viewer may; the delete writes Incoming's and Requests' as one unit of work, so here, at the
    /// top (0115 point 4).
    pub async fn delete_album(&self, source: &str, album: &str, from: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<DeleteResult, ToggleError> {
        let a = self.records().deletable_copy(source, album, from, acting).await?;
        // A copy in Incoming that arrived for requests (W4, the owner's answer (c)): read before it goes, they close as rejected once
        // it has.
        let live = self.library.live();
        let incoming = a.library.as_deref().and_then(|l| live.iter().find(|x| x.cfg.id == source)?.kind_of(l)) == Some(cratarr_domain::settings::LibraryKind::Incoming);
        // Whose it was (U5, T9): its library's fetcher, and its folder there, which Lidarr's history is matched by: a grab is marked
        // failed only for the copy's own import, where another asker is left.
        let copy = incoming.then(|| cratarr_requests::app::requests::DeletedCopy {
            fetcher: a.library.as_deref().and_then(|l| live.iter().find(|x| x.cfg.id == source)?.cfg.libraries.get(l)?.fetcher.clone()),
            folder: a.copies.first().map(|c| c.dir.clone()).unwrap_or_default(),
        });
        // Every open request of its record too (V2): one the Delete leaves keeps a fetcher.
        let (arrived, open) = match (self.served.as_ref(), cratarr_domain::ids::served::record_number(&a.id)) {
            (Some(served), Some(record)) if incoming => (cratarr_requests::app::requests::arrived_for(&served.library, &served.catalogue, &served.userdata, record, cratarr_base::app::albums_base::copy_came(&a)).await, cratarr_requests::app::requests::open_of(&served.library, &served.catalogue, &served.userdata, record).await),
            _ => (Vec::new(), Vec::new()),
        };
        // Soulseek's Placed items of its record are forgotten by the Delete itself (V1, U3: `delete_listed`).
        let done = self.incoming.delete_listed(source, a, acting).await?;
        if let Some(served) = self.served.as_ref() {
            // An administrator's Delete closes every asker's request, a requester's their own alone (Y4); what it closed is kept on
            // its journal entry, for its Undo. An open request of the record it leaves has Lidarr go on, and what Incoming's handler
            // stopped for the copy put back (V2).
            let closing = cratarr_requests::app::requests::closed_by(arrived, cratarr_accounts::serve::access::administering(self.served.as_deref().map(|s| &*s.accounts), acting), acting.account().map(cratarr_domain::ids::AccountId::as_str));
            let id = done.undo.parse::<cratarr_store::journal::EventId>().ok();
            // Soulseek's fetching for the server, as the top holds it (OWN-1 S1): a Delete forgets the record's Placed items on its list.
            let soulseek = cratarr_requests::app::soulseek::connected(&self.soulseek).await;
            let goes_on = cratarr_requests::app::requests::deleted(cratarr_requests::app::requests::fetcher(self).as_deref(), soulseek, &served.library, &served.catalogue, &served.userdata, &closing, open, copy.as_ref(), id.map(|id| (self.journal.as_ref(), id))).await;
            if goes_on && let Some(id) = id {
                self.incoming.keep_fetching(id, &done.title).await;
            }
        }
        Ok(done)
    }


    /// `account`'s copy of a record the library holds, in their own music (C52, T5: `Albums::copy_for`).
    pub(super) async fn copy_for(&self, account: &str, record: i64, sharing: bool, acting: &cratarr_domain::serve::who::Acting) -> WantCopy {
        self.records().copy_for(account, record, sharing, acting).await
    }

    /// What Replace would do (decision 0013), for the page to show before asking. Changes nothing.
    pub async fn replace_preview(&self, source: &str, album: &str, from: Option<&str>, to: Option<&str>, year: Option<&str>) -> Result<ReplacePreview, ToggleError> {
        self.records().replace_preview(source, album, from, to, year).await
    }

    /// Replace (decision 0013) of an Incoming copy, or (RY01) from someone's own copy, the administrators' as its route is.
    pub async fn replace_album(&self, source: &str, album: &str, ask: ReplaceAsk<'_>, acting: &cratarr_domain::serve::who::Acting) -> Result<KeepResult, ToggleError> {
        self.records().replace_album(source, album, ask, acting).await
    }

    /// Delete an album of someone's own music from the Users panel: an administrator's, only there.
    pub async fn delete_own_album(&self, source: &str, album: &str, from: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<DeleteResult, ToggleError> {
        self.records().delete_own_album(source, album, from, acting).await
    }

    /// Move a copy into another used library of its server (decision 0034).
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    pub async fn move_album(&self, source: &str, album: &str, from: Option<&str>, to: &str, year: Option<&str>, sheet: Option<CopySheet>, acting: &cratarr_domain::serve::who::Acting) -> Result<KeepResult, ToggleError> {
        self.records().move_album(source, album, from, to, year, sheet, acting).await
    }

    /// What that move would do.
    pub async fn move_preview(&self, source: &str, album: &str, from: Option<&str>, to: &str, year: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<KeepPreview, ToggleError> {
        self.records().move_preview(source, album, from, to, year, acting).await
    }

    /// `source`'s own-music libraries as the viewer sees them: (id, name, theirs).
    pub fn own_music_seen(&self, source: &str, acting: &cratarr_domain::serve::who::Acting) -> Vec<(String, String, bool)> {
        self.records().own_music_seen(source, acting)
    }
}
