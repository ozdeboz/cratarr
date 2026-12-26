//! Accounts through the router `main` serves (decision 0051): the Users panel's changes, an administrator's, and the account's
//! own settings and app password. Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).

use axum::body::Body;
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::whole_router::Whole;

/// Whether a cookie still signs its account in.
async fn signed_in(w: &Whole, cookie: &str) -> bool {
    w.json(cookie, Method::GET, "/api/auth/session", Value::Null).await.0 == StatusCode::OK
}

/// What the keys' list answers a cookie: an administrator's, or refused.
async fn keys(w: &Whole, cookie: &str) -> StatusCode {
    w.json(cookie, Method::GET, "/api/auth/keys", Value::Null).await.0
}

/// The Users panel's role: an administrator makes a user an administrator and back, and what they may do follows at once; a
/// user changes no one's role.
#[tokio::test]
async fn an_administrator_gives_and_takes_the_administrators_role() {
    let w = Whole::open_with_users("role").await;
    let (me, alice) = (w.session("me"), w.session("alice"));
    assert_eq!(keys(&w, &alice).await, StatusCode::FORBIDDEN);
    assert_eq!(w.json(&alice, Method::PUT, "/api/users/bob/role", json!({ "admin": true })).await.0, StatusCode::FORBIDDEN, "a user changes no one's role");
    assert_eq!(w.json(&me, Method::PUT, "/api/users/alice/role", json!({ "admin": true })).await.0, StatusCode::NO_CONTENT);
    assert_eq!(keys(&w, &alice).await, StatusCode::OK, "an administrator at once");
    assert_eq!(w.json(&me, Method::PUT, "/api/users/alice/role", json!({ "admin": false })).await.0, StatusCode::NO_CONTENT);
    assert_eq!(keys(&w, &alice).await, StatusCode::FORBIDDEN, "a user again");
}

/// The Users panel's password: an administrator sets a user's password and the user's sign-ins end; an empty one is refused
/// and nothing ends.
#[tokio::test]
async fn a_password_set_by_an_administrator_ends_the_accounts_sign_ins() {
    let w = Whole::open_with_users("password").await;
    let (me, alice) = (w.session("me"), w.session("alice"));
    assert_eq!(w.json(&me, Method::PUT, "/api/users/alice/password", json!({ "password": "" })).await.0, StatusCode::BAD_REQUEST);
    assert!(signed_in(&w, &alice).await, "a refused one ends nothing");
    assert_eq!(w.json(&me, Method::PUT, "/api/users/alice/password", json!({ "password": "a new pw" })).await.0, StatusCode::NO_CONTENT);
    assert!(!signed_in(&w, &alice).await, "her sign-ins end");
    assert!(signed_in(&w, &me).await, "the administrator's stays");
}

/// The Users panel's Remove and Restore: a removed account's sign-ins end and it can sign in no more, its data kept; restored, it
/// signs in again.
#[tokio::test]
async fn a_removed_account_is_signed_out_and_restored_signs_in_again() {
    let w = Whole::open_with_users("active").await;
    let (me, bob) = (w.session("me"), w.session("bob"));
    assert_eq!(w.json(&me, Method::PUT, "/api/users/bob/active", json!({ "active": false })).await.0, StatusCode::NO_CONTENT);
    assert!(!signed_in(&w, &bob).await, "his sign-ins end");
    assert!(w.served.accounts.users.get("bob").is_some_and(|u| !u.active), "the account kept, removed");
    assert_eq!(w.json(&me, Method::PUT, "/api/users/bob/active", json!({ "active": true })).await.0, StatusCode::NO_CONTENT);
    assert!(signed_in(&w, &w.session("bob")).await, "restored, he signs in again");
}

/// The account's own settings, as the app keeps them: read at version 0 while none is kept, written against the version last
/// read, a write against an older version refused (they changed meanwhile), and one account's never another's.
#[tokio::test]
async fn ones_settings_are_kept_by_version_and_ones_own() {
    let w = Whole::open_with_users("own-settings").await;
    let (alice, bob) = (w.session("alice"), w.session("bob"));
    let (status, none) = w.json(&alice, Method::GET, "/api/me/settings", Value::Null).await;
    assert_eq!((status, none["version"].as_i64()), (StatusCode::OK, Some(0)), "{none}");
    let (status, saved) = w.json(&alice, Method::PUT, "/api/me/settings", json!({ "base": 0, "settings": { "theme": "dark" } })).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let version = saved["version"].as_i64().unwrap();
    assert!(version > 0, "{saved}");
    let (_, read) = w.json(&alice, Method::GET, "/api/me/settings", Value::Null).await;
    assert_eq!((read["version"].as_i64(), &read["settings"]["theme"]), (Some(version), &json!("dark")), "{read}");
    assert_eq!(w.json(&alice, Method::PUT, "/api/me/settings", json!({ "base": 0, "settings": { "theme": "light" } })).await.0, StatusCode::CONFLICT, "changed meanwhile");
    let (_, his) = w.json(&bob, Method::GET, "/api/me/settings", Value::Null).await;
    assert_eq!(his["version"].as_i64(), Some(0), "never another's: {his}");
}

/// The app password (Subsonic's): a Cratarr account's password is its app password too, so it is told to change that; a key
/// sets none.
#[tokio::test]
async fn a_cratarr_accounts_app_password_is_its_own_password() {
    let w = Whole::open_with_users("app-password").await;
    let body = json!({ "current": "alice pw", "password": "an app pw" });
    let (status, said) = w.json(&w.session("alice"), Method::PUT, "/api/me/subsonic-password", body.clone()).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    let key = w.key("alice", "control");
    let (status, _) = w.send(("authorization", &key), Method::PUT, "/api/me/subsonic-password", Body::from(body.to_string())).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "a sign-in, not a key");
}
