//! Who a request comes from (decisions 0039, 0043, 0051), whatever answers it: a session, an API key (`Authorization: Bearer
//! cratarr_…`, made in Settings → Authentication or on the server), or a signed link (for players that cannot send a header:
//! Kodi's playlist and the group's sound); what is open to anyone; and who administers. The routes and the check around them are
//! the API's (`serve::access` there).

use axum::http::HeaderMap;
use sha2::{Digest, Sha256};

use crate::serve::accounts::Accounts;
use crate::serve::signin::{path_of, session_of, text};
use crate::sessions::Sessions;
use cratarr_core::random::hex;
use cratarr_core::serve::now;
use cratarr_core::serve::who::Asker;
use cratarr_domain::serve::who::{Acting, Scope, Who};

/// How long a signed link works.
pub const LINK_SECS: i64 = 24 * 3600;

/// A signed link's head, `/s/<expires>/<signature>`, ahead of the path it signs: in its path, not its query, as a player
/// that drops a link's query when it only looks at the file keeps it (2026-12-03: Kodi's file checks, 220,000 refusals of
/// the bedroom's Kodi in a week). What the query names stays in the query, unsigned, as before.
const SIGNED: &str = "/s/";

/// The purpose of Home Assistant's keys.
pub const HOME_ASSISTANT: &str = "home_assistant";

/// What anyone may load: the sign-in page (and signing out), the web app's manifest, service worker and icons, the
/// health check, the proxy's check, the OpenSubsonic API, and Last.fm's and Spotify's ways back from a sign-in. Plain paths only: none that a server could read as
/// another one (`..`, encoded dots or slashes, doubled slashes). Also the guest portal (decision 0079), whose routes
/// answer only at home while it is on (`guest`), and the built page's fingerprinted code and styles (`/assets/`), the
/// open-source app's own, which the guest page loads without a session.
pub fn public(uri: &str) -> bool {
    let path = path_of(uri);
    let lower = path.to_ascii_lowercase();
    let plain = !path.contains("..") && !path.contains("//") && !path.contains('\\') && !["%2e", "%2f", "%5c"].iter().any(|e| lower.contains(e));
    plain
        && (matches!(path, "/signin" | "/signout" | "/manifest.webmanifest" | "/sw.js" | "/api/health" | "/api/health/proof" | "/api/auth/check")
            || path.starts_with("/icons/")
            // Last.fm's way back from a sign-in, found by its one-time code (`app::scrobble::pending`).
            || path.starts_with("/api/scrobble/lastfm/callback/")
            // Spotify's way back (decision 0073), found by its one-time `state` (`app::spotify::web::take_pending`).
            || path == "/api/spotify/callback"
            || path.starts_with("/rest/")
            || path == "/guest"
            || path.starts_with("/api/guest/")
            || path.starts_with("/assets/"))
}

/// The API key a request carries (`Authorization: Bearer …`).
pub fn key_of(headers: &HeaderMap) -> Option<&str> {
    let (scheme, key) = text(headers, "authorization")?.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| key.trim())
}

/// HMAC-SHA256 (RFC 2104).
pub fn hmac(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let (mut inner, mut outer) = (Sha256::new(), Sha256::new());
    inner.update(k.map(|b| b ^ 0x36));
    inner.update(message);
    outer.update(k.map(|b| b ^ 0x5c));
    outer.update(inner.finalize());
    outer.finalize().into()
}

fn signature(secret: &[u8], path: &str, expires: i64) -> String {
    hex(&hmac(secret, format!("{path}\n{expires}").as_bytes()))
}

/// `url` signed for its path until `expires`: the [SIGNED] head put ahead of its path, its query as it was.
pub fn sign_with(secret: &[u8], url: &str, expires: i64) -> String {
    let Ok(mut u) = reqwest::Url::parse(url) else { return url.to_string() };
    let path = u.path().to_string();
    let sig = signature(secret, &path, expires);
    u.set_path(&format!("{SIGNED}{expires}/{sig}{path}"));
    u.to_string()
}

/// A path's signed link: when it expires, its signature and the path it signs. `None`: the path is no signed link's. Pure.
pub fn split_signed(path: &str) -> Option<(i64, &str, &str)> {
    let rest = path.strip_prefix(SIGNED)?;
    let (expires, rest) = rest.split_once('/')?;
    let (sig, rest) = rest.split_once('/')?;
    let expires = expires.parse::<i64>().ok()?;
    let plain = &path[path.len() - rest.len() - 1..];
    (sig.len() == 64 && sig.bytes().all(|b| b.is_ascii_hexdigit())).then_some((expires, sig, plain))
}

/// When an address's signed link expires; `None`: it is no signed link (or not of this form). Pure.
pub fn link_expiry(address: &str) -> Option<i64> {
    let u = reqwest::Url::parse(address).ok()?;
    split_signed(u.path()).map(|(expires, _, _)| expires)
}

/// An address without what signs it or what its query names: the file it is for, as two signings of it compare. Pure.
pub fn unsigned(address: &str) -> String {
    let Ok(mut u) = reqwest::Url::parse(address) else { return address.split('?').next().unwrap_or(address).to_string() };
    if let Some(plain) = split_signed(u.path()).map(|(_, _, p)| p.to_string()) {
        u.set_path(&plain);
    }
    u.set_query(None);
    u.to_string()
}

/// `url` signed by `accounts`, the server it is a path of, for [LINK_SECS], for a player that cannot send a header (decision
/// 0043). Its secret unread (its store failing): as it is, said at warn; no player opens it (it fails closed).
pub fn signed(accounts: &Accounts, url: &str) -> String {
    match accounts.sessions.link_secret() {
        Ok(secret) => sign_with(&secret, url, now() + LINK_SECS),
        // Unsigned, said at warn: it opens nothing a signature would have kept shut. Where signing in is required, `require`
        // refuses it (no session, no key, no signature); where it is off, anyone is let in with or without one. It fails closed.
        Err(e) => {
            tracing::warn!("access: no secret to sign links with: {e:#}");
            url.to_string()
        }
    }
}

/// Whether a path as it came is a signed link's that signs the rest of it, and has not expired.
fn link_ok(secret: &[u8], sent: &str, now: i64) -> bool {
    let Some((expires, sig, path)) = split_signed(sent) else { return false };
    let want = signature(secret, path, expires);
    expires >= now && sig.len() == want.len() && sig.bytes().zip(want.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}

/// Whether an address's signed link holds under `secret` at `now`: its signature signs its path and it has not expired. An
/// address that is no signed link holds nothing. Pure.
pub fn link_holds(secret: &[u8], address: &str, now: i64) -> bool {
    reqwest::Url::parse(address).is_ok_and(|u| link_ok(secret, u.path(), now))
}

/// Whether a request may pass: open, or with a session, an API key or a signed link. `path` as it came (a signed link's
/// with its head).
pub fn admitted(accounts: &Accounts, method: &str, headers: &HeaderMap, path: &str) -> bool {
    if public(path) || session_of(accounts, headers).is_some() {
        return true;
    }
    if let Some(key) = key_of(headers) {
        return key_account(accounts, key).is_some();
    }
    matches!(method, "GET" | "HEAD") && split_signed(path).is_some() && accounts.sessions.link_secret().is_ok_and(|s| link_ok(&s, path, now()))
}

/// The key this install's home address proves itself with (0.19.3, the owner 2026-12-10): the app learns it over https from a
/// sign-in (`/api/home/key`) and trusts the home address, plain http on whatever network it is on, only when that signs a fresh
/// challenge with it (`home_proof`), not by the install's id the open health check shows anyone. Derived from the link secret,
/// so kept with it and never shown but to a sign-in. Blocking: the secret is read, and the first time made, in sessions.sqlite.
pub fn home_key(accounts: &Accounts) -> anyhow::Result<String> {
    Ok(hex(&hmac(&accounts.sessions.link_secret()?, b"cratarr home address")))
}

/// This install's answer to `challenge` (`/api/health/proof`, open): HMAC-SHA256 of the challenge under the home key's text, as
/// the app checks it. None for anything that is no fresh challenge (32 to 128 hex digits) or while the key cannot be read.
/// Blocking, as `home_key`.
pub fn home_proof(accounts: &Accounts, challenge: &str) -> Option<String> {
    let fresh = (32..=128).contains(&challenge.len()) && challenge.bytes().all(|b| b.is_ascii_hexdigit());
    if !fresh {
        return None;
    }
    let key = home_key(accounts).ok()?;
    Some(hex(&hmac(key.as_bytes(), challenge.as_bytes())))
}

/// Whether the home address's proof answers a request (0.19.3): from a peer on a local address that came straight. Through a
/// proxy (`forwarded`, as the request came), from a proxy named (`named_proxy`), from the internet or no peer known, it does
/// not: open on the public address, a host at the home address on another network could relay the app's challenge there.
pub fn proof_answered(peer: Option<std::net::IpAddr>, forwarded: bool, named_proxy: bool) -> bool {
    !forwarded && !named_proxy && peer.is_some_and(cratarr_core::serve::proxy::local)
}

/// A key and the account it acts for (its owner; the owner of Cratarr for a key from before keys had one), while that account
/// may use Cratarr: a deactivated or deleted account's key is no way in, at Cratarr's own routes (`who_of`) or the proxy's check
/// (`admitted`). Blocking: the key's check reads, and now and then writes, sessions.sqlite.
fn key_account(accounts: &Accounts, key: &str) -> Option<(crate::sessions::ApiKey, crate::serve::users::User)> {
    let key = accounts.sessions.check_key(key, now())?;
    let owner = key.owner.clone().or_else(|| accounts.users.owner())?;
    let account = accounts.users.get(&owner).filter(|u| u.active)?;
    Some((key, account))
}

/// Who a request admitted is for (decision 0051): its session's account, its key's (the owner for a key from before
/// keys had one), within the key's scope; a signed link's, none (it reads what it names). `None`: not admitted. With it, who
/// asked as the log names them (SCENARIOS-LOG): the account and its sign-in's device, or the key by its name; none for no one.
pub fn who_of(accounts: &Accounts, method: &str, headers: &HeaderMap, path: &str, home: bool) -> Option<(Option<Who>, Option<Asker>)> {
    if let Some(session) = session_of(accounts, headers) {
        let asker = Asker { who: session.user.clone(), device: session.device };
        let u = accounts.users.get(&session.user).filter(|u| u.active)?;
        return Some((Some(Who { user: u.name, admin: u.admin, scope: Scope::Full, home }), Some(asker)));
    }
    if let Some(key) = key_of(headers) {
        let (key, u) = key_account(accounts, key)?;
        let asker = Asker { who: format!("key {}", key.name), device: key.name.clone() };
        let scope = if key.scope == "read" { Scope::Read } else { Scope::Control };
        return Some((Some(Who { user: u.name, admin: u.admin, scope, home }), Some(asker)));
    }
    if public(path) || admitted(accounts, method, headers, path) {
        return Some((None, None));
    }
    None
}

/// Who a request is for, as the requirement decides: `Some(Some(who))` an account, `Some(None)` no one but let in (an
/// open route, a signed link, or anyone while signing in is off and there is no account), `None` refused. While signing
/// in is not required (decision 0051), one signed in or with a key is that account, anyone else the owner, as an
/// administrator (one user, as before accounts); a key still counts as used, so Settings shows before the switch that
/// a client sends its key. Blocking: a session's and a key's check read, and now and then write, sessions.sqlite. With it,
/// who asked (`who_of`'s): none for anyone not signed in, the owner's stand-in too.
pub fn identify(accounts: &Accounts, method: &str, headers: &HeaderMap, path: &str, home: bool) -> (Option<Option<Who>>, Option<Asker>) {
    if !accounts.sign_in_required() {
        if let Some(key) = key_of(headers) {
            let _ = accounts.sessions.check_key(key, now());
        }
        return match who_of(accounts, method, headers, path, home) {
            Some((Some(who), asker)) => (Some(Some(who)), asker),
            _ => (Some(accounts.users.owner().map(|user| Who { user, admin: true, scope: Scope::Full, home })), None),
        };
    }
    match who_of(accounts, method, headers, path, home) {
        Some((who, asker)) => (Some(who), asker),
        None => (None, None),
    }
}

/// Whether the running request is an administrator's (decision 0051): signed in as one, not through a key (a key acts
/// for one of them, but changes nothing of the server's). No one: only while `accounts`, the server it came to, does not require
/// signing in (one user, an administrator); an open route or a signed link is no one's. No server (a path that holds none):
/// never, said at warn (it fails closed, and never takes another server's word).
pub fn administering(accounts: Option<&Accounts>, acting: &Acting) -> bool {
    match acting {
        Acting::Account { admin, scope, .. } => *admin && *scope == Scope::Full,
        Acting::Cratarr => match accounts {
            Some(accounts) => !accounts.sign_in_required(),
            None => {
                tracing::warn!("access: no server to ask whether signing in is required: not an administrator");
                false
            }
        },
    }
}

/// Whether the running request came with a sign-in and not a key: an account's passwords take one (decision 0051: "never
/// a key or an app"), or a key could set itself a way in as that account. No one: only while `accounts` has signing in off (its
/// server handed in, G3: no locator).
pub fn signed_in(accounts: &Accounts, acting: &Acting) -> bool {
    signed_in_as(acting, accounts.sign_in_required())
}

/// `signed_in` for `acting` (Cratarr's own: no account), with signing in required or not. Pure.
fn signed_in_as(acting: &Acting, sign_in_required: bool) -> bool {
    match acting {
        Acting::Account { scope, .. } => *scope == Scope::Full,
        Acting::Cratarr => !sign_in_required,
    }
}

/// `--new-api-key <name> --out <file>` (decision 0043): a key made on the server itself and written to an owner-only
/// file, never printed, for a client (Home Assistant) to be given without anyone seeing it.
pub fn mint(args: &[String]) -> anyhow::Result<()> {
    use anyhow::Context;
    let name = args.first().filter(|n| !n.starts_with("--")).context("usage: --new-api-key <name> --out <file>")?;
    let out = args.iter().position(|a| a == "--out").and_then(|i| args.get(i + 1)).context("usage: --new-api-key <name> --out <file>")?;
    let data = std::env::var("CRATARR_DATA_DIR").context("CRATARR_DATA_DIR is not set")?;
    mint_to_file(std::path::Path::new(&data), name, std::path::Path::new(out))?;
    println!("made the key {name:?} in {out}");
    Ok(())
}

fn mint_to_file(data_dir: &std::path::Path, name: &str, out: &std::path::Path) -> anyhow::Result<()> {
    use anyhow::Context;
    use std::io::Write;
    let sessions = Sessions::open(Some(&data_dir.join("sessions.sqlite")))?;
    let (key, _) = sessions.new_key(name, None, "control", (name == "Home Assistant").then_some(HOME_ASSISTANT), now())?;
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot make {}", dir.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        }
    }
    cratarr_core::fs::private_file(out)?.write_all(key.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use axum::http::HeaderValue;

    /// No account counts as signed in only while signing in is off, as `administering` reads it (decision 0051): work that lost its
    /// account (a task the request spawned) never passes for a sign-in while signing in is on.
    #[test]
    fn no_account_is_signed_in_only_while_signing_in_is_off() {
        let who = |scope| Who { user: "bob".into(), admin: false, scope, home: true };
        assert!(!signed_in_as(&Acting::Cratarr, true), "no account, signing in on");
        assert!(signed_in_as(&Acting::Cratarr, false), "no account, signing in off: the one user");
        assert!(signed_in_as(&Acting::of(&who(Scope::Full)), true), "a sign-in");
        assert!(!signed_in_as(&Acting::of(&who(Scope::Read)), true), "a reading key");
        assert!(!signed_in_as(&Acting::of(&who(Scope::Control)), false), "a key, signing in off");
    }

    #[test]
    fn hmac_is_rfc_4231s() {
        // RFC 4231, test case 2.
        assert_eq!(hex(&hmac(b"Jefe", b"what do ya want for nothing?")), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
        // Test case 6: a key longer than the block.
        assert_eq!(
            hex(&hmac(&[0xaa; 131], b"Test Using Larger Than Block-Size Key - Hash Key First")),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    /// A signed link's signature leads its path (2026-12-03: Kodi's file checks drop a link's query, 220,000 refusals in a
    /// week); what its query names stays in its query.
    #[test]
    fn a_signed_link_opens_its_own_path_until_it_expires() {
        let secret = b"secret".to_vec();
        let url = sign_with(&secret, "http://h:8081/api/file/cratarr/tr%201?from=x", 1_000);
        let u = reqwest::Url::parse(&url).unwrap();
        let sent = u.path();
        assert!(sent.starts_with("/s/1000/") && sent.ends_with("/api/file/cratarr/tr%201"), "{url}");
        assert_eq!(u.query(), Some("from=x"));
        assert!(link_ok(&secret, sent, 999));
        assert!(link_ok(&secret, sent, 1_000));
        assert!(!link_ok(&secret, sent, 1_001), "expired");
        assert!(!link_ok(&secret, &sent.replace("tr%201", "tr-2"), 999), "another track");
        assert!(!link_ok(b"other", sent, 999), "another secret");
        assert!(!link_ok(&secret, &sent.replace("/s/1000/", "/s/9999/"), 999), "a longer life is not signed");
        assert!(!link_ok(&secret, "/api/file/cratarr/tr%201", 999), "no signature");
        assert_eq!(link_expiry(&url), Some(1_000));
        assert_eq!(unsigned(&url), "http://h:8081/api/file/cratarr/tr%201", "the file it is for");
    }

    /// A signed link's head as `split_signed` reads it: the expiry, a 64-digit signature, the path signed; nothing else is one.
    #[test]
    fn a_signed_links_head_and_nothing_else() {
        let sig = "ab".repeat(32);
        let head = format!("/s/7/{sig}/api/file/cratarr/tr-1");
        assert_eq!(split_signed(&head), Some((7, sig.as_str(), "/api/file/cratarr/tr-1")));
        for not in [
            "/api/file/cratarr/tr-1".to_string(),
            "/s/".to_string(),
            format!("/s/x/{sig}/api/library"),
            format!("/s/7/{}/api/library", "ab".repeat(31)),
            format!("/s/7/{}/api/library", "zz".repeat(32)),
            format!("/s/7/{sig}"),
            format!("/x/s/7/{sig}/api/library"),
        ] {
            assert_eq!(split_signed(&not), None, "{not}");
        }
        assert_eq!(unsigned("http://h/api/file/cratarr/tr-1?from=x&exp=1&sig=a"), "http://h/api/file/cratarr/tr-1");
        assert_eq!(link_expiry("http://h/api/file/cratarr/tr-1?exp=1&sig=a"), None, "not this form");
        assert_eq!(unsigned("smb://films/x.mkv"), "smb://films/x.mkv");
    }

    #[test]
    fn a_key_minted_on_the_server_goes_to_an_owner_only_file() {
        let dir = std::env::temp_dir().join(format!("cratarr-mint-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("keys").join("home-assistant");
        mint_to_file(&dir, "Home Assistant", &out).unwrap();
        let key = std::fs::read_to_string(&out).unwrap();
        assert!(key.starts_with(crate::sessions::KEY_PREFIX));
        let s = Sessions::open(Some(&dir.join("sessions.sqlite"))).unwrap();
        assert_eq!(s.check_key(&key, now()).unwrap().name, "Home Assistant");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&out).unwrap().permissions().mode() & 0o777, 0o600);
            assert_eq!(std::fs::metadata(out.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
        }
        drop(s); // closed before its folder goes: Windows removes no open file
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// 0.19.3: the proof answers on the home network only. Open on every address, a host at the home address on another network
    /// could hand the app's challenge to the public address and return what it answers (a relay). What a relay cannot forge is
    /// the connection's peer: the proof answers a peer on a local address that came straight, never through a proxy (a
    /// forwarding header as it came, before `proxy::screen` takes any off; or a proxy named in CRATARR_PROXIES, headers or not).
    #[test]
    fn the_proof_answers_on_the_home_network_only() {
        let ip = |a: &str| Some(a.parse::<std::net::IpAddr>().unwrap());
        for home in ["172.16.4.2", "10.0.0.7", "127.0.0.1", "fd00::5", "::1"] {
            assert!(proof_answered(ip(home), false, false), "{home}, straight");
            assert!(!proof_answered(ip(home), true, false), "{home}, through a proxy");
            assert!(!proof_answered(ip(home), false, true), "{home}, a proxy named");
        }
        assert!(!proof_answered(ip("203.0.113.9"), false, false), "a peer out on the internet");
        assert!(!proof_answered(None, false, false), "no peer known");
        let with = |name: &'static str| {
            let mut h = HeaderMap::new();
            h.insert(name, HeaderValue::from_static("203.0.113.9"));
            h
        };
        for name in ["x-forwarded-for", "forwarded", "x-real-ip", "x-forwarded-host"] {
            assert!(cratarr_core::serve::proxy::forwarded(&with(name)), "{name}");
        }
        assert!(!cratarr_core::serve::proxy::forwarded(&HeaderMap::new()));
    }

    /// Accounts of the test's own, one of them ("me"), a sign-in required or not.
    fn accounts(required: bool) -> Accounts {
        let a = Accounts::open(None, &|_| None, Arc::new(|_| {})).unwrap();
        a.users.set("me", "pw").unwrap();
        a.sessions.set_required(required).unwrap();
        a
    }

    /// The environment makes an account, and leaves its password to it: set at every start, one changed in Account came back.
    #[test]
    fn the_environments_password_makes_an_account_and_changes_none() {
        let dir = std::env::temp_dir().join(format!("cratarr-env-password-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let env = |key: &str| match key {
            "CRATARR_SUBSONIC_USER" => Some("ann".to_string()),
            "CRATARR_SUBSONIC_PASSWORD" => Some("from the environment".to_string()),
            _ => None,
        };
        let s = Accounts::open(Some(&dir), &env, Arc::new(|_| {})).unwrap();
        assert_eq!(s.users.get("ann").unwrap().password, "from the environment", "made");
        s.users.set("ann", "chosen").unwrap();
        drop(s);
        let s = Accounts::open(Some(&dir), &env, Arc::new(|_| {})).unwrap();
        assert_eq!(s.users.get("ann").unwrap().password, "chosen", "and left as it is");
        drop(s); // closed before its folder goes: Windows removes no open file
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// 0.19.3 (the owner, 2026-12-10): the home address proves it is this Cratarr by signing a fresh challenge with a key the
    /// app learned over https (`home_key`, given only to a sign-in), never by the install's id, which the open health check
    /// shows anyone: another network's host at the same private address could repeat that, and was sent the session.
    #[test]
    fn the_home_address_proves_it_is_this_cratarr() {
        let s = accounts(true);
        let key = home_key(&s).unwrap();
        assert_eq!(key.len(), 64, "{key}");
        assert_eq!(home_key(&s).unwrap(), key, "one key, kept");
        let challenge = "0123456789abcdef0123456789abcdef";
        let proof = home_proof(&s, challenge).unwrap();
        assert_eq!(proof, hex(&hmac(key.as_bytes(), challenge.as_bytes())), "HMAC-SHA256 under the key's text");
        assert_ne!(home_proof(&s, "fedcba9876543210fedcba9876543210").unwrap(), proof, "a fresh challenge, a fresh proof");
        assert_ne!(home_proof(&accounts(true), challenge).unwrap(), proof, "another install's is not this one's");
        for none in ["", "0123", "not hex, not hex, not hex, not hex", "a".repeat(129).as_str()] {
            assert!(home_proof(&s, none).is_none(), "{none:?}: no challenge");
        }
        // The proof is open (the app asks it before it trusts the address with a session); the key is not.
        assert!(public("/api/health/proof?challenge=0123456789abcdef0123456789abcdef"));
        assert!(!public("/api/home/key"));
        // The vector the app's own check is held to (ReachProofTest).
        assert_eq!(hex(&hmac(b"key", b"The quick brown fox jumps over the lazy dog")), "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8");
    }

    /// 0.19.3 (the repository audit, 2026-12-10): a key is its account's, so the key of an account removed (Settings' Remove,
    /// kept inactive), of a directory account that left the directory, or of one deleted lets no one in, at the proxy's check
    /// (`admitted`) as on Cratarr's own routes (`who_of`); the owner's still does.
    #[test]
    fn a_key_of_an_account_that_is_gone_lets_no_one_in() {
        let s = accounts(true);
        assert!(s.users.create("bob", "pw-bob-long-enough", false).is_ok());
        assert!(s.users.from_directory("carol", false, None).is_ok());
        let now = now();
        let key = |name: &str, owner: &str| s.sessions.new_key(name, Some(owner), "control", None, now).unwrap().0;
        let (mine, bobs, carols, ghosts) = (key("mine", "me"), key("bob's", "bob"), key("carol's", "carol"), key("ghost's", "ghost"));
        assert!(key_lets_in(&s, &mine), "the owner's key");
        assert!(key_lets_in(&s, &bobs), "bob's, while bob may use Cratarr");
        assert!(key_lets_in(&s, &carols), "carol's, while carol is in the directory");
        assert!(matches!(s.users.set_active("bob", false, Some("me")), Ok(true)), "bob removed");
        assert!(key_shut_out(&s, &bobs), "bob's, removed");
        assert!(matches!(s.users.deactivate("carol"), Ok(true)), "carol left the directory");
        assert!(key_shut_out(&s, &carols), "carol's, deactivated");
        assert!(key_shut_out(&s, &ghosts), "a deleted account's");
    }

    /// A request with `key` as its Bearer.
    fn bearer(key: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(axum::http::header::AUTHORIZATION, HeaderValue::from_str(&format!("Bearer {key}")).unwrap());
        h
    }

    /// `key` lets its holder in at the proxy's check (`admitted`) and acts on Cratarr's own routes (`who_of`).
    fn key_lets_in(s: &Accounts, key: &str) -> bool {
        admitted(s, "GET", &bearer(key), "/api/library") && who_of(s, "GET", &bearer(key), "/api/library", true).is_some()
    }

    /// `key` lets no one in, at the proxy's check or on Cratarr's own routes.
    fn key_shut_out(s: &Accounts, key: &str) -> bool {
        !admitted(s, "GET", &bearer(key), "/api/library") && who_of(s, "GET", &bearer(key), "/api/library", true).is_none()
    }
}
