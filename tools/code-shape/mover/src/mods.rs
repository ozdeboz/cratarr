//! Module declarations. A module whose file ends in another crate than the file declaring it leaves its `mod`
//! declaration behind; the crate it goes to declares it under the same parents (a module whose file the rules place
//! elsewhere: under its place's, by its place's name). A parent that crate lacks is made, mirrored from where the module
//! came from: its file at the same path below the source folder, its declaration copied. A parent that is a cut file's
//! piece declares it among what the piece holds. A cut file's declarer going where another of its pieces goes keeps
//! declaring that piece; its first piece is declared where it goes, as a whole file is.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ra_ap_syntax::{AstNode, Edition, SourceFile, ast};
use ast::HasModuleItem;

use crate::edit::{Edits, with_line};
use crate::layout::join;
use crate::paths::inline_modules;
use crate::syms::ModPath;
use crate::tree::{Place, Tree};
use crate::vis::{Widening, widen};

/// Each inline module's body in a file: its bytes, braces and all.
pub fn inline_bodies(file: &SourceFile) -> Vec<(usize, usize)> {
    file.syntax()
        .descendants()
        .filter_map(ast::Module::cast)
        .filter_map(|m| m.item_list())
        .map(|l| (usize::from(l.syntax().text_range().start()), usize::from(l.syntax().text_range().end())))
        .collect()
}

/// A `mod name;` declaration.
#[derive(Clone, Debug)]
pub struct Decl {
    /// The module declared, before the move.
    pub module: ModPath,
    /// The file declaring it, and the declaration's bytes there (its attributes and docs included).
    pub file: String,
    pub start: usize,
    pub end: usize,
    /// Its text; the change that makes it `pub`, when it is not, and its text made so.
    pub text: String,
    pub widen: Option<(String, (usize, usize, String))>,
    pub text_pub: String,
}

/// Every `mod name;` declaration in the tree's library files.
pub fn decls(tree: &Tree) -> Vec<Decl> {
    let mut out = Vec::new();
    for file in tree.files.values().filter(|f| f.lib) {
        let Some(m) = &file.module else { continue };
        let parsed = SourceFile::parse(&file.text, Edition::Edition2024).tree();
        for node in parsed.syntax().descendants() {
            let Some(module) = ast::Module::cast(node.clone()) else { continue };
            let (None, Some(name)) = (module.item_list(), ast::HasName::name(&module)) else { continue };
            let mut path = m.path.clone();
            path.extend(inline_modules(&node));
            path.push(name.text().to_string());
            let r = node.text_range();
            let (start, end) = (own_line(&file.text, usize::from(r.start())), usize::from(r.end()));
            if !file.holds(start) {
                continue;
            }
            let text = file.text[start..end].to_string();
            let widen = widen(&node);
            let text_pub = match &widen {
                None => text.clone(),
                Some((_, (s, e, t))) => format!("{}{t}{}", &text[..s - start], &text[e - start..]),
            };
            let module = ModPath { package: m.package.clone(), path };
            out.push(Decl { module, file: file.key.clone(), start, end, text, widen, text_pub });
        }
    }
    out
}

/// Where a declaration of `name` goes in a file's top level, and the text to insert there: among the `mod` declarations
/// it keeps by name, else before the first item it keeps, else at `end`, where its text ends; never above a
/// `macro_rules!` it keeps, which its module sees below it alone. `keeps`: whether it keeps the item starting at a byte
/// (those the move removes left out, and a cut file's piece keeping what it holds alone).
fn insertion(text: &str, keeps: &dyn Fn(usize) -> bool, end: usize, name: &str, decl: &str) -> (usize, String) {
    let parsed = SourceFile::parse(text, Edition::Edition2024).tree();
    let items: Vec<ast::Item> = parsed.items().collect();
    let below = items
        .iter()
        .filter(|i| matches!(i, ast::Item::MacroRules(_)) && keeps(i.syntax().text_range().start().into()))
        .map(|i| usize::from(i.syntax().text_range().end()))
        .max();
    let (at, put) = by_name(text, &items, keeps, end, name, decl);
    match below {
        Some(e) if e > at => (e, format!("\n{decl}")),
        _ => (at, put),
    }
}

/// [`insertion`]'s place by name alone.
fn by_name(text: &str, items: &[ast::Item], keeps: &dyn Fn(usize) -> bool, end: usize, name: &str, decl: &str) -> (usize, String) {
    let decls: Vec<(String, usize, usize)> = items
        .iter()
        .filter_map(|i| match i {
            ast::Item::Module(m) if m.item_list().is_none() => {
                let r = m.syntax().text_range();
                Some((ast::HasName::name(m)?.text().to_string(), r.start().into(), r.end().into()))
            }
            _ => None,
        })
        .filter(|(_, s, _)| keeps(*s))
        .collect();
    if let Some((_, _, e)) = decls.iter().rfind(|(n, ..)| n.as_str() < name) {
        return (*e, format!("\n{decl}"));
    }
    if let Some((_, start, _)) = decls.first() {
        return (*start, format!("{decl}\n"));
    }
    if let Some(first) = items.iter().find(|i| keeps(i.syntax().text_range().start().into())) {
        return (first.syntax().text_range().start().into(), format!("{decl}\n"));
    }
    let lead = if end == 0 || text[..end].ends_with('\n') { "" } else { "\n" };
    (end, format!("{lead}{decl}\n"))
}

/// Where a module's children are declared after the move: a file of the tree (by its path as read) or one the move
/// makes (by its new path).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Body {
    File(String),
    New(String),
}

struct Chain<'a> {
    tree: &'a Tree,
    by_module: HashMap<&'a ModPath, &'a Decl>,
    needed: &'a BTreeSet<Place>,
    made: BTreeMap<Place, String>,
    /// Each declaration to add: its body, its name, its text and its declarer's file (what a refusal names).
    adds: Vec<(Body, String, String, String)>,
}

impl Chain<'_> {
    /// The body that declares `place`'s children after the move, made (with its own declaration) where it is missing.
    /// `package` is where the moved module came from: a made parent mirrors its namesake there.
    fn body(&mut self, place: &Place, package: &str) -> Result<Body, String> {
        let tree = self.tree;
        let krate = &tree.layout.crates[place.krate];
        if place.path.is_empty() {
            return Ok(if krate.new { Body::New(krate.lib_file.clone()) } else { Body::File(krate.lib_file.clone()) });
        }
        let found = tree.files.values().find(|f| {
            f.lib && f.to == place.krate && f.new_module.as_ref() == Some(&place.path)
        });
        if let Some(f) = found {
            return Ok(Body::File(f.key.clone()));
        }
        if let Some(path) = self.made.get(place) {
            return Ok(Body::New(path.clone()));
        }
        let source = ModPath { package: package.to_string(), path: place.path.clone() };
        let from = tree.crate_of_package(package).ok_or_else(|| format!("{package}: not a crate of the workspace"))?;
        let from_src = format!("{}/", tree.layout.crates[from].src);
        let rel = tree
            .module_files
            .get(&source)
            .filter(|f| tree.files.get(*f).and_then(|f| f.module.as_ref()) == Some(&source))
            .and_then(|f| f.strip_prefix(&from_src))
            .map(String::from)
            .unwrap_or_else(|| format!("{}/mod.rs", place.path.join("/")));
        let path = join(&krate.src, &rel);
        self.made.insert(place.clone(), path.clone());
        let name = place.path.last().expect("not the root").clone();
        let public = self.needed.contains(place);
        let text = match self.by_module.get(&source) {
            Some(d) if public => d.text_pub.clone(),
            Some(d) => d.text.clone(),
            None => format!("{}mod {name};", if public { "pub " } else { "" }),
        };
        // A module whose own file the plan deletes ([`crate::deletions`]) is made for what moves out of it: its
        // declaration's docs spoke of the file deleted.
        let gone = tree.module_files.get(&source).is_some_and(|f| tree.gone.contains(f));
        let text = match gone {
            true => text.lines().filter(|l| !l.trim_start().starts_with("///")).collect::<Vec<_>>().join("\n"),
            false => text,
        };
        let parent = self.body(&place.parent().expect("not the root"), package)?;
        let by = self.by_module.get(&source).map_or_else(|| path.clone(), |d| d.file.clone());
        self.adds.push((parent, name, text, by));
        Ok(Body::New(path))
    }
}

/// A declaration taken out of its declarer `file` (its span `at`, [`with_line`]'s), and noted as taken out by its start.
fn take_out(edits: &mut BTreeMap<String, Edits>, removed: &mut BTreeMap<String, BTreeSet<usize>>, file: &str, start: usize, at: (usize, usize)) {
    edits.entry(file.to_string()).or_default().replace(at.0, at.1, "");
    removed.entry(file.to_string()).or_default().insert(start);
}

/// Moves each declaration with its module where the two part, widens the kept declarations of modules a path from
/// another crate goes through, and returns the files the move makes (path, text). `past`: the stems beside a
/// trait's mod.rs ([`Tree::stems`]) code of their crate past the trait's folder reads, declared `pub(crate)`.
pub fn redeclare(
    tree: &Tree,
    needed: &BTreeSet<Place>,
    past: &BTreeSet<String>,
    edits: &mut BTreeMap<String, Edits>,
    report: &mut Vec<Widening>,
) -> Result<BTreeMap<String, String>, String> {
    let decls = decls(tree);
    let mut chain = Chain {
        tree,
        by_module: decls.iter().map(|d| (&d.module, d)).collect(),
        needed,
        made: BTreeMap::new(),
        adds: Vec::new(),
    };
    let mut removed: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    for d in &decls {
        let Some(body) = tree.module_files.get(&d.module).and_then(|p| tree.files.get(p)) else { continue };
        let declarer = &tree.files[&d.file];
        let removal = || {
            let (s, e) = with_line(&declarer.text, d.start, d.end);
            // One ending what the declarer holds takes the blank lines above it, as its file then ends there.
            let end = declarer.held.as_ref().and_then(|h| h.last()).map_or(declarer.text.len(), |&(_, e)| e);
            let s = if e >= end { s - (declarer.text[..s].len() - declarer.text[..s].trim_end_matches('\n').len()).saturating_sub(1) } else { s };
            (s, e)
        };
        // A deleted module's declaration goes with it, from a declarer that stays ([`crate::deletions`]).
        if tree.gone.contains(&body.path) {
            if !tree.gone.contains(&declarer.path) {
                take_out(edits, &mut removed, &d.file, d.start, removal());
            }
            continue;
        }
        // A body outside its crate's library (a `#[path]` to a shared harness) is found by its location in another
        // package: it stays declared where it is, and its declarer may not move away from it.
        if !body.lib {
            if declarer.to != declarer.krate {
                return Err(format!("{}: declares {}, outside its library; moving it is not built yet", d.file, body.path));
            }
            continue;
        }
        // A cut file's pieces besides its first: each declared in the crate it goes to, under the same parents.
        // One joining its trait's tests is declared there ([`crate::traits::place_tests`]), one joining its trait's
        // first piece is declared by that ([`crate::traits::join`]).
        let joins = |k: &String| tree.tests_join.contains_key(k) || tree.trait_join.contains_key(k);
        for key in tree.cuts.get(&body.path).into_iter().flatten().filter(|k| **k != body.key && !joins(k)) {
            let piece = &tree.files[key];
            let place = Place { krate: piece.to, path: piece.new_module.clone().expect("a library's file") };
            let text = if needed.contains(&place) { &d.text_pub } else { &d.text };
            let name = place.path.last().expect("a declared module has a name").clone();
            // A source's own items beside its trait's mod.rs: as wide as their widest reader.
            if tree.stems.contains_key(key) {
                let parent = chain.body(&place.parent().expect("below a root"), &d.module.package)?;
                let vis = match (needed.contains(&place), past.contains(key)) {
                    (true, _) => "pub ",
                    (false, true) => "pub(crate) ",
                    (false, false) => "",
                };
                chain.adds.push((parent, name.clone(), format!("{vis}mod {name};"), d.file.clone()));
                continue;
            }
            // A piece placed by its name elsewhere (a trait's file, [`crate::traits`]) is declared by that name.
            let text = named(text, &name).unwrap_or_else(|| text.clone());
            let parent = chain.body(&place.parent().expect("below a root"), &d.module.package)?;
            chain.adds.push((parent, name, text, d.file.clone()));
        }
        let place = tree.place_of(&d.module).expect("its body is read");
        let public = needed.contains(&place);
        let name = place.path.last().expect("a declared module has a name").clone();
        if body.to == declarer.to {
            if place.path != d.module.path {
                return Err(format!("{}: placed elsewhere in the crate its declaration goes to; not built yet", body.path));
            }
            if let (true, Some((was, (s, e, t)))) = (public, &d.widen) {
                edits.entry(d.file.clone()).or_default().replace(*s, *e, t.clone());
                report.push(Widening { file: declarer.new_path.clone(), name, was: was.clone() });
            }
            continue;
        }
        let pieces = tree.cuts.get(&body.path).into_iter().flatten().map(|k| &tree.files[k]);
        match pieces.filter(|p| p.key != body.key).find(|p| p.to == declarer.to) {
            Some(piece) => {
                let at = Place { krate: piece.to, path: piece.new_module.clone().expect("a library's file") };
                if let (true, Some((was, (s, e, t)))) = (needed.contains(&at), &d.widen) {
                    edits.entry(d.file.clone()).or_default().replace(*s, *e, t.clone());
                    report.push(Widening { file: declarer.new_path.clone(), name: name.clone(), was: was.clone() });
                }
            }
            None => take_out(edits, &mut removed, &d.file, d.start, removal()),
        }
        let text = if public { d.text_pub.clone() } else { d.text.clone() };
        // A module the rules place elsewhere is declared by its place's name.
        let text = match d.module.path.last() == Some(&name) {
            true => text,
            false => named(&text, &name)
                .ok_or_else(|| format!("{}: a #[path] declaration of a module placed elsewhere; not built yet", d.file))?,
        };
        let parent = place.parent().expect("below a root");
        let parent = match in_its_piece(tree, d, &parent) {
            Some(key) => Body::File(key),
            None => chain.body(&parent, &d.module.package)?,
        };
        chain.adds.push((parent, name, text, d.file.clone()));
    }
    let adds = one_each(chain.adds)?;
    let mut created: BTreeMap<String, String> = BTreeMap::new();
    for (body, name, text) in adds {
        match body {
            Body::File(path) => {
                let none = BTreeSet::new();
                let gone = removed.get(&path).unwrap_or(&none);
                // A module of that name the file goes on declaring is the one arriving: its stub, which it joins.
                let kept = |d: &Decl| d.file == path && !gone.contains(&d.start) && d.module.path.last() == Some(&name);
                if decls.iter().any(kept) {
                    continue;
                }
                let file = &tree.files[&path];
                let end = file.held.as_ref().and_then(|h| h.last()).map_or(file.text.len(), |&(_, e)| e);
                let keeps = |s: usize| file.holds(s) && !gone.contains(&s);
                let (at, t) = insertion(&file.text, &keeps, end, &name, &text);
                edits.entry(path).or_default().insert(at, t);
            }
            Body::New(path) => {
                let made = created.entry(path).or_default();
                made.push_str(&text);
                made.push('\n');
            }
        }
    }
    Ok(created)
}

/// One declaration a module, in each body that gains it: two crates' parts of one module moving into a third each bring
/// their declarer's (census 1: incoming's and media's `analysis`). A bare one (its `mod` line alone) adds nothing,
/// whichever comes first; two carrying comments or attributes of their own must carry the same, or the module's
/// declaration is not the mover's to choose. The one kept takes the widest visibility among them, never narrowing.
fn one_each(adds: Vec<(Body, String, String, String)>) -> Result<Vec<(Body, String, String)>, String> {
    let mut by: BTreeMap<(Body, String), Vec<(String, String)>> = BTreeMap::new();
    for (body, name, text, declarer) in adds {
        by.entry((body, name)).or_default().push((text, declarer));
    }
    let mut out = Vec::new();
    for ((body, name), mut all) in by {
        all.sort();
        all.dedup_by(|a, b| a.0 == b.0);
        let lines = |t: &str| -> (String, String) {
            let mut l: Vec<&str> = t.lines().collect();
            let last = l.pop().unwrap_or_default().trim().to_string();
            (l.join("\n"), last)
        };
        let decorated: Vec<&(String, String)> = all.iter().filter(|(t, _)| !lines(t).0.trim().is_empty()).collect();
        if let [first, second, ..] = decorated[..]
            && decorated.iter().any(|(t, _)| lines(t).0 != lines(&first.0).0)
        {
            let body = match &body {
                Body::File(p) | Body::New(p) => p,
            };
            let mut who = [first.1.as_str(), second.1.as_str()];
            who.sort();
            let [a, b] = who;
            return Err(format!("{body}: {name} declared twice, by {a} and {b}, each with lines of its own; not built yet"));
        }
        let kept = decorated.first().map_or(&all[0].0, |(t, _)| t);
        let widest = all.iter().map(|(t, _)| visibility(&lines(t).1)).max().unwrap_or(0);
        let (above, line) = lines(kept);
        let vis = ["", "pub(super) ", "pub(crate) ", "pub "][widest];
        let bare = line.trim_start_matches(|c: char| c != 'm').to_string();
        let line = if visibility(&line) < widest { format!("{vis}{bare}") } else { line };
        let text = if above.is_empty() { line } else { format!("{above}\n{line}") };
        out.push((body, name, text));
    }
    Ok(out)
}

/// A `mod` line's visibility, by width: none, `pub(super)`, `pub(crate)`, `pub`.
fn visibility(line: &str) -> usize {
    match line.split_whitespace().next() {
        Some("pub") => 3,
        Some("pub(crate)") => 2,
        Some(v) if v.starts_with("pub(") => 1,
        _ => 0,
    }
}

/// Where an item's bytes start on its own line: the parser gives it a comment ending the line above (`#![allow(..)]
/// // why`), which is that line's, and goes or stays with it.
fn own_line(text: &str, start: usize) -> usize {
    let line = text[..start].rfind('\n').map_or(0, |i| i + 1);
    if text[line..start].trim().is_empty() || !text[start..].starts_with("//") {
        return start;
    }
    text[start..].find('\n').map_or(start, |i| start + i + 1)
}

/// The piece a `#[path]` module is declared in where its body goes (`parent`: the module it was declared in, there):
/// its declarer's piece in that crate, when no file of the move is that module there and the piece takes another
/// name in the same folder (a trait's file, [`crate::traits`]). The path still finds the body, and no module of the
/// declarer's name is made for the declaration alone, beside a use the move writes of that name (census 3).
fn in_its_piece(tree: &Tree, d: &Decl, parent: &Place) -> Option<String> {
    let name = d.module.path.last()?;
    if named(&d.text, name).is_some() {
        return None;
    }
    let there = |f: &&crate::tree::File| f.lib && f.to == parent.krate && f.new_module.as_ref() == Some(&parent.path);
    if tree.files.values().any(|f| there(&f)) {
        return None;
    }
    let declarer = tree.files.get(&d.file)?;
    let folder = |p: &str| p.rsplit_once('/').map(|(dir, _)| dir.to_string());
    let krate = &tree.layout.crates[parent.krate];
    let own = folder(&join(&krate.src, &format!("{}.rs", parent.path.join("/"))));
    let pieces = tree.cuts.get(&declarer.path)?.iter().map(|k| &tree.files[k]);
    let piece = pieces.filter(|p| p.to == parent.krate).find(|p| p.new_module.as_ref() != Some(&parent.path))?;
    (folder(&piece.new_path) == own).then(|| piece.key.clone())
}

/// A declaration's text naming its module `name`; none for a `#[path]` one (its file is found by that path).
fn named(text: &str, name: &str) -> Option<String> {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let m = file.syntax().descendants().find_map(ast::Module::cast)?;
    if ast::HasAttrs::attrs(&m).any(|a| a.path().is_some_and(|p| p.syntax().text() == "path")) {
        return None;
    }
    let r = ast::HasName::name(&m)?.syntax().text_range();
    Some(format!("{}{name}{}", &text[..usize::from(r.start())], &text[usize::from(r.end())..]))
}

/// A stub: a file whose items are all `mod` declarations and uses, with no inner attributes (a split's leftover, saying
/// where the rest of its module is).
pub fn is_stub(text: &str) -> bool {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let mut items = file.items().peekable();
    let only = |i: ast::Item| match i {
        ast::Item::Module(m) => m.item_list().is_none(),
        ast::Item::Use(_) => true,
        _ => false,
    };
    items.peek().is_some() && ast::HasAttrs::attrs(&file).next().is_none() && items.all(only)
}

/// A file and its module's stub as one: the stub's items before the file's first item (the stub's docs go: they said
/// where the rest was).
pub fn join_stub(full: &str, stub: &str) -> String {
    let items = |t: &str| -> Vec<(usize, usize)> {
        let file = SourceFile::parse(t, Edition::Edition2024).tree();
        file.items().map(|i| (i.syntax().text_range().start().into(), i.syntax().text_range().end().into())).collect()
    };
    let s = items(stub);
    let block = match (s.first(), s.last()) {
        (Some(&(a, _)), Some(&(_, b))) => format!("{}\n", &stub[a..b]),
        _ => String::new(),
    };
    let at = items(full).first().map_or(full.len(), |&(a, _)| a);
    format!("{}{block}{}", &full[..at], &full[at..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stub_is_only_declarations_and_uses() {
        assert!(is_stub("//! The rest is in a.\npub mod history;\npub use history::{Listened, into_history};\n"));
        assert!(!is_stub("//! a.\npub mod history;\npub fn f() {}\n"), "an item of its own");
        assert!(!is_stub("//! a.\nmod t {}\n"), "an inline module");
        assert!(!is_stub("#![allow(dead_code)]\npub mod x;\n"), "an inner attribute would be lost");
        assert!(!is_stub("//! Docs alone.\n"));
    }

    #[test]
    fn a_stub_joins_before_the_files_first_item_and_its_docs_go() {
        let full = "//! The import.\nuse std::fmt;\n\npub fn f() {}\n";
        let stub = "//! The rest is in a.\n/// Its history.\npub mod history;\npub use history::Listened;\n";
        let out = "//! The import.\n/// Its history.\npub mod history;\npub use history::Listened;\nuse std::fmt;\n\npub fn f() {}\n";
        assert_eq!(join_stub(full, stub), out);
    }

    #[test]
    fn a_declaration_goes_among_the_others_by_name_or_before_the_first_item() {
        let all = |_: usize| true;
        let text = "//! Crate b.\npub mod a;\npub mod c;\npub fn two() {}\n";
        assert_eq!(insertion(text, &all, text.len(), "b", "pub mod b;"), (23, "\npub mod b;".into()));
        assert_eq!(insertion(text, &all, text.len(), "0", "pub mod 0;"), (13, "pub mod 0;\n".into()));
        let bare = "//! Crate b.\npub fn two() {}\n";
        assert_eq!(insertion(bare, &all, bare.len(), "serve", "pub mod serve;"), (13, "pub mod serve;\n".into()));
        assert_eq!(insertion("", &all, 0, "x", "mod x;"), (0, "mod x;\n".into()));
        // A cut file's piece holding the docs and the function alone: before the function; holding the docs alone, at
        // their end.
        let two = text.find("pub fn").unwrap();
        assert_eq!(insertion(text, &|s| s < 13 || s >= two, text.len(), "b", "pub mod b;"), (two, "pub mod b;\n".into()));
        assert_eq!(insertion(text, &|s| s < 13, 13, "b", "pub mod b;"), (13, "pub mod b;\n".into()));
    }

    #[test]
    fn a_declaration_takes_its_places_name() {
        let decl = "/// Its doc.\n#[cfg(test)]\npub mod ids;";
        assert_eq!(named(decl, "served").as_deref(), Some("/// Its doc.\n#[cfg(test)]\npub mod served;"));
        assert_eq!(named("#[path = \"x.rs\"]\nmod ids;", "served"), None, "found by its path");
    }
}
