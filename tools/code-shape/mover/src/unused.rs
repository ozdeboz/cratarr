//! The uses the move leaves unread, and what each becomes ([`crate::imports`]). Two checks are read: every target with the
//! crates' test helpers on, where a library is compiled twice (for the crates above, and for its own tests), and the
//! production build. A build compiling more reads more, so who still reads a name follows from which of them say it is
//! unused ([`verdict`]): one nothing reads goes, one only the tests or the test helpers read takes their gate. The name
//! stays where it is written, as its readers may have it through a `use super::*` or in a file the move did not write.
//! A use is judged and rewritten whole, once ([`rewritten`]): a build says its names unread in more than one warning, a
//! trait only type-checking finds unread apart from the others.

use std::collections::{BTreeMap, BTreeSet};

use ra_ap_syntax::{AstNode, Edition, SourceFile, SyntaxKind, SyntaxNode, TextRange, ast};
use serde_json::Value;

use crate::imports::{Fix, compiler_messages};
use crate::vis::OPENED as HELPERS;

/// The gate of what the tests alone read.
const TESTS: &str = "#[cfg(test)]";

/// A leaf's place: its file and bytes.
type Place = (String, usize, usize);

/// One warning of unused imports: names of one use one build leaves unread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub file: String,
    pub spans: Vec<(usize, usize)>,
    /// Whether a library or a binary says it, which is compiled for its own tests too.
    pub twice: bool,
}

/// What becomes of a name a build leaves unread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    /// Nothing reads it.
    Goes,
    /// The crate's own tests alone read it.
    Tests,
    /// The test helpers read it, for the crates above.
    Helpers,
}

impl Verdict {
    /// Who reads it, for the report.
    pub fn who(self) -> &'static str {
        match self {
            Verdict::Goes => "nothing",
            Verdict::Tests => "the tests",
            Verdict::Helpers => "the test helpers",
        }
    }

    fn gate(self) -> Option<&'static str> {
        match self {
            Verdict::Goes => None,
            Verdict::Tests => Some(TESTS),
            Verdict::Helpers => Some(HELPERS),
        }
    }
}

/// The unused imports cargo's JSON output `stdout` says in the files `written`, a warning per build saying it.
pub fn warnings(stdout: &str, written: &BTreeSet<String>) -> Vec<Warning> {
    let read = stdout.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok());
    read.filter(|v| v["reason"] == "compiler-message" && v["message"]["code"]["code"] == "unused_imports")
        .filter_map(|v| {
            let message = &v["message"];
            let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
            let spans: Vec<Value> = list(&message["spans"]).into_iter().filter(|s| s["is_primary"] == true).collect();
            let file = spans.first()?["file_name"].as_str()?.replace('\\', "/");
            let at = |s: &Value| Some((s["byte_start"].as_u64()? as usize, s["byte_end"].as_u64()? as usize));
            let own = ["test", "example", "bench", "custom-build"];
            let library = !list(&v["target"]["kind"]).iter().any(|k| own.contains(&k.as_str().unwrap_or_default()));
            Some(Warning {
                spans: spans.iter().filter_map(at).collect(),
                twice: library && v["target"]["test"] != false,
                file,
            })
        })
        .filter(|w| written.contains(&w.file))
        .collect()
}

/// What becomes of a name: whether the production build leaves it unread, how many times the check of every target says so
/// (the library for the crates above and the library for its tests, each once), and whether the helpers' build would say
/// it ([`helpers_say`]). The tests' build compiles all the helpers' does, and that all production does: a name it leaves
/// unread, the others compiling it do too. So said twice, nothing reads it; once by a library that production compiles,
/// its tests do, and never, the helpers. Once where production does not compile it: by the helpers' build, the tests read
/// it and the helpers do not; else by the tests', and nothing reads it. What a check does not say means that only where
/// it read every crate (`whole`: every target's, production's), not where a crate that stopped it hid those above: none
/// then, for a later round.
pub fn verdict(production: bool, said: usize, helpers: bool, whole: (bool, bool)) -> Option<Verdict> {
    match (production, said) {
        (true, 0) => whole.0.then_some(Verdict::Helpers),
        (true, 1) => Some(Verdict::Tests),
        (false, 1) if helpers => Some(Verdict::Tests),
        (false, 1) => whole.1.then_some(Verdict::Goes),
        _ => Some(Verdict::Goes),
    }
}

/// The edits `every` target's check and the `production` build's ask for, `text` giving a file's: each use a warning
/// names, rewritten once for all its names judged ([`rewritten`]). With them, a line for each use given a gate, and for
/// each name found in no use. `whole`, whether each check read every crate ([`verdict`]): a name not to be judged yet is
/// left for a later round.
pub fn edits(every: &[Warning], production: &[Warning], whole: (bool, bool), text: &dyn Fn(&str) -> Result<String, String>) -> Result<(BTreeSet<Fix>, Vec<String>), String> {
    let mut said: BTreeMap<Place, usize> = BTreeMap::new();
    let mut own_tests: BTreeSet<Place> = BTreeSet::new();
    let mut names: BTreeMap<&str, BTreeSet<(usize, usize)>> = BTreeMap::new();
    for w in every.iter().chain(production) {
        names.entry(&w.file).or_default().extend(&w.spans);
    }
    for w in every {
        for &(s, e) in &w.spans {
            let place = (w.file.clone(), s, e);
            if w.twice {
                *said.entry(place).or_default() += 1;
            } else {
                own_tests.insert(place);
            }
        }
    }
    let unread: BTreeSet<Place> = production.iter().flat_map(|w| w.spans.iter().map(|&(s, e)| (w.file.clone(), s, e))).collect();
    let (mut fixes, mut lines) = (BTreeSet::new(), Vec::new());
    for (file, spans) in names {
        let source = text(file)?;
        let root = SourceFile::parse(&source, Edition::Edition2024).tree();
        let judge = |(s, e): (usize, usize)| {
            let place = (file.to_string(), s, e);
            if own_tests.contains(&place) && !said.contains_key(&place) {
                return Some(Verdict::Goes);
            }
            verdict(unread.contains(&place), said.get(&place).copied().unwrap_or(0), helpers_say(root.syntax(), s, e), whole)
        };
        let mut judged: BTreeMap<(usize, usize), Verdict> = spans.into_iter().filter_map(|at| Some((at, judge(at)?))).collect();
        for item in root.syntax().descendants().filter_map(ast::Use::cast) {
            let Some(tree) = item.use_tree() else { continue };
            let mut all = Vec::new();
            leaves(&tree, "", &mut all);
            for l in &mut all {
                l.verdict = l.places.iter().filter_map(|at| judged.remove(at)).next();
            }
            let gated: Vec<&str> = all.iter().filter(|l| l.verdict.is_some_and(|v| v != Verdict::Goes)).map(|l| l.last.as_str()).collect();
            if !gated.is_empty() {
                lines.push(format!("{file}\tgated\t{}", gated.join(", ")));
            }
            fixes.extend(rewritten(&item, &tree, &all, &source).into_iter().map(|(s, e, new)| (file.to_string(), s, e, new)));
        }
        lines.extend(judged.keys().map(|&(s, e)| format!("{file}\tleft\t{}: in no use read here", source.get(s..e).unwrap_or_default())));
    }
    Ok((fixes, lines))
}

/// Whether the helpers' build says of what stands at `s..e` that it is unread: under the test helpers' gate, its own or
/// one around it in its file, and neither under the tests' own nor in a module saying nothing of unused imports outside
/// the tests (`#![cfg_attr(not(test), allow(.., unused_imports))]`, as the server's testing modules have). There the one
/// build saying it is the tests' (census 13g: six uses given the tests' gate again each round).
fn helpers_say(root: &SyntaxNode, s: usize, e: usize) -> bool {
    let (Ok(s), Ok(e)) = (u32::try_from(s), u32::try_from(e)) else { return false };
    let range = TextRange::new(s.into(), e.into());
    if !root.text_range().contains_range(range) {
        return false;
    }
    let attrs: Vec<ast::Attr> = root.covering_element(range).ancestors().filter_map(ast::AnyHasAttrs::cast).flat_map(|x| ast::HasAttrs::attrs(&x).collect::<Vec<_>>()).collect();
    attrs.iter().any(|a| is(a, HELPERS)) && !attrs.iter().any(|a| is(a, TESTS) || mutes(a))
}

/// Whether `attr` allows unused imports where the tests are not compiled.
fn mutes(attr: &ast::Attr) -> bool {
    let text = bare(&attr.syntax().text().to_string());
    let allowed = text.split_once("cfg_attr(not(test),allow(").and_then(|(_, rest)| rest.split_once(')')).map(|(list, _)| list);
    allowed.is_some_and(|list| list.split(',').any(|lint| ["unused_imports", "unused", "warnings"].contains(&lint)))
}

/// A text without its spaces and line breaks.
fn bare(text: &str) -> String {
    text.split_whitespace().collect()
}

/// Whether `attr` is `gate`, however spaced.
fn is(attr: &ast::Attr, gate: &str) -> bool {
    bare(&attr.syntax().text().to_string()) == bare(gate)
}

/// A use's leaf: its tree, its places (its path's, and its whole tree's with a rename), what it is under, its last name
/// (a rename or `*` with it), and what becomes of it; none, it stays.
struct Leaf {
    tree: ast::UseTree,
    places: [(usize, usize); 2],
    under: String,
    last: String,
    verdict: Option<Verdict>,
}

/// The bytes a node covers.
fn range(n: &SyntaxNode) -> (usize, usize) {
    (usize::from(n.text_range().start()), usize::from(n.text_range().end()))
}

/// The leaves of the use tree `tree` standing under the path `under`, in order.
fn leaves(tree: &ast::UseTree, under: &str, out: &mut Vec<Leaf>) {
    let join = |b: &str| match (under.is_empty(), b.is_empty()) {
        (true, _) => b.to_string(),
        (_, true) => under.to_string(),
        _ => format!("{under}::{b}"),
    };
    let path = tree.path();
    let own = path.as_ref().map(|p| p.syntax().text().to_string()).unwrap_or_default();
    if let Some(list) = tree.use_tree_list() {
        let under = join(&own);
        list.use_trees().for_each(|t| leaves(&t, &under, out));
        return;
    }
    let whole = range(tree.syntax());
    let at = path.as_ref().map_or(whole, |p| range(p.syntax()));
    let (under, last) = if tree.star_token().is_some() {
        (join(&own), "*".to_string())
    } else {
        let head = path.as_ref().and_then(|p| p.qualifier()).map(|q| q.syntax().text().to_string()).unwrap_or_default();
        let last = path.as_ref().and_then(|p| p.segment()).map(|s| s.syntax().text().to_string()).unwrap_or_default();
        let rename = tree.rename().map(|r| format!(" {}", r.syntax().text())).unwrap_or_default();
        (join(&head), format!("{last}{rename}"))
    };
    out.push(Leaf { tree: tree.clone(), places: [at, whole], under, last, verdict: None });
}

/// Whether nothing of the use tree `tree` stays: every leaf of it is `gone`.
fn all_gone(tree: &ast::UseTree, gone: &dyn Fn(&ast::UseTree) -> bool) -> bool {
    match tree.use_tree_list() {
        Some(list) => list.use_trees().count() > 0 && list.use_trees().all(|t| all_gone(&t, gone)),
        None => gone(tree),
    }
}

/// The bytes to take out of the use tree `tree`, part of which stays, for its `gone` leaves to go: each with the comma
/// beside it, and the braces that would hold one name alone.
fn cut_out(tree: &ast::UseTree, gone: &dyn Fn(&ast::UseTree) -> bool, out: &mut Vec<(usize, usize)>) {
    let Some(list) = tree.use_tree_list() else { return };
    let all: Vec<ast::UseTree> = list.use_trees().collect();
    let kept: Vec<usize> = (0..all.len()).filter(|&i| !all_gone(&all[i], gone)).collect();
    let at = |i: usize| range(all[i].syntax());
    kept.iter().for_each(|&i| cut_out(&all[i], gone, out));
    let Some(&last) = kept.last().filter(|_| kept.len() < all.len()) else { return };
    let itself = |t: &ast::UseTree| t.path().is_some_and(|p| p.syntax().text() == "self");
    if kept.len() == 1 && !itself(&all[last]) {
        out.extend([(range(list.syntax()).0, at(last).0), (at(last).1, range(list.syntax()).1)]);
        return;
    }
    out.extend((0..last).filter(|i| !kept.contains(i)).map(|i| (at(i).0, at(i + 1).0)));
    if last + 1 < all.len() {
        out.push((at(last).1, at(all.len() - 1).1));
    }
}

/// The edits (bytes and their new text) making the use `item`, of the tree `tree`, what its leaves `all` were judged: the
/// names that go out of it, and each gate's on a line of their own before it, the names of one path together, with the
/// use's own attributes and visibility. Where all of it goes, its line does; where all of it takes one gate, that stands
/// above it, in the place of the wider one it had. None where all of it stays.
fn rewritten(item: &ast::Use, tree: &ast::UseTree, all: &[Leaf], source: &str) -> Vec<(usize, usize, String)> {
    let gone = |t: &ast::UseTree| all.iter().any(|l| l.verdict.is_some() && l.tree == *t);
    let gates: BTreeSet<Verdict> = all.iter().filter_map(|l| l.verdict).filter(|v| *v != Verdict::Goes).collect();
    let attrs: Vec<ast::Attr> = ast::HasAttrs::attrs(item).collect();
    let visibility = ast::HasVisibility::visibility(item);
    let end = range(item.syntax()).1;
    let word = visibility.as_ref().map(|v| range(v.syntax()).0).or_else(|| item.use_token().map(|t| usize::from(t.text_range().start())));
    let Some(word) = word.filter(|_| all.iter().any(|l| l.verdict.is_some())) else { return Vec::new() };
    let start = attrs.first().map_or(word, |a| range(a.syntax()).0);
    // Its doc comment goes with it, and stays with what of it stays.
    let docs = item.syntax().children().find(|n| n.kind() == SyntaxKind::DOC_COMMENT).map(|n| range(&n).0);
    let top = docs.map_or(start, |d| d.min(start));
    if let Some(gate) = gates.first().filter(|g| all.iter().all(|l| l.verdict == Some(**g))).and_then(|g| g.gate()) {
        let wider = attrs.iter().find(|a| is(a, HELPERS)).map(|a| range(a.syntax()));
        return vec![wider.map_or_else(|| (word, word, format!("{gate}\n")), |(s, e)| (s, e, gate.to_string()))];
    }
    let from = source[..start].rfind('\n').map_or(0, |i| i + 1);
    let indent = &source[from..start];
    let kept: String = attrs.iter().filter(|a| !is(a, HELPERS)).map(|a| format!("{}\n{indent}", a.syntax().text())).collect();
    let visibility = visibility.map(|v| format!("{} ", v.syntax().text())).unwrap_or_default();
    let mut lines = Vec::new();
    for verdict in &gates {
        let mut paths: Vec<(&str, Vec<&str>)> = Vec::new();
        for l in all.iter().filter(|l| l.verdict == Some(*verdict)) {
            match paths.iter_mut().find(|(under, _)| *under == l.under && !under.is_empty()) {
                Some((_, lasts)) => lasts.push(&l.last),
                None => paths.push((&l.under, vec![&l.last])),
            }
        }
        for (under, lasts) in paths {
            let names = match lasts[..] {
                [one] if one != "self" && !one.starts_with("self ") => one.to_string(),
                _ => format!("{{{}}}", lasts.join(", ")),
            };
            let path = if under.is_empty() { names } else { format!("{under}::{names}") };
            lines.push(format!("{}\n{indent}{kept}{visibility}use {path};", verdict.gate().unwrap_or_default()));
        }
    }
    let gated = lines.join(&format!("\n{indent}"));
    if all_gone(tree, &gone) {
        if !gated.is_empty() {
            return vec![(start, end, gated)];
        }
        // At its line's start, the line with it (an indented one's goes as the fixes are made, [`crate::imports`]).
        let line = source[..top].rfind('\n').map_or(0, |i| i + 1) == top && source[end..].starts_with('\n');
        return vec![(top, if line { end + 1 } else { end }, String::new())];
    }
    let mut out = Vec::new();
    cut_out(tree, &gone, &mut out);
    let above = (!gated.is_empty()).then(|| (top, top, format!("{gated}\n")));
    out.into_iter().map(|(s, e)| (s, e, String::new())).chain(above).collect()
}

/// Whether cargo's JSON output `stdout` holds a compiler's error other than an unused import its workspace denies: what
/// is said of the crate is then not to be judged.
pub fn failed(stdout: &str) -> bool {
    compiler_messages(stdout).any(|m| m["level"] == "error" && m["code"]["code"] != "unused_imports")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A warning of a target of the kind `kind` that it leaves `names` of `source` unread.
    fn said(kind: &str, source: &str, names: &[&str]) -> String {
        let at = |n: &str| (source.find(n).unwrap(), source.find(n).unwrap() + n.len());
        let spans: Vec<String> = names
            .iter()
            .map(|n| format!(r#"{{"file_name":"crates\\a\\src\\x.rs","byte_start":{},"byte_end":{},"is_primary":true}}"#, at(n).0, at(n).1))
            .collect();
        format!(
            r#"{{"reason":"compiler-message","target":{{"kind":["{kind}"],"test":true}},"message":{{"code":{{"code":"unused_imports"}},"level":"warning","spans":[{}],"children":[]}}}}"#,
            spans.join(",")
        )
    }

    /// `source` after the edits its checks' outputs ask for, and what is said.
    fn after(source: &str, every: &[&String], production: &[&String]) -> (String, Vec<String>) {
        let written: BTreeSet<String> = ["crates/a/src/x.rs".to_string()].into();
        let read = |l: &[&String]| warnings(&l.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n"), &written);
        let (fixes, lines) = edits(&read(every), &read(production), (true, true), &|_| Ok(source.to_string())).unwrap();
        let mut text = source.to_string();
        let mut floor = usize::MAX;
        for (_, s, e, new) in fixes.iter().rev() {
            assert!(*e <= floor, "no edit overlaps another: {fixes:?}");
            text.replace_range(*s..*e, new);
            floor = *s;
        }
        (text, lines)
    }

    /// `source` where nothing reads `names`, each said by a warning of its own.
    fn without(source: &str, names: &[&str]) -> String {
        let each: Vec<String> = names.iter().map(|n| said("lib", source, &[n])).collect();
        let (one, twice): (Vec<&String>, Vec<&String>) = (each.iter().collect(), each.iter().chain(&each).collect());
        after(source, &twice, &one).0
    }

    #[test]
    fn a_warning_is_read_by_its_file_its_names_and_its_target() {
        let source = "use a::B;\n";
        let written: BTreeSet<String> = ["crates/a/src/x.rs".to_string()].into();
        let read = |text: &str| warnings(text, &written).pop();
        let want = |twice| Some(Warning { file: "crates/a/src/x.rs".to_string(), spans: vec![(4, 8)], twice });
        assert_eq!(read(&said("lib", source, &["a::B"])), want(true));
        assert_eq!(read(&said("test", source, &["a::B"])), want(false), "a test target's own file is compiled once");
        assert_eq!(read(&said("lib", source, &["a::B"]).replace("unused_imports", "dead_code")), None);
        assert!(warnings(&said("lib", source, &["a::B"]), &BTreeSet::new()).is_empty(), "a file the move did not write");
    }

    #[test]
    fn a_name_goes_or_takes_its_readers_gate_by_which_builds_leave_it_unread() {
        let rows = [
            ("nothing reads it", (true, 2, false), Verdict::Goes),
            ("the tests read it", (true, 1, false), Verdict::Tests),
            ("the helpers read it", (true, 0, false), Verdict::Helpers),
            ("the helpers' own, unread", (false, 2, true), Verdict::Goes),
            ("the helpers' own, the tests alone reading it", (false, 1, true), Verdict::Tests),
            ("the tests' own, unread", (false, 1, false), Verdict::Goes),
        ];
        for (row, (production, said, helpers), want) in rows {
            assert_eq!(verdict(production, said, helpers, (true, true)), Some(want), "{row}");
        }
        // A check stopped before every crate was read: what it does not say, it may not have reached.
        assert_eq!(verdict(true, 0, false, (false, true)), None, "the helpers read it, or no target above was reached");
        assert_eq!(verdict(false, 1, false, (true, false)), None, "the tests' own, or production's not reached");
        assert_eq!(verdict(false, 2, false, (false, false)), Some(Verdict::Goes), "said by both, whatever stopped");
    }

    #[test]
    fn a_build_only_a_denied_unused_import_stops_has_not_failed() {
        let one = said("lib", "use a::B;\n", &["a::B"]);
        let denied = one.replace(r#""level":"warning""#, r#""level":"error""#);
        assert!(!failed(&denied), "a workspace denying the lint: what it says is what to judge");
        assert!(failed(&denied.replace("unused_imports", "E0425")), "a name missed");
        assert!(!failed(&one));
    }

    #[test]
    fn a_whole_use_takes_the_gate_above_it() {
        let source = "/// Doc.\npub(crate) use a::B;\nfn f() {}\n";
        let one = said("lib", source, &["a::B"]);
        let (text, lines) = after(source, &[&one], &[&one]);
        assert_eq!(text, "/// Doc.\n#[cfg(test)]\npub(crate) use a::B;\nfn f() {}\n");
        assert_eq!(lines, ["crates/a/src/x.rs\tgated\tB"]);
        assert_eq!(after(source, &[], &[&one]).0, "/// Doc.\n#[cfg(any(test, feature = \"test-utils\"))]\npub(crate) use a::B;\nfn f() {}\n");
        // A trait glob's, by its path alone.
        let source = "use lofty::prelude::*;\n";
        let one = said("lib", source, &["lofty::prelude"]);
        assert_eq!(after(source, &[&one], &[&one]).0, "#[cfg(test)]\nuse lofty::prelude::*;\n");
        // One a test target of its own says is that target's file's, compiled there alone.
        assert_eq!(after(source, &[&said("test", source, &["lofty::prelude"])], &[]).0, "");
    }

    #[test]
    fn names_nothing_reads_go_with_their_commas_and_the_braces_of_one_alone() {
        // A use, its unread names, and what is left of it.
        let rows: [(&str, &[&str], &str); 16] = [
            ("/// Its ceiling.\n/// Here.\n#[allow(x)]\npub(crate) use a::B;\nfn f() {}\n", &["a::B"], "fn f() {}\n"),
            ("fn e() {}\n\n    /// Its ceiling.\n    use a::{B, C};\nfn f() {}\n", &["C"], "fn e() {}\n\n    /// Its ceiling.\n    use a::B;\nfn f() {}\n"),
            ("// Why.\nuse a::B;\nfn f() {}\n", &["a::B"], "// Why.\nfn f() {}\n"),
            ("use lofty::prelude::*;\nfn f() {}\n", &["lofty::prelude"], "fn f() {}\n"),
            ("use a::{B, T};\n", &["B", "T"], ""),
            ("use a::{B, T};\n", &["T"], "use a::B;\n"),
            ("use a::{T, B};\n", &["T"], "use a::B;\n"),
            ("use a::{T as _, B};\n", &["T as _"], "use a::B;\n"),
            ("use a::{B, C, T};\n", &["T"], "use a::{B, C};\n"),
            ("use a::{B, T, C};\n", &["T"], "use a::{B, C};\n"),
            ("use a::{T, B, U, C, V, W};\n", &["T", "U", "V", "W"], "use a::{B, C};\n"),
            ("use a::{\n    B,\n    T,\n    C,\n};\n", &["T"], "use a::{\n    B,\n    C,\n};\n"),
            ("use a::{self, T};\n", &["T"], "use a::{self};\n"),
            ("use a::{self as x, T};\n", &["T"], "use a::{self as x};\n"),
            ("use a::{b::{T}, C, D};\n", &["T"], "use a::{C, D};\n"),
            ("use a::{b::{T, U}, C, D};\n", &["T", "D"], "use a::{b::U, C};\n"),
        ];
        for (source, names, left) in rows {
            assert_eq!(without(source, names), left, "{source}");
        }
    }

    #[test]
    fn names_others_still_read_stay_and_the_gated_stand_before_them() {
        let source = "    #[allow(x)]\n    use a::{b::{C as D, self}, E, F, G};\n";
        let (library, tests) = (said("lib", source, &["C as D", "self", "E", "G"]), said("lib", source, &["G"]));
        // The line pushed down takes its indent as the fixes are made ([`crate::imports`]).
        let want = "    #[cfg(test)]\n    #[allow(x)]\n    use a::b::{C as D, self};\n    #[cfg(test)]\n    #[allow(x)]\n    use a::E;\n#[allow(x)]\n    use a::F;\n";
        assert_eq!(after(source, &[&library, &tests], &[&library]).0, want, "and what nothing reads goes with them");
    }

    #[test]
    fn a_use_its_names_are_said_unread_of_apart_is_rewritten_once() {
        // Both the helpers', one said alone (census 13f: store's placement.rs).
        let source = "use s::{Library, Source};\n";
        let (first, second) = (said("lib", source, &["Library"]), said("lib", source, &["Source"]));
        assert_eq!(after(source, &[], &[&first, &second]).0, "#[cfg(any(test, feature = \"test-utils\"))]\nuse s::{Library, Source};\n");
        // One the tests', one the helpers', and one that stays.
        let source = "use a::{B, C, D};\n";
        let (built, helpers) = (said("lib", source, &["B", "C"]), said("lib", source, &["B"]));
        let want = "#[cfg(test)]\nuse a::B;\n#[cfg(any(test, feature = \"test-utils\"))]\nuse a::C;\nuse a::D;\n";
        assert_eq!(after(source, &[&helpers], &[&built]).0, want);
        // Its doc stays with what others still read.
        let source = "/// Doc.\nuse a::{B, C};\n";
        let one = said("lib", source, &["B"]);
        assert_eq!(after(source, &[&one], &[&one]).0, "#[cfg(test)]\nuse a::B;\n/// Doc.\nuse a::C;\n");
        // The same, and none stays: the lines in the use's place.
        let source = "use a::{B, C};\n";
        let (built, helpers) = (said("lib", source, &["B", "C"]), said("lib", source, &["B"]));
        assert_eq!(after(source, &[&helpers], &[&built]).0, "#[cfg(test)]\nuse a::B;\n#[cfg(any(test, feature = \"test-utils\"))]\nuse a::C;\n");
    }

    #[test]
    fn a_helpers_use_the_tests_alone_read_takes_the_narrower_gate() {
        let source = "#[cfg(any(test, feature = \"test-utils\"))]\nuse a::B;\n";
        let one = said("lib", source, &["a::B"]);
        assert_eq!(after(source, &[&one], &[]).0, "#[cfg(test)]\nuse a::B;\n");
    }

    #[test]
    fn what_only_the_tests_compile_and_leave_unread_goes_whatever_is_around_it() {
        const HELPERS: &str = "#[cfg(any(test, feature = \"test-utils\"))]";
        // A helpers' module saying nothing of its imports outside the tests: the one warning is the tests' own (census 13g).
        let muted = |attr: &str| format!("{HELPERS}\nmod testing {{\n    {attr}\n    use super::*;\n    fn f() {{}}\n}}\n");
        for attr in ["#![cfg_attr(not(test), allow(dead_code, unused_imports))]", "#![cfg_attr(not(test), allow(unused))]"] {
            let source = muted(attr);
            assert!(!after(&source, &[&said("lib", &source, &["super"])], &[]).0.contains("use super"), "{attr}");
        }
        // One muting something else: the warning is the helpers', and the tests read it.
        let source = muted("#![cfg_attr(not(test), allow(dead_code))]");
        assert!(after(&source, &[&said("lib", &source, &["super"])], &[]).0.contains("#[cfg(test)]\nuse super::*;"));
        // A use under the tests' own gate already, in the helpers' module: never gated again.
        let source = format!("{HELPERS}\nmod testing {{\n    #[cfg(test)]\n    use a::B;\n    fn f() {{}}\n}}\n");
        let (text, lines) = after(&source, &[&said("lib", &source, &["a::B"])], &[]);
        assert_eq!((text.contains("use a::B"), text.contains("#[cfg(test)]"), lines), (false, false, Vec::new()));
    }

    #[test]
    fn a_name_in_no_use_is_said_and_left() {
        let source = "m!(use a::B;);\n";
        let (text, lines) = after(source, &[], &[&said("lib", source, &["a::B"])]);
        assert_eq!((text.as_str(), lines), (source, vec!["crates/a/src/x.rs\tleft\ta::B: in no use read here".to_string()]));
    }
}
