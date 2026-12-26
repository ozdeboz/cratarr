//! A commit as git gives it, read from git's own output by pure parsers: `git log`'s records, `git interpret-trailers
//! --parse`'s trailers, and `git diff-tree -p -U0 --first-parent --root`'s patch (the lines a commit adds, the paths it
//! changes, the tests it adds or changes). The binary runs git; these read what it printed.

/// An author or committer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Person {
    pub name: String,
    pub email: String,
}

/// One commit's record.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    pub author: Person,
    pub committer: Person,
    pub message: String,
}

/// `git var GIT_AUTHOR_IDENT`'s `Name <email> time zone` as a person; the commit-msg hook's author, its commit not made yet.
pub fn parse_ident(text: &str) -> Person {
    let (name, rest) = text.split_once('<').unwrap_or((text, ""));
    let email = rest.split_once('>').map_or(rest, |(email, _)| email);
    Person { name: name.trim().to_string(), email: email.trim().to_string() }
}

/// `git log`'s format for [`parse_log`]: the fields split by NUL, each record ended by RS.
pub const LOG_FORMAT: &str = "%H%x00%P%x00%an%x00%ae%x00%cn%x00%ce%x00%B%x1e";

/// The records of `git log --format=LOG_FORMAT`, in its order.
pub fn parse_log(text: &str) -> Vec<Commit> {
    let person = |name: &str, email: &str| Person { name: name.to_string(), email: email.to_string() };
    text.split('\x1e')
        .map(|record| record.trim_start_matches('\n'))
        .filter(|record| !record.trim().is_empty())
        .filter_map(|record| {
            let f: Vec<&str> = record.splitn(7, '\0').collect();
            let [id, parents, an, ae, cn, ce, message] = f[..] else { return None };
            Some(Commit {
                id: id.to_string(),
                parents: parents.split_whitespace().map(str::to_string).collect(),
                author: person(an, ae),
                committer: person(cn, ce),
                message: message.to_string(),
            })
        })
        .collect()
}

/// `git interpret-trailers --parse`'s lines, `Key: value` each, as (key, value).
pub fn parse_trailers(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| line.split_once(": "))
        .filter(|(key, _)| !key.is_empty() && !key.contains(char::is_whitespace))
        .map(|(key, value)| (key.to_string(), value.trim().to_string()))
        .collect()
}

/// A line a commit adds: its file, its line number in the file after the commit, its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    pub path: String,
    pub line: usize,
    pub text: String,
}

/// A patch's lines as they stand in it: a file's start, a hunk's header (its context), an added line, or
/// another (a file header, a removed line, a binary note).
enum PatchLine<'a> {
    File,
    Hunk { context: &'a str },
    Added(&'a str),
    Other,
}

/// Each line of a patch read in place, with the file it is in (the new side's path; none for a file deleted) and, for an
/// added line, its number after the change.
fn walk(patch: &str) -> Vec<(Option<String>, usize, PatchLine<'_>)> {
    let (mut path, mut at, mut in_hunk) = (None, 0, false);
    let mut out = Vec::new();
    for line in patch.lines() {
        let read = if line.starts_with("diff --git ") {
            (path, in_hunk) = (None, false);
            PatchLine::File
        } else if let Some(rest) = line.strip_prefix("@@ ") {
            in_hunk = true;
            let (ranges, context) = rest.split_once(" @@").unwrap_or((rest, ""));
            let new = ranges.split_whitespace().find_map(|r| r.strip_prefix('+')).unwrap_or("0");
            let start = new.split(',').next().and_then(|n| n.parse().ok()).unwrap_or(0);
            at = start;
            PatchLine::Hunk { context: context.trim() }
        } else if in_hunk && let Some(text) = line.strip_prefix('+') {
            at += 1;
            out.push((path.clone(), at - 1, PatchLine::Added(text)));
            continue;
        } else {
            if !in_hunk && let Some(p) = line.strip_prefix("+++ ") {
                path = p.strip_prefix("b/").map(str::to_string);
            }
            if in_hunk && line.starts_with(' ') {
                at += 1;
            }
            PatchLine::Other
        };
        out.push((path.clone(), at, read));
    }
    out
}

/// The lines a patch adds, each with its file and its line after the change.
pub fn added_lines(patch: &str) -> Vec<Added> {
    walk(patch)
        .into_iter()
        .filter_map(|(path, line, read)| match (path, read) {
            (Some(path), PatchLine::Added(text)) => Some(Added { path, line, text: text.to_string() }),
            _ => None,
        })
        .collect()
}

/// The paths a patch changes, added, changed, deleted or binary, each once, in the patch's order (the new side's name).
pub fn paths(patch: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in patch.lines() {
        let Some(names) = line.strip_prefix("diff --git ") else { continue };
        let Some((_, path)) = names.rsplit_once(" b/") else { continue };
        if !out.iter().any(|p| p == path) {
            out.push(path.to_string());
        }
    }
    out
}

/// A function's name (Rust's `fn`, Kotlin's `fun`) or a page test's title in a line.
static TEST_NAME: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r#"\b(?:fn|fun)\s+(\w+)|\b(?:test|it)\(\s*['"`]([^'"`]+)['"`]"#).expect("the test name pattern compiles")
});

/// The tests a patch adds or changes, each once: a function named on an added line or in a hunk's header (Rust's `fn`,
/// Kotlin's `fun`), and a page test's title (`test('...'` or `it('...'`).
pub fn tests_named(patch: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (_, _, read) in walk(patch) {
        let text = match read {
            PatchLine::Hunk { context, .. } => context,
            PatchLine::Added(text) => text,
            PatchLine::File | PatchLine::Other => continue,
        };
        for c in TEST_NAME.captures_iter(text) {
            let name = c.get(1).or_else(|| c.get(2)).map_or("", |m| m.as_str());
            if !name.is_empty() && !out.iter().any(|n| n == name) {
                out.push(name.to_string());
            }
        }
    }
    out
}
