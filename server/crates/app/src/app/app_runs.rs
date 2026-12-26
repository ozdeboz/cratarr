//! The app as the runs on the one path ask it (`runs_host::RunsHost`): Incoming's album actions, the cover and length
//! writers above the runs, and Cratarr's own library, wired here at the top (OWN-1 S3).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;

use super::App;
use cratarr_file_changes::runs_host::{CopyMade, RunsHost, Undoing};
use cratarr_store::catalogue::Catalogue;

impl RunsHost for App {
    fn journal(&self) -> &Arc<cratarr_store::journal::Journal> {
        &self.journal
    }

    fn catalogue(&self) -> Arc<Catalogue> {
        self.library.catalogue()
    }

    fn trash_days(&self) -> u32 {
        self.incoming.trash_days()
    }

    fn action_named(&self, e: &cratarr_store::journal::Event) -> (&'static str, String) {
        self.incoming.action_named(e)
    }

    fn undo_action<'a>(&'a self, key: &'a str, acting: &'a cratarr_domain::serve::who::Acting) -> Undoing<'a> {
        Box::pin(async move { self.incoming.undo(key, acting).await.map(|_| ()).map_err(|e| anyhow::anyhow!("{e}")) })
    }

    fn now_secs(&self) -> i64 {
        cratarr_core::app::moment::now_secs()
    }

    fn own_catalogue(&self) -> Option<Arc<Catalogue>> {
        self.served.as_ref().map(|s| s.catalogue().clone())
    }

    fn notices(&self) -> Option<Arc<dyn cratarr_core::serve::notices::Notices>> {
        self.records.as_ref().map(|r| r.notices().clone())
    }

    fn data_dir(&self) -> anyhow::Result<PathBuf> {
        let served = self.served.as_ref().context("Cratarr's own library is not open")?;
        served.data_dir.clone().context("Cratarr's data folder is needed")
    }

    fn turns(&self) -> cratarr_base::turn::Turns {
        self.incoming.turns()
    }

    fn write_cover(&self, turn: &cratarr_base::turn::Turn, keep: &Path, ready: Box<dyn FnOnce() + '_>) -> anyhow::Result<()> {
        cratarr_record_writes::app::covers::write_kept(turn, self.records.as_ref().map(|r| &**r.notices()), keep, ready)
    }

    fn undo_cover(&self, turn: &cratarr_base::turn::Turn, keep: &Path, dir: &Path) -> anyhow::Result<()> {
        cratarr_record_writes::app::covers::undo_kept(turn, self.served.as_ref().map(|s| &s.catalogue), self.records.as_ref().map(|r| &**r.notices()), keep, dir)
    }

    fn write_length(&self, turn: &cratarr_base::turn::Turn, op: &str, path: &Path, ms: Option<i64>, ready: CopyMade<'_>) -> anyhow::Result<()> {
        cratarr_health::app::length_fixes::write(turn, op, path, ms, ready)
    }

    fn keep_picked(&self, picked: &Path, run: (Option<i64>, Option<&str>), noted: Box<dyn FnOnce(&str) + '_>) -> anyhow::Result<()> {
        let records = self.records.as_deref().context("Cratarr's records are not open")?;
        cratarr_records::app::covers::keep_picked(&self.served.as_deref().context("Cratarr's own library is not open")?.catalogue, records, picked, run, noted)
    }

    fn undo_picked(&self, kept: &Path, wrote: Option<&str>) -> anyhow::Result<()> {
        let records = self.records.as_deref().context("Cratarr's records are not open")?;
        cratarr_records::app::covers::undo_picked(&self.served.as_deref().context("Cratarr's own library is not open")?.catalogue, records, kept, wrote)
    }
}
