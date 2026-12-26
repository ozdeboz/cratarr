//! The check over a range: each commit's identities, message and added lines through the name rules, the commits after
//! the baseline through the shape rules, and those after the bug register's start through its rules. Pure: the binary reads
//! git and hands each commit here as [`Read`].

use std::collections::HashMap;

use crate::commit::{self, Commit};
use crate::finding::{Finding, Place, Rule};
use crate::list::NameList;
use crate::mailmap::Mailmap;
use crate::shape::{self, Landed};

/// One commit of the range as read: its record, its trailers, its patch against its first parent, whether the shape
/// rules apply (it is after the baseline), whether the bug register's do (it is after their start), and the ids of the
/// rules whose findings on it the repository keeps ([`known`]).
#[derive(Debug, Clone, Default)]
pub struct Read {
    pub commit: Commit,
    pub trailers: Vec<(String, String)>,
    pub patch: String,
    pub shaped: bool,
    pub noted: bool,
    pub kept: Vec<String>,
}

impl Read {
    /// Whether the repository keeps `rule`'s finding on this commit ([`known`]).
    fn keeps(&self, rule: &Rule) -> bool {
        self.kept.contains(&rule.id())
    }
}

/// What the check reads its rules from: the name list, the mailmap, and the emails a commit made by hand is authored by.
pub struct Rules<'a> {
    pub list: &'a NameList,
    pub mailmap: &'a Mailmap,
    pub by_hand: &'a [String],
}

/// A range's findings, its commits oldest first; for each commit its author, its committer, its shape, its message's
/// names, then its files'.
pub fn check(range: &[Read], rules: &Rules<'_>) -> Vec<Finding> {
    let reds = red_findings(range);
    range.iter().enumerate().flat_map(|(i, read)| one(read, rules, reds.get(&i).map_or(&[][..], Vec::as_slice), true)).collect()
}

/// One commit's findings in order: its author, its committer (where it has one yet), its shape when shaped, the range's rules'
/// (`reds`, kept to the commits each reads), its message's names, its added lines'.
fn one(read: &Read, rules: &Rules<'_>, reds: &[Rule], committed: bool) -> Vec<Finding> {
    let c = &read.commit;
    let mut found = Vec::new();
    let mut at = |place: Place, rule: Rule| found.push(Finding { commit: c.id.clone(), place, rule });
    if !rules.mailmap.allows(&c.author.name, &c.author.email) {
        at(Place::Author, Rule::Identity);
    }
    if committed && !rules.mailmap.allows(&c.committer.name, &c.committer.email) {
        at(Place::Committer, Rule::Identity);
    }
    // A shape or range finding the repository keeps on this commit is left out; a name's or an identity's never is.
    if read.shaped {
        for (place, rule) in shape_of(read, rules).into_iter().filter(|(_, rule)| !read.keeps(rule)) {
            at(place, rule);
        }
    }
    for rule in reds.iter().filter(|rule| !read.keeps(rule)) {
        at(Place::Message { line: 0 }, rule.clone());
    }
    for (line, rule) in shape::message_names(rules.list, &c.message) {
        at(Place::Message { line }, rule);
    }
    for added in commit::added_lines(&read.patch) {
        for (_, rule) in rules.list.find(&added.text) {
            at(Place::File { path: added.path.clone(), line: added.line }, rule);
        }
    }
    found
}

/// A shaped commit's own findings: its message's (the subject on line 1, the blank line on 2) and its attribution's (the
/// message as a whole).
fn shape_of(read: &Read, rules: &Rules<'_>) -> Vec<(Place, Rule)> {
    let mut out: Vec<(Place, Rule)> = shape::message(&read.commit.message)
        .into_iter()
        .map(|rule| (Place::Message { line: if rule == Rule::NoBlankLine { 2 } else { 1 } }, rule))
        .collect();
    let trailers: Vec<(&str, &str)> = read.trailers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let by_hand = rules.by_hand.iter().any(|e| e.eq_ignore_ascii_case(&read.commit.author.email));
    out.extend(shape::attribution(&trailers, by_hand).into_iter().map(|a| (Place::Message { line: 0 }, Rule::Attribution(a))));
    out
}

/// The trailers' values under one key, any case.
fn values<'a>(read: &'a Read, key: &str) -> Vec<&'a str> {
    read.trailers.iter().filter(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str()).collect()
}

/// The range's rules' findings by commit index, every commit read as [`Landed`]: Red-Test's and the release note's for the
/// shaped commits, the bug register's for those after its start.
fn red_findings(range: &[Read]) -> HashMap<usize, Vec<Rule>> {
    let index: HashMap<&str, usize> = range.iter().enumerate().map(|(i, r)| (r.commit.id.as_str(), i)).collect();
    let owned: Vec<(Vec<String>, Vec<String>)> = range.iter().map(|r| (commit::paths(&r.patch), commit::tests_named(&r.patch))).collect();
    let views: Vec<[Vec<&str>; 6]> = range
        .iter()
        .zip(&owned)
        .map(|(r, (paths, tests))| {
            [paths.iter().map(String::as_str).collect(), tests.iter().map(String::as_str).collect(), values(r, "Red-Test"), values(r, "Note"), values(r, "Red"), values(r, "Fixes")]
        })
        .collect();
    let landed: Vec<Landed<'_>> = range
        .iter()
        .zip(&views)
        .map(|(r, [paths, tests, red_tests, notes, reds, fixes])| Landed {
            id: r.commit.id.as_str(),
            subject: r.commit.message.lines().next().unwrap_or(""),
            merge: r.commit.parents.len() > 1,
            first_parent: r.commit.parents.first().and_then(|p| index.get(p.as_str()).copied()),
            paths,
            tests,
            red_tests,
            reds,
            fixes,
            no_red: values(r, "No-Red").iter().any(|v| !v.trim().is_empty()),
            notes,
            no_note: values(r, "No-Note").iter().any(|v| !v.trim().is_empty()),
        })
        .collect();
    let mut out: HashMap<usize, Vec<Rule>> = HashMap::new();
    let shaped = shape::red_tests(&landed).into_iter().chain(shape::release_notes(&landed)).filter(|(i, _)| range[*i].shaped);
    let noted = shape::bug_register(&landed).into_iter().filter(|(i, _)| range[*i].noted);
    for (i, rule) in shaped.chain(noted) {
        out.entry(i).or_default().push(rule);
    }
    out
}

/// The id a message checked before its commit is made is shown by (the commit-msg hook's).
pub const NEW: &str = "new";

/// One message before its commit is made (the commit-msg hook, the writer's own feedback): its author's identity, its
/// shape but Red-Test (that reads the change, the gate's), its names; shown by [`NEW`].
pub fn message_check(message: &str, trailers: &[(String, String)], author: &crate::commit::Person, rules: &Rules<'_>) -> Vec<Finding> {
    let commit = Commit { id: NEW.to_string(), author: author.clone(), message: message.to_string(), ..Commit::default() };
    one(&Read { commit, trailers: trailers.to_vec(), patch: String::new(), shaped: true, noted: false, kept: Vec::new() }, rules, &[], false)
}

/// The id a staged change is shown by (the pre-commit hook's).
pub const STAGED: &str = "staged";

/// A staged change before its commit is made (the pre-commit hook): its added lines' names, shown by [`STAGED`].
pub fn staged_check(patch: &str, rules: &Rules<'_>) -> Vec<Finding> {
    let mut found = Vec::new();
    for added in commit::added_lines(patch) {
        for (_, rule) in rules.list.find(&added.text) {
            found.push(Finding { commit: STAGED.to_string(), place: Place::File { path: added.path.clone(), line: added.line }, rule });
        }
    }
    found
}

/// The id a file's text is shown by (`--file`: an issue's report before it is posted).
pub const FILE: &str = "file";

/// A file's text before it goes out (`--file`, an issue's report): its lines' names, every line read (a `#` line is a
/// Markdown heading there, never a comment), shown by [`FILE`], each at its line as a message's.
pub fn file_check(text: &str, rules: &Rules<'_>) -> Vec<Finding> {
    rules.list.find(text).into_iter().map(|(line, rule)| Finding { commit: FILE.to_string(), place: Place::Message { line }, rule }).collect()
}

/// Where the binary finds the list and the mailmap (`git config`), and the emails of commits made by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub list: String,
    pub mailmap: String,
    pub by_hand: Vec<String>,
}

/// The config keys: the list's path, the mailmap's path, and each email a commit by hand is authored by (multi-valued).
pub const LIST_KEY: &str = "cratarr.privacyList";
pub const MAILMAP_KEY: &str = "cratarr.privacyMailmap";
pub const BY_HAND_KEY: &str = "cratarr.privacyByHand";

/// The settings from `get` (one key's values); none of the list or the mailmap fails closed, the check never passing
/// unconfigured.
pub fn settings(get: &dyn Fn(&str) -> Vec<String>) -> Result<Settings, String> {
    // git config's last value wins, as git reads it.
    let one = |key: &str| get(key).into_iter().rfind(|v| !v.trim().is_empty());
    let list = one(LIST_KEY).ok_or("no privacy list configured")?;
    let mailmap = one(MAILMAP_KEY).ok_or("no privacy mailmap configured")?;
    Ok(Settings { list, mailmap, by_hand: get(BY_HAND_KEY) })
}

/// The findings the repository keeps (`scripts/privacy-known`), by commit: a line a landed commit's full id (as git prints
/// it), the id of a rule that came after it and why; `#` comments and blank lines skipped. Only a shape or range rule's
/// finding is kept ([`Read::kept`]), never a name's or an identity's. A line in another form is refused by its number, so
/// a list read wrong makes no check.
pub fn known(text: &str) -> Result<HashMap<String, Vec<String>>, usize> {
    let mut kept: HashMap<String, Vec<String>> = HashMap::new();
    for (i, line) in text.lines().map(str::trim).enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (id, rule) = kept_line(line).ok_or(i + 1)?;
        kept.entry(id.to_string()).or_default().push(rule.to_string());
    }
    Ok(kept)
}

/// A kept line's commit and rule: a full id (40 or 64 lowercase hex digits, as git prints it), a rule's id, then why.
fn kept_line(line: &str) -> Option<(&str, &str)> {
    let (id, rest) = line.split_once(char::is_whitespace)?;
    let (rule, why) = rest.trim_start().split_once(char::is_whitespace)?;
    let full = matches!(id.len(), 40 | 64) && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    (full && !why.trim().is_empty()).then_some((id, rule))
}
