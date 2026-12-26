//! What an album lacks of its smallest release that holds it, as Incoming's look keeps it, and the rule for the rows that still fit
//! their albums (A3.4): pure, read by Served's one read of them (`cratarr_served::serve::incomplete`) and by Incoming's pass.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// What an album lacks of its smallest release that holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Incomplete {
    /// How many tracks the release has, and the album.
    pub of: usize,
    pub has: usize,
    /// The release, as Renumber shows one ("Delight, 2023, Digital Media").
    pub release: String,
    /// Its release group: what "Ask for the full album" asks Lidarr for.
    #[serde(default)]
    pub release_group: Option<String>,
    /// The release's MusicBrainz id (0.9.8: where single-track replacement finds the missing tracks).
    #[serde(default)]
    pub release_id: Option<String>,
    /// Each missing track: its disc and number on the release (from 1), and its title.
    pub missing: Vec<(u32, u32, String)>,
    /// The release's length and its longest track (ms), where every track's length is known (0.13: the type rule reads
    /// an incomplete album as its release).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub longest_ms: Option<u64>,
}

impl Incomplete {
    /// Whether this row still fits its album (A3.4): its `has` is the album's tracks in the library now. One that no longer does (a
    /// Replace, tracks added or gone since its look) is read by nothing, and the pass looks at its album again at once.
    pub fn fits(&self, present: usize) -> bool {
        self.has == present
    }
}

/// The rows that fit their album's tracks now (`counts`, by album): `still_short`'s rule.
pub fn fitting(rows: impl IntoIterator<Item = (String, Incomplete)>, counts: &HashMap<String, usize>) -> Vec<(String, Incomplete)> {
    rows.into_iter().filter(|(album, i)| i.fits(counts.get(album).copied().unwrap_or(0))).collect()
}
