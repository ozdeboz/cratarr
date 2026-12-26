//! Sign-in everywhere (decision 0043): Cratarr itself lets a request through only with a session from its sign-in page
//! (decision 0039), an API key (`Authorization: Bearer cratarr_…`, made in Settings → Authentication or on the server),
//! or a signed link (for players that cannot send a header: Kodi's playlist and the group's sound). Open to anyone: the
//! sign-in page and what it shows, the health check, the proxy's check, and the Subsonic API, which checks its own
//! logins. While the requirement is off (Settings' switch, with the password), or while Cratarr has no account yet (a
//! new install's first account is made on its page), everything passes.
//!
//! Switching the requirement and making a key need the account's password again (as Change password does): someone
//! at a page left open, or on the home network before the requirement is on, cannot turn it off or keep a key of their
//! own. Those tries go through the sign-in page's throttle.

use cratarr_served::serve::error_body::refused;
use cratarr_core::run::Blocking;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::Next;
use tower::Layer as _;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get};

use cratarr_accounts::serve::accounts::Accounts;
use cratarr_accounts::serve::access::{HOME_ASSISTANT, administering, identify, key_of, split_signed};
use cratarr_accounts::serve::signin::{COOKIE, client, same_origin, session_of, text, token_of};
use cratarr_core::{
    serve::who::asked_by, serve::who::Asker,
};
use cratarr_domain::serve::who::{Acting, NOT_SIGNED_IN, Scope, Who};
use cratarr_core::serve::now;

/// A browser loading a page (not a script's request, nor a picture's): it can be sent to the sign-in page.
pub fn page_load(method: &str, headers: &HeaderMap) -> bool {
    if !matches!(method, "GET" | "HEAD") {
        return false;
    }
    match text(headers, "sec-fetch-mode") {
        Some(mode) => mode == "navigate",
        None => text(headers, "accept").is_some_and(|a| a.contains("text/html")),
    }
}

/// What a request refused for no one signed in answers, 401 (SCENARIOS-S3 T1: a named answer, from which its TypeScript is
/// generated): the refusal's words and where to sign in.
#[derive(Debug, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct SignInAsked {
    #[cfg_attr(test, ts(as = "String"))]
    pub error: &'static str,
    #[cfg_attr(test, ts(as = "String"))]
    pub signin: &'static str,
}

/// The answer to a request that may not pass: a page load goes to the sign-in page (and back to `uri` after),
/// anything else gets 401 with Cratarr's `Cookie` challenge (which no browser answers with a login box of its own).
pub fn refuse(method: &str, headers: &HeaderMap, uri: &str) -> Response {
    if page_load(method, headers) {
        let query = serde_urlencoded::to_string([("next", uri)]).unwrap_or_default();
        let mut r = StatusCode::SEE_OTHER.into_response();
        r.headers_mut().insert(header::LOCATION, HeaderValue::from_str(&format!("/signin?{query}")).unwrap_or(HeaderValue::from_static("/signin")));
        r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        return r;
    }
    let challenge = format!("Cookie realm=\"Cratarr\", form-action=\"/signin\", cookie-name=\"{COOKIE}\"");
    let mut r = (StatusCode::UNAUTHORIZED, axum::Json(SignInAsked { error: "Sign in to Cratarr.", signin: "/signin" })).into_response();
    r.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_str(&challenge).expect("ASCII"));
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// Why a request may not pass, for the diagnostics log (decision 0045): which way in it tried, never what it carried.
fn refused_why(headers: &HeaderMap, link: bool) -> &'static str {
    if key_of(headers).is_some() {
        "key not valid"
    } else if token_of(headers).is_some() {
        "session not valid"
    } else if link {
        "link not valid"
    } else {
        "not signed in"
    }
}

/// A refusal in the diagnostics log: who asked for what (the path only, a signed link's without its head: never what it
/// carried), why (`link`: it came as a signed link), and whether Cratarr refused it itself or answered a proxy's check
/// (`by`). A page load sent to the sign-in page is not trouble; anything else refused is. The line is the answer's
/// (SCENARIOS-LOG LOG.1): the request layer writes no second.
pub fn note_refused(r: &mut Response, headers: &HeaderMap, peer: Option<std::net::SocketAddr>, path: &str, link: bool, by: &str) {
    let client = client(headers, peer);
    let (status, reason) = (r.status().as_u16(), refused_why(headers, link));
    if r.status() == StatusCode::SEE_OTHER {
        tracing::info!(target: "signin", client, path, status, reason, by, "sent to sign in");
    } else {
        tracing::warn!(target: "signin", client, path, status, reason, by, "request refused");
    }
    r.extensions_mut().insert(cratarr_core::diagnostics::Logged);
}

/// The path a signed link came with, its head and all: kept by `unsign` for `require`, which lets it in by it.
#[derive(Clone)]
struct SignedPath(String);

/// A signed link's head off its path before the routes are matched (`signed_links`): the request goes on to its own route,
/// with the path it came with kept for `require`. One whose signature does not hold is refused there, as anything without
/// a way in ("link not valid").
async fn unsign(mut request: Request) -> Request {
    let Some((_, _, plain)) = split_signed(request.uri().path()) else { return request };
    let sent = request.uri().path().to_string();
    let with_query = match request.uri().query() {
        Some(q) => format!("{plain}?{q}"),
        None => plain.to_string(),
    };
    let mut parts = request.uri().clone().into_parts();
    parts.path_and_query = with_query.parse().ok();
    if let Ok(uri) = axum::http::Uri::from_parts(parts) {
        *request.uri_mut() = uri;
        request.extensions_mut().insert(SignedPath(sent));
    }
    request
}

/// `routes` taking signed links (decision 0043): their heads come off before the routes are matched, outside the router
/// (a router's own layers run once it has matched).
pub fn signed_links(routes: Router) -> Router {
    Router::new().fallback_service(axum::middleware::map_request(unsign).layer(routes))
}

/// The requirement, around every route (`main`): a request without a way in is refused; one let in runs as whoever it
/// is for (`who`), from the home network or not (the client after the proxies' screen, `api::request_ids`). Who asked is
/// named around the request and on its answer, for the log (SCENARIOS-LOG): an account, "key <name>", or "not signed in".
pub async fn require(State(accounts): State<Arc<Accounts>>, mut request: Request, next: Next) -> Response {
    let (method, uri) = (request.method().as_str().to_string(), request.uri().clone());
    let peer = request.extensions().get::<axum::extract::ConnectInfo<std::net::SocketAddr>>().map(|c| c.0);
    if !from_here(&method, uri.path(), request.headers()) {
        return from_elsewhere(request.headers(), peer, uri.path());
    }
    let client = client(request.headers(), peer);
    let home = cratarr_core::serve::proxy::at_home(&client);
    // Who it is for, decided on a thread of its own (0.10.2: the slow answers of 2026-10-30): its session's check holds
    // the sessions' lock and touches sessions.sqlite, which on one of the server's few async threads held up every
    // answer while the disk was slow.
    // The path as it came: a signed link's with its head (`unsign` took it off for the routes).
    let sent = request.extensions().get::<SignedPath>().map(|s| s.0.clone());
    let link = sent.is_some();
    let decided = {
        let (accounts, method, headers, path) = (Arc::clone(&accounts), method.clone(), request.headers().clone(), sent.unwrap_or_else(|| uri.path().to_string()));
        cratarr_core::run::spawn_blocking(move || identify(&accounts, &method, &headers, &path, home)).await
    };
    let Ok((decided, asker)) = decided else { return StatusCode::INTERNAL_SERVER_ERROR.into_response() };
    let asker = asker.unwrap_or_else(|| Asker { who: NOT_SIGNED_IN.into(), device: client });
    let mut r = match decided {
        // A key that only reads changes nothing. The MCP server (0.13) is asked by POST, and only reads.
        Some(Some(who)) if who.scope == Scope::Read && !matches!(method.as_str(), "GET" | "HEAD") && !mcp(uri.path()) => {
            refused(StatusCode::FORBIDDEN, "This key only reads.")
        }
        Some(Some(who)) => {
            // Handed to what it reaches by the request (A2: the administrators' layers, a handler's `Ctx`), never the task.
            request.extensions_mut().insert(who);
            asked_by(asker.clone(), next.run(request)).await
        }
        Some(None) => asked_by(asker.clone(), next.run(request)).await,
        None => {
            let shown = uri.path_and_query().map_or("/", |p| p.as_str()).to_string();
            let mut r = refuse(&method, request.headers(), &shown);
            note_refused(&mut r, request.headers(), peer, uri.path(), link, "cratarr");
            r
        }
    };
    r.extensions_mut().insert(asker);
    r
}

/// Whether a request may change something by where it came from (0.19.3): a read always; a change (any other method) unless
/// a browser says another site's page sent it (its `Origin` not the address asked, `signin::same_origin`). The session's cookie
/// is `SameSite=Lax`, which a page on the same site (another port of the home address, a sibling name) still gets sent with
/// its form's POST, and with signing in off no cookie is needed. An app, Home Assistant, a script: no Origin, as before. What
/// carries its own sign-in, which no page of another site is sent by itself, as before too: a key, and the OpenSubsonic API
/// (a player's page elsewhere may post to it). Signing in and out answer it themselves, in their own words (`signin`).
fn from_here(method: &str, path: &str, headers: &HeaderMap) -> bool {
    matches!(method, "GET" | "HEAD" | "OPTIONS")
        || matches!(path, "/signin" | "/signout")
        || path.starts_with("/rest/")
        || key_of(headers).is_some()
        || same_origin(headers)
}

/// A change refused for coming from another site's page (`from_here`), said in the diagnostics log as the refusals are.
fn from_elsewhere(headers: &HeaderMap, peer: Option<std::net::SocketAddr>, path: &str) -> Response {
    let client = client(headers, peer);
    tracing::warn!(target: "signin", client, path, status = 403u16, reason = "another site's page", by = "cratarr", "request refused");
    let mut r = refused(StatusCode::FORBIDDEN, "A change from another site's page is not taken.");
    r.extensions_mut().insert(cratarr_core::diagnostics::Logged);
    r
}

/// The MCP server's path (`crate::mcp`): every tool there reads, so a reading key may POST to it.
fn mcp(path: &str) -> bool {
    path == "/mcp" || path.starts_with("/mcp/")
}

/// Who acts in a request the access check let through: its account (`require` puts it in), else Cratarr's own (an open route).
fn acting_of(request: &Request) -> Acting {
    request.extensions().get::<Who>().map_or(Acting::Cratarr, Acting::of)
}

/// The administrators' routes, on the server the layer carries (`from_fn_with_state`; none: no one's, `administering`).
pub async fn admin(State(accounts): State<Option<Arc<Accounts>>>, request: Request, next: Next) -> Response {
    if administering(accounts.as_deref(), &acting_of(&request)) {
        return next.run(request).await;
    }
    refused(StatusCode::FORBIDDEN, "This is for administrators.")
}

/// The administrators' routes that Home Assistant calls as well (decision 0030: its voice commands review Incoming and
/// tag albums). Its key acts for the owner, and `admin` holds every key back, so these let an administrator's key through
/// if it may control; a key that reads, and anyone who is no administrator, stay out. No one: as `administering`.
pub async fn admin_or_key(State(accounts): State<Option<Arc<Accounts>>>, request: Request, next: Next) -> Response {
    let let_in = match acting_of(&request) {
        Acting::Account { admin, scope, .. } => admin && scope != Scope::Read,
        Acting::Cratarr => administering(accounts.as_deref(), &Acting::Cratarr),
    };
    if let_in {
        return next.run(request).await;
    }
    refused(StatusCode::FORBIDDEN, "This is for administrators.")
}

// --- Settings, Authentication: the requirement and the API keys ---

pub fn router(accounts: Arc<Accounts>) -> Router {
    Router::new()
        .route("/api/auth/required", get(required).put(set_required))
        .route("/api/auth/keys", get(keys).post(new_key))
        .route("/api/auth/keys/{id}", delete(revoke_key))
        .route("/api/connections/home-assistant", get(home_assistant).put(home_assistant_on))
        .layer(axum::middleware::from_fn_with_state(Some(accounts.clone()), admin))
        .with_state(accounts)
}

/// The account's password again (the account signed in here, else the owner): the sign-in's own check and throttle.
pub async fn reauthenticate(accounts: &Accounts, headers: &HeaderMap, password: &str) -> Result<String, Response> {
    let Some(name) = session_of(accounts, headers).map(|s| s.user).or_else(|| accounts.users.owner()) else {
        return Err(refused(StatusCode::CONFLICT, "Cratarr has no account yet."));
    };
    let keys = [format!("client {}", client(headers, None)), format!("account {name}")];
    if let Some(wait) = accounts.throttle.wait(&keys, now()) {
        let mut r = refused(StatusCode::TOO_MANY_REQUESTS, format!("Too many tries. Try again in {} min.", (wait + 59) / 60));
        r.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(wait));
        return Err(r);
    }
    if accounts.password_of(&name, password).await {
        accounts.throttle.succeeded(&keys);
        Ok(name)
    } else {
        accounts.throttle.failed(&keys, now());
        tracing::warn!(target: "signin", user = %name, status = 403u16, "wrong password in Settings");
        // Its `signin:` line is the answer's (SCENARIOS-LOG LOG.1).
        let mut r = refused(StatusCode::FORBIDDEN, "Wrong password.");
        r.extensions_mut().insert(cratarr_core::diagnostics::Logged);
        Err(r)
    }
}

/// Whether every request needs a sign-in (decision 0043), as read and as just switched.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct SignInRequired {
    pub required: bool,
}

/// Every API key (an administrator's list), never a key itself.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct KeysAnswer {
    pub keys: Vec<cratarr_accounts::sessions::ApiKey>,
}

/// Connections' Home Assistant: its keys, the weather it last told (none yet), and whether it is switched on.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct HomeAssistantAnswer {
    pub keys: Vec<cratarr_accounts::sessions::ApiKey>,
    pub weather: Option<cratarr_store::app::moment::Weather>,
    pub on: bool,
}

/// A key just made: `key` is in this answer only, never again.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct NewKeyAnswer {
    pub key: String,
    pub id: String,
    pub name: String,
}

async fn required(State(accounts): State<Arc<Accounts>>) -> Response {
    axum::Json(SignInRequired { required: accounts.sessions.required().unwrap_or(false) }).into_response()
}

#[derive(serde::Deserialize)]
struct SetRequired {
    on: bool,
    password: String,
}

async fn set_required(State(accounts): State<Arc<Accounts>>, headers: HeaderMap, axum::Json(s): axum::Json<SetRequired>) -> Response {
    if let Err(r) = reauthenticate(&accounts, &headers, &s.password).await {
        return r;
    }
    match accounts.sessions.blocking({ let on = s.on; move |ses| ses.set_required(on) }).await {
        Ok(()) => {
            tracing::info!(target: "signin", required = s.on, "sign-in requirement changed");
            axum::Json(SignInRequired { required: s.on }).into_response()
        }
        Err(e) => refused(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")),
    }
}

async fn keys(State(accounts): State<Arc<Accounts>>) -> Response {
    match accounts.sessions.blocking(move |ses| ses.keys()).await {
        Ok(keys) => axum::Json(KeysAnswer { keys }).into_response(),
        Err(e) => refused(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")),
    }
}

/// Connections' Home Assistant (the owner, 2026-10-24: its key there, not in Authentication; no other client needs
/// one): its keys, a key made before keys had a purpose among them (their last use is when it last called), and the
/// weather it last told.
async fn home_assistant(State(accounts): State<Arc<Accounts>>) -> Response {
    match accounts.sessions.blocking(move |ses| ses.keys()).await {
        Ok(keys) => {
            let keys: Vec<_> = keys.into_iter().filter(|k| k.purpose.as_deref().is_none_or(|p| p == HOME_ASSISTANT)).collect();
            let on = !accounts.sessions.blocking(move |ses| Ok(ses.purpose_off(HOME_ASSISTANT))).await.unwrap_or(false);
            axum::Json(HomeAssistantAnswer { keys, weather: cratarr_served::app::moment::last_told(), on }).into_response()
        }
        Err(e) => refused(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")),
    }
}

#[derive(serde::Deserialize)]
struct SwitchedOn {
    on: bool,
}

/// Home Assistant switched on or off: off, its keys are kept but refused.
async fn home_assistant_on(State(accounts): State<Arc<Accounts>>, axum::Json(b): axum::Json<SwitchedOn>) -> Response {
    match accounts.sessions.blocking({ let on = b.on; move |ses| ses.set_purpose_on(HOME_ASSISTANT, on) }).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => refused(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")),
    }
}

/// The purpose of the MCP server's keys (0.13, decision 0090: Connections → MCP): they only read.
const MCP: &str = "mcp";

#[derive(serde::Deserialize)]
struct NewKey {
    name: String,
    password: String,
    /// The account it acts for (decision 0051); none: the one making it.
    #[serde(default)]
    owner: Option<String>,
    /// `read` or `control` (the default).
    #[serde(default)]
    scope: Option<String>,
    /// What uses it: `home_assistant`, `mcp` (always a reading key); none for any other.
    #[serde(default)]
    purpose: Option<String>,
}

/// A new API key: shown in this answer once, never again.
async fn new_key(State(accounts): State<Arc<Accounts>>, who: Option<axum::Extension<Who>>, headers: HeaderMap, axum::Json(k): axum::Json<NewKey>) -> Response {
    let name = k.name.trim();
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
        return refused(StatusCode::BAD_REQUEST, "Name the key.");
    }
    if let Err(r) = reauthenticate(&accounts, &headers, &k.password).await {
        return r;
    }
    let owner = k.owner.filter(|o| !o.trim().is_empty()).or_else(|| who.map(|axum::Extension(w)| w.user));
    if let Some(o) = &owner {
        if accounts.users.get(o).is_none_or(|u| !u.active) {
            return refused(StatusCode::BAD_REQUEST, "No such user.");
        }
    }
    let purpose = k.purpose.as_deref().filter(|p| [HOME_ASSISTANT, MCP].contains(p));
    // The MCP server's keys only read, whatever is asked (decision 0090).
    let scope = if purpose == Some(MCP) { "read" } else { k.scope.as_deref().unwrap_or("control") };
    match accounts.sessions.blocking({ let name = name.to_owned(); let owner = owner.clone(); let scope = scope.to_owned(); let purpose = purpose.map(str::to_owned); let now = now(); move |ses| ses.new_key(&name, owner.as_deref(), &scope, purpose.as_deref(), now) }).await {
        Ok((key, made)) => {
            tracing::info!(target: "signin", name = %made.name, "API key made");
            let mut r = axum::Json(NewKeyAnswer { key, id: made.id, name: made.name }).into_response();
            r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            r
        }
        Err(e) => refused(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")),
    }
}

async fn revoke_key(State(accounts): State<Arc<Accounts>>, Path(id): Path<String>) -> Response {
    match accounts.sessions.blocking({ let id = id.to_owned(); move |ses| ses.revoke_key(&id) }).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => refused(StatusCode::NOT_FOUND, "No such key."),
        Err(e) => refused(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")),
    }
}

/// SCENARIOS-S3 T2 (family 4a): the sign-in and key answers, each as its type, are the `json!` they were, value for value.
#[cfg(test)]
mod answers_tests {
    use super::{HomeAssistantAnswer, KeysAnswer, NewKeyAnswer, SignInRequired};
    use cratarr_accounts::sessions::ApiKey;
    use cratarr_store::app::moment::Weather;
    use serde_json::{json, to_value};

    #[test]
    fn the_sign_in_and_key_answers_are_their_json_as_types() {
        assert_eq!(to_value(SignInRequired { required: true }).unwrap(), json!({ "required": true }));
        let key = ApiKey { id: "k1".into(), name: "Home Assistant".into(), created: 1, last_used: None, owner: Some("ann".into()), scope: "read".into(), purpose: Some("home_assistant".into()) };
        let keys = vec![key.clone()];
        assert_eq!(to_value(KeysAnswer { keys: keys.clone() }).unwrap(), json!({ "keys": keys }), "the keys");
        let weather = Weather { condition: Some("sunny".into()), temperature: Some(21.5), at: 1_760_000_000, ..Weather::default() };
        for weather in [Some(weather), None] {
            assert_eq!(
                to_value(HomeAssistantAnswer { keys: keys.clone(), weather: weather.clone(), on: true }).unwrap(),
                json!({ "keys": keys, "weather": weather, "on": true }),
                "Home Assistant's"
            );
        }
        assert_eq!(
            to_value(NewKeyAnswer { key: "cratarr_x".into(), id: "k2".into(), name: "MCP".into() }).unwrap(),
            json!({ "key": "cratarr_x", "id": "k2", "name": "MCP" }),
            "a key made"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_accounts::serve::access::sign_with;

    /// Accounts of a server's own, "me" among them where a sign-in is required, else none.
    fn accounts(required: bool) -> Arc<Accounts> {
        let a = Accounts::open(None, &|_| None, Arc::new(|_| {})).unwrap();
        if required {
            a.users.set("me", "pw").unwrap();
        }
        a.sessions.set_required(required).unwrap();
        Arc::new(a)
    }

    /// G3 (two servers in one process): who administers is decided by the server the request came to. A has no account, so signing
    /// in is off (anyone administers, decision 0051); B requires it. On A, a request no one signed in to opens its administrators'
    /// route; on B, a link B signed for that route does not (a link is no one's). Red first: the check read whichever server the
    /// process named.
    #[tokio::test]
    async fn an_administrators_check_is_its_own_servers() {
        use axum::body::Body;
        use tower::ServiceExt;
        let (a, b) = (accounts(false), accounts(true));
        let ask = |s: &Arc<Accounts>, uri: String| {
            let app = router(s.clone()).layer(axum::middleware::from_fn_with_state(s.clone(), require));
            async move { app.oneshot(axum::http::Request::builder().uri(uri).body(Body::empty()).unwrap()).await.unwrap().status() }
        };
        assert_eq!(ask(&a, "/api/auth/required".into()).await, StatusCode::OK, "A: no one, signing in off");
        let link = sign_with(&b.sessions.link_secret().unwrap(), "http://h/api/auth/required", now() + 60);
        assert_eq!(ask(&b, link["http://h".len()..].to_string()).await, StatusCode::FORBIDDEN, "B: a signed link is no one's");
    }
}
