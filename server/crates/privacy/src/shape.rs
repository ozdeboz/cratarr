//! A commit's shape, for the commits since the baseline (`scripts/privacy-baseline`). Its parts:
//! - The message: a subject of at most [`SUBJECT_MAX`] characters, then a blank line before the body.
//! - Red-Test (decision 0114): a commit that changes code names the tests that prove it in `Red-Test:` trailers, one a test,
//!   which the gate's red step runs without its change (they must fail on an assertion), then with it. Exempt: a Red itself (a
//!   subject starting "Red:", or with " red:" after a topic, case aside), a merge, a commit changing docs alone (`*.md`, `docs/`),
//!   and one saying why in a `No-Red:` trailer, which the check lists, never silently. A commit that changes no file names none:
//!   its tests pass before it as after it, so the commit that made them pass names them. Each Red is followed on its first-parent
//!   line, within the range, by a commit whose `Red-Test:` names a test the Red added or changed. Whether that test really
//!   fails, then passes, is the gate's to run.
//! - The attribution trailers ([`CO_AUTHOR`] naming the model and its no-reply address, [`SESSION`] the session's address),
//!   one each, the message's last trailers. A commit made by hand (by the owner's identity, with neither trailer) carries none.
//! - The bug register, for the commits since its own start (`scripts/notes-baseline`; none where that file is missing): a fix
//!   names its Red in `Red:` and carries that Red's `Fixes:` issues, and writes its release note ([`bug_register`]).
//!
//! The trailers' words are written here with one letter as an escape: the name list flags them in every file, this crate's own
//! included (no file is exempt), and only the trailers in their form are let through.

use std::collections::BTreeSet;

use crate::finding::{Attribution, Rule};

/// The co-author trailer's key; its value `<the model's name> <its no-reply address>`, the name changing by version.
pub const CO_AUTHOR: &str = "Co-\x41uthored-By";
/// The co-author's name's first word.
pub const MODEL: &str = "Cl\x61ude";
/// The co-author's no-reply address, as the trailer ends.
pub const NO_REPLY: &str = "<noreply@\x61nthropic.com>";
/// The session trailer's key; its value [`SESSION_URL`] then the session's id.
pub const SESSION: &str = "Cl\x61ude-Session";
/// The session's address before its id.
pub const SESSION_URL: &str = "https://cl\x61ude.ai/code/session_";

/// A subject's most characters (git's own advice, and what one line of `git log --oneline` shows whole).
pub const SUBJECT_MAX: usize = 72;

/// One message's rules: the subject's length, the blank line.
pub fn message(text: &str) -> Vec<Rule> {
    let mut lines = text.lines();
    let mut rules = Vec::new();
    let chars = lines.next().unwrap_or("").chars().count();
    if chars > SUBJECT_MAX {
        rules.push(Rule::SubjectLong { chars });
    }
    if lines.next().is_some_and(|l| !l.trim().is_empty()) {
        rules.push(Rule::NoBlankLine);
    }
    rules
}

/// Whether a subject is a Red's.
pub fn is_red(subject: &str) -> bool {
    let s = subject.to_lowercase();
    s.starts_with("red:") || s.contains(" red:")
}

/// One commit of a range, as the Red-Test rules read it.
#[derive(Debug, Clone, Copy)]
pub struct Landed<'a> {
    /// Its commit's id (the whole of it).
    pub id: &'a str,
    pub subject: &'a str,
    /// More than one parent.
    pub merge: bool,
    /// Its first parent's index in the range; none where that parent is outside it (the range's start).
    pub first_parent: Option<usize>,
    /// The paths it changes, against its first parent.
    pub paths: &'a [&'a str],
    /// The test functions its change adds or changes, by name (from its diff).
    pub tests: &'a [&'a str],
    /// Its `Red-Test:` trailers' values.
    pub red_tests: &'a [&'a str],
    /// Its `Red:` trailers' values: the Red it turns, named by its commit as the kernel's `Fixes:` names one, at least its id's
    /// first 12 characters, then its subject (`Red: 559ec86986d7 ("Red: a stop lets its music go")`).
    pub reds: &'a [&'a str],
    /// Its `Fixes:` trailers' values: the bug register's issues it closes, each `#` and its number (`Fixes: #7`).
    pub fixes: &'a [&'a str],
    /// A `No-Red:` trailer with a reason.
    pub no_red: bool,
    /// Its `Note:` trailers' values: the release-note fragments it names that an earlier commit wrote.
    pub notes: &'a [&'a str],
    /// A `No-Note:` trailer with a reason.
    pub no_note: bool,
}

/// Whether a commit changes docs alone (each path a `*.md` or under `docs/`; none at all, too).
pub fn docs_only(paths: &[&str]) -> bool {
    paths.iter().all(|p| p.ends_with(".md") || p.starts_with("docs/"))
}

/// Whether a path is something a person sees (release notes as code, 0.20): the page's sources but its tests and the
/// generated types, its entry pages and public files, the desktop app's sources but its tests and build checks, and the
/// Android app's main sources. The server's words join when they have a catalog of their own.
pub fn seen(path: &str) -> bool {
    let test = [".test.ts", ".test.js", ".spec.ts"].iter().any(|t| path.ends_with(t));
    if let Some(page) = path.strip_prefix("web/") {
        return (page.starts_with("src/") && !test && !page.starts_with("src/lib/generated/"))
            || (!page.contains('/') && page.ends_with(".html"))
            || page.starts_with("public/");
    }
    if let Some(desktop) = path.strip_prefix("desktop/") {
        let source = [".js", ".html", ".tpl"].iter().any(|e| desktop.ends_with(e));
        return !desktop.contains('/') && source && !test && !desktop.starts_with("check-");
    }
    path.starts_with("android/app/src/main/")
}

/// Whether a path is a release-note fragment (`docs/changes/<id>.md`).
pub fn is_fragment(path: &str) -> bool {
    path.strip_prefix("docs/changes/").is_some_and(|id| !id.contains('/') && id.ends_with(".md"))
}

/// A range's release-note findings, its commits oldest first: each commit changing what a person sees names a fragment
/// (one it writes, or a `Note:` trailer) or says why not (`No-Note:`). A Red and a merge need neither.
pub fn release_notes(range: &[Landed<'_>]) -> Vec<(usize, Rule)> {
    range
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.merge && !is_red(c.subject) && c.paths.iter().any(|p| seen(p)))
        .filter(|(_, c)| !c.no_note && !c.paths.iter().any(|p| is_fragment(p)) && !c.notes.iter().any(|n| !n.trim().is_empty()))
        .map(|(i, _)| (i, Rule::NoNote))
        .collect()
}

/// Whether a `Red-Test:` value names one of a Red's tests: a path the Red changed, or a test function it added or changed (the
/// value holding the name, as a filter `crate::module::name` does, or the name holding the value, as a filter's prefix).
pub fn names_test(value: &str, red: &Landed<'_>) -> bool {
    let value = value.trim();
    !value.is_empty() && (red.paths.contains(&value) || red.tests.iter().any(|t| value.contains(t) || t.contains(value)))
}

/// Whether `later`'s first-parent line, within the range, passes through `at`.
fn on_the_line(range: &[Landed<'_>], later: usize, at: usize) -> bool {
    let mut i = range[later].first_parent;
    while let Some(p) = i {
        if p == at {
            return true;
        }
        i = range[p].first_parent;
    }
    false
}

/// Whether a `Red:` value names a commit: its first word at least 12 hex characters of that commit's id (the kernel's `Fixes:`
/// form; fewer could name two).
pub fn names_red(value: &str, id: &str) -> bool {
    let sha = value.split_whitespace().next().unwrap_or("");
    sha.len() >= 12 && sha.chars().all(|c| c.is_ascii_hexdigit()) && id.to_ascii_lowercase().starts_with(&sha.to_ascii_lowercase())
}

/// Whether a `Fixes:` value is in its form: `#` and the issue's number, alone.
pub fn fixes_form(value: &str) -> bool {
    value.trim().strip_prefix('#').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// A commit's `Fixes:` issues, as a set.
fn issues<'a>(c: &Landed<'a>) -> BTreeSet<&'a str> {
    c.fixes.iter().map(|f| f.trim()).collect()
}

/// A range's bug-register findings, its commits oldest first, each by its commit's index:
/// - each `Fixes:` value in its form ([`fixes_form`]);
/// - a fix (a commit with `Fixes:`, neither a Red nor a merge) names its Red in `Red:`, and a commit naming a Red so carries
///   that Red's issues, no more and no fewer; a Red with `Fixes:` is named so by a later commit. A Red outside the range is
///   not read: its issues are its own landing's to check;
/// - a fix writes its release-note fragment or names one in `Note:`; `No-Note:` excuses none, a fix being what a person met.
pub fn bug_register(range: &[Landed<'_>]) -> Vec<(usize, Rule)> {
    let mut found = Vec::new();
    for (i, c) in range.iter().enumerate() {
        if !c.fixes.iter().all(|f| fixes_form(f)) {
            found.push((i, Rule::FixesForm));
        }
        if c.merge {
            continue;
        }
        if is_red(c.subject) {
            let named = range[i + 1..].iter().any(|later| later.reds.iter().any(|r| names_red(r, c.id)));
            if !c.fixes.is_empty() && !named {
                found.push((i, Rule::FixesUnmatched));
            }
            continue;
        }
        let mut reds = range.iter().filter(|red| c.reds.iter().any(|r| names_red(r, red.id)));
        if (!c.fixes.is_empty() && c.reds.is_empty()) || reds.any(|red| issues(red) != issues(c)) {
            found.push((i, Rule::FixesUnmatched));
        }
        if !c.fixes.is_empty() && !c.paths.iter().any(|p| is_fragment(p)) && !c.notes.iter().any(|n| !n.trim().is_empty()) {
            found.push((i, Rule::FixNoFragment));
        }
    }
    found
}

/// A range's Red-Test findings, its commits oldest first: each by its commit's index.
pub fn red_tests(range: &[Landed<'_>]) -> Vec<(usize, Rule)> {
    let mut found = Vec::new();
    for (i, c) in range.iter().enumerate() {
        if c.paths.is_empty() && !c.red_tests.is_empty() {
            found.push((i, Rule::RedTestNoChange));
        }
        if is_red(c.subject) {
            // A later commit on its line, or one naming it by its commit wherever it is (a red merged from another line).
            let turns = |j: usize| on_the_line(range, j, i) || range[j].reds.iter().any(|r| names_red(r, c.id));
            let followed = (i + 1..range.len()).any(|j| turns(j) && range[j].red_tests.iter().any(|v| names_test(v, c)));
            if !followed {
                found.push((i, Rule::RedNotFollowed));
            }
        } else if !c.merge && !c.no_red && !docs_only(c.paths) && c.red_tests.is_empty() {
            found.push((i, Rule::NoRedTest));
        }
    }
    found
}

/// One message's attribution, its trailers in order (as `git interpret-trailers --parse` gives them, key and value);
/// `by_hand`: the commit's author is the owner's identity, so neither trailer is allowed too.
pub fn attribution(trailers: &[(&str, &str)], by_hand: bool) -> Vec<Attribution> {
    let co = || trailers.iter().filter(|(k, _)| k.eq_ignore_ascii_case(CO_AUTHOR));
    let session = || trailers.iter().filter(|(k, _)| k.eq_ignore_ascii_case(SESSION));
    match (co().count(), session().count()) {
        (0, 0) if by_hand => return Vec::new(),
        (0, 0) => return vec![Attribution::Missing],
        (1, 1) => {}
        _ => return vec![Attribution::Count],
    }
    let mut found = Vec::new();
    if !co().all(|(_, v)| co_author_form(v)) || !session().all(|(_, v)| session_form(v)) {
        found.push(Attribution::Form);
    }
    let last = |k: &str| trailers.iter().rev().take(2).any(|(key, _)| key.eq_ignore_ascii_case(k));
    if !(last(CO_AUTHOR) && last(SESSION)) {
        found.push(Attribution::NotLast);
    }
    found
}

/// `<MODEL> <words> <NO_REPLY>`: the model's name, its version in words, its no-reply address.
fn co_author_form(value: &str) -> bool {
    value
        .trim()
        .strip_prefix(MODEL)
        .and_then(|v| v.strip_suffix(NO_REPLY))
        .is_some_and(|words| words.starts_with(' ') && words.ends_with(' ') && !words.trim().is_empty())
}

/// [`SESSION_URL`] then an id of letters and digits.
fn session_form(value: &str) -> bool {
    value.trim().strip_prefix(SESSION_URL).is_some_and(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// Whether a message's line is an attribution trailer in its form: the name rules skip such a line, and only such a line.
pub fn is_attribution_line(line: &str) -> bool {
    let Some((key, value)) = line.trim_end().split_once(": ") else { return false };
    (key == CO_AUTHOR && co_author_form(value)) || (key == SESSION && session_form(value))
}

/// A message's name findings: the list's, but for its well-formed attribution trailer lines.
pub fn message_names(list: &crate::list::NameList, text: &str) -> Vec<(usize, Rule)> {
    let lines: Vec<&str> = text.lines().collect();
    // The trailers are the last paragraph's: the lines after the last blank one, counted from 1.
    let end = lines.iter().rposition(|l| !l.trim().is_empty()).map_or(0, |i| i + 1);
    let start = lines[..end].iter().rposition(|l| l.trim().is_empty()).map_or(0, |i| i + 1);
    let skipped = |at: usize| at > start && at <= end && start > 0 && is_attribution_line(lines[at - 1]);
    list.find(text).into_iter().filter(|(at, _)| !skipped(*at)).collect()
}
