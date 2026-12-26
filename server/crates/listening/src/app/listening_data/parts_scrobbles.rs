//! What the trait's methods from `store`'s `userdata::parts::scrobbles` read of their own file, as it held it.

use cratarr_domain::ids::AccountId;

/// A play waiting to be sent to a listening service (app::scrobble).
#[derive(Debug, Clone, PartialEq)]
pub struct Queued {
    pub id: i64,
    pub user: AccountId,
    pub target: String,
    pub song: String,
    pub at: i64,
    pub tries: i64,
    /// A play the library does not know, handed over by a device (`scrobbles::Named` as JSON); `song` is then empty.
    pub named: Option<String>,
}

/// A listening service plays are sent to: one set, named as the page names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub enum ScrobbleService {
    #[serde(rename = "listenbrainz")]
    ListenBrainz,
    #[serde(rename = "lastfm")]
    LastFm,
}

impl ScrobbleService {
    /// Every one.
    pub const ALL: &[Self] = &[ScrobbleService::ListenBrainz, ScrobbleService::LastFm];

    /// Its name as `scrobble_target.target` keeps it.
    pub fn as_str(self) -> &'static str {
        match self {
            ScrobbleService::ListenBrainz => "listenbrainz",
            ScrobbleService::LastFm => "lastfm",
        }
    }

    /// The service of a kept name; none for one Cratarr does not know.
    pub fn of(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|s| s.as_str() == name)
    }
}

/// A listening service an account sends its plays to, as Connections shows it (never its secret).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct ScrobbleTarget {
    pub target: ScrobbleService,
    /// The account on the service.
    pub name: String,
    /// Why it stopped sending, until connected again.
    pub broken: Option<String>,
    /// Switched on (sending), or off with its sign-in kept.
    pub on: bool,
    /// Plays waiting to be sent, and why the last try failed.
    pub queued: u64,
    pub waiting: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The listening services are one set, named as the page names them.
    #[test]
    fn the_listening_services_are_one_set_named_as_the_page_names_them() {
        assert_eq!(serde_json::to_value(ScrobbleService::ALL).unwrap(), serde_json::json!(["listenbrainz", "lastfm"]));
    }
}
