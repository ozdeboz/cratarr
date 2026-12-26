//! A song heard, as the Subsonic apps' plays and Playing's reports count it (moved from `serve::queues`, which keeps its name):
//! below the HTTP handlers, as Playing calls it.

use std::sync::Arc;


/// A song heard (decision 0064): through the one way in for listening (decision 0068).
pub async fn record(library: &Arc<cratarr_index::serve::library::Library>, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, userdata: &Arc<cratarr_store::userdata::UserData>, user: &str, song: &str, heard: &cratarr_store::userdata::Heard) -> anyhow::Result<()> {
    crate::app::listening_base::heard(library, catalogue, userdata, user, song, heard).await.map(|_| ())
}
