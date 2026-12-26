//! Scrobbling (the owner, 2026-10-24: "support last.fm and ListenBrainz's connections for sending listening behavior to
//! external sources using our connections"): every play Cratarr counts, from any of its players or a Subsonic app, sent
//! to the listening services the account connected. Imported listens never count, so none goes back.
//!
//! A counted play is queued in the same transaction that logs it (`userdata::UserData::record`, decision 0068's one way
//! in), one row per connected service; this sends the queue in batches, oldest first, again later with a growing pause
//! when a service is down, and stops for a service whose login fails until it is connected again (`broken`, shown in
//! Connections). It listens on the listening channel (`app::listening`): a counted play wakes it, and a track starting
//! is sent as "now playing" (best effort, never queued).
//!
//! - **ListenBrainz:** the user token from ListenBrainz's settings page, checked when given (`validate-token`).
//! - **Last.fm:** the API key and its shared secret the person made at last.fm/api, then Last.fm's web sign-in: Cratarr
//!   sends the browser to Last.fm, which comes back to `/api/scrobble/lastfm/callback` with a token Cratarr trades for a
//!   session key (`auth.getSession`); calls are signed with the secret.
//!
//! From 0.15 (decision 0091) this is one of two ways, the account's choice: through the server (this), or from each
//! device, which then holds the sign-ins. Through the server, a device hands over its plays of other servers' tracks
//! (`POST /api/scrobbles`), queued with their names (`userdata::scrobbles::Named`), never in the history. Switched to
//! the device, what is queued is sent first and each service's keys go once its part is empty.
use std::collections::BTreeMap;
use md5::{Digest, Md5};

/// Last.fm's signature over a call's parameters: each name and value in name order, then the secret, md5 in hex.
pub fn signature(params: &BTreeMap<&str, String>, secret: &str) -> String {
    let mut s = String::new();
    for (k, v) in params {
        if *k == "format" || *k == "callback" {
            continue;
        }
        s.push_str(k);
        s.push_str(v);
    }
    s.push_str(secret);
    Md5::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}
