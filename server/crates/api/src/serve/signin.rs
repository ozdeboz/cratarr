//! Cratarr's own sign-in (decision 0039): the page a reverse proxy sends a browser to away from home (`auth_check`), and
//! the sessions it gives out (`sessions`). As the OWASP Authentication and Session Management cheat sheets advise: a
//! plain form that password managers fill in and that needs no script; the same answer for an unknown account as for a
//! wrong password; sign-ins throttled per client and per account (429 with Retry-After, which the proxy's log shows to a
//! ban list such as CrowdSec); the Origin checked; a new session at every sign-in; and a cookie the page's scripts
//! cannot read (`HttpOnly`), sent to this site alone (`SameSite=Lax`; over HTTPS the `__Host-` prefix: secure, no
//! Domain, path /) and dropped by the browser when the session's lifetime ends (`Max-Age`). The account is checked in
//! one place (`Accounts::sign_in`), so a directory (LDAP) can be asked first later.

use cratarr_served::serve::error_body::refused;
use cratarr_domain::ids::AccountId;
use cratarr_core::run::Blocking;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::extract::{ConnectInfo, Path, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use serde_json::json;

use cratarr_accounts::serve::accounts::Accounts;
use cratarr_accounts::serve::access::administering;
use cratarr_accounts::serve::signin::{COOKIE, COOKIE_HTTP, client, path_of, same_origin, session_of, text, token_of};
use cratarr_accounts::sessions::LIFETIME;
use cratarr_core::random::random_hex;
use cratarr_core::serve::now;

pub fn router(accounts: Arc<Accounts>) -> Router {
    Router::new()
        .route("/signin", get(page).post(sign_in))
        .route("/signout", post(sign_out))
        .route("/api/auth/session", get(this_session))
        .route("/api/auth/sessions", get(sessions))
        .route("/api/auth/sessions/{id}", delete(sign_out_device))
        .with_state(accounts)
}

/// Whether the browser reached Cratarr over HTTPS (the proxy says so).
fn over_https(headers: &HeaderMap) -> bool {
    text(headers, "x-forwarded-proto").is_some_and(|p| p.split(',').next().unwrap_or("").trim().eq_ignore_ascii_case("https"))
}

/// Where to go after signing in: a path on this site, as the request named it (never another site, nor the sign-in
/// page itself); else Cratarr's start.
pub fn safe_next(next: Option<&str>) -> String {
    let n = next.unwrap_or("").trim();
    let ok = n.starts_with('/')
        && !n.starts_with("//")
        && n.bytes().all(|b| (0x21..0x7f).contains(&b) && b != b'\\')
        && !matches!(path_of(n), "/signin" | "/signout");
    if ok { n.to_string() } else { "/".into() }
}

/// The player's name the Cratarr app adds to its page's User-Agent (`CratarrApp/<version> (name=<encoded>)`).
fn app_player(ua: &str) -> Option<String> {
    let encoded = ua.split("CratarrApp/").nth(1)?.split("name=").nth(1)?.split([')', ' ', ';']).next()?;
    let pairs: Vec<(String, String)> = serde_urlencoded::from_str(&format!("n={encoded}")).ok()?;
    let name: String = pairs.into_iter().next()?.1.chars().filter(|c| !c.is_control()).take(40).collect();
    Some(name.trim().to_string()).filter(|n| !n.is_empty())
}

/// What signed in, from its browser's User-Agent ("Firefox on Windows"), and what its page could tell (`browser`:
/// Brave, which says it is Chrome); the Cratarr app by its player's name ("Cratarr app · Salon tablet").
fn device_of(headers: &HeaderMap, browser: Option<&str>) -> String {
    let ua = text(headers, "user-agent").unwrap_or("");
    if ua.contains("CratarrApp/") {
        return app_player(ua).map_or_else(|| "Cratarr app".to_string(), |n| format!("Cratarr app · {n}"));
    }
    let app = text(headers, "x-requested-with").is_some_and(|w| w.starts_with("app.cratarr")) || ua.contains("; wv)");
    let what = if app {
        "Cratarr app"
    } else if browser == Some("Brave") {
        "Brave"
    } else if ua.contains("Edg/") {
        "Edge"
    } else if ua.contains("Firefox/") {
        "Firefox"
    } else if ua.contains("SamsungBrowser/") {
        "Samsung Internet"
    } else if ua.contains("OPR/") {
        "Opera"
    } else if ua.contains("Chrome/") {
        "Chrome"
    } else if ua.contains("Safari/") {
        "Safari"
    } else {
        "A browser"
    };
    let on = if ua.contains("Android") {
        "Android"
    } else if ua.contains("iPhone") || ua.contains("iPad") {
        "iOS"
    } else if ua.contains("Windows") {
        "Windows"
    } else if ua.contains("Mac OS X") {
        "macOS"
    } else if ua.contains("CrOS") {
        "ChromeOS"
    } else if ua.contains("Linux") {
        "Linux"
    } else {
        return what.to_string();
    };
    format!("{what} on {on}")
}

fn set_cookie(token: &str, https: bool) -> HeaderValue {
    let v = if https {
        format!("{COOKIE}={token}; Path=/; Max-Age={LIFETIME}; Secure; HttpOnly; SameSite=Lax")
    } else {
        format!("{COOKIE_HTTP}={token}; Path=/; Max-Age={LIFETIME}; HttpOnly; SameSite=Lax")
    };
    HeaderValue::from_str(&v).expect("a cookie of hex and ASCII")
}

fn clear_cookie(https: bool) -> HeaderValue {
    HeaderValue::from_static(if https {
        "__Host-cratarr-session=; Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Lax"
    } else {
        "cratarr-session=; Path=/; Max-Age=0; HttpOnly; SameSite=Lax"
    })
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// The sign-in page: Cratarr's colours (light or dark as the device is), its icon, the form, and one line when the last
/// try failed. A small script adds the page's own place (`#/…`, which the browser keeps from the address it came from
/// but never sends) to where it goes back to.
fn page_html(next: &str, user: &str, error: Option<&str>, nonce: &str) -> String {
    let error = error.map(|e| format!(r#"<p class="error" role="alert">{}</p>"#, escape(e))).unwrap_or_default();
    let (user_focus, password_focus) = if user.is_empty() { (" autofocus", "") } else { ("", " autofocus") };
    format!(
        r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="dark light">
<meta name="robots" content="noindex">
<title>Sign in · Cratarr</title>
<link rel="icon" href="/icons/favicon-32.png">
<style nonce="{nonce}">
  :root {{ color-scheme: dark; --bg: #0f1115; --surface: #181b22; --border: #2a2f3a; --text: #e8eaf0; --muted: #9097a5;
    --accent: #12a36a; --accent-text: #06281a; --danger: #c03e34;
    --danger-ink: color-mix(in srgb, var(--danger) 75%, var(--text)); }}
  @media (prefers-color-scheme: light) {{
    :root {{ color-scheme: light; --bg: #f5f6f8; --surface: #ffffff; --border: #d9dde5; --text: #1a1d24; --muted: #5d6573;
      --danger-ink: color-mix(in srgb, var(--danger) 75%, var(--text)); }}
  }}
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; min-height: 100vh; display: grid; place-items: center; background: var(--bg); color: var(--text);
    font: 16px/1.4 system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif; }}
  main {{ width: min(360px, 100vw - 32px); padding: 24px 0; }}
  header {{ display: flex; align-items: center; gap: 12px; margin-bottom: 24px; }}
  header img {{ width: 44px; height: 44px; border-radius: 10px; }}
  h1 {{ margin: 0; font-size: 1.6rem; font-weight: 700; }}
  form {{ display: grid; gap: 16px; background: var(--surface); border: 1px solid var(--border); border-radius: 16px;
    padding: 20px; }}
  label {{ display: grid; gap: 6px; font-weight: 600; }}
  input {{ font: inherit; color: inherit; background: var(--bg); border: 1px solid var(--border); border-radius: 10px;
    padding: 12px 14px; width: 100%; }}
  input:focus-visible {{ outline: 2px solid var(--accent); outline-offset: 1px; }}
  button {{ font: inherit; font-weight: 700; color: var(--accent-text); background: var(--accent); border: 0;
    border-radius: 999px; padding: 12px; cursor: pointer; margin-top: 4px; }}
  button:focus-visible {{ outline: 2px solid var(--text); outline-offset: 2px; }}
  .error {{ margin: 0; color: var(--danger-ink); }}
</style>
</head>
<body>
<main>
<header><img src="/icons/icon-192.png" alt=""><h1>Cratarr</h1></header>
<form method="post" action="/signin">
{error}<input type="hidden" name="next" value="{next}"><input type="hidden" name="browser" value="">
<label>User name<input name="username" value="{user}" autocomplete="username" autocapitalize="none" spellcheck="false" required{user_focus}></label>
<label>Password<input name="password" type="password" autocomplete="current-password" required{password_focus}></label>
<button>Sign in</button>
</form>
</main>
<script nonce="{nonce}">
  const next = document.querySelector('input[name=next]');
  if (location.hash && !next.value.includes('#')) next.value += location.hash;
  if (navigator.brave) document.querySelector('input[name=browser]').value = 'Brave';
  // This page goes only to a device with no live session: nobody's, whatever name the app's page kept, and with no sign-out
  // left to tell (web/src/lib/core/account.ts). The page reads that name before it can ask anything, so it is said here.
  try {{
    localStorage.setItem('cratarr-who', 'null');
    localStorage.removeItem('cratarr-sign-out-owed');
  }} catch {{}}
</script>
</body>
</html>
"##,
        next = escape(next),
        user = escape(user),
    )
}

/// The page, answered with the headers a sign-in page wants: nothing kept, not framed, scripts and styles of its own only.
fn page_response(status: StatusCode, next: &str, user: &str, error: Option<&str>, retry_after: Option<i64>) -> Response {
    let nonce = random_hex(16);
    let csp = format!(
        "default-src 'none'; img-src 'self'; style-src 'nonce-{nonce}'; script-src 'nonce-{nonce}'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'"
    );
    let mut r = (status, page_html(next, user, error, &nonce)).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_str(&csp).expect("ASCII"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("same-origin"));
    if let Some(s) = retry_after {
        h.insert(header::RETRY_AFTER, HeaderValue::from(s));
    }
    r
}

fn go(to: &str) -> Response {
    let mut r = StatusCode::SEE_OTHER.into_response();
    r.headers_mut().insert(header::LOCATION, HeaderValue::from_str(to).unwrap_or(HeaderValue::from_static("/")));
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

#[derive(serde::Deserialize)]
struct NextQuery {
    next: Option<String>,
}

const NO_ACCOUNT: &str = "Cratarr has no account yet.";

async fn page(State(accounts): State<Arc<Accounts>>, headers: HeaderMap, axum::extract::Query(q): axum::extract::Query<NextQuery>) -> Response {
    let next = safe_next(q.next.as_deref());
    // Signed in already: on to where the page was going.
    if session_of(&accounts, &headers).is_some() {
        return go(&next);
    }
    let none = accounts.users.names().is_empty();
    page_response(StatusCode::OK, &next, "", none.then_some(NO_ACCOUNT), None)
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct SignIn {
    username: String,
    password: String,
    next: String,
    /// What the page could tell of its browser (`Brave`, which says it is Chrome).
    browser: String,
}

async fn sign_in(State(accounts): State<Arc<Accounts>>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let headers = parts.headers;
    if !same_origin(&headers) {
        return (StatusCode::FORBIDDEN, "A sign-in from another site is refused.").into_response();
    }
    let Ok(body) = axum::body::to_bytes(body, 16 * 1024).await else { return StatusCode::PAYLOAD_TOO_LARGE.into_response() };
    let form: SignIn = serde_urlencoded::from_bytes(&body).unwrap_or_default();
    let next = safe_next(Some(&form.next));
    let name = form.username.trim();
    let now = now();
    let client = client(&headers, parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0));
    // The account in any case: the directory matches names regardless of it.
    let keys = [format!("client {client}"), format!("account {}", name.to_lowercase())];
    if let Some(wait) = accounts.throttle.wait(&keys, now) {
        tracing::warn!(target: "signin", client = %client, user = name, wait, status = 429u16, "sign-in throttled");
        let error = format!("Too many tries. Try again in {} min.", (wait + 59) / 60);
        return page_response(StatusCode::TOO_MANY_REQUESTS, &next, name, Some(&error), Some(wait));
    }
    let Some(user) = accounts.sign_in(name, &form.password).await else {
        accounts.throttle.failed(&keys, now);
        tracing::warn!(target: "signin", client = %client, user = name, status = 401u16, "sign-in refused");
        let error = if accounts.users.names().is_empty() { NO_ACCOUNT } else { "Wrong user name or password." };
        return page_response(StatusCode::UNAUTHORIZED, &next, name, Some(error), None);
    };
    accounts.throttle.succeeded(&keys);
    // A new session at every sign-in: one the browser held already ends.
    if let Some(old) = token_of(&headers) {
        let _ = accounts.sessions.blocking({ let old = old.to_owned(); move |ses| ses.end(&old) }).await;
    }
    let device = device_of(&headers, Some(form.browser.as_str()).filter(|b| *b == "Brave"));
    match accounts.sessions.blocking({ let user = user.to_owned(); let device = device.to_owned(); let now = now.to_owned(); move |ses| ses.create(&user, &device, now) }).await {
        Ok((token, _)) => {
            tracing::info!(target: "signin", client = %client, user = %user, device = %device, "signed in");
            let mut r = go(&next);
            r.headers_mut().append(header::SET_COOKIE, set_cookie(&token, over_https(&headers)));
            r
        }
        Err(e) => {
            tracing::warn!("sign-in: the session could not be kept: {e:#}");
            page_response(StatusCode::INTERNAL_SERVER_ERROR, &next, name, Some("The sign-in could not be kept."), None)
        }
    }
}

async fn sign_out(State(accounts): State<Arc<Accounts>>, headers: HeaderMap) -> Response {
    if !same_origin(&headers) {
        return (StatusCode::FORBIDDEN, "A sign-out from another site is refused.").into_response();
    }
    if let Some(token) = token_of(&headers)
        && let Err(e) = accounts.sessions.blocking({ let token = token.to_owned(); move |ses| ses.end(&token) }).await
    {
        tracing::warn!("sign-out: the session could not be ended: {e:#}");
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let mut r = go("/signin");
    r.headers_mut().append(header::SET_COOKIE, clear_cookie(over_https(&headers)));
    r
}

/// `GET /api/auth/session`: the account this request is signed in as, and its session (both null at home, where
/// nothing asks).
async fn this_session(State(accounts): State<Arc<Accounts>>, headers: HeaderMap) -> Response {
    let s = session_of(&accounts, &headers);
    axum::Json(json!({ "user": s.as_ref().map(|s| &s.user), "id": s.as_ref().map(|s| &s.id) })).into_response()
}

/// `GET /api/auth/sessions`: the signed-in devices (Settings → Authentication), this one marked.
async fn sessions(State(accounts): State<Arc<Accounts>>, who: Option<axum::Extension<cratarr_domain::serve::who::Who>>, headers: HeaderMap) -> Response {
    let current = session_of(&accounts, &headers).map(|s| s.id);
    // An administrator sees every account's sign-ins; a user, their own (decision 0051). An administrator signed in,
    // not one of their keys or a Subsonic login (access.rs: a key acts for them but changes nothing of the server's; the
    // audit, 2026-10-29: a Read or Control key of an administrator listed every account's sign-ins).
    let acting = who.map_or(cratarr_domain::serve::who::Acting::Cratarr, |axum::Extension(w)| cratarr_domain::serve::who::Acting::of(&w));
    let me = acting.account().cloned();
    let mine = |user: &str| administering(Some(&*accounts), &acting) || me.as_ref().map(AccountId::as_str) == Some(user);
    match accounts.sessions.blocking({ let now = now(); move |ses| ses.list(now) }).await {
        Ok(list) => {
            let list: Vec<_> = list
                .into_iter()
                .filter(|s| mine(&s.user))
                .map(|s| {
                    json!({ "id": s.id, "user": s.user, "device": s.device, "created": s.created, "last_used": s.last_used,
                        "current": current.as_deref() == Some(s.id.as_str()) })
                })
                .collect();
            axum::Json(json!({ "sessions": list })).into_response()
        }
        Err(e) => refused(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")),
    }
}

/// `DELETE /api/auth/sessions/{id}`: signs that device out.
async fn sign_out_device(State(accounts): State<Arc<Accounts>>, who: Option<axum::Extension<cratarr_domain::serve::who::Who>>, Path(id): Path<String>) -> Response {
    // An administrator signed in ends anyone's sign-in; a user, or an administrator's key, their own (decision 0051).
    let acting = who.map_or(cratarr_domain::serve::who::Acting::Cratarr, |axum::Extension(w)| cratarr_domain::serve::who::Acting::of(&w));
    if !administering(Some(&*accounts), &acting) {
        let theirs = accounts.sessions.blocking({ let now = now(); move |ses| ses.list(now) }).await.ok().and_then(|l| l.into_iter().find(|s| s.id == id)).map(|s| s.user);
        if theirs.is_some() && theirs.as_deref() /* I2: served next */ != acting.account().map(AccountId::as_str) {
            return refused(StatusCode::NOT_FOUND, "No such session.");
        }
    }
    match accounts.sessions.blocking({ let id = id.to_owned(); move |ses| ses.revoke(&id) }).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => refused(StatusCode::NOT_FOUND, "No such session."),
        Err(e) => refused(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")),
    }
}

/// The tests' helpers, shared with those moved up out of this file (`served_tests_api`).
#[cfg(test)]
pub mod testing {
    pub const FIREFOX: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:131.0) Gecko/20100101 Firefox/131.0";
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::testing::FIREFOX;

    #[test]
    fn after_signing_in_only_a_path_on_this_site() {
        assert_eq!(safe_next(Some("/#/crates")), "/#/crates");
        assert_eq!(safe_next(Some("/library?x=1")), "/library?x=1");
        for bad in ["//evil.example", "https://evil.example", "/\\evil.example", "evil", "/signin?next=/", "/signout", "/a b", "/\u{e9}", ""] {
            assert_eq!(safe_next(Some(bad)), "/", "{bad:?}");
        }
        assert_eq!(safe_next(None), "/");
    }

    #[test]
    fn devices_are_named_from_their_browsers() {
        let h = |ua: &'static str, with: Option<&'static str>| {
            let mut m = HeaderMap::new();
            m.insert("user-agent", HeaderValue::from_static(ua));
            if let Some(w) = with {
                m.insert("x-requested-with", HeaderValue::from_static(w));
            }
            device_of(&m, None)
        };
        assert_eq!(h(FIREFOX, None), "Firefox on Windows");
        let edge = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36 Edg/130.0.0.0";
        assert_eq!(h(edge, None), "Edge on Windows");
        let wv = "Mozilla/5.0 (Linux; Android 14; K; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/130.0.0.0 Mobile Safari/537.36";
        assert_eq!(h(wv, None), "Cratarr app on Android");
        let chrome = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Mobile Safari/537.36";
        assert_eq!(h(chrome, Some("app.cratarr.debug")), "Cratarr app on Android");
        assert_eq!(h(chrome, None), "Chrome on Android");
        let iphone = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1";
        assert_eq!(h(iphone, None), "Safari on iOS");
        let app = "Mozilla/5.0 (Linux; Android 14; K; wv) AppleWebKit/537.36 Chrome/130.0.0.0 Mobile Safari/537.36 CratarrApp/0.1.0 (name=Salon%20tablet)";
        assert_eq!(h(app, None), "Cratarr app · Salon tablet");
        assert_eq!(h("x CratarrApp/0.1.0 (name=)", None), "Cratarr app");
        let mut m = HeaderMap::new();
        m.insert("user-agent", HeaderValue::from_static("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 Chrome/130.0.0.0 Mobile Safari/537.36"));
        assert_eq!(device_of(&m, Some("Brave")), "Brave on Android", "Brave says it is Chrome; its page tells");
    }
}
