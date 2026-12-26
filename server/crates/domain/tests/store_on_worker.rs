//! SCENARIOS-ST1.6: a ratchet keeps the stores' locks off the async workers. Every call to a store's blocking method made from an
//! `async fn` (where the call is not inside `spawn_blocking`, a crate's own `blocking(…)`, a run's plan or one of `Store`'s two calls,
//! `read` and `write`) is on `server/tests/store_on_worker.txt`, one line per function (`<file>::<function>`) and store with its count. The count
//! only falls: a new line fails, and so does a line gone until the list loses it. The four stores moved in 0.18 (ST1.5: catalogue,
//! library, userdata, sessions) are never listed: a call of theirs on a worker fails whatever the list says.
//!
//! What it reads, and what it does not (a lexical scan, as `names.rs`):
//! - A store's blocking methods are read from every impl of its type, its extension traits' too: a method that takes its lock (`self.db()`, `self.db.lock`,
//!   `self.reader(`, or its file's field as its struct declares it, `self.journal_file.` and the like), or calls one that does.
//! - A store is known at a call by its name: the field or accessor (`userdata`, `sessions`, `library`, `catalogue()`,
//!   `journal`), a `let` bound to one, or a parameter of its type.
//! - The server's production code (`cratarr_test_utils::code::walk`: no test's, whatever its file or gate), but a `#[test]`'s,
//!   comments and strings.
//! - Not seen: a store reached through a trait object or a service (diagnostics, artist-info, playlist-sync and spotify are,
//!   and wait for 0.19's seam), and an `async` block in a plain fn.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// A store the scan knows: its name on the list, its type and the names it is reached by. Its impls are found, never named
/// ([`blocking_methods`]): a move changes their files, never the type.
struct Kind {
    store: &'static str,
    ty: &'static str,
    by: &'static str,
}

const KINDS: [Kind; 5] = [
    Kind { store: "catalogue", ty: "Catalogue", by: "catalogue" },
    Kind { store: "library", ty: "Library", by: "library" },
    Kind { store: "userdata", ty: "UserData", by: "userdata" },
    Kind { store: "sessions", ty: "Sessions", by: "sessions" },
    Kind { store: "journal", ty: "Journal", by: "journal" },
];

/// ST1.5: moved in 0.18, so never on a worker and never on the list.
const MOVED: [&str; 4] = ["catalogue", "library", "userdata", "sessions"];

/// What in a method's body takes its store's lock, besides its file's field (`locks`).
const LOCKS: [&str; 4] = ["self.db()", "self.db.lock", "self.reader(", "self.db_for_tests("];

/// The calls whose closure runs off the workers; `made`'s is a run's plan, which the runs' host plans and writes in
/// `spawn_blocking` (incoming's `file_runs::made_with`).
const OFF: [&str; 5] = ["spawn_blocking(", "blocking(", ".read(", ".write(", ".made("];

fn server() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// The index after the bracket that closes the one at `i`.
fn close(s: &[u8], i: usize) -> usize {
    let (open, shut) = (s[i], match s[i] {
        b'(' => b')',
        b'[' => b']',
        _ => b'}',
    });
    let mut depth = 0usize;
    for (j, &c) in s.iter().enumerate().skip(i) {
        if c == open {
            depth += 1;
        } else if c == shut {
            depth -= 1;
            if depth == 0 {
                return j + 1;
            }
        }
    }
    s.len()
}

fn blank(s: &mut [u8], from: usize, to: usize) {
    let to = to.min(s.len());
    for c in &mut s[from..to] {
        if *c != b'\n' {
            *c = b' ';
        }
    }
}

/// The source with its comments, strings and chars blanked (lengths kept), and a test's items: whatever `#[cfg(…test…)]` marks
/// (not `not(test)`), and every `#[test]` or `#[tokio::test]` fn.
fn strip(text: &str) -> Vec<u8> {
    let mut s = text.as_bytes().to_vec();
    let n = s.len();
    let mut i = 0;
    while i < n {
        if s[i..].starts_with(b"//") {
            let j = s[i..].iter().position(|&c| c == b'\n').map_or(n, |k| i + k);
            blank(&mut s, i, j);
            i = j;
        } else if s[i..].starts_with(b"/*") {
            let j = s[i + 2..].windows(2).position(|w| w == b"*/").map_or(n, |k| i + 2 + k + 2);
            blank(&mut s, i, j);
            i = j;
        } else if s[i] == b'r' && (i == 0 || !ident(s[i - 1])) && matches!(s.get(i + 1), Some(b'"' | b'#')) {
            let hashes = s[i + 1..].iter().take_while(|&&c| c == b'#').count();
            if s.get(i + 1 + hashes) != Some(&b'"') {
                i += 1;
                continue;
            }
            let mut end = vec![b'"'];
            end.extend(std::iter::repeat_n(b'#', hashes));
            let from = i + 2 + hashes;
            let j = s[from..].windows(end.len()).position(|w| w == end.as_slice()).map_or(n, |k| from + k + end.len());
            blank(&mut s, i, j);
            i = j;
        } else if s[i] == b'"' {
            let mut j = i + 1;
            while j < n && s[j] != b'"' {
                j += if s[j] == b'\\' { 2 } else { 1 };
            }
            let j = (j + 1).min(n);
            blank(&mut s, i, j);
            i = j;
        } else if s[i] == b'\'' {
            // A char ('x', '\n', '\u{..}'), not a lifetime ('a).
            let len = if s.get(i + 1) == Some(&b'\\') {
                s[i + 2..].iter().position(|&c| c == b'\'').map(|k| k + 3)
            } else if s.get(i + 2) == Some(&b'\'') {
                Some(3)
            } else {
                std::str::from_utf8(&s[i + 1..(i + 6).min(n)])
                    .ok()
                    .or_else(|| std::str::from_utf8(&s[i + 1..(i + 5).min(n)]).ok())
                    .and_then(|t| t.chars().next().filter(|c| c.len_utf8() > 1).map(|c| c.len_utf8()))
                    .filter(|l| s.get(i + 1 + l) == Some(&b'\''))
                    .map(|l| l + 2)
            };
            match len {
                Some(l) if l <= 12 => {
                    blank(&mut s, i, i + l);
                    i += l;
                }
                _ => i += 1,
            }
        } else {
            i += 1;
        }
    }
    let text = String::from_utf8_lossy(&s).to_string();
    let b = text.as_bytes();
    let mut out = s.clone();
    let mut at = 0;
    while let Some(k) = text[at..].find("#[") {
        let a = at + k;
        let end = close(b, a + 1);
        let attr = &text[a + 2..end - 1];
        at = end;
        let test = attr == "test"
            || attr.starts_with("tokio::test")
            || (attr.starts_with("cfg(") && attr.contains("test") && !attr.contains("not("));
        if !test {
            continue;
        }
        // The item: to its first `;` or its body's end, at depth 0.
        let mut j = end;
        let mut depth = 0i32;
        while j < b.len() {
            match b[j] {
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth -= 1,
                b';' if depth == 0 => {
                    j += 1;
                    break;
                }
                b'{' if depth == 0 => {
                    j = close(b, j);
                    break;
                }
                _ => {}
            }
            j += 1;
        }
        blank(&mut out, a, j);
        at = j.max(at);
    }
    out
}

/// A fn in the stripped source: its name, whether it is async, where its signature starts, and its body.
struct Func {
    name: String,
    asynchronous: bool,
    sig: usize,
    body: (usize, usize),
}

fn fns(s: &[u8]) -> Vec<Func> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 3 < s.len() {
        if !(s[i..].starts_with(b"fn ") && (i == 0 || !ident(s[i - 1]))) {
            i += 1;
            continue;
        }
        let name_at = i + 3 + s[i + 3..].iter().take_while(|c| c.is_ascii_whitespace()).count();
        let name_len = s[name_at..].iter().take_while(|&&c| ident(c)).count();
        let name = String::from_utf8_lossy(&s[name_at..name_at + name_len]).to_string();
        // `async` (and `unsafe`, `pub`, `const`) before it.
        let before = String::from_utf8_lossy(&s[i.saturating_sub(40)..i]).to_string();
        let words: Vec<&str> = before.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).collect();
        let asynchronous = words.iter().rev().take_while(|w| ["async", "unsafe", "const", "pub", "crate", "super", "extern"].contains(w)).any(|w| *w == "async");
        let mut j = name_at + name_len;
        let mut depth = 0i32;
        let mut body = None;
        while j < s.len() {
            match s[j] {
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth -= 1,
                b';' if depth == 0 => break,
                b'{' if depth == 0 => {
                    body = Some((j, close(s, j)));
                    break;
                }
                _ => {}
            }
            j += 1;
        }
        if let Some(body) = body {
            out.push(Func { name, asynchronous, sig: i, body });
        }
        i = name_at + name_len;
    }
    out
}

/// A store's type's blocks among its impls' code (`texts`, as [`blocking_methods`] reads them): each impl text stripped (`strip`),
/// with the spans of its blocks, braces and all, each after `head` (`"\nimpl"`, or `"struct "` as a word), any generics, the
/// type's name and its `{`.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
fn blocks(kind: &Kind, texts: &[String], head: &str) -> Vec<(Vec<u8>, Vec<(usize, usize)>)> {
    let word = head.starts_with(|c: char| c.is_ascii_alphabetic());
    texts
        .iter()
        .map(|text| {
            let s = strip(text);
            let text = String::from_utf8_lossy(&s).to_string();
            let (mut at, mut spans) = (0, Vec::new());
            while let Some(k) = text[at..].find(head) {
                let a = at + k + head.len();
                at = a;
                if word && a > head.len() && ident(s[a - head.len() - 1]) {
                    continue;
                }
                let rest = &text[a..];
                let generics = if rest.starts_with('<') { close(rest.as_bytes(), 0) } else { 0 };
                let name = rest[generics..].trim_start();
                if !(name.starts_with(kind.ty) && name[kind.ty.len()..].trim_start().starts_with('{')) {
                    continue;
                }
                let open = a + generics + (rest[generics..].len() - name.len()) + kind.ty.len() + name[kind.ty.len()..].find('{').unwrap();
                let end = close(&s, open);
                spans.push((open, end));
                at = end;
            }
            (s, spans)
        })
        .collect()
}

/// The traits of a store's type's own that `code` implements for it (`impl <Name> for <Type> {`): B1a's extension traits,
/// named `<Owner><Type>` or `<Type>Ext`. Another trait (`Default`, `Drop`) is not its own.
fn own_traits(kind: &Kind, code: &str) -> Vec<String> {
    let ext = format!("{}Ext", kind.ty);
    code.match_indices("\nimpl ")
        .filter_map(|(at, head)| {
            let rest = &code[at + head.len()..];
            let name = &rest[..rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len())];
            let own = name != kind.ty && (name.ends_with(kind.ty) || name == ext);
            (own && rest[name.len()..].starts_with(&format!(" for {} {{", kind.ty))).then(|| name.to_string())
        })
        .collect()
}

/// The fields of a store's type that hold its `db::Store` (SE0: every store a `db::Store`, `Arc`'d or not), read from the
/// struct's own declaration among its impls (`texts`): a method that takes its lock reaches it through one of them.
fn files(kind: &Kind, texts: &[String]) -> Vec<String> {
    // The bare store, or the store typed by which file it is (S11's `db::file::CatalogueFile` and its kin).
    const STORES: [&str; 2] = ["db::Store", "db::file::"];
    let mut out = Vec::new();
    for (s, spans) in blocks(kind, texts, "struct ") {
        let text = String::from_utf8_lossy(&s);
        for (open, end) in spans {
            for line in text[open + 1..end - 1].lines() {
                let field = line.trim().trim_start_matches("pub(crate) ").trim_start_matches("pub(super) ").trim_start_matches("pub ");
                let Some((name, ty)) = field.split_once(':') else { continue };
                let name = name.trim();
                // A path's `::` (a type going on from the line above) names no field.
                if ty.starts_with(':') || name.is_empty() || !name.bytes().all(ident) {
                    continue;
                }
                let bare = ty.find(STORES[0]).is_some_and(|i| !ty.as_bytes().get(i + STORES[0].len()).copied().is_some_and(ident));
                if bare || ty.contains(STORES[1]) {
                    out.push(name.to_string());
                }
            }
        }
    }
    out
}

/// What takes a store's lock in its methods: `LOCKS`, and its file's fields as its struct declares them (`files`), so a field
/// renamed is still read.
fn locks(files: &[String]) -> Vec<String> {
    // The field itself, not only a call on it: a method that hands its file out (S11's `file()`, whose caller opens the write)
    // is its lock as much as one that writes through it.
    LOCKS.iter().map(|l| l.to_string()).chain(files.iter().map(|f| format!("self.{f}"))).collect()
}

/// A store's type's file fields, its blocking methods and where it is declared, from its impls' production code: the one read of
/// them, the fields from its struct and the methods from its impl blocks. Its impls are found wherever they stand: the type's own
/// in the crate of the one file declaring its struct with a `db::Store` field (`files`; Rust lets them stand in no other crate,
/// and another crate's type of the same name is another type), and each impl of a trait of its own for it anywhere in the server
/// (B1a's extension traits, `<Owner><Type>` or `<Type>Ext`), whose methods are its methods still.
fn blocking_methods(kind: &Kind) -> (Vec<String>, BTreeSet<String>, String) {
    // The server's production code, by its path from `server/`: read once, for every store.
    static ALL: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    let all = ALL.get_or_init(|| {
        let root = server();
        let mut read = cratarr_test_utils::code::walk(root.join("crates")).unwrap();
        read.extend(cratarr_test_utils::code::walk(root.join("src")).unwrap());
        read.into_iter().map(|(f, code)| (f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"), code)).collect()
    });
    let declared: Vec<&String> = all.iter().filter(|(_, code)| !files(kind, std::slice::from_ref(code)).is_empty()).map(|(f, _)| f).collect();
    assert!(declared.len() <= 1, "{} declared with a store field in more than one file: {declared:?}", kind.ty);
    let Some(&home) = declared.first() else { return (Vec::new(), BTreeSet::new(), format!("no file declaring {} with a store field", kind.ty)) };
    let place = home.clone();
    // Its crate's folder, as `crates/store/`; the binary's is `src/`.
    let home = home.split_inclusive('/').take(if home.starts_with("crates/") { 2 } else { 1 }).collect::<String>();
    let texts: Vec<String> = all.iter().filter(|(f, _)| f.starts_with(&home)).map(|(_, code)| code.clone()).collect();
    let files = files(kind, &texts);
    let locks = locks(&files);
    let mut bodies: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut impls = blocks(kind, &texts, "\nimpl");
    for (_, code) in all {
        for name in own_traits(kind, code) {
            impls.extend(blocks(kind, std::slice::from_ref(code), &format!("\nimpl {name} for ")));
        }
    }
    for (s, spans) in impls {
        for (open, end) in spans {
            let block = &s[open..end];
            for f in fns(block) {
                bodies.entry(f.name).or_default().push(String::from_utf8_lossy(&block[f.body.0..f.body.1]).to_string());
            }
        }
    }
    let mut blocking: BTreeSet<String> =
        bodies.iter().filter(|(_, bs)| bs.iter().any(|b| locks.iter().any(|l| b.contains(l.as_str())))).map(|(n, _)| n.clone()).collect();
    loop {
        let more: Vec<String> = bodies
            .iter()
            .filter(|(n, bs)| !blocking.contains(*n) && bs.iter().any(|b| blocking.iter().any(|m| b.contains(&format!("self.{m}(")))))
            .map(|(n, _)| n.clone())
            .collect();
        if more.is_empty() {
            return (files, blocking, place);
        }
        blocking.extend(more);
    }
}

/// The body with what runs off the workers blanked: the closures given to `spawn_blocking`, `blocking` and `Store`'s calls.
fn on_the_worker(body: &[u8]) -> Vec<u8> {
    let mut out = body.to_vec();
    for off in OFF {
        let mut at = 0;
        while let Some(k) = find(body, off.as_bytes(), at) {
            at = k + off.len();
            if off.as_bytes()[0] != b'.' && k > 0 && ident(body[k - 1]) {
                continue;
            }
            let open = k + off.len() - 1;
            blank(&mut out, open, close(body, open));
        }
    }
    out
}

fn find(s: &[u8], what: &[u8], from: usize) -> Option<usize> {
    s.get(from..)?.windows(what.len()).position(|w| w == what).map(|k| from + k)
}

/// The names a store is reached by in this fn: its own, a `let` bound to it, a parameter of its type.
fn names(kind: &Kind, sig: &str, body: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::from([kind.by.to_string()]);
    let mut at = 0;
    while let Some(k) = body[at..].find("let ") {
        let a = at + k;
        at = a + 4;
        if a > 0 && ident(body.as_bytes()[a - 1]) {
            continue;
        }
        let rest = body[a + 4..].trim_start();
        let rest = rest.strip_prefix("mut ").unwrap_or(rest).trim_start();
        let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let Some(semi) = rest.find(';') else { continue };
        let Some(eq) = rest[..semi].find('=') else { continue };
        if name.is_empty() || rest[..semi].as_bytes().get(eq + 1) == Some(&b'=') {
            continue;
        }
        let mut e = rest[eq + 1..semi].trim();
        // `Arc::clone(&s.userdata)`: its closing paren, not one of the store's.
        if e.matches(')').count() > e.matches('(').count() || (e.ends_with(')') && e.contains("::clone(")) {
            e = e.strip_suffix(')').map_or(e, str::trim_end);
        }
        e = e.strip_suffix(".clone()").unwrap_or(e);
        e = e.strip_suffix("()").unwrap_or(e);
        let by_name = e.ends_with(kind.by) && e.len() > kind.by.len() && !ident(e.as_bytes()[e.len() - kind.by.len() - 1]);
        if by_name || e == kind.by || e.contains(&format!("{}::open", kind.ty)) {
            out.insert(name);
        }
    }
    // A parameter of the store's type: `name: &Ty`, `name: Arc<Ty>`, `name: &path::Ty`.
    let mut at = 0;
    while let Some(k) = sig[at..].find(kind.ty) {
        let a = at + k;
        at = a + kind.ty.len();
        let after = sig.as_bytes().get(at).copied().unwrap_or(b' ');
        if ident(after) || (a > 0 && ident(sig.as_bytes()[a - 1]) && !sig[..a].ends_with("::")) {
            continue;
        }
        let mut before = &sig[..a];
        while let Some(b) = before.strip_suffix("::") {
            before = b.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_');
        }
        let before = before.trim_end();
        let before = before.strip_suffix("Arc<").unwrap_or(before).trim_end();
        let before = before.strip_suffix('&').unwrap_or(before).trim_end();
        if let Some(b) = before.strip_suffix(':') {
            let name: String = b.trim_end().chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<String>().chars().rev().collect();
            if !name.is_empty() {
                out.insert(name);
            }
        }
    }
    out
}

/// The calls of a store's blocking methods on a name it is reached by: `name.method(`, `name().method(`, across lines.
fn calls(body: &str, names: &BTreeSet<String>, blocking: &BTreeSet<String>) -> usize {
    let b = body.as_bytes();
    let mut n = 0;
    for name in names {
        let mut at = 0;
        while let Some(k) = body[at..].find(name.as_str()) {
            let a = at + k;
            at = a + name.len();
            if (a > 0 && ident(b[a - 1])) || b.get(at).is_some_and(|&c| ident(c)) {
                continue;
            }
            let mut j = at;
            if body[j..].starts_with("()") {
                j += 2;
            }
            let rest = body[j..].trim_start();
            let Some(rest) = rest.strip_prefix('.') else { continue };
            let rest = rest.trim_start();
            let method: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            let after = rest[method.len()..].trim_start();
            if (after.starts_with('(') || after.starts_with("::<")) && blocking.contains(&method) {
                n += 1;
            }
        }
    }
    n
}

/// The scan of one file's source: (function, store) → calls on the worker.
fn scan_source(text: &str, kinds: &[(&Kind, BTreeSet<String>)]) -> BTreeMap<(String, String), usize> {
    let s = strip(text);
    let mut out = BTreeMap::new();
    for f in fns(&s).into_iter().filter(|f| f.asynchronous) {
        let body = String::from_utf8_lossy(&on_the_worker(&s[f.body.0..f.body.1])).to_string();
        let sig = String::from_utf8_lossy(&s[f.sig..f.body.0]).to_string();
        for (kind, blocking) in kinds {
            let n = calls(&body, &names(kind, &sig, &body), blocking);
            if n > 0 {
                *out.entry((f.name.clone(), kind.store.to_string())).or_insert(0) += n;
            }
        }
    }
    out
}

/// Every call on a worker in the server's sources: (file, function, store) → count.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
fn sites() -> BTreeMap<(String, String, String), usize> {
    let root = server();
    let found: Vec<(&Kind, (Vec<String>, BTreeSet<String>, String))> = KINDS.iter().map(|k| (k, blocking_methods(k))).collect();
    for (k, (_, b, place)) in &found {
        assert!(!b.is_empty(), "no blocking method read for {} (its impls at {place})", k.store);
    }
    let kinds: Vec<(&Kind, BTreeSet<String>)> = found.into_iter().map(|(k, (_, b, _))| (k, b)).collect();
    // The production code of every crate and the binary (`code::walk`: no test's, whatever its file or gate).
    let mut files = cratarr_test_utils::code::walk(root.join("crates")).unwrap();
    files.extend(cratarr_test_utils::code::walk(root.join("src")).unwrap());
    files.sort();
    let mut out = BTreeMap::new();
    for (f, text) in files {
        let rel = f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        if rel.starts_with("crates/domain/") {
            continue;
        }
        for ((func, store), n) in scan_source(&text, &kinds) {
            *out.entry((rel.clone(), func, store)).or_insert(0) += n;
        }
    }
    out
}

fn listed() -> BTreeMap<(String, String, String), usize> {
    let text = std::fs::read_to_string(server().join("tests/store_on_worker.txt")).unwrap();
    let mut out = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split(" | ").map(str::trim).collect();
        assert_eq!(parts.len(), 3, "store_on_worker.txt:{}: FILE::FUNCTION | STORE | COUNT", n + 1);
        let (file, func) = parts[0].split_once("::").unwrap_or_else(|| panic!("store_on_worker.txt:{}: FILE::FUNCTION", n + 1));
        let count: usize = parts[2].parse().unwrap_or_else(|_| panic!("store_on_worker.txt:{}: a count", n + 1));
        let key = (file.to_string(), func.to_string(), parts[1].to_string());
        assert!(out.insert(key, count).is_none(), "store_on_worker.txt:{}: listed twice", n + 1);
    }
    out
}

/// A store's lock is taken through the field of its type that holds its `db::Store` (SE0), bare or typed by which file it is
/// (S11), whatever that field is called: the scan reads the field from the struct, so a rename (the hubs' `store` became
/// `catalogue_file`, `library_file`, `userdata_file` and `journal_file` in 0.20's seams, 2026-12-16) or a type around it hides
/// no lock. A kind whose type holds no store fails by name: moved, or no longer a store.
#[test]
fn each_store_s_lock_is_read_through_its_file_field() {
    for k in &KINDS {
        let (files, _, place) = blocking_methods(k);
        assert!(!files.is_empty(), "{} holds no db::Store field ({place}: moved, or no longer a store?)", k.ty);
        let locks = locks(&files);
        for f in files {
            assert!(locks.contains(&format!("self.{f}")), "{}'s file `{f}` is not read as its lock: its methods' locks through it go unseen", k.ty);
        }
    }
}

/// A store's methods are read from every impl of its type, wherever in its crate it stands: `impl Journal` is in entries.rs and
/// intake.rs beside journal.rs (census 13 of 0.20's move, 2026-12-23: read from journal.rs alone, ten calls of entries.rs's in
/// base's commands.rs went uncounted).
#[test]
fn a_store_s_methods_are_read_from_every_impl_of_its_type() {
    let of = |store: &str| blocking_methods(KINDS.iter().find(|k| k.store == store).unwrap()).1;
    let journal = of("journal");
    let unread: Vec<&str> = ["change_entry", "unsettled", "steps_of"].into_iter().filter(|m| !journal.contains(*m)).collect();
    assert!(unread.is_empty(), "the journal's methods that read its file, not seen: {unread:?}");
}

/// ST1.6 (red first): no call of a store's lock on an async worker but the 0.19 stores' listed ones, and those only fall.
#[test]
fn no_store_lock_on_an_async_worker() {
    let (now, list) = (sites(), listed());
    let mut wrong: Vec<String> = Vec::new();
    for ((file, func, store), n) in &now {
        let key = (file.clone(), func.clone(), store.clone());
        if MOVED.contains(&store.as_str()) {
            wrong.push(format!("on a worker: {file}::{func} | {store} | {n} (a store moved in 0.18: through spawn_blocking or its Store's calls)"));
            continue;
        }
        match list.get(&key) {
            None => wrong.push(format!("new: {file}::{func} | {store} | {n} (off the worker, never onto the list)")),
            Some(listed) if listed < n => wrong.push(format!("more: {file}::{func} | {store} | {n}, listed {listed}")),
            Some(listed) if listed > n => wrong.push(format!("fewer: {file}::{func} | {store} | {n}, listed {listed}: lower the list")),
            _ => {}
        }
    }
    for ((file, func, store), listed) in &list {
        if MOVED.contains(&store.as_str()) {
            wrong.push(format!("listed: {file}::{func} | {store}: a store moved in 0.18 is never on the list"));
        } else if !now.contains_key(&(file.clone(), func.clone(), store.clone())) {
            wrong.push(format!("gone: {file}::{func} | {store}, listed {listed}: take it off the list"));
        }
    }
    let total: usize = list.values().sum();
    assert!(wrong.is_empty(), "the stores on the workers (server/tests/store_on_worker.txt, {total} calls) and the sources disagree:\n{}", wrong.join("\n"));
}

/// The scan itself, on hand-written sources: what it counts on a worker, and what it does not.
#[test]
fn the_scan_counts_a_store_call_on_a_worker_and_nothing_else() {
    let kind = &KINDS[2];
    let blocking = BTreeSet::from(["meta".to_string(), "set_meta".to_string()]);
    let kinds = [(kind, blocking)];
    let one = |src: &str| scan_source(src, &kinds).values().sum::<usize>();
    let rows: [(&str, &str, usize); 14] = [
        ("a direct call", "async fn h(s: Arc<Serve>) { s.userdata.meta(\"k\"); }", 1),
        ("across lines", "async fn h(s: Arc<Serve>) { s\n    .userdata\n    .set_meta(\"k\", \"v\"); }", 1),
        ("a let bound to it", "async fn h(s: Arc<Serve>) { let ud = &s.userdata; ud.meta(\"k\"); }", 1),
        ("a let of a clone", "async fn h(s: Arc<Serve>) { let ud = s.userdata.clone(); ud.meta(\"k\"); }", 1),
        ("a parameter of its type", "async fn h(ud: &UserData) { ud.meta(\"k\"); }", 1),
        ("in spawn_blocking", "async fn h(s: Arc<Serve>) { run::spawn_blocking(move || s.userdata.meta(\"k\")).await; }", 0),
        ("in the store's blocking", "async fn h(s: Arc<Serve>) { s.userdata.blocking(move |ud| ud.meta(\"k\")).await; }", 0),
        ("in a crate's blocking", "async fn h(s: Arc<Serve>) { blocking(move || s.userdata.meta(\"k\")).await; }", 0),
        ("in a Store's read", "async fn h(s: Arc<Serve>) { s.store.read(\"x\", move |c| s.userdata.meta(\"k\")).await; }", 0),
        ("in a run's plan", "async fn h(app: Arc<dyn Host>) { app.made(kept, Box::new(move |_| s.userdata.meta(\"k\"))).await; }", 0),
        ("a plain fn", "fn h(s: &Serve) { s.userdata.meta(\"k\"); }", 0),
        ("a method not blocking", "async fn h(s: Arc<Serve>) { s.userdata.short_kept(); }", 0),
        ("a test", "#[tokio::test]\nasync fn h(s: Arc<Serve>) { s.userdata.meta(\"k\"); }", 0),
        ("in a comment or a string", "async fn h() { // s.userdata.meta(\nlet x = \"s.userdata.meta(\"; }", 0),
    ];
    for (row, src, n) in rows {
        assert_eq!(one(src), n, "{row}: {src}");
    }
}
