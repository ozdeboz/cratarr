use cratarr_domain::ids::{AccountId, AlbumKey};
use super::super::UserData;

/// An album asked for (decision 0070), as kept.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
pub struct Request {
    pub id: i64,
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "string"))]
    pub user: AccountId,
    /// The suggestion's key and its artist's (app::discover), so it leaves that account's Discover.
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "string"))]
    pub album_key: AlbumKey,
    pub artist_key: String,
    pub release_group: Option<String>,
    pub album: String,
    pub artist: String,
    pub year: Option<i32>,
    pub cover: Option<String>,
    pub at: i64,
    /// `pending`, `approved`, `declined` or `cancelled`; `rejected`, its arrival deleted (W4); `delivered`, done for its asker and
    /// closed (AL02.8).
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "\"pending\" | \"approved\" | \"declined\" | \"cancelled\" | \"rejected\" | \"delivered\""))]
    pub status: String,
    /// Why it was declined, if a reason was given.
    pub reason: Option<String>,
    pub decided_by: Option<String>,
    pub decided_at: Option<i64>,
    /// What the fetcher (Lidarr) said when it was handed the request.
    pub fetched: Option<String>,
    /// The record asked for (C49a), the catalogue's: what its names and references come from. None only before 0.17's step.
    pub record: Option<i64>,
}

/// An account's requests changed (0.19.4): one made, answered, withdrawn or closed, told to that account's pages alone, which read
/// what they show of them again (a Bandcamp album's Want on another device).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestsChanged {
    pub account: AccountId,
}

pub const REQUEST_COLUMNS: &str =
    "id, user, album_key, artist_key, release_group, album, artist, year, cover, at, status, reason, decided_by, decided_at, fetched, record";

/// A request's status, why, by whom and when, where it still has the status it was read with (`?6`).
pub const SET_STATUS: &str = "UPDATE request SET status = ?2, reason = ?3, decided_by = ?4, decided_at = ?5 WHERE id = ?1 AND status = ?6";

impl UserData {
    /// Every account whose requests a write changes from now on (`RequestsChanged`).
    pub fn subscribe_requests(&self) -> tokio::sync::broadcast::Receiver<RequestsChanged> {
        self.requests_changed.subscribe()
    }
}
