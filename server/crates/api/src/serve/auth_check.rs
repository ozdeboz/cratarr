//! `GET /api/auth/check` (decisions 0039 and 0043): whether a request may pass, for a reverse proxy's forward auth
//! (Caddy's `forward_auth`, Traefik's `forwardAuth`, nginx's `auth_request`). The proxy asks it before passing a request
//! on, with the request's headers and its method and URI (`X-Forwarded-Method`, `X-Forwarded-Uri`), and hands any answer
//! but 2xx to the browser as it is.
//!
//! The same rules as Cratarr's own (`access`), whether or not the requirement is on there: a signed-in device's
//! session passes as its account (`X-Cratarr-User`), and so do an API key and a signed link; the sign-in page and what
//! it shows, the health check and the OpenSubsonic API are open. Otherwise a page load goes to the sign-in page (303,
//! and back after) and anything else gets 401 with a `Cookie` challenge.

use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

use cratarr_accounts::serve::accounts::Accounts;
use cratarr_accounts::serve::access::{admitted, split_signed};
use crate::serve::access::{note_refused, refuse};
use cratarr_accounts::serve::signin::{session_of, text};

pub fn router(accounts: Arc<Accounts>) -> Router {
    Router::new().route("/api/auth/check", get(check)).with_state(accounts)
}

async fn check(State(accounts): State<Arc<Accounts>>, headers: HeaderMap) -> Response {
    if let Some(s) = session_of(&accounts, &headers) {
        return (StatusCode::NO_CONTENT, [("x-cratarr-user", HeaderValue::from_str(&s.user).unwrap_or(HeaderValue::from_static("")))]).into_response();
    }
    let uri = text(&headers, "x-forwarded-uri").unwrap_or("/");
    let method = text(&headers, "x-forwarded-method").unwrap_or("GET");
    let path = uri.split_once('?').map_or(uri, |(p, _)| p);
    if admitted(&accounts, method, &headers, path) {
        return StatusCode::NO_CONTENT.into_response();
    }
    let mut r = refuse(method, &headers, uri);
    // The client as the proxy names it (X-Forwarded-For); a signed link's path without its head.
    let plain = split_signed(path).map(|(_, _, p)| p);
    note_refused(&mut r, &headers, None, plain.unwrap_or(path), plain.is_some(), "proxy");
    r
}

#[cfg(test)]
mod tests {
    use crate::serve::access::page_load;
    use cratarr_accounts::serve::access::public;
    use axum::http::{HeaderMap, HeaderValue};

    #[test]
    fn only_plain_public_paths_pass_without_a_session() {
        for uri in ["/signin", "/signin?next=%2F", "/signout", "/manifest.webmanifest", "/sw.js", "/icons/icon-192.png", "/rest/ping.view?u=me", "/api/health", "/guest", "/api/guest/now", "/assets/index-abc.js"] {
            assert!(public(uri), "{uri}");
        }
        for uri in [
            "/",
            "/api/library",
            "/signin/x",
            "/signinx",
            "/rest/../api/library",
            "/icons/..%2Fapi",
            "/icons/%2e%2e/api",
            "//rest/x",
            "/rest\\..\\api",
            "/api/x?next=/signin",
            "/api/healthz",
            "/guests",
            "/assets/../api/library",
        ] {
            assert!(!public(uri), "{uri}");
        }
    }

    #[test]
    fn a_page_load_is_a_browser_navigating() {
        let h = |pairs: &[(&'static str, &'static str)]| {
            let mut m = HeaderMap::new();
            for (k, v) in pairs {
                m.insert(*k, HeaderValue::from_static(v));
            }
            m
        };
        assert!(page_load("GET", &h(&[("sec-fetch-mode", "navigate")])));
        assert!(!page_load("GET", &h(&[("sec-fetch-mode", "cors"), ("accept", "text/html")])));
        assert!(!page_load("POST", &h(&[("sec-fetch-mode", "navigate")])));
        assert!(page_load("GET", &h(&[("accept", "text/html,application/xhtml+xml")])), "a browser without Sec-Fetch");
        assert!(!page_load("GET", &h(&[("accept", "*/*")])), "a player's stream");
        assert!(!page_load("GET", &h(&[])));
    }
}
