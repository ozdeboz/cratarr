//! `listening`'s way in, in base: a track heard, written and then told on the one in-process channel (decision 0068),
//! as Cratarr's own source counts a play. `listening` re-exports it, and keeps who listens and what starts. And an account's
//! plays as the playlists read them (`AccountPlays`).

use cratarr_domain::ids::AccountId;
use std::collections::HashMap;

/// An account's plays as Listening keeps them (the user data's annotations), as the playlists' table and rows read them (OWN-1 S5,
/// a port in base): Listening implements it (`plays::KeptPlays`), the top hands it to the playlist service. Blocking.
pub trait AccountPlays: Send + Sync {
    /// What changes when the account plays anything (how many songs, how many plays, the latest): a cache's key.
    fn plays_print(&self, account: &AccountId) -> anyhow::Result<(i64, i64, i64)>;
    /// Every song the account played: its play count and when it was last played.
    fn song_plays(&self, account: &AccountId) -> anyhow::Result<HashMap<String, (u32, Option<i64>)>>;
    /// Of `songs`, each one's play count and when it was last played, those the account played.
    fn play_stats(&self, account: &AccountId, songs: &[String]) -> anyhow::Result<HashMap<String, (u32, Option<i64>)>>;
}
