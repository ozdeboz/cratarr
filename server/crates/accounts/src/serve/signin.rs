//! What a request's sign-in says of it (decision 0039): the session cookie it carries, the client it comes from, and whether this
//! site's own page sent it. The sign-in page itself is the API's (`serve::signin` there).

use std::net::SocketAddr;

use axum::http::{HeaderMap, header};

use crate::serve::accounts::Accounts;
use crate::sessions::Session;
use cratarr_core::serve::now;

/// The session cookie over HTTPS (behind the proxy), and over plain HTTP (no `__Host-` without HTTPS).
pub const COOKIE: &str = "__Host-cratarr-session";
pub const COOKIE_HTTP: &str = "cratarr-session";

/// The session token a request carries: the `__Host-` cookie first.
pub fn token_of(headers: &HeaderMap) -> Option<String> {
    let mut plain = None;
    for value in headers.get_all(header::COOKIE) {
        let Ok(value) = value.to_str() else { continue };
        for pair in value.split(';') {
            let Some((name, token)) = pair.trim().split_once('=') else { continue };
            let token = token.trim();
            if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
                continue;
            }
            if name == COOKIE {
                return Some(token.to_string());
            }
            if name == COOKIE_HTTP && plain.is_none() {
                plain = Some(token.to_string());
            }
        }
    }
    plain
}

/// The session a request is signed in with, while it lasts.
pub fn session_of(accounts: &Accounts, headers: &HeaderMap) -> Option<Session> {
    accounts.sessions.check(&token_of(headers)?, now())
}

/// A header's words; none where it is not there or empty.
pub fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|v| v.to_str().ok()).map(str::trim).filter(|v| !v.is_empty())
}

/// The client, as the nearest proxy saw it (the last `X-Forwarded-For`), else as Cratarr does.
pub fn client(headers: &HeaderMap, peer: Option<SocketAddr>) -> String {
    text(headers, "x-forwarded-for")
        .and_then(|f| f.rsplit(',').next())
        .map(|ip| ip.trim().to_string())
        .filter(|ip| !ip.is_empty())
        .or_else(|| peer.map(|p| p.ip().to_string()))
        .unwrap_or_else(|| "unknown".into())
}

/// A form post from this site's own page: its Origin is the address the request came to. (Browsers send an Origin
/// with every form post; a request without one is no browser's, and a cookie set for it reaches no browser.)
pub fn same_origin(headers: &HeaderMap) -> bool {
    let Some(origin) = text(headers, "origin") else { return true };
    let Some(authority) = origin.split_once("://").map(|(_, a)| a.trim_end_matches('/')) else { return false };
    [text(headers, "host"), text(headers, "x-forwarded-host").map(|h| h.split(',').next().unwrap_or("").trim())]
        .into_iter()
        .flatten()
        .any(|h| h.eq_ignore_ascii_case(authority))
}

/// A URI's path, without its query or fragment.
pub fn path_of(uri: &str) -> &str {
    uri.split(['?', '#']).next().unwrap_or("")
}

