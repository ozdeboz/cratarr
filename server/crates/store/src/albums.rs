//! Duplicate albums: the same release sitting in two folders (`Melanie - …` and `Mélanie - …`). This module finds
//! candidate folders by name and compares them. It only reads; nothing here changes the library.
use serde::Serialize;

#[derive(Debug, Serialize, Clone, PartialEq)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "DuplicateTrack"))]
pub struct TrackView {
    pub file: String,
    pub key: Option<String>,
    pub bytes: u64,
    pub seconds: Option<f64>,
    pub kbps: Option<u32>,
    pub plays: u32,
    pub favourite: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "DuplicateAlbum"))]
pub struct AlbumView {
    pub folder: String,
    pub tracks: Vec<TrackView>,
    pub total_bytes: u64,
    pub cover_bytes: Option<u64>,
    pub plays: u32,
    pub favourites: u32,
    /// Playlist lines that point into this folder, per playlist.
    pub playlist_lines: Vec<(String, usize)>,
}

#[derive(Debug, Serialize, PartialEq)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "DuplicateComparison"))]
pub struct Comparison {
    pub same_track_count: bool,
    /// Tracks that exist in both folders under the same track number.
    pub matched: usize,
    /// Of the matched tracks, how many have lengths within a second of each other.
    pub same_length: usize,
    /// Of the matched tracks, how many have identical file sizes.
    pub same_size: usize,
    /// "same", "similar" or "different"; wording for the person, not a promise of byte equality.
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "\"same\" | \"similar\" | \"different\""))]
    pub verdict: &'static str,
}

#[derive(Debug, Serialize, PartialEq)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "DuplicateSuggestion"))]
pub struct Suggestion {
    pub keep: String,
    pub reasons: Vec<String>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "DuplicateGroup"))]
#[cfg_attr(test, ts(export))]
pub struct AlbumGroup {
    pub albums: Vec<AlbumView>,
    /// Each later album against the first.
    pub comparisons: Vec<Comparison>,
    pub suggestion: Suggestion,
}

/// The album-title part of a `Artist - Album (Year)` folder name, used as a Jellyfin search term.
pub fn search_term(folder: &str) -> String {
    let after = folder.split_once(" - ").map_or(folder, |(_, rest)| rest);
    match after.rfind(" (") {
        Some(i) if after.ends_with(')') => after[..i].to_string(),
        _ => after.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_domain::albums::fold;

    #[test]
    fn accents_and_punctuation_fold_away() {
        assert_eq!(fold("Mélanie - Cri D'Amour (2022)"), fold("Melanie - Cri D'Amour (2022)"));
        assert_ne!(fold("Melanie De Biasio - Lilies (2017)"), fold("Melanie Charles - Lilies (2017)"));
    }

    #[test]
    fn search_term_is_the_album_title() {
        assert_eq!(search_term("Mélanie - Cri D'Amour (2022)"), "Cri D'Amour");
        assert_eq!(search_term("Various - Dubbel-Dubb (2020)"), "Dubbel-Dubb");
        assert_eq!(search_term("No Dashes Here"), "No Dashes Here");
    }
}
