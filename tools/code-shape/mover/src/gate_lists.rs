//! What the gate's lists need to follow a move (0.20's gate changes: moves keep every list): each whole file moved, each
//! function of a cut file to the file holding it after, and each cut file with the files its code went to. Written as
//! the arguments of the lists' own steps (`scripts/gate/complexity.mjs move`, `scripts/gate/lists.mjs move clones`,
//! `move asserts` and `split clones`), which a dry run runs before the ratchet and the clone check on its tree.

use std::collections::BTreeMap;

use ra_ap_syntax::{AstNode, Edition, SourceFile, ast};

use crate::tree::{File, Tree};

/// The lists' moves, by workspace paths.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct GateLists {
    /// Whole files moved: from, to.
    pub files: Vec<(String, String)>,
    /// A cut file's functions (`<file>#<name>`, the complexity list's name) to the file holding them after.
    pub functions: Vec<(String, String)>,
    /// A cut file and the files its code went to.
    pub splits: Vec<(String, Vec<String>)>,
}

/// The listed functions of each file before the move, by Clippy's report (`scored`): each one's name, as the
/// complexity list gives it, and where it starts.
pub type Scored = BTreeMap<String, Vec<(String, usize)>>;

/// The functions the complexity list holds (over its limit, 15) by Clippy's cognitive_complexity report of the tree before
/// the move (cargo's JSON lines; the gate's `.gate/complexity/server.json`), per file from the workspace's root: each one
/// by the source Clippy marks (a `fn`'s name, a closure's head) and its first byte, in the order of its line, as
/// `scripts/gate/complexity.mjs` numbers them. Each function once, though Clippy reports a crate's for each target.
pub fn scored(report: &str) -> Scored {
    let mut found: BTreeMap<String, BTreeMap<(u64, String), usize>> = BTreeMap::new();
    for line in report.lines().filter(|l| l.starts_with('{')) {
        let Ok(m) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let message = &m["message"];
        if message["code"]["code"] != "clippy::cognitive_complexity" {
            continue;
        }
        let score = message["message"].as_str().and_then(|t| t.split_once('(')?.1.split_once('/')?.0.parse::<u32>().ok());
        let spans = message["spans"].as_array().map(Vec::as_slice).unwrap_or_default();
        let Some(span) = spans.iter().find(|s| s["is_primary"] == true).or(spans.first()) else { continue };
        let (Some(file), Some(row), Some(at)) = (span["file_name"].as_str(), span["line_start"].as_u64(), span["byte_start"].as_u64()) else { continue };
        let text = &span["text"][0];
        let (Some(t), Some(from), Some(to)) = (text["text"].as_str(), text["highlight_start"].as_u64(), text["highlight_end"].as_u64()) else { continue };
        let name: String = t.chars().skip(from as usize - 1).take(to.saturating_sub(from) as usize).collect();
        if score.is_some_and(|s| s > 15) {
            found.entry(file.to_string()).or_default().insert((row, name), at as usize);
        }
    }
    found.into_iter().map(|(file, by)| (file, by.into_iter().map(|((_, name), at)| (name, at)).collect())).collect()
}

/// The lists' moves of `tree`'s placed files; a cut file's name in two pieces placed by `scored`'s lines.
pub fn follow(tree: &Tree, scored: &Scored) -> GateLists {
    let mut by_path: BTreeMap<&str, Vec<&File>> = BTreeMap::new();
    // A file the plan deletes is written nowhere: its lines stay, for the ratchet's check to judge.
    for file in tree.files.iter().filter(|(key, _)| !tree.gone.contains(*key)).map(|(_, f)| f) {
        by_path.entry(file.path.as_str()).or_default().push(file);
    }
    let mut out = GateLists::default();
    for (path, pieces) in by_path {
        let mut lands: Vec<&str> = pieces.iter().map(|f| f.new_path.as_str()).collect();
        lands.sort_unstable();
        lands.dedup();
        match lands[..] {
            [one] if one == path => {}
            // Every piece in one place: the file moved whole, its lines with it.
            [one] => out.files.push((path.to_string(), one.to_string())),
            _ => {
                out.functions.extend(cut(path, &pieces, scored.get(path).map(Vec::as_slice).unwrap_or_default()));
                out.splits.push((path.to_string(), lands.into_iter().filter(|l| *l != path).map(String::from).collect()));
            }
        }
    }
    out
}

/// A cut file's functions to the file holding them after, by the complexity list's names: a name held in one other file
/// goes there, its second and later (`name#2`) with it. A name held in two files cannot say which of them it is: the
/// list's functions of that name (`scored`, Clippy's before the move) each go to the piece holding where it starts,
/// numbered as the list numbers them; without them, it stays as listed, for the ratchet's check to judge.
fn cut(path: &str, pieces: &[&File], scored: &[(String, usize)]) -> Vec<(String, String)> {
    let mut names: BTreeMap<String, (usize, Vec<&str>)> = BTreeMap::new();
    for (name, at) in functions(&pieces[0].text) {
        let (count, lands) = names.entry(name).or_default();
        *count += 1;
        if let Some(piece) = pieces.iter().find(|p| p.holds(at))
            && !lands.contains(&piece.new_path.as_str())
        {
            lands.push(piece.new_path.as_str());
        }
    }
    let mut out = Vec::new();
    for (name, (count, lands)) in names {
        let [to] = lands[..] else {
            let listed = scored.iter().filter(|(n, _)| *n == name).enumerate();
            for (i, (_, at)) in listed {
                let Some(piece) = pieces.iter().find(|p| p.holds(*at)) else { continue };
                if piece.new_path != path {
                    let numbered = if i == 0 { name.clone() } else { format!("{name}#{}", i + 1) };
                    out.push((format!("{path}#{numbered}"), piece.new_path.clone()));
                }
            }
            continue;
        };
        if to == path {
            continue;
        }
        for n in 1..=count {
            let numbered = if n == 1 { name.clone() } else { format!("{name}#{n}") };
            out.push((format!("{path}#{numbered}"), to.to_string()));
        }
    }
    out
}

/// Each function in `text` by the complexity list's name for it, with where that name starts: a `fn` by its name, a
/// closure by its head (`|x|`), as Clippy marks them.
fn functions(text: &str) -> Vec<(String, usize)> {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let mut out = Vec::new();
    for node in file.syntax().descendants() {
        let named = match (ast::Fn::cast(node.clone()), ast::ClosureExpr::cast(node)) {
            (Some(f), _) => ast::HasName::name(&f).map(|n| n.syntax().clone()),
            (_, Some(c)) => c.param_list().map(|p| p.syntax().clone()),
            _ => None,
        };
        if let Some(n) = named {
            out.push((n.text().to_string(), usize::from(n.text_range().start())));
        }
    }
    out
}

impl GateLists {
    /// The tests the move writes beside a trait's file (`tests`: each tests' file and its text, `<stem>_tests.rs`, by
    /// [`crate::traits::tests_beside`]; `written`: the files written, the trait's among them, without its tests): a
    /// function listed to the trait's file that the tests' file holds and the trait's no longer does goes to the tests'
    /// file, and a cut file whose code went to the trait's file went to its tests' file too. A name both hold stays, for
    /// the ratchet's check to judge.
    pub fn beside(&mut self, tests: &BTreeMap<String, (String, String)>, written: &BTreeMap<String, String>) {
        for (tests_path, (host, tests_text)) in tests {
            let rest = written.get(host).map_or("", String::as_str);
            for (unit, to) in self.functions.iter_mut().filter(|(_, to)| to == host) {
                let Some((_, name)) = unit.split_once(".rs#") else { continue };
                let name = name.split('#').next().unwrap_or(name);
                if holds(tests_text, name) && !holds(rest, name) {
                    *to = tests_path.clone();
                }
            }
            for (_, lands) in self.splits.iter_mut().filter(|(_, lands)| lands.contains(host) && !lands.contains(tests_path)) {
                lands.push(tests_path.clone());
                lands.sort();
            }
        }
    }

    /// Each step's arguments after `node`, its paths from the repository's root (`prefix`, the workspace's path there
    /// with its slash); `report` is jscpd's report a split's pairs are measured by. None when nothing moved.
    pub fn args(&self, prefix: &str, report: &str) -> Vec<Vec<String>> {
        let at = |path: &str| format!("{prefix}{path}");
        let pairs = |moves: &[(String, String)]| moves.iter().flat_map(|(from, to)| [at(from.as_str()), at(to.as_str())]).collect::<Vec<_>>();
        let step = |head: &[&str], rest: Vec<String>| head.iter().map(|s| s.to_string()).chain(rest).collect::<Vec<_>>();
        let mut out = Vec::new();
        let complexity = [pairs(&self.files), pairs(&self.functions)].concat();
        if !complexity.is_empty() {
            out.push(step(&["scripts/gate/complexity.mjs", "move", "complexity.txt"], complexity.clone()));
            // The asserts record's helpers follow as the complexity list's functions do (test-asserts.txt; asserts.mjs).
            out.push(step(&["scripts/gate/lists.mjs", "move", "asserts", "test-asserts.txt"], complexity));
        }
        if !self.files.is_empty() {
            out.push(step(&["scripts/gate/lists.mjs", "move", "clones", "clones.txt"], pairs(&self.files)));
        }
        for (from, to) in &self.splits {
            let files = std::iter::once(from).chain(to).map(|p| at(p.as_str())).collect();
            out.push(step(&["scripts/gate/lists.mjs", "split", "clones", report, "clones.txt"], files));
        }
        out
    }
}

/// Whether `text` holds the function the complexity list names `name`: a `fn` by its name, a closure by its head.
fn holds(text: &str, name: &str) -> bool {
    if name.starts_with('|') {
        return text.contains(name);
    }
    text.contains(&format!("fn {name}(")) || text.contains(&format!("fn {name}<"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_arguments_name_their_paths_from_the_repositorys_root() {
        let lists = GateLists {
            files: vec![("crates/a/src/x.rs".into(), "crates/b/src/x.rs".into())],
            functions: vec![("crates/a/src/y.rs#go".into(), "crates/b/src/y.rs".into())],
            splits: vec![("crates/a/src/y.rs".into(), vec!["crates/b/src/y.rs".into()])],
        };
        let line = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(
            lists.args("server/", "jscpd.json"),
            [
                line(
                    "scripts/gate/complexity.mjs move complexity.txt server/crates/a/src/x.rs server/crates/b/src/x.rs \
                     server/crates/a/src/y.rs#go server/crates/b/src/y.rs"
                ),
                line(
                    "scripts/gate/lists.mjs move asserts test-asserts.txt server/crates/a/src/x.rs server/crates/b/src/x.rs \
                     server/crates/a/src/y.rs#go server/crates/b/src/y.rs"
                ),
                line("scripts/gate/lists.mjs move clones clones.txt server/crates/a/src/x.rs server/crates/b/src/x.rs"),
                line("scripts/gate/lists.mjs split clones jscpd.json clones.txt server/crates/a/src/y.rs server/crates/b/src/y.rs"),
            ]
        );
        assert!(GateLists::default().args("server/", "jscpd.json").is_empty(), "nothing moved, no step");
    }
}
