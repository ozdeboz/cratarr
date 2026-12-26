//! Cratarr as its own source (decision 0032): the library it serves over OpenSubsonic (decision 0030) seen through the
//! Source trait, so the pages, the Android app and the playlist and Incoming features work without a media server.
//! Tracks are `tr-<n>` and albums `al-…`, as the OpenSubsonic API hands them out; paths are the files' own, as the
//! container sees them. Favourites, plays and ratings are the owner account's (the first Subsonic account).
//!
//! Its libraries are the folders chosen in Settings (decision 0044, as the *arr apps' root folders), in their order:
//! `values["folders"]`. A library's id is its folder's path. The music folders found under the mounts (decision 0009:
//! within a mount that holds other mounts, each folder with audio; any other mount with audio, itself; see
//! `library_folders`) are what an install from before had, and what Settings suggests (`found_folders`,
//! `suggested_folders`).
//!
//! The player side (what plays, the controls, Play On) is decision 0031's and not here.

use anyhow::{Result, bail};

use crate::{
    source::Field, source::Kind, source::Source, source::Values,
};

pub const KIND: Kind = Kind { id: crate::source::CRATARR, label: "Cratarr", fields, connect };

/// None: Cratarr's own source is set in Settings by its folders, not by a kind's fields.
fn fields() -> Vec<Field> {
    Vec::new()
}

/// Refused: Cratarr's own source is connected by the app, through `super::connect_handed`'s `own` (`connect_served`, with the
/// server as the start handed it; G2c), so nothing reaches it by the kind. The kind keeps only its id and label, which the
/// Sources door names it by, and so reads nothing above it.
fn connect(_values: &Values, _partial: bool) -> Result<Box<dyn Source>> {
    bail!("Cratarr's own source is connected by the app, through connect_handed's own, never by its kind")
}

/// What the start hands the source with its settings, never saved (CU17): each folder's id for life, by its path (`Catalogue::ids_by_path`).
pub const IDS: &str = "ids";

pub async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    crate::run::spawn_blocking(f).await?
}
