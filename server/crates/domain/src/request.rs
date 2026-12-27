//! What a request's stored line says, typed (`requests::handover` reads and writes the line): what was handed, and to whom, the
//! house's copy into its asker's own music, or what it waits for. With them, whose a copy that came is, and when a short copy arrived
//! and may be accepted. What a request does next is `requests::requests`' (its round), and its state for a view `request_state`'s.
//!
//! No I/O, no clock: every time is handed in.

use serde::{Deserialize, Serialize};

/// Epoch seconds.
pub type Time = i64;

/// Who asked for a record, and when (`requesters`, kept by Requests, asked through base's `Requesters`).
#[derive(Debug, Clone, PartialEq)]
pub struct Requester {
    pub user: String,
    /// When they asked, epoch seconds.
    pub at: Time,
}

impl Requester {
    /// Whether a copy that came at `came` is theirs to keep into their own music or to delete: it came after they asked (R32,
    /// N14, the owner's). One the library held already (an upgrade the administrator's Lidarr fetched, an album that was there
    /// when they asked), or whose coming is not known, stays an administrator's.
    pub fn of_copy(&self, came: Option<Time>) -> bool {
        came.is_some_and(|came| came >= self.at)
    }
}

/// What was handed, and to whom (C.1's `Handed`): replacing 0.17's `fetched` words.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handed {
    pub lidarr: Lidarr,
    /// Handed to Soulseek: its list holds an item of the record for it.
    #[serde(default)]
    pub soulseek: bool,
    #[serde(default)]
    pub house: House,
    /// Lidarr's own words of it, for administrators (W6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
}

/// Where Lidarr is with the request's record.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lidarr {
    /// Not handed to Lidarr (yet).
    #[default]
    NotYet,
    /// Lidarr took it: it looks for it, has it, or fetches it when it comes out.
    Took,
    /// Lidarr refused it (its own words in `said`).
    Refused,
    /// Lidarr doesn't know the record: asked by its names (no MusicBrainz group, a Discogs-only record), it found none (0.19.9, the
    /// owner: an answer, not a failure). Its words in `said`.
    Unknown,
    /// Lidarr could not be reached: handed again once it answers.
    Away,
    /// Told to stop when the record arrived (X1).
    StoppedOnArrival,
    /// A stop owed while Lidarr was away (the outbox): told once it answers.
    StopOwed,
    /// Told to stop when the request was taken back (X2).
    StoppedTakenBack,
    /// Taken back, but another open request keeps Lidarr at the record (X2): not told to stop.
    KeptForAnother,
}

/// Which fetchers are on now: connected and switched on (read by the caller, never stored).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct On {
    pub lidarr: bool,
    pub soulseek: bool,
}

impl Handed {
    /// Whether something fetches the record now (0.19.9, SCENARIOS DW2, DW21): Lidarr took it and is on, or Soulseek searches for it
    /// and is on. Where nothing does, the request shows what went wrong (the red mark, Retry, Health's count); never while something
    /// fetches (N28).
    pub fn fetches(&self, on: On) -> bool {
        (self.lidarr == Lidarr::Took && on.lidarr) || (self.soulseek && on.soulseek)
    }
}

/// The house's copy into the asker's own music (I05, C52).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "house", content = "why", rename_all = "snake_case")]
pub enum House {
    #[default]
    Nothing,
    Copied,
    AlreadyHad,
    /// Not made, and why.
    NotCopied(String),
}

/// What a request waits for of itself, as its line says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Wait {
    Room,
    Space,
    Release,
}

/// Whether a Want's copy arrived short (K7, P31-P35, P45): its record's copies all placed for it (`placed_only`: a download placed
/// for a record that had none, joined whatever its tracks, P1), and of the list that judges them some tracks there but not all
/// (`has` of `of`, the holding's Partly in the asker's view). The tracks there and the list's, where it did. A copy that arrived
/// any other way keeps today's rule: delivered once whole, never asked about.
pub fn arrived_short(placed_only: bool, has: u32, of: u32) -> Option<(u32, u32)> {
    (placed_only && has > 0 && has < of).then_some((has, of))
}

/// Whether a request's short copy may be accepted as delivered (K7, P44), and why not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accept {
    Yes,
    NotYours,
    NotOpen,
    NotShort,
}

/// Who may accept a short copy as delivered (K7, P37, P40, P44; the owner's ruling by question): the asker of their own request, or
/// one who answers requests of any; only an approved request, and only while its copy arrived short. Who may not is told so first.
pub fn may_accept(own: bool, manages: bool, approved: bool, short: bool) -> Accept {
    if !own && !manages {
        Accept::NotYours
    } else if !approved {
        Accept::NotOpen
    } else if !short {
        Accept::NotShort
    } else {
        Accept::Yes
    }
}

#[cfg(test)]
mod tests;
