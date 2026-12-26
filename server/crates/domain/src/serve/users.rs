//! Who may use the OpenSubsonic API, and checking a request's login (decision 0030). The classic Subsonic login sends
//! either the password or `md5(password + salt)` with the salt, so the server must know each password itself: logins
//! are kept as Cratarr keeps its other secrets, in an owner-only file in the data folder (`subsonic-users.json`, written
//! atomically, never sent to a page), not in the user data database that goes into backups.
//!
//! The login check follows nghe's `auth` module (https://github.com/vnghia/nghe, AGPL-3.0, Copyright vnghia):
//! token (`t`, `s`), password (`p`, plain or `enc:` hex), each with the user `u`. Changed: Subsonic's error codes are
//! answered in the envelope with HTTP 200 (see `api`), and API keys are not offered yet.
//!
//! Cratarr's own accounts, made and kept in the Users panel beside the directory's (decision 0051, amended
//! 2026-10-19), are translated from nghe's user routes (same project and licence: `nghe/src/route/user/{setup,create,
//! update_role,update_password,delete}.rs`), with Navidrome's rules as the checklist. Changed from nghe: a name is taken
//! whatever its case and by either kind of account; a removed account is kept, inactive (its data stays), not deleted;
//! no one changes their own role or removes themselves; the last active administrator stays one.
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};

/// The Subsonic API's sign-in token: the MD5 of the password and the request's salt, in hex. An app sends it and Cratarr checks it;
/// Cratarr sends it to a Subsonic server.
pub fn subsonic_token(password: &str, salt: &str) -> String {
    Md5::digest(format!("{password}{salt}").as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// What a user may do beyond playing (decision 0051, the Users panel): keep tracks to play offline, make playlists,
/// share them with the others, and make public share links (OpenSubsonic's `createShare`); ask for albums (since 0.17 the
/// gate itself: a Want goes ahead with no one's yes, AL02), and answer everyone's requests (decision 0070). 0.16's "approve
/// requests automatically" is gone (AL02.6): a file that holds it is read, and written again, without it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[serde(default)]
pub struct Permissions {
    pub offline: bool,
    pub playlists: bool,
    pub share: bool,
    pub links: bool,
    pub request: bool,
    pub manage_requests: bool,
}

impl Default for Permissions {
    fn default() -> Self {
        Self { offline: true, playlists: true, share: true, links: false, request: true, manage_requests: false }
    }
}

impl Permissions {
    /// An administrator's: everything.
    pub fn all() -> Self {
        Self { offline: true, playlists: true, share: true, links: true, request: true, manage_requests: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_is_the_md5_of_password_and_salt() {
        // The Subsonic API documentation's own example.
        assert_eq!(subsonic_token("sesame", "c19b2d"), "26719a1196d2a940705a59634eb18eab");
    }

    #[test]
    fn an_administrator_may_do_everything() {
        let everything = Permissions { offline: true, playlists: true, share: true, links: true, request: true, manage_requests: true };
        assert_eq!(Permissions::all(), everything);
    }
}
