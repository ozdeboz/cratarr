//! What the move makes visible across crates. A definition that code in another crate names because of the move (the
//! code moved, or the definition did) becomes `pub`, and so does every module on the way to it that the move's paths go
//! through. One its own crate names from outside its private or `pub(super)` reach becomes `pub(crate)`. Each change
//! is reported, for the widenings list. A definition another crate names that its own crate's tests alone compile
//! (`#[cfg(test)]`) is opened to the test helpers' feature ([`open_gates`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ra_ap_syntax::{AstNode, Edition, SourceFile, SyntaxKind, SyntaxNode, TextSize, ast};

use crate::edit::{Edits, Lines};
use crate::mods;
use crate::paths::Touched;
use crate::tree::{Place, Tree};

#[derive(Clone, Debug, Default)]
pub struct Needed {
    /// Definitions named from another crate, by symbol.
    pub items: BTreeSet<u32>,
    /// Modules a path from another crate goes through, by their place after the move.
    pub modules: BTreeSet<Place>,
    /// Definitions named in their own crate from outside what their visibility reaches, by symbol ([`beyond`]).
    pub in_crate: BTreeSet<u32>,
    /// Those of `in_crate` read from outside their module's parent and what it holds: a source's own item beside its
    /// trait's mod.rs ([`Tree::stems`]) is widened to `pub(super)` unless it is one.
    pub wider: BTreeSet<u32>,
    /// Definitions their own crate reads from outside their module's parent, whatever their visibility: a source's
    /// own item beside its trait's mod.rs, already `pub`, still needs its stem's module seen there ([`Tree::stems`]).
    pub past: BTreeSet<u32>,
}

/// One visibility the move widens.
#[derive(Clone, Debug)]
pub struct Widening {
    pub file: String,
    pub name: String,
    pub was: String,
}

impl Needed {
    pub fn add_modules(&mut self, place: &Place) {
        let mut p = place.clone();
        while !p.path.is_empty() {
            self.modules.insert(p.clone());
            p = p.parent().expect("not the root");
        }
    }
}

/// The fields a file's struct literals with a functional update (`Item { a: 1, ..base() }`) read without naming them:
/// every field of each such struct the file holds, at the literal's path (`named`: what the file names, at its bytes).
/// Rust reads each field the update fills, so a field a moved reader of another crate does not name must be as visible
/// as one it does (census 5: `failure`, crate-private, of the requests' `Item` an app test helper built so).
fn update_fields(tree: &Tree, file: &crate::tree::File, named: &[(u32, Option<usize>)]) -> Vec<(u32, Option<usize>)> {
    let parsed = SourceFile::parse(&file.text, Edition::Edition2024).tree();
    let mut out = Vec::new();
    for record in parsed.syntax().descendants().filter_map(ast::RecordExpr::cast) {
        let spread = record.record_expr_field_list().and_then(|l| l.spread()).is_some();
        let Some(name) = record.path().and_then(|p| p.segment()).and_then(|s| s.name_ref()) else { continue };
        let at = usize::from(name.syntax().text_range().start());
        if !spread || !file.holds(at) {
            continue;
        }
        let Some(ty) = named.iter().find(|&&(_, o)| o == Some(at)).and_then(|&(s, _)| tree.index.sym(s)) else { continue };
        let fields = tree.index.syms.iter().enumerate().filter_map(|(n, s)| Some((u32::try_from(n).ok()?, s.as_ref()?)));
        let of_it = |s: &crate::syms::Sym| {
            s.package == ty.package && s.descs.len() == ty.descs.len() + 1 && s.descs.starts_with(&ty.descs)
                && matches!(s.descs.last(), Some((_, scip::types::descriptor::Suffix::Term)))
        };
        out.extend(fields.filter(|(_, s)| of_it(s)).map(|(n, _)| (n, Some(at))));
    }
    out
}

/// What must be visible after the move: from each file's prefixes (by the modules they lead to) and occurrences (by the
/// definitions they name), where the file or the definition moved and they end in different crates. A doctest's prefix
/// shows nothing: a `compile_fail` one may name what is hidden on purpose.
pub fn needed(tree: &Tree, touched: &BTreeMap<String, Touched>) -> Needed {
    let mut n = Needed::default();
    let mut reaches = HashMap::new();
    let mut parents = HashMap::new();
    // A file the plan deletes reads nothing after the move ([`crate::deletions`]).
    for (path, file) in tree.files.iter().filter(|(path, _)| !tree.gone.contains(*path)) {
        for p in touched.get(path).into_iter().flat_map(|t| &t.prefixes) {
            if !p.doctest && (!file.lib || p.to.krate != file.to) {
                n.add_modules(&p.to);
            }
        }
        // What the file names, and the siblings a piece reads in format strings alone (no occurrence names them).
        // Each with where it is read: its occurrence, or its format string's start.
        let formatted = touched.get(path).into_iter().flat_map(|t| t.formatted.iter().map(|&(s, at)| (s, Some(at))));
        let lines = Lines::new(&file.text);
        let named = tree.occurrences(file).iter().filter(|o| !o.def).map(|o| (o.sym, lines.offset(o.line, o.col))).collect::<Vec<_>>();
        // A struct update reads the fields it does not name too ([`update_fields`]).
        let updated = update_fields(tree, file, &named);
        let mut parsed = None;
        for (sym, at) in named.into_iter().chain(formatted).chain(updated) {
            if tree.index.sym(sym).is_none_or(|s| s.module().is_some()) {
                continue;
            }
            let (Some(before), Some(after)) = (tree.crate_before(sym), tree.crate_after(sym)) else { continue };
            let moved = file.to != file.krate || before != after;
            if moved && (!file.lib || after != file.to) {
                n.items.insert(sym);
            } else if moved && let (Some(module), Some(at)) = (&file.new_module, at) {
                let root = parsed.get_or_insert_with(|| SourceFile::parse(&file.text, Edition::Edition2024).tree());
                let from: Vec<String> = module.iter().cloned().chain(inline_at(root.syntax(), at)).collect();
                if parent_of(tree, sym, &mut parents).is_some_and(|p| !from.starts_with(p)) {
                    n.past.insert(sym);
                }
                if beyond(tree, sym, &from, &mut reaches) {
                    n.in_crate.insert(sym);
                    // Past the parent of the definition's own module: `pub(super)` falls short, whether the item
                    // had it already or is given it.
                    let parent = reaches.get(&sym).cloned().flatten().map(|(_, parent)| parent);
                    if !parent.is_some_and(|p| from.starts_with(&p)) {
                        n.wider.insert(sym);
                    }
                }
            }
        }
    }
    n
}

/// The inline modules around byte `at` of a parsed file, outermost first.
fn inline_at(root: &SyntaxNode, at: usize) -> Vec<String> {
    let Some(token) = root.token_at_offset(TextSize::from(at as u32)).right_biased() else { return Vec::new() };
    let mut names: Vec<String> = token
        .parent_ancestors()
        .filter_map(ast::Module::cast)
        .filter_map(|m| ast::HasName::name(&m))
        .map(|n| n.text().to_string())
        .collect();
    names.reverse();
    names
}

/// The piece holding a definition, its file's text parsed, and where in it the definition starts.
fn defined_at(tree: &Tree, sym: u32) -> Option<(&crate::tree::File, SourceFile, usize)> {
    let (path, i) = tree.index.defs.get(&sym)?;
    let file = tree.files.get(tree.def_key(sym)?)?;
    let o = tree.index.files[path][*i];
    let start = Lines::new(&file.text).offset(o.line, o.col)?;
    Some((file, SourceFile::parse(&file.text, Edition::Edition2024).tree(), start))
}

/// The parent of a definition's own module after the move (its file's, and the inline modules around it), once read.
fn parent_of<'a>(tree: &Tree, sym: u32, parents: &'a mut HashMap<u32, Option<Vec<String>>>) -> Option<&'a Vec<String>> {
    parents
        .entry(sym)
        .or_insert_with(|| {
            let (file, parsed, start) = defined_at(tree, sym)?;
            let module: Vec<String> = file.new_module.clone()?.into_iter().chain(inline_at(parsed.syntax(), start)).collect();
            Some(module[..module.len().checked_sub(1)?].to_vec())
        })
        .as_ref()
}

/// A definition's reach: the module path its visibility reaches, and its own module's parent.
type Reach = (Vec<String>, Vec<String>);

/// Whether a definition is out of reach of code in module `from` of its crate after the move: private (or
/// `pub(self)`), it reaches its module and those below; `pub(super)`, its parent's. Its module is its file's after the
/// move and the inline modules around it. Any other visibility reaches the crate. `reaches`: each definition's module
/// path it reaches and its own module's parent, once read.
fn beyond(tree: &Tree, sym: u32, from: &[String], reaches: &mut HashMap<u32, Option<Reach>>) -> bool {
    let reach = reaches.entry(sym).or_insert_with(|| {
        let (file, parsed, start) = defined_at(tree, sym)?;
        let token = parsed.syntax().token_at_offset(TextSize::from(start as u32)).right_biased()?;
        let owner = token.parent_ancestors().find(|n| can_be_pub(n.kind()))?;
        let up = match ast::AnyHasVisibility::cast(owner.clone()).and_then(|v| ast::HasVisibility::visibility(&v)) {
            None => 0,
            Some(v) if v.syntax().text() == "pub(self)" => 0,
            Some(v) if v.syntax().text() == "pub(super)" => 1,
            Some(_) => return None,
        };
        let inline = inline_at(parsed.syntax(), start);
        let module: Vec<String> = file.new_module.clone()?.into_iter().chain(inline).collect();
        let parent = module[..module.len().checked_sub(1)?].to_vec();
        Some((module[..module.len().checked_sub(up)?].to_vec(), parent))
    });
    reach.as_ref().is_some_and(|(m, _)| !from.starts_with(m))
}

/// The definitions a needed item shows to another crate, made needed with it, and theirs in turn: a type named in a
/// struct's public or tuple field, a field itself needed, an enum's variants, a type alias's type, a function's
/// parameters and return type. Each is the item's crate's after the move; one left as it was would be more private than
/// what shows it (the compiler's private_interfaces, or "type … is private" where another crate holds a value of it).
/// `shows`: items as public as what they belong to (a trait's methods), not made needed themselves, whose signatures
/// show their types the same way.
pub fn reach(tree: &Tree, needed: &mut Needed, shows: &BTreeSet<u32>) {
    let mut todo: Vec<u32> = needed.items.iter().chain(shows).copied().collect();
    while let Some(sym) = todo.pop() {
        let (Some((path, i)), Some(key)) = (tree.index.defs.get(&sym), tree.def_key(sym)) else { continue };
        let Some(file) = tree.files.get(key) else { continue };
        let occs = &tree.index.files[path];
        let lines = Lines::new(&file.text);
        let Some(start) = lines.offset(occs[*i].line, occs[*i].col) else { continue };
        let parsed = SourceFile::parse(&file.text, Edition::Edition2024).tree();
        let Some(token) = parsed.syntax().token_at_offset(TextSize::from(start as u32)).right_biased() else { continue };
        let Some(owner) = token.parent_ancestors().find(|n| can_be_pub(n.kind())) else { continue };
        let shown = shown(&owner);
        let krate = tree.crate_after(sym);
        for o in occs.iter().filter(|o| !o.def && o.sym != sym) {
            let Some(at) = lines.offset(o.line, o.col) else { continue };
            if !shown.iter().any(|&(s, e)| s <= at && at < e) || tree.index.sym(o.sym).is_none_or(|s| s.module().is_some()) {
                continue;
            }
            if tree.crate_after(o.sym) == krate && needed.items.insert(o.sym) {
                todo.push(o.sym);
            }
        }
    }
}

/// The byte ranges of what an item shows to whoever sees it ([`reach`]).
fn shown(owner: &SyntaxNode) -> Vec<(usize, usize)> {
    let range = |n: &SyntaxNode| (usize::from(n.text_range().start()), usize::from(n.text_range().end()));
    let public = |n: &SyntaxNode| {
        n.kind() == SyntaxKind::TUPLE_FIELD
            || ast::RecordField::cast(n.clone()).and_then(|f| ast::HasVisibility::visibility(&f)).is_some_and(|v| v.syntax().text() == "pub")
    };
    match owner.kind() {
        SyntaxKind::STRUCT => owner.descendants().filter(public).map(|n| range(&n)).collect(),
        // A field named from another crate is widened itself ([`widen_items`]): it shows its type.
        SyntaxKind::ENUM | SyntaxKind::TYPE_ALIAS | SyntaxKind::RECORD_FIELD => vec![range(owner)],
        SyntaxKind::FN => ast::Fn::cast(owner.clone())
            .map(|f| f.param_list().map(|p| range(p.syntax())).into_iter().chain(f.ret_type().map(|r| range(r.syntax()))).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn can_be_pub(kind: SyntaxKind) -> bool {
    use SyntaxKind::*;
    matches!(kind, FN | STRUCT | ENUM | UNION | TRAIT | TYPE_ALIAS | CONST | STATIC | MODULE | RECORD_FIELD | MACRO_DEF)
}

/// Whether an item lives in a trait or a trait's impl, where items take no visibility.
fn in_trait(node: &SyntaxNode) -> bool {
    let Some(owner) = node.parent().filter(|p| p.kind() == SyntaxKind::ASSOC_ITEM_LIST).and_then(|p| p.parent()) else {
        return false;
    };
    owner.kind() == SyntaxKind::TRAIT || ast::Impl::cast(owner).is_some_and(|i| i.trait_().is_some())
}

/// Where a visibility goes in an item that has none: at its first token that is neither trivia (whitespace, a comment, a doc
/// comment by its kind or by its `//`/`/*` text, whatever node holds it) nor in one of its attributes.
pub fn visibility_at(node: &SyntaxNode) -> usize {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| {
            let comment = t.text().starts_with("//") || t.text().starts_with("/*");
            let in_attr = t.parent_ancestors().take_while(|a| a != node).any(|a| a.kind() == SyntaxKind::ATTR);
            !t.kind().is_trivia() && !comment && !in_attr
        })
        .map(|t| t.text_range().start().into())
        .unwrap_or_else(|| node.text_range().start().into())
}

/// The change making a node with a visibility `pub`, if it is not: its old visibility's text and the edit.
pub fn widen(node: &SyntaxNode) -> Option<(String, (usize, usize, String))> {
    widen_to(node, "pub")
}

/// How far a visibility reaches, to compare two: its own module (none, `pub(self)`), its parent's (`pub(super)`), a
/// crate's or a path's in it (`pub(crate)`, `pub(in ..)`), everywhere (`pub`).
fn how_far(vis: &str) -> u8 {
    match vis {
        "" | "pub(self)" => 0,
        "pub(super)" => 1,
        "pub" => 3,
        _ => 2,
    }
}

/// The change making a node's visibility `to` (`pub`, or `pub(crate)` where it is narrower), if it is not already
/// that or wider: its old visibility's text and the edit.
fn widen_to(node: &SyntaxNode, to: &str) -> Option<(String, (usize, usize, String))> {
    match ast::AnyHasVisibility::cast(node.clone()).and_then(|v| ast::HasVisibility::visibility(&v)) {
        Some(v) if how_far(&v.syntax().text().to_string()) >= how_far(to) => None,
        Some(v) => {
            let r = v.syntax().text_range();
            Some((v.syntax().text().to_string(), (r.start().into(), r.end().into(), to.into())))
        }
        None => {
            let at = visibility_at(node);
            Some((String::new(), (at, at, format!("{to} "))))
        }
    }
}

/// Each definition to widen, by its file: its name's bytes, and how far one its crate alone needs is widened (none:
/// `pub`).
type ToWiden<'a> = BTreeMap<&'a str, Vec<(usize, usize, Option<&'a str>)>>;

/// Makes each needed definition `pub` where it is defined, and a tuple struct's fields with it: no occurrence names a
/// tuple field, built (`Name(`) or read (`.0`) in the other crate. One its crate alone needs is made `pub(crate)`.
pub fn widen_items(
    tree: &Tree,
    needed: &Needed,
    edits: &mut BTreeMap<String, Edits>,
    report: &mut Vec<Widening>,
) -> Result<(), String> {
    let mut by_file: ToWiden = BTreeMap::new();
    let in_crate = needed.in_crate.iter().filter(|s| !needed.items.contains(s)).map(|s| (s, true));
    for (sym, crate_only) in needed.items.iter().map(|s| (s, false)).chain(in_crate) {
        let (Some((path, i)), Some(key)) = (tree.index.defs.get(sym), tree.def_key(*sym)) else { continue };
        let Some(file) = tree.files.get(key) else { continue };
        let o = tree.index.files[path][*i];
        let lines = Lines::new(&file.text);
        // How far one named in its crate alone is widened: a source's own item beside its trait's mod.rs read only
        // there or beside it, to its parent ([`Tree::stems`]).
        let within = (crate_only && tree.stems.contains_key(key) && !needed.wider.contains(sym)).then_some("pub(super)");
        let to = if crate_only { Some(within.unwrap_or("pub(crate)")) } else { None };
        if let (Some(s), Some(e)) = (lines.offset(o.line, o.col), lines.offset(o.end_line, o.end_col)) {
            by_file.entry(key).or_default().push((s, e, to));
        }
    }
    let mut enums = BTreeSet::new();
    for (path, defs) in by_file {
        let file = &tree.files[path];
        let parsed = SourceFile::parse(&file.text, Edition::Edition2024).tree();
        // Each definition widened once, whether named or a twin of one that is.
        let mut done = BTreeSet::new();
        for (start, end, to) in defs {
            let Some(token) = parsed.syntax().token_at_offset(TextSize::from(start as u32)).right_biased() else {
                continue;
            };
            let Some(owner) = token.parent_ancestors().find(|n| can_be_pub(n.kind())) else { continue };
            let name = owner.children().find(|c| c.kind() == SyntaxKind::NAME);
            let named_here = name.as_ref().is_some_and(|n| {
                let r = n.text_range();
                (usize::from(r.start()), usize::from(r.end())) == (start, end)
            });
            if !named_here || in_trait(&owner) {
                continue;
            }
            // A variant's field is as visible as its enum, and takes no visibility of its own (E0449): its enum is
            // widened instead, once.
            let variant = owner.ancestors().any(|n| n.kind() == SyntaxKind::VARIANT);
            let (owner, name) = match owner.ancestors().find(|n| n.kind() == SyntaxKind::ENUM).filter(|_| variant) {
                Some(e) if !enums.insert((path, usize::from(e.text_range().start()))) => continue,
                Some(e) => {
                    let name = e.children().find(|c| c.kind() == SyntaxKind::NAME);
                    (e, name)
                }
                None => (owner, name),
            };
            let name = name.map(|n| n.text().to_string()).unwrap_or_default();
            for owner in std::iter::once(owner.clone()).chain(cfg_twins(&owner, &name)) {
                if !done.insert(usize::from(owner.text_range().start())) {
                    continue;
                }
                let widened = match to {
                    Some(to) => widen_to(&owner, to),
                    None => widen(&owner),
                };
                if let Some((was, (s, e, text))) = widened {
                    edits.entry(path.to_string()).or_default().replace(s, e, text);
                    report.push(Widening { file: file.new_path.clone(), name: name.clone(), was });
                }
            }
            // Its tuple fields as far as it: no occurrence names one, built (`Name(`) or read (`.0`) past its module.
            let fields = owner.children().filter(|_| owner.kind() == SyntaxKind::STRUCT).filter(|c| c.kind() == SyntaxKind::TUPLE_FIELD_LIST);
            for (i, field) in fields.flat_map(|l| l.children().filter(|c| c.kind() == SyntaxKind::TUPLE_FIELD).collect::<Vec<_>>()).enumerate() {
                let widened = match to {
                    Some(to) => widen_to(&field, to),
                    None => widen(&field),
                };
                if let Some((was, (s, e, text))) = widened {
                    edits.entry(path.to_string()).or_default().replace(s, e, text);
                    report.push(Widening { file: file.new_path.clone(), name: format!("{name}.{i}"), was });
                }
            }
        }
    }
    Ok(())
}

/// The definitions beside `owner` (in its impl, trait or module) of its kind and name, each under a `cfg`: its twins on
/// the other side of a `cfg`, production's and the tests'. The index reads with `test` on and names one of them alone;
/// a caller in another crate compiles against the other.
fn cfg_twins(owner: &SyntaxNode, name: &str) -> Vec<SyntaxNode> {
    let gated = |n: &SyntaxNode| {
        ast::AnyHasAttrs::cast(n.clone()).is_some_and(|a| ast::HasAttrs::attrs(&a).any(|at| at.syntax().text().to_string().starts_with("#[cfg(")))
    };
    let Some(parent) = owner.parent() else { return Vec::new() };
    if !gated(owner) {
        return Vec::new();
    }
    parent
        .children()
        .filter(|n| n != owner && n.kind() == owner.kind() && gated(n))
        .filter(|n| n.children().find(|c| c.kind() == SyntaxKind::NAME).is_some_and(|c| c.text() == name))
        .collect()
}

/// The feature a crate's test helpers are under, which a crate above turns on for its tests.
pub const TEST_UTILS: &str = "test-utils";

/// The gate a definition another crate's tests name is opened to: a crate's tests build the libraries below without
/// `test`, so what those libraries' tests alone compile is not there.
pub const OPENED: &str = "#[cfg(any(test, feature = \"test-utils\"))]";

/// Opens each `#[cfg(test)]` over a definition another crate names after the move (its own, an inline module's around
/// it, its file's declaration's and those above it) to the test helpers' feature ([`OPENED`]): only the tests above
/// read it (the library's code could not have), and they turn the feature on ([`crate::outside`]). Each is reported;
/// returned by its file and the attribute's first byte, for what compiles the code under it ([`crate::outside::Reader::open`]).
/// One whose crate declares no test helpers' feature is refused.
pub fn open_gates(
    tree: &Tree,
    needed: &Needed,
    edits: &mut BTreeMap<String, Edits>,
    report: &mut Vec<Widening>,
) -> Result<BTreeMap<String, BTreeSet<usize>>, String> {
    // Each file's declaration: the file declaring it and where the declaration ends.
    let mut up: HashMap<&str, (&str, usize)> = HashMap::new();
    let decls = mods::decls(tree);
    for d in &decls {
        if let Some(child) = tree.module_files.get(&d.module) {
            up.insert(child.as_str(), (d.file.as_str(), d.end.saturating_sub(1)));
        }
    }
    let mut parsed: HashMap<String, SourceFile> = HashMap::new();
    let mut opened: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let mut refused = BTreeSet::new();
    // Each opened definition's own reads in its file follow it (census 3: records' words/store.rs, `fixture()` opened
    // for the tests above and the `#[cfg(test)]` FIXTURE it reads left to the tests alone): by name or in a format
    // string.
    let mut work: Vec<u32> = needed.items.iter().rev().copied().collect();
    let mut seen: BTreeSet<u32> = needed.items.clone();
    while let Some(sym) = work.pop() {
        let sym = &sym;
        let (Some((path, i)), Some(key)) = (tree.index.defs.get(sym), tree.def_key(*sym)) else { continue };
        let o = tree.index.files[path][*i];
        let lines = Lines::new(&tree.files[key].text);
        let Some(mut at) = lines.offset(o.line, o.col) else { continue };
        for read in same_file_reads(tree, path, &lines, at) {
            if seen.insert(read) {
                work.push(read);
            }
        }
        let mut key = key.clone();
        loop {
            let file = &tree.files[&key];
            let root = parsed.entry(file.path.clone()).or_insert_with(|| SourceFile::parse(&file.text, Edition::Edition2024).tree());
            let Some(token) = u32::try_from(at).ok().and_then(|a| root.syntax().token_at_offset(TextSize::from(a)).right_biased()) else { break };
            for item in token.parent_ancestors().filter_map(ast::AnyHasAttrs::cast) {
                for (s, e) in test_gates(&item) {
                    if !opened.entry(file.path.clone()).or_default().insert(s) {
                        continue;
                    }
                    if !declares(tree, file.krate, TEST_UTILS) {
                        refused.insert(format!("{}: a `#[cfg(test)]` another crate's tests read under, and {} declares no {TEST_UTILS} feature; not built yet", file.path, tree.layout.crates[file.krate].short));
                    }
                    // The piece holding the attribute writes it.
                    let holder = tree.cuts.get(&file.path).and_then(|keys| keys.iter().find(|k| tree.files[*k].holds(s))).unwrap_or(&key);
                    edits.entry(holder.clone()).or_default().replace(s, e, OPENED);
                    let name = item.syntax().children().find(|c| c.kind() == SyntaxKind::NAME).map(|n| n.text().to_string()).unwrap_or_default();
                    report.push(Widening { file: tree.files[holder].new_path.clone(), name, was: "cfg(test)".to_string() });
                }
            }
            let Some(&(declarer, end)) = up.get(file.path.as_str()) else { break };
            key = declarer.to_string();
            at = end;
        }
        // An opened field is set under the same gate where its file builds its struct: each `#[cfg(test)]` over such a
        // field of a struct expression there opens with it (census 3: accounts' sessions.rs, `fail_next_read`).
        let def_key = tree.def_key(*sym).cloned().unwrap_or_default();
        let Some(file) = tree.files.get(&def_key) else { continue };
        let root = parsed.entry(file.path.clone()).or_insert_with(|| SourceFile::parse(&file.text, Edition::Edition2024).tree()).clone();
        for o in tree.index.files.get(path).into_iter().flatten().filter(|o| !o.def && o.sym == *sym) {
            let Some(x) = lines.offset(o.line, o.col) else { continue };
            let Some(token) = u32::try_from(x).ok().and_then(|a| root.syntax().token_at_offset(TextSize::from(a)).right_biased()) else { continue };
            let Some(field) = token.parent_ancestors().take_while(|n| ast::Item::cast(n.clone()).is_none()).find_map(ast::RecordExprField::cast) else {
                continue;
            };
            for (s, e) in test_gates(&field) {
                if !opened.entry(file.path.clone()).or_default().insert(s) {
                    continue;
                }
                let holder = tree.cuts.get(&file.path).and_then(|keys| keys.iter().find(|k| tree.files[*k].holds(s))).unwrap_or(&def_key);
                edits.entry(holder.clone()).or_default().replace(s, e, OPENED);
            }
        }
    }
    if refused.is_empty() { Ok(opened) } else { Err(refused.into_iter().collect::<Vec<_>>().join("\n")) }
}

/// Each `#[cfg(test)]` on `node`: its bytes.
fn test_gates(node: &impl ast::HasAttrs) -> Vec<(usize, usize)> {
    node.attrs()
        .filter(|a| a.syntax().text().to_string().split_whitespace().collect::<String>() == "#[cfg(test)]")
        .map(|a| (usize::from(a.syntax().text_range().start()), usize::from(a.syntax().text_range().end())))
        .collect()
}

/// The definitions in the file at `path` the item defined at `at` reads: by an occurrence in its text, or by a format
/// string's capture (`{FIXTURE}`) naming one the file defines in the item's own module, unless a binding of the item
/// (a parameter, a `let`) has its name; none it holds under a `#[cfg(test)]` of its own, nor what a module it reads
/// through holds.
fn same_file_reads(tree: &Tree, path: &str, lines: &Lines, at: usize) -> Vec<u32> {
    let Some(text) = tree.files.get(path).map(|f| f.text.as_str()) else { return Vec::new() };
    let root = SourceFile::parse(text, Edition::Edition2024).tree();
    let Some(token) = u32::try_from(at).ok().and_then(|a| root.syntax().token_at_offset(TextSize::from(a)).right_biased()) else {
        return Vec::new();
    };
    let Some(item) = token.parent_ancestors().find_map(ast::Item::cast) else { return Vec::new() };
    let (s, e) = (usize::from(item.syntax().text_range().start()), usize::from(item.syntax().text_range().end()));
    let occs = tree.index.files.get(path).map_or(&[][..], Vec::as_slice);
    let here = |sym: u32| tree.index.defs.get(&sym).is_some_and(|(p, _)| p == path);
    // What the item holds under a `#[cfg(test)]` of its own is the tests' (census 13c: core's `run::cost`, its tests
    // module's `spin`; accounts' `Sessions::open`, setting its test-only field): the item's own gate is not among them.
    let tests: Vec<(usize, usize)> = item
        .syntax()
        .descendants()
        .skip(1)
        .filter_map(ast::AnyHasAttrs::cast)
        .filter(|x| ast::HasAttrs::attrs(x).any(|a| a.syntax().text().to_string().split_whitespace().collect::<String>() == "#[cfg(test)]"))
        .map(|x| (usize::from(x.syntax().text_range().start()), usize::from(x.syntax().text_range().end())))
        .collect();
    let read = |x: usize| s <= x && x < e && !tests.iter().any(|&(ts, te)| ts <= x && x < te);
    // A path through a module reads none of what the module holds.
    let module = |sym: u32| tree.index.sym(sym).is_some_and(|x| x.module().is_some());
    let mut out: Vec<u32> = occs
        .iter()
        .filter(|o| !o.def && here(o.sym) && !module(o.sym))
        .filter(|o| lines.offset(o.line, o.col).is_some_and(read))
        .map(|o| o.sym)
        .collect();
    // A capture names an item of the item's own module, not one a binding of its own shadows (census 7: rules'
    // index.rs, `artist_id(artist)`'s `{artist}` read as the `artist()` of its `#[cfg(test)] mod tests`).
    let home = inline_at(root.syntax(), s);
    let defined: HashMap<String, u32> = occs
        .iter()
        .filter(|o| o.def)
        .filter(|o| lines.offset(o.line, o.col).is_some_and(|x| inline_at(root.syntax(), x) == home))
        .filter_map(|o| Some((tree.index.sym(o.sym)?.item()?.1.to_string(), o.sym)))
        .collect();
    let bound: BTreeSet<String> =
        item.syntax().descendants().filter_map(ast::IdentPat::cast).filter_map(|p| ast::HasName::name(&p)).map(|n| n.text().to_string()).collect();
    for t in item.syntax().descendants_with_tokens().filter_map(|x| x.into_token()).filter(|t| t.kind() == SyntaxKind::STRING && read(usize::from(t.text_range().start()))) {
        out.extend(crate::cut::format_names(t.text()).into_iter().filter(|(_, name)| !bound.contains(name)).filter_map(|(_, name)| defined.get(&name).copied()));
    }
    out
}

/// Opens the test-only derive of the page's writer (`#[cfg_attr(test, derive(.., ts_rs::TS))]`) on a type one of the
/// page's types of another crate reads as a field after the move (census 3: domain's AutoplayMode, read by base's
/// playon_base.rs): that crate's tests build it without `test`, so it is derived under the feature of its crate after
/// the move that brings ts-rs in ([`ts_feature`]: domain's `ts`) too, which those tests turn on ([`crate::manifest`]).
/// Each is reported; returned by its file, the attribute's first byte and that feature
/// ([`crate::outside::Reader::open_ts`]). One whose crate has no such feature is refused.
pub fn open_ts(
    tree: &Tree,
    reader: &crate::outside::Reader,
    edits: &mut BTreeMap<String, Edits>,
    report: &mut Vec<Widening>,
) -> Result<BTreeMap<String, BTreeMap<usize, String>>, String> {
    use scip::types::descriptor::Suffix;
    let mut types = BTreeSet::new();
    for file in tree.files.values().filter(|f| !tree.gone.contains(&f.key)) {
        let spans = reader.ts_items(&file.path);
        if spans.is_empty() {
            continue;
        }
        for o in tree.occurrences(file).iter().filter(|o| !o.def) {
            let Some(s) = reader.offset(&file.path, o.line, o.col) else { continue };
            let typed = tree.index.sym(o.sym).is_some_and(|x| matches!(x.descs.last(), Some((_, Suffix::Type))));
            if typed && spans.iter().any(|(a, b, _)| *a <= s && s < *b) && tree.crate_after(o.sym).is_some_and(|n| n != file.to) {
                types.insert(o.sym);
            }
        }
    }
    let mut opened: BTreeMap<String, BTreeMap<usize, String>> = BTreeMap::new();
    let mut refused = BTreeSet::new();
    for sym in types {
        let (Some((path, i)), Some(key)) = (tree.index.defs.get(&sym), tree.def_key(sym)) else { continue };
        let o = tree.index.files[path][*i];
        let Some(at) = reader.offset(path, o.line, o.col) else { continue };
        let tests_alone = reader.ts_items(path).iter().any(|(a, b, g)| *a <= at && at < *b && *g == crate::outside::Gate::Tests);
        if !tests_alone {
            continue;
        }
        let file = &tree.files[key];
        let root = SourceFile::parse(&file.text, Edition::Edition2024).tree();
        let Some(token) = u32::try_from(at).ok().and_then(|a| root.syntax().token_at_offset(TextSize::from(a)).right_biased()) else { continue };
        let Some(item) = token.parent_ancestors().find_map(ast::Item::cast) else { continue };
        for attr in ast::HasAttrs::attrs(&item) {
            let flat: String = attr.syntax().text().to_string().split_whitespace().collect();
            let Some(rest) = flat.strip_prefix("#[cfg_attr(test,") else { continue };
            if !rest.contains("TS") {
                continue;
            }
            let s = usize::from(attr.syntax().text_range().start());
            if opened.get(&file.path).is_some_and(|m| m.contains_key(&s)) {
                continue;
            }
            // The crate the type is in after the move derives its writer under the feature that brings ts-rs in.
            let to = tree.files[key].to;
            let Some(feature) = ts_feature(tree, to) else {
                let short = &tree.layout.crates[to].short;
                refused.insert(format!("{}: a test-only derive of TS another crate's tests read, and {short} has no feature bringing ts-rs in; not built yet", file.path));
                continue;
            };
            let text = attr.syntax().text().to_string();
            let Some(p) = text.find("test") else { continue };
            let holder = tree.cuts.get(&file.path).and_then(|keys| keys.iter().find(|k| tree.files[*k].holds(s))).unwrap_or(key);
            edits.entry(holder.clone()).or_default().replace(s + p, s + p + 4, format!("any(test, feature = \"{feature}\")"));
            opened.entry(file.path.clone()).or_default().insert(s, feature);
            let name = item.syntax().children().find(|c| c.kind() == SyntaxKind::NAME).map(|n| n.text().to_string()).unwrap_or_default();
            report.push(Widening { file: tree.files[holder].new_path.clone(), name, was: "cfg_attr(test, derive(TS))".to_string() });
        }
    }
    if refused.is_empty() { Ok(opened) } else { Err(refused.into_iter().collect::<Vec<_>>().join("\n")) }
}

/// The feature of crate `k` that brings ts-rs in (`dep:ts-rs` among its entries): `ts`, else the test helpers', else the
/// first by name; none where none does.
fn ts_feature(tree: &Tree, k: usize) -> Option<String> {
    let path = tree.layout.root.join(crate::layout::join(&tree.layout.crates[k].dir, "Cargo.toml"));
    let doc = std::fs::read_to_string(path).ok()?.parse::<toml_edit::DocumentMut>().ok()?;
    let features = doc.get("features")?.as_table_like()?;
    let brings = |name: &str| {
        features.get(name).and_then(|v| v.as_array()).is_some_and(|a| a.iter().any(|e| e.as_str() == Some("dep:ts-rs")))
    };
    let mut names: Vec<String> = features.iter().map(|(n, _)| n.to_string()).filter(|n| brings(n)).collect();
    names.sort_by_key(|n| (n != "ts", n != TEST_UTILS, n.clone()));
    names.into_iter().next()
}

/// Whether crate `k`'s manifest declares feature `name`.
fn declares(tree: &Tree, k: usize, name: &str) -> bool {
    let path = tree.layout.root.join(crate::layout::join(&tree.layout.crates[k].dir, "Cargo.toml"));
    let doc = std::fs::read_to_string(path).ok().and_then(|t| t.parse::<toml_edit::DocumentMut>().ok());
    doc.is_some_and(|d| d.get("features").and_then(|f| f.get(name)).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A method's `pub` goes before its `fn`: after its doc comments (`///` or `/** */`), its attributes and plain comments,
    /// never before the first of them (the accessors fixture's `base` once read `pub /// Nothing added.`).
    #[test]
    fn a_visibility_goes_before_the_items_keyword_after_its_comments_and_attributes() {
        for lead in ["/// Nothing added.\n    ", "/// Nothing added.\n    #[inline]\n    ", "/** Nothing. */\n    ", "// plain\n    ", ""] {
            let text = format!("impl Kind {{\n    {lead}fn base(&self) -> u32 {{\n        0\n    }}\n}}\n");
            let parsed = SourceFile::parse(&text, Edition::Edition2024).tree();
            let f = parsed.syntax().descendants().find(|n| n.kind() == SyntaxKind::FN).unwrap();
            let at = text.find("fn base").unwrap();
            assert_eq!(widen(&f), Some((String::new(), (at, at, "pub ".to_string()))), "lead {lead:?}");
        }
    }
}
