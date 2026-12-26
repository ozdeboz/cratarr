//! The directory's settings as Settings' Authentication shows them (decision 0040): read-only, and whether the service account's
//! password file can be read, never its contents. The directory itself is the accounts' (`cratarr_accounts::serve::ldap`).

use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde::Serialize;

use cratarr_accounts::serve::ldap::Config;
use cratarr_accounts::serve::accounts::Accounts;

/// Read-only: the page shows the directory settings, never sets them (see `ldap::Directory::open`).
pub fn router(accounts: Arc<Accounts>) -> Router {
    Router::new().route("/api/auth/ldap", get(settings)).layer(axum::middleware::from_fn_with_state(Some(accounts.clone()), super::access::admin)).with_state(accounts)
}

/// Whether the service account's password file is named and can be read (never its contents).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum BindPassword {
    #[serde(rename = "set")]
    Set,
    #[serde(rename = "not set")]
    NotSet,
    #[serde(rename = "unreadable")]
    Unreadable,
}

impl BindPassword {
    /// Every one.
    pub const ALL: &[Self] = &[BindPassword::Set, BindPassword::NotSet, BindPassword::Unreadable];
}

/// The settings, and whether the service account's password file can be read (never its contents).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "DirectorySettings"))]
#[cfg_attr(test, ts(export))]
pub struct Settings {
    pub config: Config,
    pub bind_password: BindPassword,
}

fn view(config: &Config) -> Settings {
    let readable = !config.bind_password_file.is_empty()
        && std::fs::read_to_string(&config.bind_password_file).is_ok_and(|p| !p.trim_end_matches(['\n', '\r']).is_empty());
    let bind_password = if config.bind_password_file.is_empty() {
        BindPassword::NotSet
    } else if readable {
        BindPassword::Set
    } else {
        BindPassword::Unreadable
    };
    Settings { config: config.clone(), bind_password }
}

async fn settings(State(accounts): State<Arc<Accounts>>) -> Response {
    axum::Json(view(&accounts.directory.config())).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_accounts::serve::ldap::testing::config;

    /// Whether the password file can be read is one set, named as the page names it.
    #[test]
    fn the_password_files_state_is_one_set_named_as_the_page_names_it() {
        assert_eq!(serde_json::to_value(BindPassword::ALL).unwrap(), serde_json::json!(["set", "not set", "unreadable"]));
    }

    #[test]
    fn the_service_accounts_password_is_never_shown() {
        let d = std::env::temp_dir().join(format!("cratarr-ldap-view-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let pw = d.join("bind");
        std::fs::write(&pw, "s3cret-bind\n").unwrap();
        let v = serde_json::to_string(&view(&Config { bind_password_file: pw.display().to_string(), ..config() })).unwrap();
        assert!(!v.contains("s3cret-bind") && v.contains("\"bind_password\":\"set\""));
        assert_eq!(view(&Config { bind_password_file: "/nowhere".into(), ..config() }).bind_password, BindPassword::Unreadable);
        std::fs::remove_dir_all(&d).ok();
    }
}
