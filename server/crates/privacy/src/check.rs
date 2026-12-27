//! The checks over a range, each a step of the gate: [`check`], a commit's identities, its attribution, and the names in its
//! message and added lines, which only a machine holding the list can answer; and [`commits`], a commit's form, its tests and its
//! release note, which read nothing private. The form and the attribution are read of the commits after the baseline, the bug
//! register's rules of those after its own start. Pure: the binary reads git and hands each commit here as [`Read`].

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

/// What the check reads its rules from: the name list, the mailmap, the emails a commit made by hand is authored by, and those
/// of authors taken in from outside, whose commits are asked for no attribution.
pub struct Rules<'a> {
    pub list: &'a NameList,
    pub mailmap: &'a Mailmap,
    pub by_hand: &'a [String],
    pub outside: &'a [String],
}

/// The rules asked of the project's own commits alone: the release note, which whoever takes a proposal in writes.
fn ours_alone(rule: &Rule) -> bool {
    matches!(rule, Rule::NoNote | Rule::FixNoFragment)
}

/// The commit rules' findings, a range's commits oldest first: for each its message's form, then the range's rules'. `ours`: on
/// a machine of the project's, where [`ours_alone`]'s rules are asked too. A commit whose parent isn't there is a snapshot (a
/// release's one commit, in a public clone), no change with a test: its form alone is read. A finding the repository keeps on
/// a commit is left out.
pub fn commits(range: &[Read], ours: bool) -> Vec<Finding> {
    let reds = red_findings(range);
    let mut found = Vec::new();
    for (i, read) in range.iter().enumerate() {
        if read.shaped {
            found.extend(form(&read.commit.id, &read.commit.message));
        }
        if read.commit.parents.is_empty() {
            continue;
        }
        let asked = reds.get(&i).into_iter().flatten().filter(|rule| ours || !ours_alone(rule));
        found.extend(asked.map(|rule| Finding { commit: read.commit.id.clone(), place: Place::Message { line: 0 }, rule: rule.clone() }));
    }
    let kept: HashMap<&str, &Read> = range.iter().map(|r| (r.commit.id.as_str(), r)).collect();
    found.retain(|f| !kept.get(f.commit.as_str()).is_some_and(|read| read.keeps(&f.rule)));
    found
}

/// A message's form, its subject's findings on line 1, the blank line's on 2.
fn form(commit: &str, message: &str) -> Vec<Finding> {
    let line = |rule: &Rule| if *rule == Rule::NoBlankLine { 2 } else { 1 };
    shape::message(message).into_iter().map(|rule| Finding { commit: commit.to_string(), place: Place::Message { line: line(&rule) }, rule }).collect()
}

/// A range's private findings, its commits oldest first; for each commit its author, its committer, its attribution, its
/// message's names, then its files'.
pub fn check(range: &[Read], rules: &Rules<'_>) -> Vec<Finding> {
    range.iter().flat_map(|read| one(read, rules, true)).collect()
}

/// One commit's private findings in order: its author, its committer (where it has one yet), its attribution when shaped, its
/// message's names, its added lines'.
fn one(read: &Read, rules: &Rules<'_>, committed: bool) -> Vec<Finding> {
    let c = &read.commit;
    let mut found = Vec::new();
    let mut at = |place: Place, rule: Rule| found.push(Finding { commit: c.id.clone(), place, rule });
    if !rules.mailmap.allows(&c.author.name, &c.author.email) {
        at(Place::Author, Rule::Identity);
    }
    if committed && !rules.mailmap.allows(&c.committer.name, &c.committer.email) {
        at(Place::Committer, Rule::Identity);
    }
    // An attribution finding the repository keeps on this commit is left out; a name's or an identity's never is.
    if read.shaped {
        for rule in attribution_of(read, rules).into_iter().filter(|rule| !read.keeps(rule)) {
            at(Place::Message { line: 0 }, rule);
        }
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

/// A commit's attribution findings; none of an author taken in from outside, whose tools leave what lines they leave.
fn attribution_of(read: &Read, rules: &Rules<'_>) -> Vec<Rule> {
    let one_of = |emails: &[String]| emails.iter().any(|e| e.eq_ignore_ascii_case(&read.commit.author.email));
    if one_of(rules.outside) {
        return Vec::new();
    }
    let trailers: Vec<(&str, &str)> = read.trailers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    shape::attribution(&trailers, one_of(rules.by_hand)).into_iter().map(Rule::Attribution).collect()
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
/// attribution, its names; shown by [`NEW`].
pub fn message_check(message: &str, trailers: &[(String, String)], author: &crate::commit::Person, rules: &Rules<'_>) -> Vec<Finding> {
    let commit = Commit { id: NEW.to_string(), author: author.clone(), message: message.to_string(), ..Commit::default() };
    one(&Read { commit, trailers: trailers.to_vec(), patch: String::new(), shaped: true, noted: false, kept: Vec::new() }, rules, false)
}

/// One message's form before its commit is made (the commit-msg hook), shown by [`NEW`]: not Red-Test, which reads the change.
pub fn message_form(message: &str) -> Vec<Finding> {
    form(NEW, message)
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

/// Where the binary finds the list and the mailmap (`git config`), the emails of commits made by hand, and those of authors
/// taken in from outside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub list: String,
    pub mailmap: String,
    pub by_hand: Vec<String>,
    pub outside: Vec<String>,
}

/// The config keys: the list's path, the mailmap's path, each email a commit by hand is authored by, and each author's taken in
/// from outside (both multi-valued).
pub const LIST_KEY: &str = "cratarr.privacyList";
pub const MAILMAP_KEY: &str = "cratarr.privacyMailmap";
pub const BY_HAND_KEY: &str = "cratarr.privacyByHand";
pub const OUTSIDE_KEY: &str = "cratarr.privacyOutside";

/// The settings from `get` (one key's values); none where neither the list nor the mailmap is named, the check then being another
/// machine's to make. One without the other fails closed: a machine that holds the list never passes for one that doesn't.
pub fn settings(get: &dyn Fn(&str) -> Vec<String>) -> Result<Option<Settings>, String> {
    // git config's last value wins, as git reads it.
    let one = |key: &str| get(key).into_iter().rfind(|v| !v.trim().is_empty());
    let (list, mailmap) = (one(LIST_KEY), one(MAILMAP_KEY));
    if list.is_none() && mailmap.is_none() {
        return Ok(None);
    }
    let list = list.ok_or("no privacy list configured")?;
    let mailmap = mailmap.ok_or("no privacy mailmap configured")?;
    Ok(Some(Settings { list, mailmap, by_hand: get(BY_HAND_KEY), outside: get(OUTSIDE_KEY) }))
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
