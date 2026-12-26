//! Discover (decision 0069; the owner, 2026-10-24: "I wouldn't be interested in suggestions within my library, but
//! suggestions outside of"; "we need a discover page next to playlists"): albums the library does not have, each with
//! why it is suggested, from the signed-in account's own listening services (decision 0068).
//!
//! - **ListenBrainz** (its user: the one the account scrobbles as): its recommendations for the user (recordings,
//!   scored; marked experimental, 204 while none are made) and the newest Weekly Exploration made for them, each
//!   recording named through ListenBrainz's metadata (its album's release group, album artist, year, cover).
//! - **Last.fm** (the user it scrobbles as, else the one it imported from; asked as the import asks, `lastfm::Auth`;
//!   without one, with the server's own key, `server_lastfm_key`): the account's most played artists in Cratarr and on
//!   Last.fm, the artists like them (`artist.getSimilar`), and of each such artist the library has not got their best
//!   known album (`artist.getTopAlbums`).
//! - **The library's artists' discographies** (0.9, no service needed): each artist's albums and EPs on MusicBrainz the
//!   library has none of, the account's most played first (`from_discographies`, read a few artists a look and kept).
//! - **ListenBrainz's fresh releases** for its user: new albums and EPs by artists they listen to (`from_fresh`).
//!
//! An album the library has (Music or Incoming) is left out: by its MusicBrainz release group where both know it, else
//! by its name and artist through the import's matcher. So is one the account answered (Not interested, or wanted), and
//! every album of an artist it said no to twice. The same album from more than one source is one suggestion with all
//! their reasons, ranked higher. Looked up once a day for an account that opens Discover, as a task (`app::tasks`), and
//! kept in between.

use anyhow::{Context, Result};
use crate::app::lastfm::Auth;
const FM_API: &str = "https://ws.audioscrobbler.com/2.0/";
/// Where the server's own Last.fm key is kept (an import choice), and what gives it until one is saved.
pub const SERVER_LASTFM: &str = "lastfm:server";
const SERVER_LASTFM_ENV: &str = "LASTFM_API_KEY";

// ---- Last.fm

/// One call to Last.fm, signed with the account's sign-in where it has one.
pub async fn fm(auth: &Auth, by: crate::app::outside::By, method: &str, params: &[(&str, &str)]) -> Result<serde_json::Value> {
    let mut q: std::collections::BTreeMap<&str, String> = std::collections::BTreeMap::new();
    q.insert("method", method.to_string());
    q.insert("api_key", auth.key.clone());
    for (k, v) in params {
        q.insert(*k, v.to_string());
    }
    if let Some((session, secret)) = &auth.signed {
        q.insert("sk", session.clone());
        let sig = crate::app::scrobble::signature(&q, secret);
        q.insert("api_sig", sig);
    }
    q.insert("format", "json".into());
    // SCENARIOS-LF LF.1: a key Last.fm refuses reads asks nothing; its refusal heard here refuses it.
    crate::app::lastfm::gate(&auth.key, method)?;
    // Last.fm's one pacer at the gate, whoever asks (O6, OS1); its switch for the server's key; its rate limit holds everyone a minute.
    let outside = by.outside().clone();
    let body: serde_json::Value = crate::app::outside::ask(auth.source, by, |c| c.get(FM_API).query(&q)).await.context("Last.fm did not answer")?.json().await?;
    crate::app::lastfm::heard(&auth.key, &body, cratarr_core::app::moment::now_secs())?;
    if crate::app::lastfm::said_limit(&body) {
        crate::app::lastfm::limited(&outside).await;
    }
    if let Some(why) = body["message"].as_str().filter(|_| body.get("error").is_some()) {
        anyhow::bail!("Last.fm: {why}");
    }
    Ok(body)
}

/// The server's own Last.fm key (0069 amended, 0.9: "one key for the whole server", so every account gets the artists
/// like its own most played, a Last.fm account or not): the one saved under Connections, else `LASTFM_API_KEY`.
pub fn server_lastfm_key(ud: &cratarr_store::userdata::UserData) -> Result<Option<String>> {
    // Switched off (0.9.6): the key is kept, not used.
    if !cratarr_store::app::switches::is_on(cratarr_store::app::switches::LASTFM) {
        return Ok(None);
    }
    let saved = ud.import_choice(SERVER_LASTFM)?.filter(|k| !k.trim().is_empty());
    Ok(saved.or_else(|| std::env::var(SERVER_LASTFM_ENV).ok().filter(|k| !k.trim().is_empty())))
}
