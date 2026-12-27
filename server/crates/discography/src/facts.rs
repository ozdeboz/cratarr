//! What is read of records from two owners' stores at once, the served library's and the catalogue's or the user data's: free functions
//! over the parts they take, no state of their own (decision 0115 point 7).

use std::sync::Arc;

use anyhow::Result;
use cratarr_domain::ids::served;
use cratarr_domain::incomplete::{Incomplete, fitting};
use cratarr_index::serve::library::Library;
use cratarr_store::catalogue::Catalogue;
use cratarr_store::userdata::UserData;

use crate::discography_catalogue::{CatalogueArtists, CatalogueRecordRows};
use crate::discography_data::{UserDataReleaseTypes, UserDataReleaseMatches, UserDataMusicBrainz};

/// Each record's type as the Library list serves it (GOTO.S1, S4), by album id: a had record's kept `release_type` and
/// `secondary` (the build's rule with the hand's `set`), a record not had's kept `records.kind`; another server's or no record's
/// left out. Read once for all of an answer's tracks, never worked out again here. Blocking.
pub fn record_types(library: &Library, catalogue: &Catalogue, ids: &[String]) -> std::collections::HashMap<String, (Option<String>, Vec<String>)> {
    let mut out = library.kept_types(ids).unwrap_or_else(|e| {
        tracing::debug!(reason = %format!("{e:#}"), "records' types not read");
        Default::default()
    });
    for id in ids {
        if out.contains_key(id) {
            continue;
        }
        if let Some(row) = served::record_number(id).and_then(|n| catalogue.record(n).ok().flatten()).filter(|r| !r.had) {
            out.insert(id.clone(), (row.kind.clone(), Vec::new()));
        }
    }
    out
}

/// Cratarr's artist of this name, as its id is served: the one asked for by a name alone (a page's address, an import's row). Blocking.
pub fn artist_id(catalogue: &Catalogue, name: &str) -> Result<Option<String>> {
    Ok(catalogue.artist_of(name)?.map(served::artist))
}

/// The albums found missing tracks whose rows still fit them (A3.4), each with its row: what Health's records missing tracks, a
/// record's own health rows (and their "Ask for the full album") and the missing tracks' release read. The one read of them, where
/// the rows and the songs are both in reach. Blocking.
pub fn still_short(library: &Library, userdata: &UserData, only: Option<&str>) -> Result<Vec<(String, Incomplete)>> {
    let counts = library.song_counts(only)?;
    let rows = userdata.albums_incomplete(only)?.into_iter().filter_map(|(album, json)| Some((album, serde_json::from_str::<Incomplete>(&json).ok()?)));
    Ok(fitting(rows, &counts))
}

/// How far MusicBrainz was asked of the releases held, for its status line: the releases the library has, the user data's answers.
pub struct AskedOfReleases {
    pub library: Arc<Library>,
    pub userdata: Arc<UserData>,
}

impl cratarr_outside::app::musicbrainz::ReleasesAsked for AskedOfReleases {
    fn releases_asked(&self) -> Result<cratarr_outside::app::musicbrainz::Asked> {
        let releases = self.library.album_releases()?;
        let typed = self.userdata.release_types_asked("mb:", 0)?;
        let read = self.userdata.mb_releases_asked(0, 0)?;
        Ok(cratarr_outside::app::musicbrainz::Asked {
            typed: releases.iter().filter(|r| typed.contains(*r)).count(),
            works: releases.iter().filter(|r| read.contains(*r)).count(),
            of: releases.len(),
        })
    }
}
