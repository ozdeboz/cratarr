//! Which page runs (APP-4): an app carries its own copy of the page, so it opens with Cratarr out of reach, and one rule,
//! shared by both apps and the page's service worker, decides from one source, the server's build, whether that copy runs or
//! the server's page does. The app's copy runs when it is the server's build, or when the server's build is not known
//! (Cratarr not heard from yet, or out of reach); otherwise the server's page runs, newer or older than the app's, so the
//! page always fits the server's API. The server's half: a call that names another build is refused with the server's own,
//! so the page reloads; a call naming none (a Subsonic app, Home Assistant), or any call to a server built without a page
//! build, is answered as always.

use serde::{Deserialize, Serialize};

/// A page's build as its `build.json` says (decision 0085, step 1): the release it is and the id its files make.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Build {
    pub version: String,
    pub build: String,
}

/// The page an app opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runs {
    /// The copy the app carries.
    AppCopy,
    /// The page the server serves.
    ServerPage,
}

/// The server's answer to a call by the build it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Answered as always.
    Answered,
    /// Refused (409), naming the build the server serves, so the page reloads into it.
    OtherBuild(Build),
}

/// The page an app whose copy is `app` opens, by the server's build: none when the server has not been heard from, is out
/// of reach, or was built without a page build.
pub fn runs(app: &Build, server: Option<&Build>) -> Runs {
    match server {
        Some(server) if server != app => Runs::ServerPage,
        _ => Runs::AppCopy,
    }
}

/// The server's answer to a call naming `call` (none from a Subsonic app or Home Assistant), by the build it serves.
pub fn answer(call: Option<&Build>, server: Option<&Build>) -> Answer {
    match (call, server) {
        (Some(call), Some(server)) if call != server => Answer::OtherBuild(server.clone()),
        _ => Answer::Answered,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(version: &str, build: &str) -> Build {
        Build { version: version.into(), build: build.into() }
    }

    #[test]
    fn the_apps_copy_runs_on_the_servers_build() {
        assert_eq!(runs(&build("0.20.1", "a1"), Some(&build("0.20.1", "a1"))), Runs::AppCopy);
    }

    #[test]
    fn the_servers_page_runs_on_any_other_build_older_newer_or_rebuilt() {
        let app = build("0.20.1", "a1");
        for server in [build("0.20.0", "a1"), build("0.20.2", "a1"), build("0.20.1", "b2"), build("0.20.0", "z9")] {
            assert_eq!(runs(&app, Some(&server)), Runs::ServerPage, "server on {server:?}");
        }
    }

    #[test]
    fn the_apps_copy_runs_while_the_servers_build_is_not_known() {
        assert_eq!(runs(&build("0.20.1", "a1"), None), Runs::AppCopy);
    }

    #[test]
    fn a_call_on_the_servers_build_is_answered() {
        assert_eq!(answer(Some(&build("0.20.1", "a1")), Some(&build("0.20.1", "a1"))), Answer::Answered);
    }

    #[test]
    fn a_call_on_another_build_is_refused_naming_the_servers() {
        let server = build("0.20.1", "b2");
        for call in [build("0.20.1", "a1"), build("0.20.0", "b2"), build("0.20.2", "c3")] {
            assert_eq!(answer(Some(&call), Some(&server)), Answer::OtherBuild(server.clone()), "call on {call:?}");
        }
    }

    #[test]
    fn a_call_naming_no_build_is_never_refused() {
        assert_eq!(answer(None, Some(&build("0.20.1", "b2"))), Answer::Answered);
        assert_eq!(answer(None, None), Answer::Answered);
    }

    #[test]
    fn a_server_built_without_a_page_build_refuses_no_call() {
        assert_eq!(answer(Some(&build("0.20.1", "a1")), None), Answer::Answered);
    }

    #[test]
    fn the_build_reads_as_build_json_writes_it() {
        let read: Build = serde_json::from_str(r#"{"version":"0.20.1","build":"a1"}"#).unwrap();
        assert_eq!(read, build("0.20.1", "a1"));
    }
}
