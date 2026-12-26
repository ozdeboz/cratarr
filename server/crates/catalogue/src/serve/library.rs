//! The OpenSubsonic library (decision 0030): songs, albums and artists as the API shows them, derived from the
//! catalogue into their own SQLite file (deleting it costs a rebuild). Patterns from Navidrome
//! (https://github.com/navidrome/navidrome, GPL-3.0-or-later, Copyright the Navidrome authors), translated:
//!
//! - an album's aggregates live on its row (songs, length, size, years, discs, genres, added = its oldest song);
//! - search through contentless FTS5 tables (`unicode61 remove_diacritics 2`), each word as `(word OR word*)`, ranked
//!   by bm25 with column weights (`persistence/sql_search_fts.go`); beside them (0.12: one matcher, search in general)
//!   trigram tables over each name's letters run together (`TRIGRAMS`), for the candidates the matcher judges;
//! - paging in two phases, the page's row ids first and their details after, over covering indexes
//!   (`persistence/sql_search.go`);
//! - WAL, `synchronous=NORMAL`, a busy timeout, and `ANALYZE` after a rebuild (`db/optimize.go`).
//!
//! Changed from Navidrome: the library is rebuilt whole when the catalogue's files change (24,000 songs take seconds),
//! where Navidrome refreshes the albums a scan touched; one library; no tag tables (the catalogue keeps the tags).

use cratarr_domain::ids::FolderKey;
#[cfg(any(test, feature = "test-utils"))]
use std::path::Path;

use cratarr_domain::settings::LibraryKind as Kind;
#[cfg(any(test, feature = "test-utils"))]
use crate::catalogue_ext::served::ServedRow;
use cratarr_domain::serve::library::kind_in;
use crate::catalogue_in_use::CatalogueInUse;

/// Where room reads, by catalogue folder: each own-music folder with the account it is named for (switched on or off, OQ-R2),
/// the main libraries', and Incoming's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    pub own: Vec<(i64, String)>,
    pub main: Vec<i64>,
    pub incoming: Vec<i64>,
}

impl Places {
    /// From each catalogue folder's library (`Library::kinds`) and the folders in use: a parked folder is none of them.
    pub fn of(kinds: &[(i64, Kind)], folders: &cratarr_store::catalogue::parts::folders::InUse) -> Self {
        let mut places = Places::default();
        for (folder, kind) in kinds {
            let Some(path) = folders.get(FolderKey::of_row(*folder)) else { continue };
            match kind {
                Kind::Main => places.main.push(*folder),
                Kind::Incoming => places.incoming.push(*folder),
                Kind::Own => {
                    if let Some(account) = path.file_name() {
                        places.own.push((*folder, account.to_string_lossy().into_owned()));
                    }
                }
            }
        }
        places
    }
}

/// Each catalogue folder's library as the holding reads it (`CopyFacts::library`), from the libraries' kinds and the folders in use:
/// an own-music folder is the account's its name is (as room reads it, `Places`). The holding reads no fetcher.
pub fn library_of(kinds: &[(i64, Kind)], places: &Places) -> impl Fn(i64) -> cratarr_rules::holding::Library {
    use cratarr_rules::{holding::Fetcher, holding::Library};
    let (kinds, own) = (kinds.to_vec(), places.own.clone());
    move |folder: i64| match kind_in(&kinds, FolderKey::of_row(folder)).0 {
        Kind::Main => Library::Main,
        Kind::Incoming => Library::Incoming { fetcher: Fetcher::Lidarr, uploader: None },
        Kind::Own => Library::Own(own.iter().find(|(f, _)| *f == folder).map(|(_, account)| account.clone()).unwrap_or_default()),
    }
}

/// Test helpers, for this module's tests and those moved up to the crates above (SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    pub fn tag(r: &mut ServedRow, name: &str, value: &str) {
        r.tags.retain(|(n, _)| n != name);
        r.tags.push((name.into(), value.into()));
        r.mtime += 1;
    }

    /// `add_files` in one of a catalogue's folders.
    pub fn add_files_to(cat: &cratarr_store::catalogue::Catalogue, folder: i64, root: &Path, files: &[(&str, &str, &str)]) {
        let tagged: Vec<(&str, [(&str, &str); 3])> = files.iter().map(|(rel, album, title)| (*rel, [("album", *album), ("albumartist", "Artist"), ("title", *title)])).collect();
        crate::catalogue::testing::files_read(cat, folder, root, &tagged);
    }

    /// A copy of a record: two tracks numbered from `first`, in `dir`, with the same tags as any other copy's.
    pub fn copy_rows(first: i64, dir: &str, record: i64, format: &str, kbps: u32) -> Vec<ServedRow> {
        let lossless = format == "FLAC";
        [("One", "01"), ("Two", "02")]
            .into_iter()
            .zip(first..)
            .map(|((title, n), track)| ServedRow {
                format: Some(format.into()),
                kbps: Some(kbps),
                bits: lossless.then_some(16),
                rate: Some(44_100),
                record: Some(record),
                came: Some(1_800_000_000 + track),
                ..row(track, &format!("{dir}/{n} {title}.{}", format.to_lowercase()), &[("title", title), ("artist", "Artist"), ("albumartist", "Artist"), ("album", "Album"), ("tracknumber", n)])
            })
            .collect()
    }

    pub fn row(track: i64, rel: &str, tags: &[(&str, &str)]) -> ServedRow {
        ServedRow {
            rel: rel.into(),
            track: Some(track),
            born: Some(1_700_000_000 + track),
            format: Some("FLAC".into()),
            kbps: Some(900),
            duration_ms: Some(200_000),
            size: 20_000_000,
            mtime: 1,
            tags: tags.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect(),
            analysis: None,
            ..ServedRow::default()
        }
    }
}
