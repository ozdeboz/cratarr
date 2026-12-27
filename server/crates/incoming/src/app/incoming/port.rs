//! Incoming's service as the Library page's list and moves ask it (base's `Incoming`, OWN-1 S2): each its own method.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use cratarr_base::app::incoming_base::{Asked, CopySheet, DeleteResult, Incoming, IncomingView, JobView, KeepPreview, KeepResult, ReplacePreview, ReplaceSheet};
use cratarr_domain::serve::who::Acting;
use cratarr_core::app::error::ToggleError;
use cratarr_core::source::Album;

use super::IncomingService;

impl Incoming for IncomingService {
    fn list<'a>(&'a self, want: Option<&'a str>) -> Asked<'a, IncomingView> {
        Box::pin(IncomingService::list(self, want))
    }

    fn list_of<'a>(&'a self, want: Option<&'a str>, album: &'a str) -> Asked<'a, IncomingView> {
        Box::pin(IncomingService::list_of(self, want, Some(album)))
    }

    fn kept_deletable(&self) -> Asked<'_, HashSet<(String, String)>> {
        Box::pin(IncomingService::kept_deletable(self))
    }

    fn jobs(&self) -> Vec<JobView> {
        IncomingService::jobs(self)
    }

    fn requesters(&self) -> Asked<'_, Arc<HashMap<i64, cratarr_domain::request::Requester>>> {
        Box::pin(IncomingService::requesters(self))
    }

    fn shares(&self, from: &Path, to: &Path) -> bool {
        IncomingService::shares(self, from, to)
    }

    fn copy_album<'a>(&'a self, source_id: &'a str, album: Album, to: &'a str, year: Option<&'a str>, sheet: Option<&'a CopySheet>, acting: &'a Acting) -> Asked<'a, Result<KeepResult, ToggleError>> {
        Box::pin(IncomingService::copy_album(self, source_id, album, to, year, sheet, acting))
    }

    fn copy_preview<'a>(&'a self, source_id: &'a str, album: Album, to: &'a str, year: Option<&'a str>) -> Asked<'a, Result<KeepPreview, ToggleError>> {
        Box::pin(IncomingService::copy_preview(self, source_id, album, to, year))
    }

    fn move_album<'a>(&'a self, source_id: &'a str, album: Album, to: &'a str, year: Option<&'a str>, acting: &'a Acting) -> Asked<'a, Result<KeepResult, ToggleError>> {
        Box::pin(IncomingService::move_album(self, source_id, album, to, year, acting))
    }

    fn move_preview<'a>(&'a self, source_id: &'a str, album: Album, to: &'a str, year: Option<&'a str>) -> Asked<'a, Result<KeepPreview, ToggleError>> {
        Box::pin(IncomingService::move_preview(self, source_id, album, to, year))
    }

    fn replace<'a>(&'a self, source_id: &'a str, album_id: &'a str, from: Option<&'a str>, to: Option<&'a str>, year: Option<&'a str>, keep: bool, carry: bool, acting: &'a Acting) -> Asked<'a, Result<KeepResult, ToggleError>> {
        Box::pin(IncomingService::replace(self, source_id, album_id, from, to, year, keep, carry, acting))
    }

    fn replace_preview<'a>(&'a self, source_id: &'a str, album_id: &'a str, from: Option<&'a str>, to: Option<&'a str>, year: Option<&'a str>) -> Asked<'a, Result<ReplacePreview, ToggleError>> {
        Box::pin(IncomingService::replace_preview(self, source_id, album_id, from, to, year))
    }

    fn replace_from_copy<'a>(&'a self, source_id: &'a str, album: Album, main: (i64, String), year: Option<&'a str>, sheet: &'a ReplaceSheet, acting: &'a Acting) -> Asked<'a, Result<KeepResult, ToggleError>> {
        Box::pin(IncomingService::replace_from_copy(self, source_id, album, main, year, sheet, acting))
    }

    fn replace_from_copy_preview<'a>(&'a self, source_id: &'a str, album: Album, main: (i64, String), year: Option<&'a str>) -> Asked<'a, Result<ReplacePreview, ToggleError>> {
        Box::pin(IncomingService::replace_from_copy_preview(self, source_id, album, main, year))
    }

    fn delete_listed<'a>(&'a self, source_id: &'a str, album: Album, acting: &'a Acting) -> Asked<'a, Result<DeleteResult, ToggleError>> {
        Box::pin(IncomingService::delete_listed(self, source_id, album, acting))
    }
}
