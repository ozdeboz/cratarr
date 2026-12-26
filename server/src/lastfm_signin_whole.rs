//! Last.fm's sign-in for scrobbling through the router `main` serves: begun at Last.fm's own page, then back with its token, traded
//! for a session. Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).
//!
//! Last.fm's answers are written from its published reference, the values made up:
//! - last.fm/api/webauth: the browser sent to last.fm/api/auth/ with `api_key` and `cb`; back at `cb` with `?token=`.
//! - last.fm/api/show/auth.getSession: its sample answer, `<session>` with `<name>`, `<key>` and `<subscriber>`.
//! - last.fm/api/rest, "JSON Responses": that XML as JSON, each text child a string member.

use crate::whole_router::with_stand_ins::*;

/// Where the sign-in comes back to, as the page gives it.
const CALLBACK: &str = "https://cratarr.example/api/scrobble/lastfm/callback";

/// auth.getSession's answer as JSON: its sample's session.
fn session() -> Value {
    json!({ "session": { "name": "tide-listener", "key": "d580d57f32848f5dcf574d1ce18d78b2", "subscriber": "0" } })
}

/// A server with alice on it; Last.fm's auth.getSession answered with its session, every other question 404.
async fn with_lastfm(name: &str) -> (Whole, StandIns) {
    let stand_ins = StandIns::set(Arc::new(|a: &Asked| {
        let trade = a.source == "lastfm" && a.query.split('&').any(|p| p == "method=auth.getSession");
        Some(if trade { (200, session().to_string()) } else { (404, String::new()) })
    }))
    .await;
    let w = Whole::open(name).await;
    w.served.accounts.users.create("alice", "alice pw", false).unwrap();
    (w, stand_ins)
}

/// Alice's sign-in begun with her own API account's key and secret (`app`: from the Android app): where her browser goes.
async fn begun(w: &Whole, app: bool) -> reqwest::Url {
    let (status, answer) = w.json(&w.session("alice"), Method::POST, "/api/scrobble/lastfm", json!({ "api_key": "k-alice", "api_secret": "s-alice", "callback": CALLBACK, "app": app })).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    reqwest::Url::parse(answer["url"].as_str().unwrap_or_else(|| panic!("{answer}"))).unwrap()
}

/// Alice's Last.fm, as Connections reads it.
async fn alices_lastfm(w: &Whole) -> Value {
    let (status, answer) = w.json(&w.session("alice"), Method::GET, "/api/scrobble", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer["targets"].as_array().unwrap_or_else(|| panic!("{answer}")).iter().find(|t| t["target"] == "lastfm").cloned().unwrap_or_else(|| panic!("{answer}"))
}

/// A sign-in begun: the browser sent to Last.fm's own page with the account's key, coming back to this server's callback with a code
/// of its own; Last.fm asked nothing yet, the service kept as not signed in yet.
#[tokio::test]
async fn a_lastfm_sign_in_begins_at_lastfms_page() {
    let (w, stand_ins) = with_lastfm("fm-begin").await;
    let to = begun(&w, false).await;
    assert_eq!((to.host_str(), to.path()), (Some("www.last.fm"), "/api/auth/"), "{to}");
    let asked: std::collections::HashMap<String, String> = to.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
    assert_eq!(asked.get("api_key").map(String::as_str), Some("k-alice"), "{to}");
    let back = asked.get("cb").unwrap_or_else(|| panic!("its way back: {to}"));
    assert!(back.strip_prefix(&format!("{CALLBACK}/")).is_some_and(|code| !code.is_empty() && !code.contains('/')), "{back}");
    assert_eq!(stand_ins.count("lastfm"), 0, "Last.fm asked nothing");
    assert_eq!(alices_lastfm(&w).await["broken"], "Not signed in at Last.fm yet");
}

/// The token Last.fm's sign-in comes back with: 32 hexadecimal characters, as the reference has it.
const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// A page the browser is sent to, as alice's browser reads it: its status and text.
async fn page(w: &Whole, path: &str) -> (StatusCode, String) {
    use tower::ServiceExt;
    let asked = axum::http::Request::builder().uri(path).header("cookie", w.session("alice")).body(axum::body::Body::empty()).unwrap();
    let r = w.router.clone().oneshot(asked).await.unwrap();
    let status = r.status();
    (status, String::from_utf8_lossy(&axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap()).into_owned())
}

/// A sign-in from the Android app coming back with Last.fm's token: the token traded for a session (signed, as Last.fm asks), the
/// way back the app's own page, and Last.fm signed in as the session's user.
#[tokio::test]
async fn a_lastfm_sign_in_comes_back_signed_in() {
    let (w, stand_ins) = with_lastfm("fm-back").await;
    let to = begun(&w, true).await;
    let back = to.query_pairs().find(|(k, _)| k == "cb").map(|(_, v)| v.into_owned()).unwrap();
    let path = format!("{}?token={TOKEN}", back.strip_prefix("https://cratarr.example").unwrap());
    let (status, page) = page(&w, &path).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert!(page.contains("cratarr://connected/lastfm") && !page.contains("scrobble="), "back to the app with no complaint: {page}");
    let traded: Vec<Asked> = stand_ins.asked().into_iter().filter(|a| a.source == "lastfm").collect();
    assert_eq!(traded.len(), 1, "one question: {traded:?}");
    let q: std::collections::HashMap<String, String> = reqwest::Url::parse(&format!("https://x/?{}", traded[0].query)).unwrap().query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
    assert_eq!((q.get("token").map(String::as_str), q.get("api_key").map(String::as_str)), (Some(TOKEN), Some("k-alice")), "{q:?}");
    assert!(q.get("api_sig").is_some_and(|s| s.len() == 32), "signed: {q:?}");
    let fm = alices_lastfm(&w).await;
    assert_eq!((fm["name"].as_str(), fm["broken"].as_str()), (Some("tide-listener"), None), "{fm}");
}

/// A sign-in from the browser coming back with Last.fm's token: redirected at once to the settings' Last.fm, with no complaint
/// (shared/addresses.json's `listening_service`: `settings:tracking/{service}`), and Last.fm signed in.
#[tokio::test]
async fn a_lastfm_sign_in_from_the_browser_comes_back_to_its_settings() {
    use tower::ServiceExt;
    let (w, _stand_ins) = with_lastfm("fm-browser").await;
    let to = begun(&w, false).await;
    let back = to.query_pairs().find(|(k, _)| k == "cb").map(|(_, v)| v.into_owned()).unwrap();
    let path = format!("{}?token={TOKEN}", back.strip_prefix("https://cratarr.example").unwrap());
    let asked = axum::http::Request::builder().uri(&path).header("cookie", w.session("alice")).body(axum::body::Body::empty()).unwrap();
    let r = w.router.clone().oneshot(asked).await.unwrap();
    let location = r.headers().get(axum::http::header::LOCATION).and_then(|l| l.to_str().ok()).map(str::to_string);
    assert!(r.status().is_redirection(), "{}", r.status());
    assert_eq!(location.as_deref(), Some("/#/settings?view=settings%3Atracking%2Flastfm"), "to the settings' Last.fm, no complaint");
    assert_eq!(alices_lastfm(&w).await["name"], "tide-listener");
}
