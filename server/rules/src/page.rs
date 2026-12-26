//! Which page runs (APP-4): an app carries its own copy of the page so it opens with Cratarr out of reach, and one rule,
//! shared by both apps and the page's service worker, decides from one source, the server's build. The app's copy runs
//! when it is the server's build or the server's build is not known; otherwise the server's page, newer or older, so the
//! page always fits the server's API. The server refuses a call from a page of another build, so the page reloads.
//!
//! Pure: whether the server answers is the caller's to find out; it hands in the build it answered with, or none.

use serde::{Deserialize, Serialize};

/// A page's build, as its `build.json` and the health check's `web` say it: its release (X.Y.Z) and the id its files make
/// (two builds of one commit share it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Build {
    pub version: String,
    pub build: String,
}

/// The page that runs: the app's own copy, or the server's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Own,
    Servers,
}

/// Which page an app runs, from its own copy's build (none: it carries no copy) and the server's build as the server
/// answers now (none: not heard from yet, or out of reach).
pub fn runs(own: Option<&Build>, server: Option<&Build>) -> Page {
    match (own, server) {
        (None, _) => Page::Servers,
        (Some(_), None) => Page::Own,
        (Some(own), Some(server)) if own == server => Page::Own,
        (Some(_), Some(_)) => Page::Servers,
    }
}

/// Whether a call from a page of build `sent` fits a server whose page is `serves` (the builds' ids): a call with no build
/// (not the page's), or to a server built without one, always fits.
pub fn fits(sent: Option<&str>, serves: Option<&str>) -> bool {
    match (sent, serves) {
        (Some(sent), Some(serves)) => sent == serves,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(version: &str, build: &str) -> Build {
        Build { version: version.into(), build: build.into() }
    }

    #[test]
    fn the_apps_copy_runs_when_it_is_the_servers_build() {
        let own = build("0.20.1", "a1");
        assert_eq!(runs(Some(&own), Some(&build("0.20.1", "a1"))), Page::Own);
    }

    #[test]
    fn the_servers_page_runs_older_newer_or_built_again() {
        let own = build("0.20.1", "a1");
        for server in [build("0.20.0", "z9"), build("0.20.2", "c3"), build("0.20.1", "b2")] {
            assert_eq!(runs(Some(&own), Some(&server)), Page::Servers, "{server:?}");
        }
    }

    #[test]
    fn the_apps_copy_runs_while_the_server_is_not_heard_from() {
        assert_eq!(runs(Some(&build("0.20.1", "a1")), None), Page::Own);
    }

    #[test]
    fn an_app_with_no_copy_runs_the_servers_page() {
        assert_eq!(runs(None, Some(&build("0.20.1", "a1"))), Page::Servers);
        assert_eq!(runs(None, None), Page::Servers);
    }

    #[test]
    fn a_page_of_another_build_does_not_fit_and_a_call_with_none_always_does() {
        assert!(!fits(Some("a1"), Some("b2")));
        assert!(fits(Some("b2"), Some("b2")));
        assert!(fits(None, Some("b2")), "a Subsonic app or Home Assistant sends no build");
        assert!(fits(Some("a1"), None), "a server built without a page build refuses none");
    }
}
