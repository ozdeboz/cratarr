//! The import's routes (decision 0030, amended 2026-10-15): the servers that can import, the import running now or the last one,
//! starting one and undoing one. What an import does is listening's (`cratarr_listening::serve::import`).

use std::sync::Arc;

use anyhow::Result;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use cratarr_domain::ids::AccountId;
use cratarr_listening::app::listening_data::UserDataImports;
use cratarr_listening::serve::import::{Pace, run};
use cratarr_listening::serve::import_job::{Importer, Job, Request, What};
use cratarr_served::serve::{Serve, error_body::refused};
use cratarr_store::userdata::ImportKey;
use serde::Deserialize;
use serde_json::json;

/// The import's routes' state: the user data the choices are kept in and an undo is made in, the library an undo names its albums by,
/// the accounts an import may go into, its job and sources, and how one is run.
#[derive(Clone)]
pub struct Importing {
    pub library: Arc<cratarr_index::serve::library::Library>,
    pub userdata: Arc<cratarr_store::userdata::UserData>,
    pub accounts: Arc<cratarr_accounts::serve::accounts::Accounts>,
    pub importer: Arc<Importer>,
    /// The server an import runs over (`import::run`).
    pub serve: Arc<Serve>,
}

/// The id prefix of a Subsonic server imported from without being a source.
pub const SUBSONIC: &str = "subsonic:";

/// A server's account to import from, by its id there (SCENARIOS-S3 T2): inlined in its source's type, an id and a name being
/// no type of their own.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ImportUser {
    pub id: String,
    pub name: String,
}

/// A source's choices for its next import: those made last time (else its own account, and everything), or why its accounts
/// could not be read.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(untagged)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum ImportChoices {
    Chosen { user: Option<String>, account: Option<String>, what: What },
    Unread { error: String },
}

/// A server that can import: a connected server's id, or `subsonic:<address>` for a Subsonic server imported from (decision
/// 0067), whose password is asked for each run (`password`, said only for those).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ImportSource {
    pub id: String,
    #[cfg_attr(test, ts(inline))]
    pub users: Vec<ImportUser>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub password: bool,
    #[serde(flatten)]
    pub choices: ImportChoices,
}

/// The sources that can import, and the Cratarr accounts an import may go into.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ImportSources {
    pub accounts: Vec<String>,
    pub sources: Vec<ImportSource>,
}

/// The import running now, or the last one; none since the start.
#[derive(Debug, Clone, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ImportNow {
    pub job: Option<Job>,
}

/// An import begun.
#[derive(Debug, Clone, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ImportStarted {
    pub job: Job,
}

/// What an import's undo took back.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ImportUndoneAnswer {
    pub undone: cratarr_store::userdata::Undone,
}

/// `GET /api/subsonic/import/sources`: the sources that can import, each with its accounts and the choices made last
/// time (else its own account, and everything), and the Cratarr accounts.
pub async fn sources(State(Importing { userdata, accounts, importer, .. }): State<Importing>) -> Response {
    let accounts = accounts.users.names();
    let mut out = Vec::new();
    for (id, s) in importer.sources() {
        let (users, mine) = tokio::join!(s.users(), s.sync_account());
        let (ud, key) = (userdata.clone(), id.clone());
        let last: Option<Request> =
            cratarr_core::run::spawn_blocking(move || ud.import_choice(&key)).await.ok().and_then(Result::ok).flatten().and_then(|c| serde_json::from_str(&c).ok());
        match users {
            Ok(users) => {
                let user = last.as_ref().map(|l| l.user.clone()).filter(|u| users.iter().any(|(i, _)| i == u)).or(mine.ok());
                let account = last.as_ref().map(|l| l.account.clone()).filter(|a| accounts.contains(a));
                let users = users.into_iter().map(|(id, name)| ImportUser { id, name }).collect();
                let choices = ImportChoices::Chosen { user, account, what: last.map(|l| l.what).unwrap_or_default() };
                out.push(ImportSource { id, users, password: false, choices });
            }
            Err(e) => out.push(ImportSource { id, users: Vec::new(), password: false, choices: ImportChoices::Unread { error: format!("{e:#}") } }),
        }
    }
    // The Subsonic servers imported from before (decision 0067): their address, login and choices; the password is
    // asked for again each run.
    let kept = cratarr_core::run::spawn_blocking(move || userdata.import_choices(SUBSONIC)).await.ok().and_then(Result::ok).unwrap_or_default();
    for (id, choice) in kept {
        let Ok(last) = serde_json::from_str::<Request>(&choice) else { continue };
        let account = Some(last.account.clone()).filter(|a| accounts.contains(a));
        let users = vec![ImportUser { id: last.user.clone(), name: last.user.clone() }];
        out.push(ImportSource { id, users, password: true, choices: ImportChoices::Chosen { user: Some(last.user), account, what: last.what } });
    }
    axum::Json(ImportSources { accounts, sources: out }).into_response()
}

/// `GET /api/subsonic/import`: the import running now, or the last one.
pub async fn status(State(on): State<Importing>) -> Response {
    axum::Json(ImportNow { job: on.importer.job() }).into_response()
}

/// `POST /api/subsonic/import`: starts an import (or a preview) in the background.
pub async fn start(State(Importing { userdata, accounts, importer, serve, .. }): State<Importing>, axum::Json(req): axum::Json<Request>) -> Response {
    let refuse = |status: StatusCode, why: &str| refused(status, why);
    let source = match importer.sources().into_iter().find(|(id, _)| *id == req.source) {
        Some((_, s)) => s,
        // A Subsonic server, for this run only, with the password given now (decision 0067).
        None if req.source.starts_with(SUBSONIC) => {
            let Some(password) = req.password.as_deref().filter(|p| !p.is_empty()) else {
                return refuse(StatusCode::BAD_REQUEST, "The server's password is needed.");
            };
            let mut values = cratarr_core::source::Values::new();
            values.insert("url".into(), json!(&req.source[SUBSONIC.len()..]));
            values.insert("username".into(), json!(req.user));
            values.insert("password".into(), json!(password));
            match (cratarr_sources::source::subsonic::KIND.connect)(&values, false) {
                Ok(s) => Arc::from(s),
                Err(e) => return refuse(StatusCode::BAD_REQUEST, &format!("{e:#}")),
            }
        }
        None => return refuse(StatusCode::BAD_REQUEST, "That server is not connected."),
    };
    if !accounts.users.names().contains(&req.account) {
        return refuse(StatusCode::BAD_REQUEST, "There is no such account.");
    }
    let w = req.what;
    if !(w.plays || w.favorites || w.ratings || w.added) || req.user.trim().is_empty() {
        return refuse(StatusCode::BAD_REQUEST, "Nothing to import.");
    }
    let job = match importer.begin(req.clone()) {
        Ok(j) => j,
        Err(why) => return refuse(StatusCode::CONFLICT, why),
    };
    // The choices are offered again next time.
    let choice = Request { preview: false, ..req.clone() };
    let kept = cratarr_core::run::spawn_blocking(move || -> Result<()> { userdata.file().write_blocking(|ud_tx| userdata.set_import_choice(ud_tx, &choice.source, &serde_json::to_string(&choice)?)) }).await;
    if let Ok(Err(e)) = kept {
        tracing::warn!(target: "imports", reason = %format!("{e:#}"), "import choices not kept");
    }
    cratarr_core::run::spawn(run(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone(), importer, source, req, Pace::default()));
    (StatusCode::ACCEPTED, axum::Json(ImportStarted { job })).into_response()
}

/// Whose import an undo takes back (decision 0067).
#[derive(Debug, Deserialize)]
pub struct Whose {
    pub source: String,
    pub user: String,
    pub account: String,
}

/// `DELETE /api/subsonic/import`: an import from a server undone as a whole (decision 0067): the plays it added, the
/// stars and ratings it set that are still as it set them; not while an import runs.
pub async fn undo(State(Importing { library, userdata, importer, .. }): State<Importing>, axum::Json(w): axum::Json<Whose>) -> Response {
    if importer.job().is_some_and(|j| j.finished.is_none()) {
        return refused(StatusCode::CONFLICT, "An import is running.");
    }
    let done = cratarr_core::run::spawn_blocking(move || {
        let key = ImportKey { account: &AccountId::from_raw(w.account.clone()) /* I2: api next */, source: &w.source, server_user: &w.user };
        userdata.undo_import(key, |song| library.play_targets(song).ok().flatten().map(|(_, album, artists)| (album, artists)))
    })
    .await;
    match done {
        Ok(Ok(u)) => {
            tracing::info!(target: "imports", items = u.items, plays = u.plays, "import undone");
            axum::Json(ImportUndoneAnswer { undone: u }).into_response()
        }
        Ok(Err(e)) => refused(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")),
        Err(e) => refused(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")),
    }
}

/// SCENARIOS-S3 T2 (family 4b): the import's sources, as their types, are the `json!` they were: a source read, one whose
/// accounts could not be read, a Subsonic server imported from before.
#[cfg(test)]
mod answers_tests {
    use super::{ImportChoices, ImportSource, ImportSources, ImportUser};
    use cratarr_listening::serve::import_job::What;
    use serde_json::{json, to_value};

    #[test]
    fn the_import_sources_are_their_json_as_types() {
        let what = What::default();
        let read = ImportSource { id: "jf".into(), users: vec![ImportUser { id: "u1".into(), name: "Ann".into() }], password: false, choices: ImportChoices::Chosen { user: Some("u1".into()), account: None, what } };
        let unread = ImportSource { id: "nav".into(), users: Vec::new(), password: false, choices: ImportChoices::Unread { error: "refused".into() } };
        let kept = ImportSource { id: "subsonic:https://music.example".into(), users: vec![ImportUser { id: "ann".into(), name: "ann".into() }], password: true, choices: ImportChoices::Chosen { user: Some("ann".into()), account: Some("ann".into()), what } };
        let all = ImportSources { accounts: vec!["ann".into()], sources: vec![read, unread, kept] };
        assert_eq!(
            to_value(&all).unwrap(),
            json!({ "accounts": ["ann"], "sources": [
                { "id": "jf", "users": [{ "id": "u1", "name": "Ann" }], "user": "u1", "account": null, "what": what },
                { "id": "nav", "users": [], "error": "refused" },
                { "id": "subsonic:https://music.example", "users": [{ "id": "ann", "name": "ann" }], "user": "ann", "account": "ann", "what": what, "password": true },
            ] })
        );
    }
}
