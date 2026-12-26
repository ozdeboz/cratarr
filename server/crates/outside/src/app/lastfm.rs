//! Last.fm into Cratarr (decision 0067, step 3): a user's scrobbles into the history, and their loved tracks as
//! favourites. Read from Last.fm's API with the API key the person made there (Last.fm asks one of every caller; it is
//! kept with the import's choices, not a password). Found by the shared matcher (`app::import`), previewed first, safe to
//! run again, undone as a whole.
//!
//! - **Scrobbles** are logged as heard: finished, not counted (counts come from a server's import), context `lastfm`,
//!   their own id its time and names. One already in the history from elsewhere (the same song within a minute, from
//!   ListenBrainz say, which a scrobbler often fed too) is not added twice.
//! - **Loved tracks** are stars, kept as an import's (`userdata::apply_import`, source `lastfm`), so the undo takes
//!   away the ones still as it set them, and a track loved no more there is unstarred here next time.
//!
//! It runs as a task (`app::tasks`): reading the scrobbles and the loves says how far it is, and what was read is kept
//! for an hour, so the Import after a Preview reads only what came since. A history Last.fm keeps private is read
//! through the account's own Last.fm sign-in (Connections, `app::scrobble`), where it has one.
use std::collections::BTreeMap;
use std::sync::Mutex;

use anyhow::Result;
use crate::app::outside::Source;
/// Last.fm's error for its rate limit: no question for a minute after it (O6).
pub const RATE_LIMITED: i64 = 29;

/// Whether Last.fm's answer is its rate limit (error 29).
pub fn said_limit(body: &serde_json::Value) -> bool {
    body["error"].as_i64() == Some(RATE_LIMITED)
}

/// Last.fm said its rate limit: no question for a minute, whoever asks of `outside`, its App's (O6).
pub async fn limited(outside: &crate::app::outside::Outside) {
    outside.turn(crate::app::outside::Source::LastFm).limited(None);
    tracing::warn!(target: "lastfm", "Last.fm said its rate limit: no question for a minute");
}

/// A read refused at once (SCENARIOS-LF LF.1): Last.fm said this key's account has no Pro, which its reads need; scrobbling needs
/// none (`is_read`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProRequired;

impl std::fmt::Display for ProRequired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Last.fm reads need a Pro account")
    }
}

impl std::error::Error for ProRequired {}

/// Whether Last.fm's answer refuses a read to a key whose account has no Pro (LF.1): known by its message, "Pro Required", never
/// by its number. Last.fm's reference does not mention Pro: its error 26 there is "Suspended API key". Last.fm's reads need a
/// Pro account since 2026-12-01; the refusal Cratarr meets is error 26 with that message.
pub fn pro_required(body: &serde_json::Value) -> bool {
    body.get("error").is_some() && body["message"].as_str().is_some_and(|m| m.trim_start().starts_with("Pro Required") || m.contains("active Pro subscription"))
}

/// Whether a method reads (LF.2): every one but signing in, scrobbling and what plays now, which Last.fm answers without Pro.
pub fn is_read(method: &str) -> bool {
    !matches!(method, "track.scrobble" | "track.updateNowPlaying" | "auth.getSession" | "auth.getToken" | "auth.getMobileSession")
}

/// The keys Last.fm refused reads, each with when it said so (LF.1, per key: Q-LF-a). Kept while the server runs: after a start a
/// key's first read asks once, and that answer refuses it again.
pub fn refused() -> &'static Mutex<BTreeMap<String, i64>> {
    static REFUSED: std::sync::OnceLock<Mutex<BTreeMap<String, i64>>> = std::sync::OnceLock::new();
    REFUSED.get_or_init(Default::default)
}

/// A question with `key` asked now: a read refused at once while Last.fm refuses that key (LF.1); a write never (LF.2).
pub fn gate(key: &str, method: &str) -> Result<(), ProRequired> {
    let refusing = refused().lock().is_ok_and(|r| r.contains_key(key));
    if refusing && is_read(method) { Err(ProRequired) } else { Ok(()) }
}

/// What Last.fm answered `key`, heard (LF.1): its refusal of a read refuses that key's reads from `at`, said once in the log.
pub fn heard(key: &str, body: &serde_json::Value, at: i64) -> Result<(), ProRequired> {
    if !pro_required(body) {
        return Ok(());
    }
    if refused().lock().is_ok_and(|mut r| r.insert(key.to_string(), at).is_none()) {
        tracing::warn!(target: "lastfm", "Last.fm refused a key's reads: its account has no Pro; asked again once a day");
    }
    Err(ProRequired)
}

/// How Cratarr asks Last.fm: with an API key, and the account's Last.fm sign-in where it has one (signed with the
/// secret its key came with), which also reads a history kept private.
#[derive(Debug, Clone)]
pub struct Auth {
    pub key: String,
    pub signed: Option<(String, String)>,
    /// Whose key it is, as the outside sources' gate asks with it (OS1): the server's (`Source::LastFm`, held by Last.fm's switch)
    /// or a person's own (`Source::LastFmAccount`, never).
    pub source: Source,
}
