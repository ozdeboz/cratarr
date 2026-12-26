//! The app's incoming (SP2-MOVE-NIGHT.md): Incoming and its runs, the album actions, fixes, covers and the
//! analysis pass. The app's other parts are below it and above it.


// An arrival's matching and Discogs' search by its names, its job (F53.7, LK.B1).
pub mod arrival_job;
pub mod incoming;
pub mod incoming_host;
#[cfg(test)]
mod backup_list_tests;
pub mod file_runs;
pub mod file_words;
#[cfg(test)]
mod runner_tests;
pub mod covers;
pub mod incoming_catalogue;
pub mod incoming_data;
pub mod incoming_settings;
pub mod intake_card;

pub use incoming::{AlbumFate, CopySheet, DeleteResult, IncomingService, IncomingView, JobView, KeepPreview, KeepResult, ReplacePreview, ReplaceSheet, shown_jobs as incoming_jobs_shown};
