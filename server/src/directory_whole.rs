//! A directory account's own app password through the router `main` serves, set knowing the password the directory checks. Each
//! test reaches routes no test had reached (0.20's gate: routes-untested.txt).
//!
//! The directory is a stand-in on this machine answering as RFC 4511 has it, its people made up: a simple bind (section 4.2)
//! answers success, or invalidCredentials (49, section 4.1.9) for a wrong password; a search (section 4.5) answers each entry its
//! filter matches (equality, presence, and, or, not over the entries' attributes) and then its done. Its messages are read and
//! written by `ldap3_proto` (kanidm's server-side codec), never by hand. Cratarr's own directory client is the one under test.

use axum::http::{Method, StatusCode};
use ldap3_proto::proto::{LdapFilter, LdapMsg, LdapOp, LdapPartialAttribute, LdapResult, LdapResultCode, LdapSearchResultEntry, LdapBindResponse, LdapBindCred};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_util::bytes::BytesMut;
use tokio_util::codec::{Decoder, Encoder};

use crate::whole_router::Whole;

const BASE: &str = "ou=people,dc=example,dc=com";
const SERVICE: &str = "uid=svc,ou=people,dc=example,dc=com";
const SERVICE_PASSWORD: &str = "svc pw";

/// One person the directory has: its DN, its attributes, its password.
struct Person {
    dn: String,
    attributes: Vec<(&'static str, String)>,
    password: String,
}

/// The directory's people: alice, signing in with "alice dir pw".
fn people() -> Vec<Person> {
    vec![Person {
        dn: format!("uid=alice,{BASE}"),
        attributes: vec![("uid", "alice".into()), ("mail", "alice@example.com".into()), ("cn", "Alice".into()), ("displayName", "Alice".into())],
        password: "alice dir pw".into(),
    }]
}

/// `person`'s values of an attribute, its name matched regardless of case, as directories match them.
fn values<'a>(person: &'a Person, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    person.attributes.iter().filter(move |(a, _)| a.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
}

/// Whether `filter` matches `person`.
fn matches(filter: &LdapFilter, person: &Person) -> bool {
    match filter {
        LdapFilter::And(all) => all.iter().all(|f| matches(f, person)),
        LdapFilter::Or(any) => any.iter().any(|f| matches(f, person)),
        LdapFilter::Not(f) => !matches(f, person),
        LdapFilter::Equality(name, value) => values(person, name).any(|v| v.eq_ignore_ascii_case(value)),
        LdapFilter::Present(name) => name.eq_ignore_ascii_case("objectClass") || values(person, name).next().is_some(),
        _ => false,
    }
}

/// One answer's result: `code`, no message.
fn result(code: LdapResultCode) -> LdapResult {
    LdapResult { code, matcheddn: String::new(), message: String::new(), referral: Vec::new() }
}

/// The answers to one message.
fn answer(msg: LdapMsg, people: &[Person]) -> Option<Vec<LdapOp>> {
    Some(match msg.op {
        LdapOp::BindRequest(b) => {
            let LdapBindCred::Simple(password) = b.cred else { return Some(vec![LdapOp::BindResponse(LdapBindResponse { res: result(LdapResultCode::AuthMethodNotSupported), saslcreds: None })]) };
            let known = (b.dn == SERVICE && password == SERVICE_PASSWORD) || people.iter().any(|p| p.dn == b.dn && p.password == password);
            vec![LdapOp::BindResponse(LdapBindResponse { res: result(if known { LdapResultCode::Success } else { LdapResultCode::InvalidCredentials }), saslcreds: None })]
        }
        LdapOp::SearchRequest(s) => {
            let wanted = |name: &str| s.attrs.is_empty() || s.attrs.iter().any(|a| a.eq_ignore_ascii_case(name));
            let mut out: Vec<LdapOp> = people
                .iter()
                .filter(|p| p.dn.ends_with(&s.base) && matches(&s.filter, p))
                .map(|p| {
                    let attributes = p.attributes.iter().filter(|(a, _)| wanted(a)).map(|(a, v)| LdapPartialAttribute { atype: a.to_string(), vals: vec![v.as_bytes().to_vec()] }).collect();
                    LdapOp::SearchResultEntry(LdapSearchResultEntry { dn: p.dn.clone(), attributes })
                })
                .collect();
            out.push(LdapOp::SearchResultDone(result(LdapResultCode::Success)));
            out
        }
        LdapOp::UnbindRequest => return None,
        _ => vec![],
    })
}

/// The directory on this machine: its address (`ldap://…`).
#[expect(clippy::excessive_nesting, reason = "over the limit when it was set (decision 0117)")]
async fn directory() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ldap://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let (mut codec, mut read, people) = (ldap3_proto::LdapCodec::default(), BytesMut::new(), people());
                loop {
                    while let Ok(Some(msg)) = codec.decode(&mut read) {
                        let msgid = msg.msgid;
                        let Some(ops) = answer(msg, &people) else { return };
                        let mut written = BytesMut::new();
                        for op in ops {
                            codec.encode(LdapMsg { msgid, op, ctrl: Vec::new() }, &mut written).unwrap();
                        }
                        if stream.write_all(&written).await.is_err() {
                            return;
                        }
                    }
                    if matches!(stream.read_buf(&mut read).await, Ok(0) | Err(_)) {
                        return;
                    }
                }
            });
        }
    });
    url
}

/// A server whose sign-ins its directory checks (the stand-in at `url`), alice an account from it.
fn with_directory(w: &Whole, url: String) {
    let secret = w.dir().join("ldap-bind");
    std::fs::write(&secret, SERVICE_PASSWORD).unwrap();
    let config = cratarr_accounts::serve::ldap::Config {
        enabled: true,
        url,
        base_dn: BASE.into(),
        bind_dn: SERVICE.into(),
        bind_password_file: secret.display().to_string(),
        ..Default::default()
    };
    w.served.accounts.directory.set_config(config).unwrap();
    w.served.accounts.users.from_directory("alice", false, Some("Alice")).unwrap();
}

/// A directory account's own app password, set with a sign-in and the password the directory knows: its apps sign in with it; with
/// a wrong one, refused and none set.
#[tokio::test]
async fn a_directory_accounts_app_password_is_set_knowing_its_password() {
    let w = Whole::open("dir-app-password").await;
    with_directory(&w, directory().await);
    let alice = w.session("alice");
    let (status, refused) = w.json(&alice, Method::PUT, "/api/me/subsonic-password", json!({ "current": "not hers", "password": "an app pw" })).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{refused}");
    assert!(w.served.accounts.users.sign_in("alice", "an app pw").is_none(), "none set");
    let (status, set) = w.json(&alice, Method::PUT, "/api/me/subsonic-password", json!({ "current": "alice dir pw", "password": "an app pw" })).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{set}");
    assert!(w.served.accounts.users.sign_in("alice", "an app pw").is_some(), "her apps sign in with it");
}
