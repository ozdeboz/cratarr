//! Manifests after the move: each crate depends on the crates its files name after the move (its build script's aside),
//! by what compiles each naming. A crate its tests alone name is a dev-dependency; an item under a feature (a test helper) brings that
//! feature, on the line its tests read it by, and through the naming code's feature when that is a helper too; none to
//! the library's code naming one with a twin the library compiles (production's, beside a test's). A line
//! the move adds is written `<package>.workspace = true` (the workspace lists every crate), with its feature when it
//! has one; one it takes away is deleted with its comment. A line a feature's entry still names goes with that entry
//! when it names one of the tree's crates, every build keeping what the entry turned on ([`crate::forwards`]); an
//! outside crate's stays (reported). A dev line's features and an entry the move makes needless stay where a build had
//! a feature through them alone ([`forwards::keep_turned_on`]). Outside crates and the features a file names follow
//! that file ([`crate::outside`]), by the same rule. A crate that would name one depending on it, by a dev line too, is
//! refused, each naming by its file and line ([`cycles`]).

use std::collections::{BTreeMap, BTreeSet};

use scip::types::descriptor::Suffix;

use crate::forwards;
use crate::layout::{Krate, join, read_toml};
use crate::outside::{self, Gate, Needs, Reader};
use crate::paths::Touched;
use crate::tree::Tree;

fn inside(ranges: &[(usize, usize)], s: usize, e: usize) -> bool {
    ranges.iter().any(|&(a, b)| a <= s && e <= b)
}

/// What each crate's files need of the tree's crates (its build script's aside: [`outside::target_gate`]), by number ([`outside::tree_need`]). A crate is named where a
/// path's head writes its name, as an outside crate is ([`outside::heads`]): before the move, each such head; after it,
/// each touched prefix's crate, each touched use's (with braces' leaves) and each head the move leaves as it was. An item
/// under a feature, however named (a path's leaf, a method, a field), brings that feature to its crate's line where the
/// crate's files name that crate by a head too; a method or a field alone names no crate, as cargo reads it. The
/// library's code naming an item with a twin the library compiles ([`Reader::def_twinned`]) brings no feature: each
/// build compiles the twin it keeps, and the feature would turn the tests' twin on in the library's build. A type of
/// another crate in one of the page's types (ts-rs's `TS` derived) brings the feature that derives its writer, in each
/// build that derives the page's type ([`Reader::def_ts_feature`]). Each naming is read with what compiles it;
/// visibilities and `mod` declarations' names name nothing outside, nor does a comment, but for a doctest's touched
/// prefix, its crate's tests'.
pub fn tree_needs(tree: &Tree, reader: &Reader, touched: &BTreeMap<String, Touched>, after: bool) -> Vec<Needs> {
    needs_named(tree, reader, touched, after).0
}

/// Where each crate's files name each of the tree's crates by a path's head: its file and line, as read.
type Named = Vec<BTreeMap<usize, BTreeSet<(String, usize)>>>;

/// [`tree_needs`], with where each crate names each other by a path's head ([`Named`]).
fn needs_named(tree: &Tree, reader: &Reader, touched: &BTreeMap<String, Touched>, after: bool) -> (Vec<Needs>, Named) {
    let count = tree.layout.crates.len();
    let mut out: Vec<Needs> = (0..count).map(|_| Needs::default()).collect();
    let mut headed: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); count];
    let mut named: Named = vec![BTreeMap::new(); count];
    let mut featured: Vec<Vec<(usize, Gate, String)>> = vec![Vec::new(); count];
    let package = |n: usize| tree.layout.crates[n].package.as_str();
    // After the move a file the plan deletes names nothing ([`crate::deletions`]).
    let kept = |path: &String| !(after && tree.gone.contains(path));
    for (path, file) in
        tree.files.iter().filter(|(path, f)| kept(path) && !tree.layout.crates[f.krate].is_build_file(&f.path))
    {
        let krate = if after { file.to } else { file.krate };
        let t = touched.get(path);
        let own = t.map(|t| t.own.clone()).unwrap_or_default();
        let mut head = |out: &mut Vec<Needs>, n: usize, gate: &Gate, at: usize| {
            if n != krate {
                headed[krate].insert(n);
                let line = file.text[..at.min(file.text.len())].matches('\n').count() + 1;
                named[krate].entry(n).or_default().insert((file.path.clone(), line));
                outside::tree_need(package(n), n, gate, None, &mut out[krate]);
            }
        };
        let ts = reader.ts_items(&file.path);
        let mut moved = Vec::new();
        if after {
            for p in t.into_iter().flat_map(|t| &t.prefixes) {
                moved.push((p.start, p.end));
                // A doctest's code is a comment's to its file: its crate's tests compile it.
                let gate = if p.doctest {
                    Some(Gate::Tests)
                } else {
                    reader.gate_at(&file.path, p.start).map(|(g, _)| g)
                };
                if let Some(gate) = gate {
                    head(&mut out, p.to.krate, &gate, p.start);
                }
            }
            for u in t.into_iter().flat_map(|t| &t.uses) {
                moved.push((u.start, u.end));
                let Some((gate, _)) = reader.gate_at(&file.path, u.start) else { continue };
                for &n in &u.names {
                    head(&mut out, n, &gate, u.start);
                }
            }
        }
        for o in tree.occurrences(file).iter().filter(|o| !o.def) {
            let (Some(s), Some(e)) = (reader.offset(&file.path, o.line, o.col), reader.offset(&file.path, o.end_line, o.end_col)) else {
                continue;
            };
            let Some(sym) = tree.index.sym(o.sym) else { continue };
            if inside(&own, s, e) {
                continue;
            }
            // A type of another crate in one of the page's types: the feature that derives its writer, where that derives.
            if let Some((_, _, g)) = ts.iter().find(|(a, b, _)| *a <= s && e <= *b)
                && matches!(sym.descs.last(), Some((_, Suffix::Type)))
                && let Some(n) = (if after { tree.crate_after(o.sym) } else { tree.crate_before(o.sym) })
                && n != krate
                && let Some(x) = reader.def_ts_feature(o.sym)
            {
                featured[krate].push((n, g.clone(), x));
            }
            // A crate's root names its crate where it heads its path (no feature); any other item, only the feature it
            // is under. In a touched path the crate is its prefix's or its use's: a leaf there brings only its feature.
            let (n, feature) = if inside(&moved, s, e) {
                let module = matches!(sym.descs.last(), Some((_, Suffix::Namespace)));
                match (module, tree.crate_after(o.sym), reader.def_feature(o.sym)) {
                    (false, Some(n), Some(x)) => (n, Some(x)),
                    _ => continue,
                }
            } else if matches!(&sym.descs[..], [(name, Suffix::Namespace)] if name == "crate") {
                let Some(n) = tree.crate_of_package(&sym.package) else { continue };
                (n, None)
            } else {
                let n = if after { tree.crate_after(o.sym) } else { tree.crate_before(o.sym) };
                match (n, reader.def_feature(o.sym)) {
                    (Some(n), Some(x)) => (n, Some(x)),
                    _ => continue,
                }
            };
            if n == krate {
                continue;
            }
            let Some((gate, token)) = reader.gate_at(&file.path, s) else { continue };
            match feature {
                Some(_) if gate == Gate::Lib && reader.def_twinned(o.sym) => {}
                Some(x) => featured[krate].push((n, gate, x)),
                None if !matches!(token.text(), "crate" | "self" | "super") && outside::heads(&token, &file.text, s) => {
                    head(&mut out, n, &gate, s);
                }
                None => {}
            }
        }
    }
    for (k, list) in featured.into_iter().enumerate() {
        for (n, gate, x) in list.into_iter().filter(|(n, ..)| headed[k].contains(n)) {
            outside::tree_need(package(n), n, &gate, Some(&x), &mut out[k]);
        }
    }
    (out, named)
}

/// Refuses a crate gaining a line, a dev line too, for one of the tree's crates that reaches it by its libraries' lines
/// after the move: cargo refuses a library's cycle, and a dev line's builds the crate below twice, its tests' types not
/// those of the crate above (calls point down, tests' too). Each naming of an item the move takes up there is said on
/// a line of its own, by its file and line as read, and each path's head naming that crate (the line the crate's need
/// comes from); refused before any file is written, as the tables must keep the item down or move its namings up with
/// it.
pub fn cycles(tree: &Tree, reader: &Reader, touched: &BTreeMap<String, Touched>) -> Result<(), String> {
    let (before, _) = needs_named(tree, reader, touched, false);
    let (after, named) = needs_named(tree, reader, touched, true);
    let crates = &tree.layout.crates;
    let lib = |needs: &Needs, n: usize| needs.lines.contains_key(&(vec!["dependencies".to_string()], crates[n].package.clone()));
    let names = |needs: &Needs, n: usize| needs.lines.keys().any(|(_, key)| *key == crates[n].package);
    // Whether `from` reaches `to` by the libraries' lines after the move.
    let reaches = |from: usize, to: usize| {
        let (mut seen, mut next) = (BTreeSet::from([from]), vec![from]);
        while let Some(k) = next.pop() {
            if k == to {
                return true;
            }
            next.extend((0..crates.len()).filter(|&n| n != k && lib(&after[k], n) && seen.insert(n)));
        }
        false
    };
    let mut refused = BTreeSet::new();
    for k in 0..crates.len() {
        for n in (0..crates.len()).filter(|&n| n != k && names(&after[k], n) && !names(&before[k], n) && reaches(n, k)) {
            let (up, down) = (&crates[n].short, &crates[k].short);
            let mut said = BTreeSet::new();
            for file in tree.files.values().filter(|f| f.to == k && !tree.gone.contains(&f.key)) {
                for o in tree.occurrences(file).iter().filter(|o| !o.def) {
                    if tree.crate_after(o.sym) != Some(n) || tree.crate_before(o.sym) == Some(n) {
                        continue;
                    }
                    let Some(at) = reader.offset(&file.path, o.line, o.col) else { continue };
                    if reader.gate_at(&file.path, at).is_none() {
                        continue;
                    }
                    let Some((name, _)) = tree.index.sym(o.sym).and_then(|s| s.descs.last().cloned()) else { continue };
                    said.insert(format!("{}: line {}: names {name}, moved up to {up}, a crate depending on {down}; that cycle is refused", file.path, o.line + 1));
                }
            }
            for (path, line) in named[k].get(&n).into_iter().flatten() {
                said.insert(format!("{path}: line {line}: names {up} after the move, a crate depending on {down}; that cycle is refused"));
            }
            refused.extend(said);
        }
    }
    if refused.is_empty() { Ok(()) } else { Err(refused.into_iter().collect::<Vec<_>>().join("\n")) }
}

/// The features a text names (`feature = "x"`, in a `cfg`, a `cfg_attr` or `cfg!`).
pub(crate) fn named_features(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (i, _) in text.match_indices("feature") {
        let rest = text[i + "feature".len()..].trim_start();
        let Some(rest) = rest.strip_prefix('=').map(str::trim_start).and_then(|r| r.strip_prefix('"')) else { continue };
        if let Some(end) = rest.find('"') {
            out.insert(rest[..end].to_string());
        }
    }
    out
}

/// Writes each manifest the move changes; returns a line per change. Each crate's lines follow what its files name
/// after the move, the tree's crates ([`tree_needs`]) as outside ones ([`outside`]): read from every manifest as it was
/// before any is written, and written by one rule ([`outside::apply`]); then the lines a feature's entry kept are
/// settled with every manifest at hand ([`forwards::settle`]), then what turned a feature on that the move made
/// needless, against the builds before it ([`forwards::keep_turned_on`]); and the changed ones written. `reader`
/// reads what compiles each file's code before the move, `opened` after it (the tests' gates the move opens:
/// [`Reader::open`]).
pub fn update(tree: &Tree, reader: &Reader, opened: &Reader, touched: &BTreeMap<String, Touched>) -> Result<Vec<String>, String> {
    let manifest = |k: &Krate| tree.layout.root.join(join(&k.dir, "Cargo.toml"));
    let mut was = Vec::new();
    for k in &tree.layout.crates {
        was.push(if k.new { None } else { Some(read_toml(&manifest(k))?) });
    }
    let mut plans = outside::plans(tree, &outside::named(reader, &was), &outside::named(opened, &was), &was);
    let before = tree_needs(tree, reader, touched, false);
    let after = tree_needs(tree, opened, touched, true);
    for ((plan, b), a) in plans.iter_mut().zip(before).zip(after) {
        plan.before.merge(b);
        plan.after.merge(a);
    }
    let mut report = Vec::new();
    let (mut docs, mut texts, mut kept, mut held) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (n, (k, plan)) in tree.layout.crates.iter().zip(&plans).enumerate() {
        let mut doc = read_toml(&manifest(k))?;
        texts.push(doc.to_string());
        let h = outside::apply(&mut doc, &k.short, plan, &was, &mut report);
        kept.extend(h.forwards.into_iter().map(|line| (n, line)));
        held.extend(h.turned_on.into_iter().map(|t| (n, t)));
        docs.push(doc);
    }
    let packages: Vec<String> = tree.layout.crates.iter().map(|k| k.package.clone()).collect();
    let shorts: Vec<String> = tree.layout.crates.iter().map(|k| k.short.clone()).collect();
    forwards::settle(&mut docs, &packages, &shorts, &kept, &mut report)?;
    forwards::keep_turned_on(&mut docs, &was, &packages, &shorts, &held, &mut report);
    let needs: Vec<&Needs> = plans.iter().map(|p| &p.after).collect();
    forwards::meet(&mut docs, &needs, &packages, &shorts, &mut report);
    for ((k, doc), text) in tree.layout.crates.iter().zip(&docs).zip(&texts) {
        let now = doc.to_string();
        if now != *text {
            let path = manifest(k);
            std::fs::write(&path, now).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_files_features_are_those_its_cfgs_name() {
        let text = "#[cfg(feature = \"extra\")]\nfn a() {}\n#[cfg_attr(feature=\"ts\", derive(TS))]\nstruct B;\n\
                    fn c() -> bool { cfg!(feature = \"test-utils\") }\n// a feature, said\n";
        let want: BTreeSet<String> = ["extra", "test-utils", "ts"].into_iter().map(String::from).collect();
        assert_eq!(named_features(text), want);
    }
}
