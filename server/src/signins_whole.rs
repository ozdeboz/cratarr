//! Sign-ins and API keys through the router `main` serves (decisions 0043 and 0051): an administrator's keys listed, never
//! shown, and ended by revoking; each account's sign-ins, an administrator's every one, ended by their own or an
//! administrator, never another's. Each test reaches routes no test had reached (0.20's gate: routes-untested.txt).

use axum::body::Body;
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::whole_router::Whole;

/// Who a cookie or a key is signed in as, and its sign-in's id: `GET /api/auth/session`, its status with them.
async fn session(w: &Whole, by: (&str, &str)) -> (StatusCode, Value) {
    w.send(by, Method::GET, "/api/auth/session", Body::empty()).await
}

/// The id of the sign-in a cookie carries.
async fn id_of(w: &Whole, cookie: &str) -> String {
    let (status, s) = session(w, ("cookie", cookie)).await;
    assert_eq!(status, StatusCode::OK, "{s}");
    s["id"].as_str().unwrap_or_else(|| panic!("its id: {s}")).to_string()
}

/// Decision 0043: an administrator's keys are listed with their names, never the key itself; a revoked key lets its client in
/// no more and is gone from the list; revoking it again finds none. A user lists none.
#[tokio::test]
async fn a_key_is_listed_never_shown_and_revoked_lets_no_one_in() {
    let w = Whole::open_with_users("keys-revoked").await;
    let me = w.session("me");
    let (status, made) = w.json(&me, Method::POST, "/api/auth/keys", json!({ "name": "a player", "password": "pw" })).await;
    assert_eq!(status, StatusCode::OK, "{made}");
    let (id, key) = (made["id"].as_str().unwrap().to_string(), made["key"].as_str().unwrap().to_string());
    let (status, list) = w.json(&me, Method::GET, "/api/auth/keys", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert!(list["keys"].as_array().unwrap().iter().any(|k| k["id"] == id.as_str() && k["name"] == "a player"), "{list}");
    assert!(!list.to_string().contains(&key), "the key itself is never listed");
    let bearer = format!("Bearer {key}");
    assert_eq!(session(&w, ("authorization", &bearer)).await.0, StatusCode::OK, "the key lets its client in");
    assert_eq!(w.json(&w.session("alice"), Method::GET, "/api/auth/keys", Value::Null).await.0, StatusCode::FORBIDDEN, "a user lists no keys");
    assert_eq!(w.json(&me, Method::DELETE, &format!("/api/auth/keys/{id}"), Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(session(&w, ("authorization", &bearer)).await.0, StatusCode::UNAUTHORIZED, "revoked, it lets no one in");
    let (_, list) = w.json(&me, Method::GET, "/api/auth/keys", Value::Null).await;
    assert!(list["keys"].as_array().unwrap().iter().all(|k| k["id"] != id.as_str()), "gone from the list: {list}");
    assert_eq!(w.json(&me, Method::DELETE, &format!("/api/auth/keys/{id}"), Value::Null).await.0, StatusCode::NOT_FOUND, "none to revoke again");
}

/// Decision 0051, Settings → Authentication: a user sees their own sign-ins, this one marked, an administrator everyone's; a user
/// signs out a device of their own, never another's (not found, so none is named); an administrator signs out anyone's. The proxy's
/// check lets a signed-in cookie through, naming its account.
#[tokio::test]
async fn a_user_ends_their_own_sign_ins_an_administrator_anyones() {
    let w = Whole::open_with_users("sign-ins").await;
    let (alice, alice_too, bob, me) = (w.session("alice"), w.session("alice"), w.session("bob"), w.session("me"));
    let (alice_id, alice_too_id, bob_id) = (id_of(&w, &alice).await, id_of(&w, &alice_too).await, id_of(&w, &bob).await);
    assert_eq!(session(&w, ("cookie", &alice)).await.1["user"], "alice");
    let listed = |answer: &Value| -> Vec<(String, String, bool)> {
        answer["sessions"].as_array().unwrap().iter().map(|s| (s["id"].as_str().unwrap().to_string(), s["user"].as_str().unwrap().to_string(), s["current"] == true)).collect()
    };
    let (status, hers) = w.json(&alice, Method::GET, "/api/auth/sessions", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{hers}");
    let hers = listed(&hers);
    assert!(hers.iter().all(|(_, user, _)| user == "alice"), "her own only: {hers:?}");
    assert!(hers.contains(&(alice_id.clone(), "alice".into(), true)) && hers.contains(&(alice_too_id.clone(), "alice".into(), false)), "{hers:?}");
    let everyones = listed(&w.json(&me, Method::GET, "/api/auth/sessions", Value::Null).await.1);
    assert!(everyones.iter().any(|(id, user, _)| *id == bob_id && user == "bob"), "an administrator's: everyone's, {everyones:?}");
    let (status, _) = w.send(("cookie", &alice), Method::GET, "/api/auth/check", Body::empty()).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "the proxy lets her through");
    assert_eq!(w.json(&alice, Method::DELETE, &format!("/api/auth/sessions/{bob_id}"), Value::Null).await.0, StatusCode::NOT_FOUND, "never another's");
    assert_eq!(session(&w, ("cookie", &bob)).await.0, StatusCode::OK, "bob still signed in");
    assert_eq!(w.json(&alice, Method::DELETE, &format!("/api/auth/sessions/{alice_too_id}"), Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(session(&w, ("cookie", &alice_too)).await.0, StatusCode::UNAUTHORIZED, "that device signed out");
    assert_eq!(session(&w, ("cookie", &alice)).await.0, StatusCode::OK, "this one stays");
    assert_eq!(w.json(&me, Method::DELETE, &format!("/api/auth/sessions/{bob_id}"), Value::Null).await.0, StatusCode::NO_CONTENT, "an administrator's: anyone's");
    assert_eq!(session(&w, ("cookie", &bob)).await.0, StatusCode::UNAUTHORIZED);
}

/// Decision 0051, the account's own panel and the Users panel: `/api/me/sessions/{id}` ends a sign-in of the account's own,
/// never another's; `/api/users/{name}/sessions/{id}` is an administrator's, and ends only a sign-in of that account.
#[tokio::test]
async fn the_account_panel_ends_its_own_sign_ins_the_users_panel_anyones() {
    let w = Whole::open_with_users("panels").await;
    let (alice, alice_too, bob, me) = (w.session("alice"), w.session("alice"), w.session("bob"), w.session("me"));
    let (alice_too_id, bob_id) = (id_of(&w, &alice_too).await, id_of(&w, &bob).await);
    assert_eq!(w.json(&alice, Method::DELETE, &format!("/api/me/sessions/{bob_id}"), Value::Null).await.0, StatusCode::NOT_FOUND, "never another's");
    assert_eq!(w.json(&alice, Method::DELETE, &format!("/api/me/sessions/{alice_too_id}"), Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(session(&w, ("cookie", &alice_too)).await.0, StatusCode::UNAUTHORIZED, "that device signed out");
    assert_eq!(w.json(&alice, Method::DELETE, &format!("/api/users/bob/sessions/{bob_id}"), Value::Null).await.0, StatusCode::FORBIDDEN, "the Users panel is an administrator's");
    assert_eq!(w.json(&me, Method::DELETE, &format!("/api/users/alice/sessions/{bob_id}"), Value::Null).await.0, StatusCode::NOT_FOUND, "only that account's");
    assert_eq!(session(&w, ("cookie", &bob)).await.0, StatusCode::OK);
    assert_eq!(w.json(&me, Method::DELETE, &format!("/api/users/bob/sessions/{bob_id}"), Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(session(&w, ("cookie", &bob)).await.0, StatusCode::UNAUTHORIZED);
}

/// The home address's proof (0.19.3): an app signed in reads the home key over https, then trusts the home address only where
/// it answers a fresh challenge with that key's proof, which it does to a peer on the home network that came straight. Through
/// a proxy, or from the internet, there is no proof; a key, never a sign-in, reads no home key.
#[tokio::test]
async fn the_home_address_proves_itself_with_the_key_a_sign_in_reads() {
    use tower::ServiceExt as _;
    let w = Whole::open("home-proof").await;
    let (status, answer) = w.json(&w.session("me"), Method::GET, "/api/home/key", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["key"].as_str().map(str::len), Some(64), "the key: {answer}");
    let (status, _) = w.send(("authorization", &w.key("me", "control")), Method::GET, "/api/home/key", Body::empty()).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "a key");

    let challenge = "0123456789abcdef".repeat(4);
    let asked = |peer: &str, through: Option<&str>| {
        let mut b = axum::http::Request::get(format!("/api/health/proof?challenge={challenge}"));
        if let Some(proxy) = through {
            b = b.header("x-forwarded-for", proxy);
        }
        let mut req = b.body(Body::empty()).unwrap();
        req.extensions_mut().insert(axum::extract::ConnectInfo(peer.parse::<std::net::SocketAddr>().unwrap()));
        w.router.clone().oneshot(req)
    };
    let r = asked("127.0.0.1:50000", None).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK, "on the home network, straight");
    let proof: Value = serde_json::from_slice(&axum::body::to_bytes(r.into_body(), 1 << 16).await.unwrap()).unwrap();
    assert_eq!(proof["proof"].as_str(), cratarr_accounts::serve::access::home_proof(&w.served.accounts, &challenge).as_deref(), "the key's proof");
    assert_eq!(asked("127.0.0.1:50000", Some("203.0.113.9")).await.unwrap().status(), StatusCode::NOT_FOUND, "through a proxy");
    assert_eq!(asked("203.0.113.9:50000", None).await.unwrap().status(), StatusCode::NOT_FOUND, "from the internet");
}
