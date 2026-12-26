//! Which folders a server's music lies in (decision 0009). Servers report track paths as they see them (Jellyfin,
//! for one, reports `/data/media/Music/...` while Cratarr sees `/music/...`), so no configured prefix is trusted.
//! Instead the core strips leading folders off a few sample tracks of each library until what is left is a file in
//! one of Cratarr's folders. What was stripped is that folder as the server sees it (its "root").
//!
//! The uses (Music, Incoming) are set on libraries; the folders behind them are found here. A track can go in
//! playlists when its path lies under the Music folder's root.
use serde::Serialize;

#[cfg(any(test, feature = "test-utils"))]
use cratarr_core::source::{Library, Source};

/// Samples per library: enough to survive one odd file, few enough to stay cheap.
pub const SAMPLES: usize = 3;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Placement {
    /// Each folder the server's tracks were found in, with the server's own path for it.
    pub roots: Vec<FolderRoot>,
    pub libraries: Vec<PlacedLibrary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FolderRoot {
    /// As Cratarr sees it: "/music".
    pub folder: String,
    /// As the server sees it, ending in `/`: "/data/media/Music/".
    pub root: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct PlacedLibrary {
    pub id: String,
    pub name: String,
    /// Cratarr's folders its sample tracks were found in; empty when Cratarr cannot see its files.
    pub folders: Vec<String>,
    /// Its folders as the server describes them (to say what to mount).
    pub paths: Vec<String>,
    /// Cratarr sees its files but cannot write there (filled in for the Settings page, which says so).
    pub read_only: bool,
}

impl Placement {
    /// The server's path for one of Cratarr's folders, if its tracks were found there.
    pub fn root(&self, folder: &str) -> Option<&str> {
        self.roots.iter().find(|r| r.folder == folder).map(|r| r.root.as_str())
    }
}

/// No `..`, `.`, NUL or drive letters: the relative path can only point inside the playlist folder.
pub fn safe_relative(rel: &str) -> bool {
    !rel.is_empty()
        && !rel.starts_with('/')
        && !rel.contains('\0')
        && rel.split('/').all(|s| !s.is_empty() && s != "." && s != ".." && !s.contains(':'))
}

/// Test helpers, for this module's tests and those moved up to the crates above (SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use cratarr_core::source::{Fut};

    /// A source with fixed libraries and samples, and (optionally) each library's own folder.
    pub struct Fake(pub Vec<(Library, Vec<String>)>, pub Vec<(String, String)>);

    impl Source for Fake {
        cratarr_core::says_nothing!(status, options, now_playing, track, playlists_changed);
        fn libraries(&self) -> Fut<'_, Vec<Library>> {
            Box::pin(async { Ok(self.0.iter().map(|(l, _)| l.clone()).collect()) })
        }
        fn sample_paths<'a>(&'a self, id: &'a str, n: usize) -> Fut<'a, Vec<String>> {
            Box::pin(async move { Ok(self.0.iter().find(|(l, _)| l.id == id).map(|(_, s)| s.iter().take(n).cloned().collect()).unwrap_or_default()) })
        }
        fn library_roots<'a>(&'a self, id: &'a str) -> Fut<'a, Vec<String>> {
            Box::pin(async move { Ok(self.1.iter().filter(|(l, _)| l == id).map(|(_, r)| r.clone()).collect()) })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsafe_relative_paths_are_refused() {
        for bad in ["", "/a", "a/../b", "./a", "a//b", "C:/x", "a\0b", ".."] {
            assert!(!safe_relative(bad), "{bad:?}");
        }
        assert!(safe_relative("Artist - Album (2020)/01 Song.mp3"));
    }
}
