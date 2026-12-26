//! The extension traits (docs/versions/0.20.md, "The mover": the traits; the owner's ruling): each owner's methods on
//! a hub move into a trait of its own, `pub trait <Owner>Data` for the user data (`<Owner><Type>` for another hub), in
//! its crate, implemented there for the hub. The tool's table names each method's trait, the owner's crate and the
//! trait's file (`traits.tsv`: unit, trait, crate, file, why). The plan's cut gives the methods' piece to that crate;
//! here it takes the trait's file as its place, and its impl becomes the trait's declaration and its impl for the type:
//! each method's doc and signature go on the declaration, its body into the impl, where it reads a private field of the
//! type, `self.f`, as `self.f()`, an accessor the type gains (`self.f_field()` where the type has another method `f`:
//! [`crate::accessors`], listed for the ratchet). The piece
//! says what it holds in its own module doc.
//!
//! The call sites follow by the tool's table (`trait-uses.tsv`: a file, the method name's span as the index gives it,
//! the unit, how): a file calling one where it sees the trait (`use`) imports the trait once. A method called where the
//! trait is not seen, below its crate or beside it (`in_store`, B1b's list), keeps its body in the hub's crate, renamed
//! `<name>_in_store` and public, the plan's row for it set aside; those callers call it by that name, and the trait
//! declares it after its moved methods, its impl forwarding to it. A free item of the file the plan sends to the
//! trait's crate too (its own row's: the cut gave it to the piece) stays in the trait's file as written, above the
//! trait, its privacy kept. A piece holding methods of several traits (of one crate) parts by its impls, one piece a
//! trait, each at its trait's file ([`part`]), each free item with the trait whose methods reach it ([`homes`]); a type
//! written with lifetimes alone (`Rows<'_>`) keeps them in its impl's header. A trait fed by pieces of several files is
//! written once, in its first piece's file: each other piece joins it, its impl's methods into the trait's impl after
//! the first's, its uses each name once, its other items with it ([`join`]). Refused, not built yet: a call from a test
//! (`test`), a trait whose every method stays, a piece holding other items than its trait's methods and those, an impl
//! holding two traits' methods, a piece of several traits holding any other item than their impls, uses, free items,
//! impls of those and tests' modules, a member that is not a function, a qualified function (`async`, `const`, `unsafe`), a staying
//! method whose parameters are not plain names, an impl with generics or of a type written by its path, a write to the
//! type's field, a read of its private tuple field (an accessor needs a name), one trait's methods on two types, two
//! impls of one trait's methods in one piece.

use std::collections::{BTreeMap, BTreeSet};

use ra_ap_syntax::ast::{HasGenericParams, HasModuleItem, HasName, HasVisibility};
use ra_ap_syntax::{AstNode, Edition, SourceFile, SyntaxKind, ast};

use crate::accessors::{Names, self_field, struct_of, written};
use crate::cut::line_end;
use crate::edit::{Copies, Lines};
use crate::impls::named;
use crate::paths::occurrences_at;
use crate::receiver::unit_sym;
use crate::tree::{Place, Tree};

/// A method's row of the tool's traits table: its trait, the owner's crate, the trait's file; and whether its body
/// stays in the hub's crate (a caller there, `in_store`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub trait_: String,
    pub krate: usize,
    pub file: String,
    pub stays: bool,
}

/// The units of the methods whose bodies stay in the hub's crate: those the tool's trait-uses table calls `in_store`
/// somewhere. The plan's rows for them are set aside before the move.
pub fn staying(uses: &str) -> Result<BTreeSet<String>, String> {
    let mut lines = uses.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let Some(head) = lines.next() else { return Ok(BTreeSet::new()) };
    let head: Vec<&str> = head.split('\t').collect();
    let col = |name: &str| head.iter().position(|c| *c == name).ok_or_else(|| format!("trait uses: no {name} column"));
    let (unit, how) = (col("unit")?, col("how")?);
    let mut out = BTreeSet::new();
    for line in lines {
        let cells: Vec<&str> = line.split('\t').collect();
        if cells.get(how) == Some(&"in_store") {
            out.insert(cells.get(unit).ok_or_else(|| format!("trait uses: {line}: too few columns"))?.to_string());
        }
    }
    Ok(out)
}

/// What the traits write: each impl made a trait's (its piece's key, where its self type starts), for
/// [`crate::impls::kept`]; each change by file key; the methods moved into traits and the private fields their bodies
/// read, kept as they are by the visibility step ([`crate::vis`]); each type's fields read, with their types, for the
/// accessors ([`crate::accessors`]); the trait modules call sites in other crates import their traits through, for
/// the visibility step; the trait's first pieces holding several impls of its methods, joined once written
/// ([`one_impl`]).
#[derive(Debug, Default)]
pub struct Traits {
    pub several: BTreeSet<String>,
    pub impls: BTreeSet<(String, usize)>,
    pub edits: BTreeMap<String, Vec<(usize, usize, String)>>,
    pub methods: BTreeSet<u32>,
    pub fields: BTreeSet<u32>,
    pub read: BTreeMap<u32, BTreeMap<String, String>>,
    pub modules: BTreeSet<Place>,
    /// Each import of a trait from another crate: the file's key, the call it is for, and the trait's module.
    pub uses: Vec<(String, usize, Place)>,
}

/// The files holding the traits table's methods that move (not `staying`), for [`Tree::place`] to cut a file the plan
/// moves whole that holds one.
pub fn files(tree: &Tree, table: &str, staying: &BTreeSet<String>) -> Result<BTreeSet<String>, String> {
    let mut out = BTreeSet::new();
    let mut lines = table.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let Some(head) = lines.next() else { return Ok(out) };
    let at = head.split('\t').position(|c| c == "unit").ok_or_else(|| "traits: no unit column".to_string())?;
    for line in lines {
        let unit = line.split('\t').nth(at).ok_or_else(|| format!("traits: {line}: too few columns"))?;
        if staying.contains(unit) {
            continue;
        }
        let sym = unit_sym(tree, unit).map_err(|e| format!("traits: {e}"))?;
        out.extend(tree.def_key(sym).cloned());
    }
    Ok(out)
}

/// The tool's traits table by method, each piece holding its methods placed at its trait's file. Read after the plan's
/// units are placed, before any path is read: a piece's module is where its paths are written from.
pub fn place(tree: &mut Tree, table: &str, staying: &BTreeSet<String>) -> Result<BTreeMap<u32, Row>, String> {
    let mut rows = BTreeMap::new();
    let mut lines = table.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let Some(head) = lines.next() else { return Ok(rows) };
    let head: Vec<&str> = head.split('\t').collect();
    let col = |name: &str| head.iter().position(|c| *c == name).ok_or_else(|| format!("traits: no {name} column"));
    let cols = [col("unit")?, col("trait")?, col("crate")?, col("file")?];
    for line in lines {
        let cells: Vec<&str> = line.split('\t').collect();
        let cell = |i: usize| cells.get(cols[i]).copied().ok_or_else(|| format!("traits: {line}: too few columns"));
        let short = cell(2)?;
        let krate = tree.layout.by_short(short).ok_or_else(|| format!("traits: {short}: no crate of that name"))?;
        let sym = unit_sym(tree, cell(0)?).map_err(|e| format!("traits: {e}"))?;
        // A file whose cut is refused stays as read: its refusal is said already ([`Tree::cut_refused`]).
        if tree.def_key(sym).is_some_and(|k| tree.cut_refused.contains(k)) {
            continue;
        }
        let stays = staying.contains(cell(0)?);
        rows.insert(sym, Row { trait_: cell(1)?.to_string(), krate, file: cell(3)?.to_string(), stays });
    }
    let mut pieces: BTreeMap<String, BTreeMap<String, &Row>> = BTreeMap::new();
    for (sym, row) in rows.iter().filter(|(_, r)| !r.stays) {
        let name = &tree.index.names[*sym as usize];
        let key = tree.def_key(*sym).ok_or_else(|| format!("traits: {name}: not defined in the tree"))?;
        let file = &tree.files[key];
        if file.held.is_none() {
            return Err(format!("traits: {name}: its whole file moves; a trait's methods move cut from it"));
        }
        if file.to != row.krate {
            let short = |k: usize| tree.layout.crates[k].short.clone();
            return Err(format!("traits: {name}: the plan places it in {}, its trait's crate is {}", short(file.to), short(row.krate)));
        }
        pieces.entry(key.clone()).or_default().insert(row.trait_.clone(), row);
    }
    let mut placed = Vec::new();
    for (key, traits) in &pieces {
        match traits.values().collect::<Vec<_>>()[..] {
            [row] => placed.push((key.clone(), (*row).clone())),
            _ => placed.extend(part(tree, key, traits, &rows)?),
        }
    }
    // A trait fed by pieces of several files: each after the first joins the first's file ([`join`]).
    let mut first: BTreeMap<&str, &str> = BTreeMap::new();
    for (key, row) in &placed {
        match first.get(row.trait_.as_str()) {
            Some(home) => {
                tree.trait_join.insert(key.clone(), home.to_string());
            }
            None => {
                first.insert(&row.trait_, key);
            }
        }
    }
    // A trait fed by pieces of two or more source files, one holding items of its own: a folder, each such source's
    // own items beside its mod.rs ([`own_apart`]).
    let mut sources: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (key, row) in &placed {
        sources.entry(row.trait_.clone()).or_default().insert(tree.files[key].path.clone());
    }
    let mut owning: BTreeMap<String, Own> = BTreeMap::new();
    for (key, row) in &placed {
        if sources[&row.trait_].len() > 1
            && let Some(own) = own_items(&tree.files[key])
        {
            owning.insert(key.clone(), own);
        }
    }
    let apart: BTreeSet<String> = placed.iter().filter(|(k, _)| owning.contains_key(k)).map(|(_, r)| r.trait_.clone()).collect();
    let mut stems = Vec::new();
    for (key, row) in placed {
        let src = &tree.layout.crates[row.krate].src;
        let rel = row.file.strip_prefix(&format!("{src}/")).ok_or_else(|| format!("traits: {}: outside {src}", row.file))?;
        let module = crate::tree::module_of(rel).map_err(|e| format!("traits: {e}"))?;
        // The folder its stems go to: a mod.rs's or lib.rs's own directory (the trait staying in it), else the
        // file's path less `.rs` (the trait becoming its mod.rs).
        let (folder, own_dir) = match row.file.rsplit_once('/') {
            Some((dir, "mod.rs" | "lib.rs")) => (dir, true),
            _ => (row.file.strip_suffix(".rs").ok_or_else(|| format!("traits: {}: not a file of Rust", row.file))?, false),
        };
        let new_path = if apart.contains(&row.trait_) && !own_dir { format!("{folder}/mod.rs") } else { row.file.clone() };
        if let Some(own) = owning.remove(&key) {
            stems.push((key.clone(), folder.to_string(), module.clone(), own));
        }
        let file = tree.files.get_mut(&key).expect("a definition's piece");
        (file.new_path, file.new_module) = (new_path, Some(module));
    }
    // Each source's stem, by its trait's folder ([`stem_names`]); one two sources share, or naming a file the folder
    // holds already, is refused: a numbered name would say nothing of what it holds.
    let mut by_folder: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (n, (_, folder, ..)) in stems.iter().enumerate() {
        by_folder.entry(folder.clone()).or_default().push(n);
    }
    let mut names = vec![String::new(); stems.len()];
    for (folder, ns) in &by_folder {
        let files: Vec<&crate::tree::File> = ns.iter().map(|&n| &tree.files[&stems[n].0]).collect();
        let sources: Vec<(String, Vec<String>)> = files
            .iter()
            .map(|f| (tree.layout.crates[f.krate].short.clone(), f.module.as_ref().map(|m| m.path.clone()).unwrap_or_default()))
            .collect();
        let named = stem_names(&sources);
        for (i, stem) in named.iter().enumerate() {
            if let Some(j) = (0..i).find(|&j| named[j] == *stem) {
                return Err(format!("traits: {folder}: {} and {} would both be its module {stem}; refused", files[j].path, files[i].path));
            }
            let places = [format!("{folder}/{stem}.rs"), format!("{folder}/{stem}/mod.rs")];
            if let Some(there) = tree.files.values().find(|f| places.contains(&f.new_path)) {
                return Err(format!("traits: {folder}: {} would be its module {stem}, {} is; refused", files[i].path, there.path));
            }
            // The file already there the stems are declared in (a mod.rs or lib.rs the pieces join): its own names.
            let target = ["mod.rs", "lib.rs"].iter().find_map(|n| tree.files.get(&format!("{folder}/{n}")));
            if let Some(file) = target {
                let at = occurrences_at(tree, file);
                let kind = |s: usize, e: usize| at.get(&(s, e)).and_then(|sym| tree.index.sym(*sym)).and_then(|y| Ns::of(y.descs.last()?.1));
                if let Some(why) = stem_clash(&file.text, stem, &kind) {
                    return Err(format!("traits: {folder}: {} would be its module {stem}, {} binds {why}; refused", files[i].path, file.path));
                }
            }
            names[ns[i]].clone_from(stem);
        }
    }
    for ((key, folder, module, own), stem) in stems.into_iter().zip(names) {
        own_apart(tree, &key, (&folder, &module, stem), own);
    }
    Ok(rows)
}

/// A name's namespace, as a stem's module could clash with it: the type namespace (a module's, a type's), or the
/// value namespace alone (a function's, a constant's, a static's), or another (a macro's).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Ns {
    Type,
    Value,
    Other,
}

impl Ns {
    /// The namespace of a symbol by its last descriptor's suffix.
    fn of(suffix: scip::types::descriptor::Suffix) -> Option<Ns> {
        use scip::types::descriptor::Suffix;
        match suffix {
            Suffix::Namespace | Suffix::Type => Some(Ns::Type),
            Suffix::Term | Suffix::Method => Some(Ns::Value),
            Suffix::Macro => Some(Ns::Other),
            _ => None,
        }
    }
}

/// What a file's top level (`text`) binds that a stem's module `stem` would clash with, said for a refusal: an item of
/// the type namespace of its name (a module, struct, enum, union, trait or type alias), or a use leaf binding it that
/// names a module or type, by `kind` (the namespace of what a leaf's name, at its bytes, reads). A function, constant
/// or static binds the value namespace alone, so does not clash; a glob binds nothing the stem's declaration does not
/// shadow. The text alone does not tell a leaf's kind: one the index says nothing of is refused all the same.
fn stem_clash(text: &str, stem: &str, kind: &dyn Fn(usize, usize) -> Option<Ns>) -> Option<String> {
    let parsed = SourceFile::parse(text, Edition::Edition2024).tree();
    parsed.items().find_map(|item| {
        let named = |what: &str| {
            let name = ast::AnyHasName::cast(item.syntax().clone())?.name()?;
            (name.text() == stem).then(|| format!("the {what} {stem}"))
        };
        match &item {
            ast::Item::Module(_) => named("module"),
            ast::Item::Struct(_) => named("struct"),
            ast::Item::Enum(_) => named("enum"),
            ast::Item::Union(_) => named("union"),
            ast::Item::Trait(_) => named("trait"),
            ast::Item::TypeAlias(_) => named("type alias"),
            ast::Item::Use(u) => use_clash(&u.use_tree()?, None, stem, kind),
            _ => None,
        }
    })
}

/// The modules a file the move writes (`text`) declares at its top level whose names a use there binds too, of the type
/// namespace: each clashing. A leaf's kind is `ns` of its use's path, its names as written (the written text's leaves
/// are not the index's); a function, a constant or a static binds the value namespace alone and does not clash, as a
/// module's own function re-exported by its name (`mod router; pub use self::router::router;`). One `ns` does not
/// tell is said all the same.
pub(crate) fn declared_and_used(text: &str, ns: &dyn Fn(&[String]) -> Option<Ns>) -> Vec<String> {
    let parsed = SourceFile::parse(text, Edition::Edition2024).tree();
    let items: Vec<ast::Item> = parsed.items().collect();
    let modules: BTreeSet<String> = items
        .iter()
        .filter_map(|i| match i {
            ast::Item::Module(m) => m.name().map(|n| n.text().to_string()),
            _ => None,
        })
        .collect();
    let mut leaves = Vec::new();
    for tree in items.iter().filter_map(|i| if let ast::Item::Use(u) = i { u.use_tree() } else { None }) {
        use_leaves(&tree, "", &mut leaves);
    }
    // Each leaf's path as written, its rename aside; a glob binds nothing a module's declaration does not shadow.
    let segs = |path: &str| -> Vec<String> { path.split_whitespace().next().unwrap_or_default().split("::").map(String::from).collect() };
    let clashing = |(path, bound): &(String, String)| !bound.ends_with('*') && modules.contains(bound) && ns(&segs(path)) != Some(Ns::Value);
    let named: BTreeSet<String> = leaves.iter().filter(|l| clashing(l)).map(|(_, bound)| bound.clone()).collect();
    named.into_iter().collect()
}

/// What a use's path (`segs`, its names as written) names, by the index: the namespace of the symbols whose last names
/// are the path's last two (one, where it has one), its `crate`, `self` and `super` aside. The type namespace where any
/// is a module, type or trait; the value namespace where all are functions, constants or statics; none where the index
/// holds no such symbol (a crate's name alone, a module the move made).
pub(crate) fn leaf_ns(index: &crate::index::Index, segs: &[String]) -> Option<Ns> {
    let names: Vec<&str> = segs.iter().map(String::as_str).filter(|s| !matches!(*s, "crate" | "self" | "super")).collect();
    let tail = &names[names.len().saturating_sub(2)..];
    if tail.is_empty() {
        return None;
    }
    let kinds: BTreeSet<Ns> = index
        .syms
        .iter()
        .flatten()
        .filter(|s| s.descs.len() >= tail.len() && s.descs[s.descs.len() - tail.len()..].iter().map(|(n, _)| n.as_str()).eq(tail.iter().copied()))
        .filter_map(|s| s.descs.last().and_then(|(_, suffix)| Ns::of(*suffix)))
        .collect();
    if kinds.contains(&Ns::Type) {
        Some(Ns::Type)
    } else {
        kinds.first().copied()
    }
}

/// A use tree's leaf binding `stem` in the type namespace ([`stem_clash`]); `above`: the name of the path a list is
/// under, which a `self` leaf reads.
fn use_clash(tree: &ast::UseTree, above: Option<ast::NameRef>, stem: &str, kind: &dyn Fn(usize, usize) -> Option<Ns>) -> Option<String> {
    if let Some(list) = tree.use_tree_list() {
        let last = tree.path().and_then(|p| p.segment()?.name_ref()).or(above);
        return list.use_trees().find_map(|t| use_clash(&t, last.clone(), stem, kind));
    }
    if tree.star_token().is_some() {
        return None;
    }
    let own = tree.path()?.segment()?.name_ref()?;
    let read = if own.text() == "self" { above? } else { own };
    let bound = match tree.rename() {
        Some(r) => r.name()?.text().to_string(),
        None => read.text().to_string(),
    };
    if bound != stem {
        return None;
    }
    let r = read.syntax().text_range();
    match kind(r.start().into(), r.end().into()) {
        Some(Ns::Type) => Some(format!("a type or module as {stem}")),
        Some(_) => None,
        None => Some(format!("{stem}, of a kind the index does not say")),
    }
}

/// The stems of one trait's sources, each by its crate's short name and its module's path: each the shortest end of
/// its path no other's ends with, its names joined by `_`; one no end of its own tells apart (another crate's of
/// the same path, or one its path ends) takes its crate's name before its whole path.
pub(crate) fn stem_names(sources: &[(String, Vec<String>)]) -> Vec<String> {
    let named = |i: usize, (krate, path): &(String, Vec<String>)| {
        let apart = |k: usize| sources.iter().enumerate().all(|(j, (_, o))| j == i || !o.ends_with(&path[path.len() - k..]));
        match (1..=path.len()).find(|&k| apart(k)) {
            Some(k) => path[path.len() - k..].join("_"),
            None => std::iter::once(krate.as_str()).chain(path.iter().map(String::as_str)).collect::<Vec<_>>().join("_"),
        }
    };
    sources.iter().enumerate().map(|(i, s)| named(i, s)).collect()
}

/// A piece's own items ([`own_items`]): each one's chunk, and its uses' (each piece keeps the uses it reads).
type Own = (Vec<(usize, usize)>, Vec<(usize, usize)>);

/// The items a piece holds of its own, all but its uses and its impls of a type it does not define (the hub's: its
/// trait's), each by its chunk: from its line's start to the line after it, the blank lines below it with it; with
/// the piece's uses' chunks. An impl goes with the type it is for, inherent or of any trait. None: it holds none.
fn own_items(file: &crate::tree::File) -> Option<Own> {
    let parsed = SourceFile::parse(&file.text, Edition::Edition2024).tree();
    let lines = Lines::new(&file.text);
    let range = |i: &ast::Item| {
        let s = usize::from(i.syntax().text_range().start());
        let s = lines.offset(u32::try_from(lines.line_of(s)).unwrap_or(u32::MAX), 0).unwrap_or(s);
        let mut e = line_end(&file.text, usize::from(i.syntax().text_range().end()));
        while e < file.text.len() && file.text[e..line_end(&file.text, e)].trim().is_empty() {
            e = line_end(&file.text, e);
        }
        (s, e)
    };
    let held = file.held.clone().unwrap_or_default();
    let holds = |i: &ast::Item| {
        let (s, e) = (usize::from(i.syntax().text_range().start()), usize::from(i.syntax().text_range().end()));
        held.iter().any(|&(a, b)| a <= s && e <= b)
    };
    let items: Vec<ast::Item> = parsed.items().filter(holds).collect();
    // The types the piece defines, by name: an impl's self type is one when its path's last name is (generics aside).
    let types: BTreeSet<String> = items
        .iter()
        .filter(|i| matches!(i, ast::Item::Struct(_) | ast::Item::Enum(_) | ast::Item::Union(_)))
        .filter_map(|i| ast::AnyHasName::cast(i.syntax().clone())?.name().map(|n| n.text().to_string()))
        .collect();
    let for_own = |imp: &ast::Impl| match imp.self_ty() {
        Some(ast::Type::PathType(p)) => p.path().and_then(|p| p.segment()?.name_ref()).is_some_and(|n| types.contains(n.text())),
        _ => false,
    };
    let goes = |i: &&ast::Item| match i {
        ast::Item::Use(_) => false,
        ast::Item::Impl(imp) => for_own(imp),
        _ => true,
    };
    let own: Vec<(usize, usize)> = items.iter().filter(goes).map(range).collect();
    let uses = items.iter().filter(|i| matches!(i, ast::Item::Use(_))).map(range).collect();
    (!own.is_empty()).then_some((own, uses))
}

/// A stem piece's ranges: its uses' and its own items', in the order of its text, as a piece's are (what it leaves
/// out is read between them, in that order: a use below an own item would leave that item out).
fn held_in_order(uses: &[(usize, usize)], own: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut held: Vec<(usize, usize)> = uses.iter().chain(own).copied().collect();
    held.sort_unstable();
    held
}

/// A piece (`key`) of a trait fed by several source files, its own items `own` ([`own_items`]): those go to a piece of
/// their own, `<key>#<stem>.rs`, a module in the trait's folder (`at`: its path, its module, the stem, [`stem_names`]),
/// with the definitions in them; the piece keeps the rest, and the uses besides. Its key names its file: a cut's piece
/// is `<path>#<crate>`, and census 2's stem `served` of `parts/served.rs`, keyed `<path>#served`, took the place of
/// its piece going to the served crate.
fn own_apart(tree: &mut Tree, key: &str, at: (&str, &[String], String), (own, uses): Own) {
    let (folder, module, stem) = at;
    let file = &tree.files[key];
    let lines = Lines::new(&file.text);
    let held = file.held.clone().unwrap_or_default();
    let mut less = Vec::new();
    for &(s, e) in &held {
        let mut parts = vec![(s, e)];
        for &(a, b) in &own {
            parts = parts.into_iter().flat_map(|(s, e)| [(s, e.min(a)), (s.max(b), e)]).filter(|(s, e)| s < e).collect();
        }
        // A part of nothing but blank lines was what parted its own items from the rest: it goes with them.
        less.extend(parts.into_iter().filter(|&(s, e)| !file.text[s..e].trim().is_empty()));
    }
    let k = format!("{key}#{stem}.rs");
    assert!(!tree.files.contains_key(&k), "{k}: a stem's piece takes the key of a piece there already");
    let apart = crate::tree::File {
        key: k.clone(),
        path: file.path.clone(),
        text: file.text.clone(),
        krate: file.krate,
        lib: file.lib,
        module: file.module.clone(),
        new_module: Some(module.iter().cloned().chain([stem.clone()]).collect()),
        to: file.to,
        new_path: format!("{folder}/{stem}.rs"),
        held: Some(held_in_order(&uses, &own)),
        dropped: file.dropped.clone(),
    };
    let path = file.path.clone();
    let defs: Vec<(usize, u32)> = tree.index.files.get(&path).into_iter().flatten().filter(|o| o.def).filter_map(|o| Some((lines.offset(o.line, o.col)?, o.sym))).collect();
    let source = format!("`{}`'s `{}`", tree.layout.crates[file.krate].short, file.module.as_ref().map(|m| m.path.join("::")).unwrap_or_default());
    tree.stems.insert(k.clone(), format!("//! What the trait's methods from {source} read of their own file, as it held it.\n"));
    tree.files.get_mut(key).expect("a definition's piece").held = Some(less);
    tree.files.insert(k.clone(), apart);
    tree.cuts.entry(path).or_default().push(k.clone());
    definitions_go(tree, &defs, key, &own, &k);
}

/// Each of a file's definitions (`defs`: where it starts, its symbol) that piece `key` holds within `own` goes to piece `to`.
fn definitions_go(tree: &mut Tree, defs: &[(usize, u32)], key: &str, own: &[(usize, usize)], to: &str) {
    for &(at, sym) in defs {
        if own.iter().any(|&(s, e)| s <= at && at < e) && tree.cut_defs.get(&sym).is_some_and(|d| d == key) {
            tree.cut_defs.insert(sym, to.to_string());
        }
    }
}

/// A piece (`key`) holding methods of several traits (`traits`, by name), parted by its impls, one piece a trait: the
/// first trait's keeps the key, each other's is a piece of its own (`<key>#<trait>`); each holds the piece less the
/// other traits' impls (each impl's chunk, from the line after the item before it), the definitions in it with it.
/// Each free item (a function, constant, static, struct, enum or type alias) goes with its chunk, and the impls of it
/// as a type, to the piece of the trait whose methods reach it ([`parted`]); what another piece reads of one is noted
/// in [`Tree::trait_shared`], made `pub` by the visibility step, and that piece imports it as a sibling
/// ([`crate::paths`]). Its uses go to each, which keeps those it reads ([`crate::imports`]). Refused, not built yet:
/// an impl holding two traits' methods, one holding none not of a free type, any other item.
fn part(tree: &mut Tree, key: &str, traits: &BTreeMap<String, &Row>, rows: &BTreeMap<u32, Row>) -> Result<Vec<(String, Row)>, String> {
    let file = &tree.files[key];
    let (path, text) = (file.path.clone(), file.text.clone());
    let lines = Lines::new(&text);
    let line = |at: usize| lines.line_of(at) + 1;
    let defs: Vec<(usize, u32)> = tree.index.files.get(&path).into_iter().flatten().filter(|o| o.def).filter_map(|o| Some((lines.offset(o.line, o.col)?, o.sym))).collect();
    let reads: Vec<(usize, u32)> = tree.index.files.get(&path).into_iter().flatten().filter(|o| !o.def).filter_map(|o| Some((lines.offset(o.line, o.col)?, o.sym))).collect();
    let trait_of = |sym: u32| rows.get(&sym).filter(|r| !r.stays).map(|r| r.trait_.clone());
    let these = || traits.keys().cloned().collect::<Vec<_>>().join(" and ");
    let read = parted(&text, &|at| file.holds(at), &defs, &reads, &trait_of).map_err(|(s, why)| match why {
        Refused::Impl(n) => format!("{path}: line {}: an impl beside methods of {} in one piece, holding {n} of them; not built yet", line(s), these()),
        Refused::Item => format!("{path}: line {}: an item beside methods of {} in one piece; not built yet", line(s), these()),
    })?;
    let mut spans: Vec<((usize, usize), &str)> = Vec::new();
    for (chunk, home) in &read.spans {
        let (t, _) = traits.get_key_value(home).ok_or_else(|| format!("{path}: a chunk placed with {home}, a trait not in its piece"))?;
        spans.push((*chunk, t.as_str()));
    }
    let shared = read.shared;
    let held = file.held.clone().unwrap_or_default();
    let less = |others: &[(usize, usize)]| -> Vec<(usize, usize)> {
        let mut out = held.clone();
        for &(a, b) in others {
            out = out.into_iter().flat_map(|(s, e)| [(s, e.min(a)), (s.max(b), e)]).filter(|(s, e)| s < e).collect();
        }
        out
    };
    let mut made = Vec::new();
    for (n, (name, row)) in traits.iter().enumerate() {
        let others: Vec<(usize, usize)> = spans.iter().filter(|(_, t)| *t != name.as_str()).map(|&(c, _)| c).collect();
        let own: Vec<(usize, usize)> = spans.iter().filter(|(_, t)| *t == name.as_str()).map(|&(c, _)| c).collect();
        let k = if n == 0 { key.to_string() } else { format!("{key}#{name}") };
        made.push((k, less(&others), own, (*row).clone()));
    }
    let piece = |k: &str, held: Vec<(usize, usize)>, f: &crate::tree::File| crate::tree::File {
        key: k.to_string(),
        path: f.path.clone(),
        text: f.text.clone(),
        krate: f.krate,
        lib: f.lib,
        module: f.module.clone(),
        new_module: f.new_module.clone(),
        to: f.to,
        new_path: f.new_path.clone(),
        held: Some(held),
        dropped: f.dropped.clone(),
    };
    let pieces: Vec<crate::tree::File> = made.iter().map(|(k, held, ..)| piece(k, held.clone(), file)).collect();
    for p in pieces {
        if p.key != key {
            tree.cuts.entry(path.clone()).or_default().push(p.key.clone());
        }
        tree.files.insert(p.key.clone(), p);
    }
    tree.trait_shared.extend(shared);
    // Each definition in another trait's impl or free item to that trait's piece.
    for (k, _, own, _) in made.iter().skip(1) {
        definitions_go(tree, &defs, key, own, k);
    }
    Ok(made.into_iter().map(|(k, .., row)| (k, row)).collect())
}

/// A piece parted by its traits, as [`parted`] reads it: each chunk it parts by (in order) and the trait whose piece
/// takes it, and the definitions read from another trait's piece than theirs (made `pub`, [`Tree::trait_shared`]).
#[derive(Debug, PartialEq, Eq)]
struct Parted {
    spans: Vec<((usize, usize), String)>,
    shared: BTreeSet<u32>,
}

/// An item of a piece parted by its traits that [`parted`] refuses: an impl holding methods of this many traits (none:
/// of no free type of the piece either), or another kind of item.
#[derive(Debug, PartialEq, Eq)]
enum Refused {
    Impl(usize),
    Item,
}

/// A piece holding methods of several traits, read for [`part`]: `text` its file's, `held` whether it holds a byte,
/// `defs` and `reads` the index's definitions and other occurrences (where each starts, its symbol), `trait_of` a
/// moving method's trait. An impl of one trait's methods is that trait's chunk; a free item (a function, constant,
/// static, struct, enum or type alias) goes with its chunk, and the impls of it as a type (one of no trait's methods,
/// a trait impl too), to the trait reaching it ([`homes`]): what a chunk reads of the item, or of what it defines,
/// names it. A tests' module (inline, under a test's `cfg`) goes with what it reads there (a free item, a trait's
/// method), placed as a free item those name would be. Refused, where: an impl of several traits' methods, one of none
/// not of a free type, another item.
fn parted(text: &str, held: &dyn Fn(usize) -> bool, defs: &[(usize, u32)], reads: &[(usize, u32)], trait_of: &dyn Fn(u32) -> Option<String>) -> Result<Parted, (usize, Refused)> {
    let syntax = SourceFile::parse(text, Edition::Edition2024).tree();
    let items: Vec<(usize, usize, ast::Item)> = syntax.items().map(|i| (i.syntax().text_range().start().into(), i.syntax().text_range().end().into(), i)).collect();
    let within = |at: usize, (s, e): (usize, usize)| s <= at && at < e;
    // Each impl of one trait's methods: its chunk and that trait; each trait's methods in the piece; each free item:
    // its chunks (its own, then its impls'), its definition, its name; each impl of no trait's methods: its chunk,
    // where its type is named, where it starts.
    let mut traits: Vec<((usize, usize), String)> = Vec::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    type FreeItem = (Vec<(usize, usize)>, u32, String);
    let mut frees: Vec<FreeItem> = Vec::new();
    let mut typed: Vec<((usize, usize), usize, usize)> = Vec::new();
    let mut tests: Vec<((usize, usize), usize, usize)> = Vec::new();
    for (n, (s, e, item)) in items.iter().enumerate() {
        if !held(*s) {
            continue;
        }
        let from = n.checked_sub(1).map_or_else(|| text[..*s].rfind('\n').map_or(0, |i| i + 1), |m| line_end(text, items[m].1));
        let chunk = (from, line_end(text, *e));
        match item {
            ast::Item::Use(_) => {}
            ast::Item::Impl(imp) => {
                let methods: Vec<String> = defs.iter().filter(|&&(at, _)| within(at, (*s, *e)) && held(at)).filter_map(|&(_, sym)| trait_of(sym)).collect();
                let named: BTreeSet<&String> = methods.iter().collect();
                match named.len() {
                    0 => typed.push((chunk, type_named(imp).map(|n| usize::from(n.syntax().text_range().start())).ok_or((*s, Refused::Impl(0)))?, *s)),
                    1 => {
                        *counts.entry(methods[0].clone()).or_default() += methods.len();
                        traits.push((chunk, methods[0].clone()));
                    }
                    several => return Err((*s, Refused::Impl(several))),
                }
            }
            ast::Item::Fn(_) | ast::Item::Const(_) | ast::Item::Static(_) | ast::Item::Struct(_) | ast::Item::Enum(_) | ast::Item::TypeAlias(_) => {
                let name = item.syntax().children().find_map(ast::Name::cast);
                let def = name.as_ref().and_then(|n| defs.iter().find(|&&(at, _)| at == usize::from(n.syntax().text_range().start())));
                let (Some(n), Some(&(_, sym))) = (name, def) else { return Err((*s, Refused::Item)) };
                frees.push((vec![chunk], sym, n.text().to_string()));
            }
            ast::Item::Module(md) if md.item_list().is_some() && ast::HasAttrs::attrs(md).any(|a| crate::units::test_attr(&a)) => tests.push((chunk, *s, *e)),
            _ => return Err((*s, Refused::Item)),
        }
    }
    // An impl of no trait's methods goes with the free type it is of.
    for (chunk, ty, s) in typed {
        let sym = reads.iter().find(|&&(at, _)| at == ty).map(|&(_, sym)| sym);
        let x = sym.and_then(|sym| frees.iter().position(|f| f.1 == sym)).ok_or((s, Refused::Impl(0)))?;
        frees[x].0.push(chunk);
    }
    // Each free item's definitions (its own, its fields', its impls' methods), by symbol; each read of one, and each
    // name a format string reads (`{COLUMNS}`), held.
    let mut owner: BTreeMap<u32, usize> = BTreeMap::new();
    for (x, (chunks, sym, _)) in frees.iter().enumerate() {
        owner.insert(*sym, x);
        for &(_, d) in defs.iter().filter(|&&(at, _)| chunks.iter().any(|&c| within(at, c))) {
            owner.entry(d).or_insert(x);
        }
    }
    let by_name: BTreeMap<&str, u32> = frees.iter().map(|(_, sym, n)| (n.as_str(), *sym)).collect();
    let strings = syntax.syntax().descendants_with_tokens().filter_map(|e| e.into_token()).filter(|t| t.kind() == SyntaxKind::STRING);
    let formatted = strings.flat_map(|t| {
        let at = usize::from(t.text_range().start());
        crate::cut::format_names(t.text()).into_iter().filter_map(|(i, n)| Some((at + i, *by_name.get(n.as_str())?))).collect::<Vec<_>>()
    });
    let read: Vec<(usize, u32, usize)> = reads.iter().copied().chain(formatted).filter(|&(at, _)| held(at)).filter_map(|(at, sym)| Some((at, sym, *owner.get(&sym)?))).collect();
    // Where a read is: a trait's impl (its methods), or a free item's chunks.
    let reader = |at: usize| -> Option<Result<&str, usize>> {
        if let Some((_, t)) = traits.iter().find(|&&(c, _)| within(at, c)) {
            return Some(Ok(t.as_str()));
        }
        frees.iter().position(|(chunks, ..)| chunks.iter().any(|&c| within(at, c))).map(Err)
    };
    let mut free: Vec<Free> = frees.iter().map(|_| Free::default()).collect();
    for &(at, _, x) in &read {
        match reader(at) {
            Some(Ok(t)) => {
                free[x].traits.insert(t.to_string());
            }
            Some(Err(y)) if y != x => {
                free[x].items.insert(y);
            }
            _ => {}
        }
    }
    let placed = homes(&counts, &free);
    let mut shared = BTreeSet::new();
    for &(at, sym, x) in &read {
        let from = match reader(at) {
            Some(Ok(t)) => t,
            Some(Err(y)) => placed[y].as_str(),
            None => continue,
        };
        if from != placed[x] {
            shared.insert(sym);
        }
    }
    let mut spans = traits;
    for ((chunks, ..), home) in frees.iter().zip(&placed) {
        spans.extend(chunks.iter().map(|&c| (c, home.clone())));
    }
    // Each tests' module with what it reads: the pieces of the free items it names, the traits of the methods.
    for (chunk, s, e) in tests {
        let reads_here: Vec<u32> = reads.iter().filter(|&&(at, _)| s <= at && at < e && held(at)).map(|&(_, sym)| sym).collect();
        let named: BTreeSet<String> = reads_here.iter().filter_map(|&sym| owner.get(&sym).map(|&x| placed[x].clone()).or_else(|| trait_of(sym))).collect();
        let home = homes(&counts, &[Free { traits: named, items: BTreeSet::new() }]).into_iter().next().unwrap_or_default();
        shared.extend(reads_here.into_iter().filter(|sym| owner.get(sym).is_some_and(|&x| placed[x] != home)));
        spans.push((chunk, home));
    }
    spans.sort();
    Ok(Parted { spans, shared })
}

/// Where an impl names its type, written as a bare path (`Held`, `Rows<'_>`): its last segment's name.
fn type_named(imp: &ast::Impl) -> Option<ast::NameRef> {
    let ast::Type::PathType(p) = imp.self_ty()? else { return None };
    let path = p.path()?;
    if path.qualifier().is_some() {
        return None;
    }
    path.segment()?.name_ref()
}

/// Whether a piece holds an inline module only as braces around test code: each item of it the piece holds a use, a
/// module under a test attribute, or a module so in turn ([`crate::cut`]'s parting modules).
fn around_tests(file: &crate::tree::File, m: &ast::Module) -> bool {
    let held = |i: &ast::Item| file.holds(i.syntax().text_range().start().into());
    m.item_list().is_some_and(|l| {
        l.items().filter(held).all(|i| match &i {
            ast::Item::Use(_) => true,
            ast::Item::Module(n) => ast::HasAttrs::attrs(n).any(|a| crate::units::test_attr(&a)) || around_tests(file, n),
            _ => false,
        })
    })
}

/// Whether an impl in a trait's piece (`key`) is of a free type the piece holds (its name read at `at`), none of its
/// members a trait's method: it goes with the type as written ([`parted`]).
fn of_free_type(tree: &Tree, at: &std::collections::HashMap<(usize, usize), u32>, key: &str, imp: &ast::Impl, rows: &BTreeMap<u32, Row>) -> bool {
    let sym_of = |r: ra_ap_syntax::TextRange| at.get(&(r.start().into(), r.end().into())).copied();
    let Some(sym) = type_named(imp).and_then(|n| sym_of(n.syntax().text_range())) else { return false };
    let members = imp.assoc_item_list().into_iter().flat_map(|l| l.assoc_items());
    let methods = members.filter_map(|m| if let ast::AssocItem::Fn(f) = m { f.name() } else { None });
    tree.cut_defs.get(&sym).is_some_and(|k| k == key) && !methods.filter_map(|n| sym_of(n.syntax().text_range())).any(|s| rows.contains_key(&s))
}

/// A free item of a piece parted by its traits ([`part`]): the traits whose methods name it, and the piece's other
/// free items naming it (each by its place in the list).
#[derive(Debug, Default)]
struct Free {
    traits: BTreeSet<String>,
    items: BTreeSet<usize>,
}

/// Each free item's trait ([`part`]), by the piece's methods (`methods`: each trait's count): the one trait whose
/// methods name it, directly or through other free items; one several name, or none, goes with the trait of the most
/// methods among them (among all, for none), the first by name on a tie.
fn homes(methods: &BTreeMap<String, usize>, free: &[Free]) -> Vec<String> {
    // The traits reaching each: its own namers', and theirs in turn, until none grows.
    let mut reach: Vec<BTreeSet<&str>> = free.iter().map(|f| f.traits.iter().map(String::as_str).collect()).collect();
    loop {
        let mut grown = false;
        for (x, f) in free.iter().enumerate() {
            for &y in &f.items {
                let more: Vec<&str> = reach[y].iter().copied().filter(|t| !reach[x].contains(t)).collect();
                grown |= !more.is_empty();
                reach[x].extend(more);
            }
        }
        if !grown {
            break;
        }
    }
    reach
        .iter()
        .map(|r| {
            if let [one] = r.iter().copied().collect::<Vec<_>>()[..] {
                return one.to_string();
            }
            // By name, a later trait taking it only with more methods.
            let pool = methods.iter().filter(|(t, _)| r.is_empty() || r.contains(t.as_str()));
            let best = pool.fold(None, |best: Option<(&String, usize)>, (t, &n)| match best {
                Some((_, m)) if m >= n => best,
                _ => Some((t, n)),
            });
            best.map(|(t, _)| t.clone()).unwrap_or_default()
        })
        .collect()
}

/// A file's module doc, its leading `//!` lines: from its start to its last line's end, before the newline.
fn module_doc(text: &str) -> Option<(usize, usize)> {
    let mut end = None;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if !line.starts_with("//!") {
            break;
        }
        end = Some(at + line.trim_end_matches(['\n', '\r']).len());
        at += line.len();
    }
    end.map(|e| (0, e))
}

/// The `///` lines right above the line holding `at`: where the first starts, and their text (each line whole, its
/// indent with it).
fn doc_above(text: &str, lines: &Lines, at: usize) -> (usize, String) {
    let line_start = |n: usize| lines.offset(u32::try_from(n).unwrap_or(u32::MAX), 0);
    let here = lines.line_of(at);
    let mut first = here;
    while first > 0 {
        let (Some(s), Some(e)) = (line_start(first - 1), line_start(first)) else { break };
        if !text[s..e].trim_start().starts_with("///") {
            break;
        }
        first -= 1;
    }
    let (Some(s), Some(e)) = (line_start(first), line_start(here)) else { return (at, String::new()) };
    (s, text[s..e].to_string())
}

/// The name of the method `sym`, where it is one of the type `name`'s (`impl#[Type]method().`).
fn method_of(tree: &Tree, sym: u32, name: &str) -> Option<String> {
    use scip::types::descriptor::Suffix;
    match &tree.index.sym(sym)?.descs[..] {
        [.., (ty, Suffix::TypeParameter), (method, Suffix::Method)] if ty.split('<').next() == Some(name) => Some(method.clone()),
        _ => None,
    }
}

/// A method of a type as its doc's fences may call it ([`fenced_use`]): its name, its trait's path as a doctest writes it,
/// and whether that trait is another crate's than the doc's.
struct Called {
    name: String,
    path: String,
    away: bool,
}

/// A method's doc (`///` lines) with `use <path>;` hidden (`# `) opening each Rust fence, once for each trait whose
/// methods of its type its code calls (`.name(`; `methods`, the documented one and its neighbours): made a trait's, a
/// method is in scope only through the trait; a `compile_fail` fence would fail for the missing method, not for what it
/// guards (census 14's doctests: `crate_facts`' second and third fences, calling its neighbours). A fence calling a method
/// whose trait is another crate's is refused, by the doc's line (from 0) and the method: that crate may be above, where no
/// `use` reaches; the example belongs with the method it calls. Each line to write in, after the doc's line of its number:
/// the doc's own lines are copied as the move writes them ([`Copies`]).
fn fenced_use(docs: &str, methods: &[Called]) -> Result<Vec<(usize, String)>, (usize, String)> {
    let lines: Vec<&str> = docs.lines().collect();
    let body = |l: &str| l.trim_start().strip_prefix("///").unwrap_or_default().trim().to_string();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let open = body(lines[i]);
        let Some(info) = open.strip_prefix("```") else {
            i += 1;
            continue;
        };
        let end = (i + 1..lines.len()).find(|&j| body(lines[j]).starts_with("```")).unwrap_or(lines.len());
        if crate::paths::rust_fence(info) {
            let indent = &lines[i][..lines[i].len() - lines[i].trim_start().len()];
            let mut paths = BTreeSet::new();
            for m in methods {
                let call = format!(".{}(", m.name);
                let Some(at) = (i + 1..end).find(|&j| lines[j].contains(&call)) else { continue };
                if m.away {
                    return Err((at, m.name.clone()));
                }
                paths.insert(m.path.as_str());
            }
            out.extend(paths.into_iter().map(|path| (i, format!("{indent}/// # use {path};"))));
        }
        i = end + 1;
    }
    Ok(out)
}

/// A word of a name in lower case, each capital starting one: `UserData`, "user data".
fn words(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push(' ');
        }
        out.extend(c.to_lowercase());
    }
    out
}

/// An owner's crate as a sentence starts it: `file-changes`, "File changes".
fn owner(short: &str) -> String {
    let spaced = short.replace(['-', '_'], " ");
    let mut chars = spaced.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// The changes making each placed piece's impl its trait's, and the call sites' imports (`uses`: the tool's
/// trait-uses table). A member the lifts lift (`lifted`) is no trait's: it leaves the impl ([`crate::lifts`]).
pub fn plan(tree: &Tree, rows: &BTreeMap<u32, Row>, lifted: &BTreeSet<u32>, uses: &str, copies: &mut Copies) -> Result<Traits, String> {
    let mut out = Traits::default();
    if rows.is_empty() {
        return Ok(out);
    }
    let mut names = Names::default();
    out.methods = rows.keys().copied().collect();
    // The staying methods' declarations and forwarders, by trait.
    let mut stayed: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for (sym, row) in rows.iter().filter(|(_, r)| r.stays) {
        let (decl, forward) = stay(tree, *sym, &mut out.edits)?;
        stayed.entry(row.trait_.clone()).or_default().push((decl, forward));
    }
    let mut made: BTreeSet<String> = BTreeSet::new();
    let mut heads: Vec<Head> = Vec::new();
    let keys: BTreeSet<&String> = rows.iter().filter(|(_, r)| !r.stays).filter_map(|(s, _)| tree.def_key(*s)).collect();
    for key in keys {
        let file = &tree.files[key];
        let text = &file.text;
        let lines = Lines::new(text);
        let line = |at: usize| lines.line_of(at) + 1;
        let syntax = SourceFile::parse(text, Edition::Edition2024).tree();
        let at = occurrences_at(tree, file);
        let edits = out.edits.entry(key.clone()).or_default();
        let mut row = None;
        // Its module doc says what it holds.
        let docs = module_doc(text).filter(|(s, _)| file.holds(*s));
        for item in syntax.items().filter(|i| file.holds(i.syntax().text_range().start().into())) {
            let item_at = usize::from(item.syntax().text_range().start());
            let imp = match item {
                ast::Item::Use(_) => continue,
                // Its moving tests' module lands beside the trait's file as written ([`tests_beside`]).
                ast::Item::Module(m) if m.item_list().is_some() && ast::HasAttrs::attrs(&m).any(|a| crate::units::test_attr(&a)) => continue,
                // An impl of a free type the piece holds goes with it as written ([`parted`]).
                ast::Item::Impl(imp) if of_free_type(tree, &at, key, &imp, rows) => continue,
                ast::Item::Impl(imp) if imp.trait_().is_none() => imp,
                // A free item its own row sends here: the cut gave the piece the definition the index read.
                ast::Item::Fn(_) | ast::Item::Const(_) | ast::Item::Static(_) | ast::Item::Struct(_) | ast::Item::Enum(_) | ast::Item::TypeAlias(_)
                    if sent_with(tree, &at, key, &item) =>
                {
                    continue;
                }
                // Modules held only as braces around test code (a testing module's helper the plan sends here, written in
                // an inline module) land in the trait's file as written.
                ast::Item::Module(m) if around_tests(file, &m) => continue,
                _ => return Err(format!("{}: line {}: a piece of trait methods holding another item; not built yet", file.path, line(item_at))),
            };
            let Some(ty) = imp.self_ty() else { continue };
            let Some((sym, name)) = named(Some(ty.clone()), &at) else { continue };
            let bare = matches!(&ty, ast::Type::PathType(p) if p.path().is_some_and(|p| p.qualifier().is_none()));
            // Its generic arguments may be lifetimes alone (`Rows<'_>`): its header writes the type as written.
            let args = ty.syntax().descendants().filter_map(ast::GenericArgList::cast).flat_map(|l| l.generic_args().collect::<Vec<_>>());
            if !bare || imp.generic_param_list().is_some() || args.into_iter().any(|a| !matches!(a, ast::GenericArg::LifetimeArg(_))) {
                return Err(format!("{}: line {}: an impl of {name} written with a path or generics; its trait is not built yet", file.path, line(item_at)));
            }
            let list = imp.assoc_item_list().ok_or_else(|| format!("{}: line {}: an impl without braces", file.path, line(item_at)))?;
            let (Some(open), Some(impl_kw)) = (list.l_curly_token(), imp.impl_token()) else {
                return Err(format!("{}: line {}: an impl without braces", file.path, line(item_at)));
            };
            let mut decls = Vec::new();
            let mut fields = None;
            let mut tuple: Vec<bool> = Vec::new();
            // An impl's attributes (a `cfg`) go on each of its methods, declared and joined ([`members_of`]).
            let impl_attrs: Vec<String> = ast::HasAttrs::attrs(&imp).map(|a| a.syntax().text().to_string()).collect();
            for member in list.assoc_items().filter(|i| file.holds(i.syntax().text_range().start().into())) {
                let m_at = usize::from(member.syntax().text_range().start());
                let ast::AssocItem::Fn(f) = member else {
                    return Err(format!("{}: line {}: a trait's member that is not a function; not built yet", file.path, line(m_at)));
                };
                let fname = f.name().map(|n| n.text().to_string()).unwrap_or_default();
                let n = f.name().map(|n| n.syntax().text_range());
                let m_sym = n.and_then(|r| at.get(&(r.start().into(), r.end().into())).copied());
                // A lifted member leaves the impl once the piece's text is written ([`crate::lifts::lifted_out`]).
                if m_sym.is_some_and(|s| lifted.contains(&s)) {
                    continue;
                }
                let Some(r) = m_sym.and_then(|s| rows.get(&s)) else {
                    return Err(format!("{}: line {}: {name}::{fname} beside its trait's methods, in no trait; not built yet", file.path, line(m_at)));
                };
                if row.is_some_and(|w: &Row| w != r) {
                    return Err(format!("{}: line {}: methods of two traits in one impl; not built yet", file.path, line(m_at)));
                }
                row = Some(r);
                if f.async_token().is_some() || f.const_token().is_some() || f.unsafe_token().is_some() {
                    return Err(format!("{}: line {}: {name}::{fname} is qualified; its trait is not built yet", file.path, line(m_at)));
                }
                let (Some(fn_kw), Some(body)) = (f.fn_token(), f.body()) else {
                    return Err(format!("{}: line {}: {name}::{fname} has no body", file.path, line(m_at)));
                };
                // Its doc and signature go on the declaration; its doc and visibility leave the impl.
                let mut decl = String::new();
                // Its code starts at its first attribute, its visibility or `fn`: its doc is the lines above.
                let attr = ra_ap_syntax::ast::HasAttrs::attrs(&f).next().map(|a| a.syntax().text_range().start());
                let code = attr.or(f.visibility().map(|v| v.syntax().text_range().start())).unwrap_or(fn_kw.text_range().start()).into();
                let (from, docs) = doc_above(text, &lines, code);
                // A doctest is a crate of its own: one calling the method names the trait by its crate's name.
                let mut called = Vec::new();
                for (method, w) in rows.iter().filter(|(_, w)| !docs.is_empty() && !w.stays).filter_map(|(s, w)| Some((method_of(tree, *s, &name)?, w))) {
                    let module = crate::tree::module_of(w.file.strip_prefix(&format!("{}/", tree.layout.crates[w.krate].src)).unwrap_or(&w.file))?;
                    let path = format!("{}::{}", tree.canonical(&Place { krate: w.krate, path: module }, None), w.trait_);
                    called.push(Called { name: method, path, away: w.krate != r.krate });
                }
                let fenced = fenced_use(&docs, &called).map_err(|(at, other)| {
                    let l = line(from) + at;
                    format!("{}: line {l}: {name}::{fname}'s doc calls {name}::{other}, whose trait is another crate's; the example belongs with {other}", file.path)
                })?;
                // Its doc's lines are copied as the paths change, a doctest's too, the uses between them.
                let mut doc_at = from;
                for (i, doc) in docs.split_inclusive('\n').enumerate() {
                    decl.push_str(&copies.mark(key, doc_at, doc_at + doc.trim_end_matches(['\r', '\n']).len()));
                    decl.push('\n');
                    doc_at += doc.len();
                    for (_, line) in fenced.iter().filter(|(after, _)| *after == i) {
                        decl.push_str(&format!("{line}\n"));
                    }
                }
                if from < code {
                    edits.push((from, lines.offset(u32::try_from(lines.line_of(code)).unwrap_or(u32::MAX), 0).unwrap_or(code), String::new()));
                }
                for a in &impl_attrs {
                    decl.push_str(&format!("    {a}\n"));
                }
                // Its own `cfg` too: where that is off, the impl has no such method.
                let cfg = |a: &ast::Attr| a.syntax().text().to_string().chars().filter(|c| !c.is_whitespace()).collect::<String>().starts_with("#[cfg(");
                for a in ast::HasAttrs::attrs(&f).filter(cfg) {
                    decl.push_str(&format!("    {}\n", a.syntax().text()));
                }
                let s = usize::from(fn_kw.text_range().start());
                let sig = &text[s..usize::from(body.syntax().text_range().start())];
                decl.push_str(&format!("    {};\n", declared(&f, key, (s, s + sig.trim_end().len()), copies)));
                decls.push(decl);
                if let Some(v) = f.visibility() {
                    let s = usize::from(v.syntax().text_range().start());
                    let e = usize::from(fn_kw.text_range().start());
                    edits.push((s, e, String::new()));
                }
                // A private field of the type reads through its accessor: on `self`, or on another receiver whose
                // field the index reads as the type's (a local holding it).
                let hub_ds = crate::units::descriptors(&tree.index.names[sym as usize]).unwrap_or_default().to_string();
                let of_hub = |n: &ast::NameRef| {
                    let r = n.syntax().text_range();
                    let s = at.get(&(r.start().into(), r.end().into()));
                    s.is_some_and(|&s| crate::units::descriptors(&tree.index.names[s as usize]) == Some(&format!("{hub_ds}{}.", n.text())))
                };
                for e in body.syntax().descendants().filter_map(ast::FieldExpr::cast) {
                    let on_self = self_field(&e);
                    let Some(n) = on_self.clone().or_else(|| e.name_ref().filter(of_hub)) else { continue };
                    let field = n.text().to_string();
                    if fields.is_none() {
                        let s = struct_of(tree, sym)?;
                        (fields, tuple) = (Some(s.fields), s.tuple);
                    }
                    // A private tuple field has no name for its accessor: refused by name, never left to fail the build.
                    if let Ok(i) = field.parse::<usize>() {
                        if tuple.get(i).is_some_and(|public| !public) {
                            let begin = usize::from(e.syntax().text_range().start());
                            return Err(format!(
                                "{}: line {}: {name}::{fname}, moved into its trait, reads its type's private tuple field {field}; an accessor for it is not built yet",
                                file.path,
                                line(begin)
                            ));
                        }
                        continue;
                    }
                    let Some((_, public, fty)) = fields.iter().flatten().find(|(x, ..)| *x == field) else { continue };
                    let begin = usize::from(e.syntax().text_range().start());
                    if written(&e) {
                        return Err(format!("{}: line {}: {name}::{fname}, moved into its trait, writes its type's field {field}: refused", file.path, line(begin)));
                    }
                    if *public {
                        continue;
                    }
                    let r = n.syntax().text_range();
                    out.fields.extend(at.get(&(r.start().into(), r.end().into())).copied());
                    out.read.entry(sym).or_default().insert(field.clone(), fty.clone());
                    let (accessor, _) = names.of(tree, sym, &field, fty)?;
                    match on_self {
                        Some(_) => edits.push((begin, e.syntax().text_range().end().into(), format!("self.{accessor}()"))),
                        None => edits.push((r.start().into(), r.end().into(), format!("{accessor}()"))),
                    }
                }
            }
            let Some(r) = row else { continue };
            let close = list.r_curly_token().ok_or_else(|| format!("{}: line {}: an impl without braces", file.path, line(item_at)))?;
            let c = usize::from(close.text_range().start());
            heads.push(Head {
                key: key.clone(),
                row: r.clone(),
                decls,
                header: (impl_kw.text_range().start().into(), open.text_range().end().into()),
                close: lines.offset(u32::try_from(lines.line_of(c)).unwrap_or(u32::MAX), 0).unwrap_or(c),
                ty: ty.syntax().text().to_string(),
                ty_at: ty.syntax().text_range().start().into(),
                line: line(item_at),
                path: file.path.clone(),
                name: name.clone(),
                docs,
            });
        }
    }
    // Each trait's impls: its first piece's declares the trait, every piece's methods in their order, and is its impl;
    // another piece's joins it as written when the files land ([`join`]), and the first's others once it is written
    // ([`one_impl`]).
    let mut by_trait: BTreeMap<String, Vec<Head>> = BTreeMap::new();
    for h in heads {
        by_trait.entry(h.row.trait_.clone()).or_default().push(h);
    }
    for (t, mut hs) in by_trait {
        hs.sort_by_key(|h| (tree.trait_join.contains_key(&h.key), h.key.clone()));
        if hs.iter().skip(1).any(|h| h.key == hs[0].key) {
            out.several.insert(hs[0].key.clone());
        }
        for h in &hs {
            if h.ty != hs[0].ty {
                return Err(format!("{}: line {}: {t}'s methods on {}, its others on {}; a trait of two types is not built yet", h.path, h.line, h.ty, hs[0].ty));
            }
        }
        let first = &hs[0];
        let mut decls: Vec<String> = hs.iter().flat_map(|h| h.decls.iter().cloned()).collect();
        let staying = stayed.get(&t).map(Vec::as_slice).unwrap_or_default();
        decls.extend(staying.iter().map(|(d, _)| d.clone()));
        let edits = out.edits.entry(first.key.clone()).or_default();
        if !staying.is_empty() {
            let forwards: Vec<&str> = staying.iter().map(|(_, f)| f.as_str()).collect();
            edits.push((first.close, first.close, format!("\n{}", forwards.join("\n"))));
        }
        let owner = owner(&tree.layout.crates[first.row.krate].short);
        let header = format!(
            "/// What {} asks of the {}.\npub trait {t} {{\n{}}}\n\nimpl {t} for {} {{",
            owner.to_lowercase(),
            words(&first.name),
            decls.join("\n"),
            first.ty
        );
        edits.push((first.header.0, first.header.1, header));
        made.insert(t.clone());
        for h in &hs {
            out.impls.insert((h.key.clone(), h.ty_at));
            if let Some((s, e)) = h.docs {
                let what = format!("//! {owner}'s methods on the {}, as an extension trait the move made.", words(&h.name));
                out.edits.entry(h.key.clone()).or_default().push((s, e, what));
            }
        }
    }
    if let Some(t) = stayed.keys().find(|t| !made.contains(*t)) {
        return Err(format!("traits: every method of {t} stays in its hub's crate; a trait with no moved method is not built yet"));
    }
    sites(tree, rows, uses, &mut out.edits, (&mut out.modules, &mut out.uses))?;
    Ok(out)
}

/// A method's signature (bytes `start..end` of its piece `key`) as its trait declares it: as the move writes it, its
/// paths changing as the impl's do ([`Copies`]), each parameter by its name alone (`mut more` as `more`, any other
/// pattern as `_`): a function without a body takes no pattern.
fn declared(f: &ast::Fn, key: &str, (start, end): (usize, usize), copies: &mut Copies) -> String {
    let mut out = String::new();
    let mut at = start;
    for pat in f.param_list().into_iter().flat_map(|l| l.params().filter_map(|p| p.pat()).collect::<Vec<_>>()) {
        let name = match &pat {
            ast::Pat::IdentPat(i) if i.pat().is_none() => i.name().map(|n| n.text().to_string()),
            ast::Pat::WildcardPat(_) => continue,
            _ => None,
        };
        if name.as_deref() == Some(pat.syntax().text().to_string().as_str()) {
            continue;
        }
        let r = pat.syntax().text_range();
        out.push_str(&copies.mark(key, at, r.start().into()));
        out.push_str(name.as_deref().unwrap_or("_"));
        at = r.end().into();
    }
    out.push_str(&copies.mark(key, at, end));
    out
}

/// An impl made a trait's, for [`plan`]'s second pass: its piece, the trait's row, its methods' declarations, the
/// bytes its header replaces, where the line of its closing brace starts, its type as written and where that starts,
/// its file and line, its type's name, and its piece's module doc.
struct Head {
    key: String,
    row: Row,
    decls: Vec<String>,
    header: (usize, usize),
    close: usize,
    ty: String,
    ty_at: usize,
    line: usize,
    path: String,
    name: String,
    docs: Option<(usize, usize)>,
}

/// A use's names, a `use` each: its line and the name it binds (an alias's; a glob's path). One with attributes
/// is kept whole, bound by its text.
fn use_lines(u: &ast::Use) -> Vec<(String, String)> {
    if ast::HasAttrs::attrs(u).next().is_some() {
        let text = u.syntax().text().to_string();
        return vec![(text.clone(), text)];
    }
    let vis = u.visibility().map(|v| format!("{} ", v.syntax().text())).unwrap_or_default();
    let mut leaves = Vec::new();
    if let Some(tree) = u.use_tree() {
        use_leaves(&tree, "", &mut leaves);
    }
    leaves.into_iter().map(|(path, name)| (format!("{vis}use {path};"), name)).collect()
}

/// The names a use under an attribute binds, as a plain use's leaves bind them; none for a plain use. Such a use is
/// bound by its text ([`use_lines`]), and goes where plain uses bind each of its names: the attribute narrows when the
/// name is bound, never widens it (a test use beside an always one is the same name twice under test).
fn attributed_names(u: &ast::Use) -> Vec<String> {
    if ast::HasAttrs::attrs(u).next().is_none() {
        return Vec::new();
    }
    let mut leaves = Vec::new();
    if let Some(tree) = u.use_tree() {
        use_leaves(&tree, "", &mut leaves);
    }
    leaves.into_iter().map(|(_, name)| name).collect()
}

/// Whether a use under an attribute binds only names `bound` holds ([`attributed_names`]).
fn covered(u: &ast::Use, bound: &BTreeSet<String>) -> bool {
    let names = attributed_names(u);
    !names.is_empty() && names.iter().all(|n| bound.contains(n))
}

/// A use under an attribute less its leaves whose names plain uses bind (`bound`): the attribute narrows a name, never
/// binds it twice (census 11: a tests-only gate's `{ChangeKind, Op, Since}` beside another piece's plain `ChangeKind`
/// and `Op`). As written where none is bound, a use a leaf, each under its attributes and docs, where some are; none
/// where all are. A plain use, as written.
fn narrowed(u: &ast::Use, bound: &BTreeSet<String>) -> Option<String> {
    let text = u.syntax().text().to_string();
    let Some(tree) = u.use_tree().filter(|_| !attributed_names(u).is_empty()) else { return Some(text) };
    let mut leaves = Vec::new();
    use_leaves(&tree, "", &mut leaves);
    let kept: Vec<&(String, String)> = leaves.iter().filter(|(_, name)| !bound.contains(name)).collect();
    if kept.len() == leaves.len() {
        return Some(text);
    }
    let head = &text[..usize::from(tree.syntax().text_range().start() - u.syntax().text_range().start())];
    (!kept.is_empty()).then(|| kept.iter().map(|(path, _)| format!("{head}{path};")).collect::<Vec<_>>().join("\n"))
}

/// A use tree's leaves below `prefix`: each one's path as written and the name it binds.
fn use_leaves(tree: &ast::UseTree, prefix: &str, out: &mut Vec<(String, String)>) {
    let full = match tree.path().map(|p| p.syntax().text().to_string()) {
        Some(p) if prefix.is_empty() => p,
        Some(p) => format!("{prefix}::{p}"),
        None => prefix.to_string(),
    };
    if let Some(list) = tree.use_tree_list() {
        for t in list.use_trees() {
            use_leaves(&t, &full, out);
        }
    } else if tree.star_token().is_some() {
        let glob = if full.is_empty() { "*".to_string() } else { format!("{full}::*") };
        out.push((glob.clone(), glob));
    } else {
        let path = full.strip_suffix("::self").unwrap_or(&full).to_string();
        let last = path.rsplit("::").next().unwrap_or(&path).to_string();
        match tree.rename() {
            Some(r) => {
                let name = r.name().map_or_else(|| "_".to_string(), |n| n.syntax().text().to_string());
                out.push((format!("{path} {}", r.syntax().text()), name));
            }
            None => out.push((path, last)),
        }
    }
}

/// A trait's first piece's text, written, with the other impls of its type it holds joined into the trait's impl: their
/// methods after its own, in their order, each impl's attributes on each of its methods ([`members_of`]).
pub fn one_impl(text: &str) -> String {
    let parsed = SourceFile::parse(text, Edition::Edition2024).tree();
    let items: Vec<ast::Item> = parsed.items().collect();
    let name = items.iter().find_map(|i| if let ast::Item::Trait(t) = i { t.name() } else { None }).map(|n| n.text().to_string());
    let impls = items.iter().filter_map(|i| if let ast::Item::Impl(imp) = i { Some(imp) } else { None });
    let Some(ours) = impls.clone().find(|imp| imp.trait_().is_some() && imp.trait_().map(|t| t.syntax().text().to_string()) == name) else {
        return text.to_string();
    };
    let (Some(close), Some(hub)) = (ours.assoc_item_list().and_then(|l| l.r_curly_token()), ours.self_ty().map(|t| t.syntax().text().to_string())) else {
        return text.to_string();
    };
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut members = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let ast::Item::Impl(imp) = item else { continue };
        if imp.trait_().is_some() || imp.self_ty().map(|t| t.syntax().text().to_string()).as_ref() != Some(&hub) {
            continue;
        }
        members.extend(members_of(text, imp));
        let end = usize::from(item.syntax().text_range().end());
        let start = match i {
            0 => usize::from(item.syntax().text_range().start()),
            _ => usize::from(items[i - 1].syntax().text_range().end()),
        };
        edits.push((start, if i == 0 { crate::cut::line_end(text, end) } else { end }, String::new()));
    }
    if members.is_empty() {
        return text.to_string();
    }
    let at = usize::from(close.text_range().start());
    edits.push((at, at, format!("\n{}\n", members.join("\n\n"))));
    crate::lifts::applied(text, edits)
}

/// An impl's members as written between its braces, its attributes (a `cfg`) on each, without the blank lines around
/// them: what joins another impl of its type.
fn members_of(text: &str, imp: &ast::Impl) -> Option<String> {
    let list = imp.assoc_item_list()?;
    let (open, close) = (usize::from(list.l_curly_token()?.text_range().end()), usize::from(list.r_curly_token()?.text_range().start()));
    let attrs: Vec<String> = ast::HasAttrs::attrs(imp).map(|a| a.syntax().text().to_string()).collect();
    let mut inner = text[open..close].to_string();
    if !attrs.is_empty() {
        let starts: Vec<usize> = list.assoc_items().map(|m| usize::from(m.syntax().text_range().start())).collect();
        for at in starts.into_iter().rev() {
            let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
            let indent = if text[line..at].trim().is_empty() { &text[line..at] } else { "" };
            let with: String = attrs.iter().map(|a| format!("{a}\n{indent}")).collect();
            inner.insert_str(at - open, &with);
        }
    }
    Some(inner.trim_matches('\n').trim_end().to_string())
}

/// `start` and the names the uses among `items` bind.
fn bound_by_uses(mut start: BTreeSet<String>, items: &[ast::Item]) -> BTreeSet<String> {
    for item in items {
        if let ast::Item::Use(u) = item {
            start.extend(use_lines(u).into_iter().map(|(_, name)| name));
        }
    }
    start
}

/// A use's lines ([`use_lines`]) binding a name `bound` does not hold yet, which it then holds.
fn unbound_uses(u: &ast::Use, bound: &mut BTreeSet<String>) -> Vec<String> {
    if covered(u, bound) {
        return Vec::new();
    }
    use_lines(u).into_iter().filter(|(_, name)| bound.insert(name.clone())).map(|(l, _)| l).collect()
}

/// The text of a trait's file already there (`existing`) with a trait's piece landing in it (`piece`, its declaration
/// and its impl as the traits' pass made them) added: the piece's declarations join the file's declaration of the
/// trait of that name, their bodies its impl of the trait for the piece's type, each after the file's own; the piece's
/// uses the file does not bind join its uses ([`join`]'s way), its free items and its tests' modules its end, and its
/// module doc goes (the file has its own). Refused where the file declares no such trait or has no such impl.
pub fn into_existing(existing: &str, piece: &str) -> Result<String, String> {
    let items: Vec<ast::Item> = SourceFile::parse(piece, Edition::Edition2024).tree().items().collect();
    let declared = items.iter().find_map(|i| if let ast::Item::Trait(t) = i { Some(t.clone()) } else { None });
    let declared = declared.ok_or_else(|| "a trait's piece declaring no trait".to_string())?;
    let name = declared.name().map(|n| n.text().to_string()).unwrap_or_default();
    let of_it = |imp: &ast::Impl| imp.trait_().is_some_and(|t| t.syntax().text() == name.as_str());
    let imp = items.iter().find_map(|i| if let ast::Item::Impl(x) = i { Some(x.clone()).filter(of_it) } else { None });
    let hub = imp.as_ref().and_then(ast::Impl::self_ty).map(|t| t.syntax().text().to_string());
    let there: Vec<ast::Item> = SourceFile::parse(existing, Edition::Edition2024).tree().items().collect();
    let its_trait = there.iter().find_map(|i| match i {
        ast::Item::Trait(t) if t.name().is_some_and(|n| n.text() == name.as_str()) => t.assoc_item_list(),
        _ => None,
    });
    let its_trait = its_trait.ok_or_else(|| format!("the file there declares no trait {name}"))?;
    let mut adds: Vec<(usize, usize, String)> = Vec::new();
    // Each list's members after the file's own: the piece's declarations, then its impl's bodies.
    let mut after_own = |list: &ast::AssocItemList, block: String| {
        let (Some(open), Some(close)) = (list.l_curly_token(), list.r_curly_token()) else { return };
        let (open, close) = (usize::from(open.text_range().end()), usize::from(close.text_range().start()));
        let line = existing[..close].rfind('\n').map_or(0, |i| i + 1).max(open);
        let at = if existing[line..close].trim().is_empty() { line } else { close };
        let gap = if existing[open..close].trim().is_empty() { "" } else { "\n" };
        let head = if at == close && !existing[..at].ends_with('\n') { "\n" } else { "" };
        adds.push((at, at, format!("{head}{gap}{block}\n")));
    };
    if let Some(list) = declared.assoc_item_list()
        && let (Some(open), Some(close)) = (list.l_curly_token(), list.r_curly_token())
    {
        let block = piece[usize::from(open.text_range().end())..usize::from(close.text_range().start())].trim_matches('\n').trim_end();
        if !block.is_empty() {
            after_own(&its_trait, block.to_string());
        }
    }
    if let Some(imp) = &imp {
        let its_impl = there.iter().find_map(|i| match i {
            ast::Item::Impl(x) if of_it(x) && x.self_ty().map(|t| t.syntax().text().to_string()) == hub => x.assoc_item_list(),
            _ => None,
        });
        let its_impl = its_impl.ok_or_else(|| format!("the file there has no impl of {name} for {}", hub.clone().unwrap_or_default()))?;
        if let Some(block) = members_of(piece, imp).filter(|b| !b.is_empty()) {
            after_own(&its_impl, block);
        }
    }
    let mut bound = bound_by_uses(BTreeSet::new(), &there);
    let (mut uses, mut free, mut tests) = (Vec::new(), Vec::new(), Vec::new());
    for item in &items {
        match item {
            ast::Item::Trait(t) if *t == declared => {}
            ast::Item::Impl(x) if imp.as_ref() == Some(x) => {}
            ast::Item::Use(u) => uses.extend(unbound_uses(u, &mut bound)),
            ast::Item::Module(m) if ast::HasAttrs::attrs(m).any(|a| crate::units::test_attr(&a)) => tests.push(item.syntax().text().to_string()),
            _ => free.push(item.syntax().text().to_string()),
        }
    }
    if !uses.is_empty() {
        match (there.iter().rfind(|i| matches!(i, ast::Item::Use(_))), there.first()) {
            (Some(u), _) => adds.push((u.syntax().text_range().end().into(), u.syntax().text_range().end().into(), format!("\n{}", uses.join("\n")))),
            (None, Some(i)) => adds.push((i.syntax().text_range().start().into(), i.syntax().text_range().start().into(), format!("{}\n\n", uses.join("\n")))),
            (None, None) => {}
        }
    }
    free.extend(tests);
    if !free.is_empty() {
        adds.push((existing.len(), existing.len(), format!("\n{}\n", free.join("\n\n"))));
    }
    Ok(crate::lifts::applied(existing, adds))
}

/// A trait's first piece's text (`first`) with its other pieces' (`others`, [`Tree::trait_join`]) joined in: each
/// one's inherent impl's members at the end of the trait's impl (its attributes on each, [`members_of`]), its uses
/// after the first's, each name bound once (a use a leaf a line), its free items (an impl of another type among them)
/// above the trait, its tests' modules at the end. A first holding no trait (a file a piece of tests alone lands in,
/// [`place_tests`]) takes the pieces' impls and free items whole, at its end. A use, the first's or a piece's,
/// binding a name the joined file defines goes ([`defined`]): it names the file from within it; but one read through
/// the module of its name stays, written once ([`through_module`], which refuses what it cannot tell apart).
pub fn join(first: &str, others: &[String], here: &[String]) -> Result<String, String> {
    let parsed = SourceFile::parse(first, Edition::Edition2024).tree();
    let items: Vec<ast::Item> = parsed.items().collect();
    let declared = items.iter().find(|i| matches!(i, ast::Item::Trait(_)));
    // The trait's impl: of the trait the file declares (an impl of a free type beside it may be a trait's too), else
    // the first trait impl.
    let name = declared.and_then(|i| ast::AnyHasName::cast(i.syntax().clone())?.name()).map(|n| n.text().to_string());
    let ours = items.iter().filter_map(|i| if let ast::Item::Impl(imp) = i { Some(imp) } else { None }).filter(|imp| imp.trait_().is_some());
    let ours: Vec<&ast::Impl> = ours.collect();
    let trait_impl = ours.iter().find(|imp| imp.trait_().map(|t| t.syntax().text().to_string()) == name).or(ours.first());
    let made = trait_impl.and_then(|imp| imp.assoc_item_list()?.r_curly_token());
    let hub = trait_impl.and_then(|imp| imp.self_ty()).map(|t| t.syntax().text().to_string());
    let parsed_others: Vec<SourceFile> = others.iter().map(|o| SourceFile::parse(o, Edition::Edition2024).tree()).collect();
    let theirs: Vec<ast::Item> = parsed_others.iter().flat_map(|p| p.items()).collect();
    // A name the file reads as a path's head (`change_log::…`) is a module's or a type's: a fn, const or static of
    // that name is in the other namespace, so a use binding it is no clash ([`defined`]).
    let heads = path_heads(std::iter::once(&parsed).chain(&parsed_others));
    let own = defined(items.iter().chain(&theirs), &heads);
    let modules = module_names(items.iter().chain(&theirs));
    // The first's uses binding its own names: each one's range, what stays of it in its place.
    let mut cuts: Vec<(usize, usize, String)> = Vec::new();
    let mut written: BTreeSet<String> = BTreeSet::new();
    for item in &items {
        if let ast::Item::Use(u) = item {
            let lines = use_lines(u);
            let through: Vec<bool> = lines.iter().map(|(l, name)| through_module(l, name, &modules)).collect::<Result<_, _>>()?;
            let clash = |i: usize| own.contains(&lines[i].1) && !through[i];
            written.extend(lines.iter().map(|(l, _)| l.clone()));
            if (0..lines.len()).any(clash) {
                let kept: Vec<String> = (0..lines.len()).filter(|&i| !clash(i)).map(|i| lines[i].0.clone()).collect();
                let (s, e): (usize, usize) = (u.syntax().text_range().start().into(), u.syntax().text_range().end().into());
                // One keeping nothing goes with the line break before it.
                let s = if kept.is_empty() && first[..s].ends_with('\n') { s - 1 } else { s };
                cuts.push((s, e, kept.join("\n")));
            }
        }
    }
    let mut bound = bound_by_uses(own.clone(), &items);
    // The names the pieces' plain uses add: a first's use under an attribute binding only those goes.
    let mut added = BTreeSet::new();
    // A piece's use the join cuts for a name the file binds otherwise (another piece's own item, another use's path):
    // the piece's reads of the name are written by the cut use's path ([`in_full`]); the file's own import goes.
    let mut paths: BTreeMap<String, String> = BTreeMap::new();
    for item in &items {
        if let ast::Item::Use(u) = item {
            paths.extend(use_lines(u).into_iter().map(|(l, name)| (name, leaf_path(&l).to_string())));
        }
    }
    let mut seen = bound.clone();
    let mut texts: Vec<String> = Vec::new();
    for (text, parsed) in others.iter().zip(&parsed_others) {
        let mut full: BTreeMap<String, String> = BTreeMap::new();
        for item in parsed.items() {
            let ast::Item::Use(u) = item else { continue };
            for (l, name) in use_lines(&u) {
                let path = leaf_path(&l).to_string();
                if through_module(&l, &name, &modules)? || seen.insert(name.clone()) {
                    paths.insert(name, path);
                    continue;
                }
                let own_import = path.starts_with("self::") || path.rsplit_once("::").is_some_and(|(m, _)| here.iter().any(|h| h == m));
                if paths.get(&name) != Some(&path) && !own_import {
                    full.insert(name, path);
                }
            }
        }
        texts.push(if full.is_empty() { text.clone() } else { in_full(text, parsed, &full)? });
    }
    let parsed_others: Vec<SourceFile> = texts.iter().map(|o| SourceFile::parse(o, Edition::Edition2024).tree()).collect();
    let (mut uses, mut members, mut free, mut tests) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // The pieces' uses under an attribute, read once every plain use is bound ([`narrowed`]).
    let mut gated: Vec<ast::Use> = Vec::new();
    for (text, parsed) in texts.iter().zip(&parsed_others) {
        for item in parsed.items() {
            match &item {
                ast::Item::Use(u) if !attributed_names(u).is_empty() => gated.push(u.clone()),
                ast::Item::Use(u) => {
                    // One read through the module of its name binds what is in it: written once, beside the module.
                    for (l, name) in use_lines(u) {
                        if (through_module(&l, &name, &modules)? && written.insert(l.clone())) || bound.insert(name.clone()) {
                            uses.push(l);
                            added.insert(name);
                        }
                    }
                }
                ast::Item::Impl(i) if i.trait_().is_none() && made.is_some() && i.self_ty().map(|t| t.syntax().text().to_string()) == hub => {
                    members.extend(members_of(text, i));
                }
                ast::Item::Module(m) if ast::HasAttrs::attrs(m).any(|a| crate::units::test_attr(&a)) => tests.push(item.syntax().text().to_string()),
                _ => free.push(item.syntax().text().to_string()),
            }
        }
    }
    for u in &gated {
        if let Some(text) = narrowed(u, &bound)
            && bound.insert(text.clone())
        {
            uses.push(text);
        }
    }
    for item in &items {
        let ast::Item::Use(u) = item else { continue };
        let (s, e): (usize, usize) = (u.syntax().text_range().start().into(), u.syntax().text_range().end().into());
        match narrowed(u, &added) {
            None if !attributed_names(u).is_empty() => {
                let s = if first[..s].ends_with('\n') { s - 1 } else { s };
                cuts.push((s, e, String::new()));
            }
            Some(text) if text != u.syntax().text().to_string() => cuts.push((s, e, text)),
            _ => {}
        }
    }
    let mut adds: Vec<(usize, String)> = Vec::new();
    match (free.is_empty(), declared) {
        (true, _) => {}
        (false, Some(t)) => adds.push((t.syntax().text_range().start().into(), format!("{}\n\n", free.join("\n\n")))),
        (false, None) => adds.push((first.len(), format!("\n{}\n", free.join("\n\n")))),
    }
    if let (false, Some(c)) = (members.is_empty(), made) {
        adds.push((c.text_range().start().into(), format!("\n{}\n", members.join("\n\n"))));
    }
    if !tests.is_empty() {
        adds.push((first.len(), format!("\n{}\n", tests.join("\n\n"))));
    }
    // The uses last: an insert made after another at its place lands above it, so they open what lands there.
    let last_use = items.iter().rfind(|i| matches!(i, ast::Item::Use(_)));
    if !uses.is_empty() {
        match (last_use, items.first()) {
            (Some(u), _) => adds.push((u.syntax().text_range().end().into(), format!("\n{}", uses.join("\n")))),
            (None, Some(i)) => adds.push((i.syntax().text_range().start().into(), format!("{}\n\n", uses.join("\n")))),
            (None, None) => adds.push((first.len(), format!("{}\n", uses.join("\n")))),
        }
    }
    let mut out = first.to_string();
    // From the end: an insert at a cut use's end lands after what stays of it.
    let mut all: Vec<(usize, usize, String)> = adds.into_iter().map(|(at, text)| (at, at, text)).chain(cuts).collect();
    all.sort_by_key(|(s, _, _)| std::cmp::Reverse(*s));
    for (s, e, text) in all {
        out.replace_range(s..e, &text);
    }
    Ok(out)
}

/// A trait's pieces' texts (the first's, then the others' it joins, [`join`]), each by its source's stem
/// ([`stem_names`]): where two or more of them hold tests' modules written in place (census 3's
/// discography_catalogue/tests.rs: a source's `mod tests` and `pub mod testing` parted between crates, so held by no
/// stem), each such module is named by its stem, `<stem>_tests`, `<stem>_testing` (ruling 4, as [`tests_named`]
/// names a piece of tests alone), for the trait's tests' file to hold them apart and its testing to re-export each
/// testing one ([`tests_beside`]). Refused where two pieces of one source would both name a module so.
pub fn tests_by_source(pieces: &[(String, String)]) -> Result<Vec<String>, String> {
    let modules = |text: &str| -> Vec<(String, usize, usize)> {
        let parsed = SourceFile::parse(text, Edition::Edition2024).tree();
        parsed
            .items()
            .filter_map(|i| match i {
                ast::Item::Module(m) if m.item_list().is_some() && ast::HasAttrs::attrs(&m).any(|a| crate::units::test_attr(&a)) => {
                    let name = m.name()?;
                    let r = name.syntax().text_range();
                    Some((name.text().to_string(), usize::from(r.start()), usize::from(r.end())))
                }
                _ => None,
            })
            .collect()
    };
    let found: Vec<Vec<(String, usize, usize)>> = pieces.iter().map(|(_, t)| modules(t)).collect();
    if found.iter().filter(|m| !m.is_empty()).count() < 2 {
        return Ok(pieces.iter().map(|(_, t)| t.clone()).collect());
    }
    let mut named: BTreeMap<String, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for (i, ((stem, text), ms)) in pieces.iter().zip(&found).enumerate() {
        let olds: BTreeSet<&str> = ms.iter().map(|(n, ..)| n.as_str()).collect();
        let mut edits: Vec<(usize, usize, String)> = Vec::new();
        for (name, s, e) in ms {
            let new = format!("{stem}_{name}");
            if let Some(j) = named.insert(new.clone(), i).filter(|&j| j != i) {
                return Err(format!("its pieces {} and {} would both hold tests' module {new}; refused", pieces[j].0, pieces[i].0));
            }
            edits.push((*s, *e, new));
        }
        // Inside them, `super::<module>` naming one of the piece's own so named names it by its new name: a sibling
        // in the tests' file ([`rewritten`]).
        let parsed = SourceFile::parse(text, Edition::Edition2024).tree();
        for m in parsed.items().filter_map(|i| if let ast::Item::Module(m) = i { Some(m) } else { None }) {
            if !m.name().is_some_and(|n| olds.contains(n.text().to_string().as_str())) {
                continue;
            }
            let tokens: Vec<_> = m.syntax().descendants_with_tokens().filter_map(|e| e.into_token()).filter(|t| !t.kind().is_trivia()).collect();
            for (k, w) in tokens.windows(3).enumerate() {
                let head = k == 0 || tokens[k - 1].kind() != SyntaxKind::COLON2;
                if head && w[0].kind() == SyntaxKind::SUPER_KW && w[1].kind() == SyntaxKind::COLON2 && w[2].kind() == SyntaxKind::IDENT && olds.contains(w[2].text()) {
                    let r = w[2].text_range();
                    edits.push((r.start().into(), r.end().into(), format!("{stem}_{}", w[2].text())));
                }
            }
        }
        edits.sort_by_key(|(s, ..)| std::cmp::Reverse(*s));
        let mut text = text.clone();
        for (s, e, new) in edits {
            text.replace_range(s..e, &new);
        }
        out.push(text);
    }
    Ok(out)
}

/// A trait's file whose tests stay in it ([`tests_by_source`] named its sources' testing modules apart,
/// `<stem>_testing`, and no [`tests_beside`] takes them) and that declares no `testing`: one is declared at its end,
/// under the first's `cfg`, re-exporting each, as callers named it (census 3: app's app/mod.rs, `crate::app::testing`
/// and `super::testing` read). The text as it is otherwise.
pub fn with_testing(text: &str, stems: &[String]) -> String {
    let parsed = SourceFile::parse(text, Edition::Edition2024).tree();
    let modules: Vec<ast::Module> = parsed
        .items()
        .filter_map(|i| if let ast::Item::Module(m) = i { Some(m) } else { None })
        .filter(|m| m.item_list().is_some())
        .collect();
    let name = |m: &ast::Module| m.name().map(|n| n.text().to_string()).unwrap_or_default();
    if modules.iter().any(|m| name(m) == "testing") {
        return text.to_string();
    }
    let renamed: Vec<&ast::Module> = modules
        .iter()
        .filter(|m| m.visibility().is_some() && stems.iter().any(|s| name(m) == format!("{s}_testing")))
        .filter(|m| ast::HasAttrs::attrs(*m).any(|a| crate::units::test_attr(&a)))
        .collect();
    let Some(first) = renamed.first() else { return text.to_string() };
    let gate: Vec<String> = ast::HasAttrs::attrs(*first).filter(crate::units::test_attr).map(|a| a.syntax().text().to_string()).collect();
    let uses: String = renamed.iter().map(|m| format!("    pub use super::{}::*;\n", name(m))).collect();
    let mut out = text.trim_end().to_string();
    out.push_str(&format!("\n\n/// Test support: each source's, as it was named.\n{}\npub mod testing {{\n{uses}}}\n", gate.join("\n")));
    out
}

/// The names `items` define at their file's top, a use binding one clashing: each named item's but a use's (a joined use
/// binding one names its own file, [`join`]), and but a fn's, const's or static's whose name the file reads as a path's
/// head (`heads`): a value, beside the module or type a use binds by that name. A struct binds a type (a tuple or unit
/// one a value too): it clashes always.
fn defined<'a>(items: impl Iterator<Item = &'a ast::Item>, heads: &BTreeSet<String>) -> BTreeSet<String> {
    let named = items.filter(|i| !matches!(i, ast::Item::Use(_) | ast::Item::Impl(_)));
    let name = |i: &ast::Item| ast::AnyHasName::cast(i.syntax().clone())?.name().map(|n| n.text().to_string());
    let value = |i: &ast::Item| matches!(i, ast::Item::Fn(_) | ast::Item::Const(_) | ast::Item::Static(_));
    named.filter_map(|i| name(i).filter(|n| !(value(i) && heads.contains(n)))).collect()
}

/// The names `files` read as a path's head: a path's first segment, a qualifier of a longer one (`change_log` of
/// `change_log::rev()`).
fn path_heads<'a>(files: impl Iterator<Item = &'a SourceFile>) -> BTreeSet<String> {
    let paths = files.flat_map(|f| f.syntax().descendants().filter_map(ast::Path::cast));
    let heads = paths.filter(|p| p.qualifier().is_none() && p.syntax().parent().is_some_and(|q| ast::Path::can_cast(q.kind())));
    heads.filter_map(|p| p.segment()?.name_ref().map(|n| n.text().to_string())).collect()
}

/// A use's line's path (`use a::b as c;`: `a::b`).
fn leaf_path(line: &str) -> &str {
    let path = line.split_once("use ").map_or(line, |(_, p)| p).trim_end_matches(';');
    path.split(" as ").next().unwrap_or(path)
}

/// A piece's text (`text`, parsed `parsed`) with each read of a name its cut use bound (`full`: name, the use's path)
/// written by that path: each path headed by the name, outside the uses. Refused where the piece defines the name
/// itself, or a macro's body reads it (its tokens are not paths the text can rewrite). A name its fn binds (a `let`, a
/// parameter: `let moved = ..`, read `Followed { moved }`) is that local where no `::` follows it, written as it is. A
/// name read otherwise outside macros only as a longer path's head (`moved::follow_songs`) is a module's: a macro's
/// token of it reads it only followed by `::`, a field's name or a field read reading none (census 9).
fn in_full(text: &str, parsed: &SourceFile, full: &BTreeMap<String, String>) -> Result<String, String> {
    for item in parsed.items() {
        let name = ast::AnyHasName::cast(item.syntax().clone()).and_then(|i| i.name()).map(|n| n.text().to_string());
        if let Some(path) = name.as_ref().and_then(|n| full.get(n)) {
            return Err(format!("a piece defines `{}` and imports `{path}`: by hand", name.unwrap_or_default()));
        }
    }
    let heads = parsed.syntax().descendants().filter_map(ast::Path::cast).filter(|p| p.qualifier().is_none());
    let named = |p: &ast::Path| p.segment().and_then(|s| s.name_ref()).map(|n| n.text().to_string());
    let longer = |p: &ast::Path| p.syntax().parent().is_some_and(|q| ast::Path::can_cast(q.kind()));
    let local = |at: Option<ra_ap_syntax::SyntaxNode>, name: &str| {
        let f = at.into_iter().flat_map(|n| n.ancestors()).find_map(ast::Fn::cast);
        f.is_some_and(|f| f.syntax().descendants().filter_map(ast::IdentPat::cast).any(|b| b.name().is_some_and(|n| n.text() == name)))
    };
    let heads = heads.filter(|p| !p.syntax().ancestors().any(|a| ast::Use::can_cast(a.kind())));
    let heads: Vec<ast::Path> = heads.filter(|p| longer(p) || !named(p).is_some_and(|n| local(Some(p.syntax().clone()), &n))).collect();
    let module = |name: &str| {
        let reads: Vec<&ast::Path> = heads.iter().filter(|p| named(p).as_deref() == Some(name)).collect();
        !reads.is_empty() && reads.iter().all(|p| longer(p))
    };
    let tokens = parsed.syntax().descendants().filter_map(ast::TokenTree::cast).flat_map(|t| t.syntax().descendants_with_tokens());
    let next = |t: &ra_ap_syntax::SyntaxToken| std::iter::successors(t.next_token(), |n| n.next_token()).find(|n| !n.kind().is_trivia());
    // A token tree's `::` is two `:` there.
    let path_head = |t: &ra_ap_syntax::SyntaxToken| {
        next(t).is_some_and(|n| n.kind() == SyntaxKind::COLON2 || (n.kind() == SyntaxKind::COLON && n.next_token().is_some_and(|c| c.kind() == SyntaxKind::COLON)))
    };
    let reads = |t: &ra_ap_syntax::SyntaxToken| path_head(t) || !(local(t.parent(), t.text()) || module(t.text()));
    if let Some((name, path)) = tokens.filter_map(|t| t.into_token()).filter(reads).find_map(|t| full.get_key_value(t.text())) {
        return Err(format!("a macro's body reads `{name}`, whose import `{path}` the join cuts: by hand"));
    }
    let heads = heads.into_iter();
    let mut at: Vec<(usize, usize, &String)> = heads
        .filter_map(|p| p.segment()?.name_ref())
        .filter_map(|n| full.get(n.text()).map(|path| (n.syntax().text_range().start().into(), n.syntax().text_range().end().into(), path)))
        .collect();
    at.sort_by_key(|&(s, ..)| std::cmp::Reverse(s));
    let mut out = text.to_string();
    for (s, e, path) in at {
        out.replace_range(s..e, path);
    }
    Ok(out)
}

/// The names `items` declare modules by.
fn module_names<'a>(items: impl Iterator<Item = &'a ast::Item>) -> BTreeSet<String> {
    let modules = items.filter_map(|i| if let ast::Item::Module(m) = i { ast::HasName::name(m) } else { None });
    modules.map(|n| n.text().to_string()).collect()
}

/// Whether a use's leaf (`line`, binding `name`) reads through the module of its name the joined file declares
/// (`modules`): `use events::connect as events;` binds what is in the module, of another namespace than it (a fn), so
/// it stays beside it. The join reads text, not the index, so it cannot see what a leaf binds: one whose path ends in
/// the name too (`events::events as events`, a submodule) would bind a second module by that name, and is refused; one
/// renaming a module or type of another name to it (`events::sub as events`) is kept, and the move's check reports it.
fn through_module(line: &str, name: &str, modules: &BTreeSet<String>) -> Result<bool, String> {
    let Some((_, path)) = line.split_once("use ") else { return Ok(false) };
    let path = path.trim_end_matches(';');
    let segs: Vec<&str> = path.split(" as ").next().unwrap_or(path).split("::").collect();
    if !modules.contains(name) || segs.len() < 2 || segs[0] != name {
        return Ok(false);
    }
    match segs.last() == Some(&name) {
        true => Err(format!("`{line}` binds `{name}` through `mod {name}` to an item of that name: the join cannot tell what it binds; by hand")),
        false => Ok(true),
    }
}

/// Whether a free item of a trait's piece (`key`) is there by its own row: the index read its definition (`at`, by its
/// name's bytes) and the cut gave that definition to the piece.
fn sent_with(tree: &Tree, at: &std::collections::HashMap<(usize, usize), u32>, key: &str, item: &ast::Item) -> bool {
    let Some(name) = item.syntax().children().find_map(ast::Name::cast) else { return false };
    let r = name.syntax().text_range();
    at.get(&(r.start().into(), r.end().into())).is_some_and(|sym| tree.cut_defs.get(sym).is_some_and(|k| k == key))
}

/// A staying method `sym`: its declaration (its doc and signature) and its forwarder for the trait's impl, its name in
/// its file made `<name>_in_store` and its visibility `pub`.
fn stay(tree: &Tree, sym: u32, edits: &mut BTreeMap<String, Vec<(usize, usize, String)>>) -> Result<(String, String), String> {
    let name = || tree.index.names[sym as usize].clone();
    let key = tree.def_key(sym).ok_or_else(|| format!("traits: {}: not defined in the tree", name()))?;
    let file = &tree.files[key];
    let (_, n) = tree.index.defs.get(&sym).ok_or_else(|| format!("traits: {}: not defined in the tree", name()))?;
    let o = tree.index.files[&file.path][*n];
    let text = &file.text;
    let lines = Lines::new(text);
    let at = lines.offset(o.line, o.col).ok_or_else(|| format!("traits: {}: outside its file", name()))?;
    let syntax = SourceFile::parse(text, Edition::Edition2024).tree();
    let named_here = |f: &ast::Fn| f.name().is_some_and(|n| usize::from(n.syntax().text_range().start()) == at);
    let f = syntax.syntax().descendants().filter_map(ast::Fn::cast).find(named_here).ok_or_else(|| format!("traits: {}: not a function", name()))?;
    let line = lines.line_of(at) + 1;
    let fname = f.name().map(|n| n.text().to_string()).unwrap_or_default();
    let (Some(fn_kw), Some(body), Some(params)) = (f.fn_token(), f.body(), f.param_list()) else {
        return Err(format!("{}: line {line}: {fname}, staying, has no body", file.path));
    };
    if params.self_param().is_none() {
        return Err(format!("{}: line {line}: {fname}, staying, takes no receiver", file.path));
    }
    let mut args = Vec::new();
    for p in params.params() {
        match p.pat() {
            Some(ast::Pat::IdentPat(i)) if i.ref_token().is_none() && i.mut_token().is_none() && i.pat().is_none() => {
                args.push(i.name().map(|n| n.text().to_string()).unwrap_or_default());
            }
            _ => return Err(format!("{}: line {line}: {fname}, staying, has a parameter that is not a plain name; not built yet", file.path)),
        }
    }
    let attr = ra_ap_syntax::ast::HasAttrs::attrs(&f).next().map(|a| a.syntax().text_range().start());
    let code = attr.or(f.visibility().map(|v| v.syntax().text_range().start())).unwrap_or(fn_kw.text_range().start()).into();
    let (_, docs) = doc_above(text, &lines, code);
    let sig = text[usize::from(fn_kw.text_range().start())..usize::from(body.syntax().text_range().start())].trim_end();
    let decl = format!("{docs}    {sig};\n");
    let forward = format!("    {sig} {{\n        self.{fname}_in_store({})\n    }}\n", args.join(", "));
    let list = edits.entry(key.clone()).or_default();
    let r = f.name().map(|n| n.syntax().text_range()).expect("named above");
    list.push((r.start().into(), r.end().into(), format!("{fname}_in_store")));
    match f.visibility() {
        None => list.push((fn_kw.text_range().start().into(), fn_kw.text_range().start().into(), "pub ".to_string())),
        Some(v) if v.syntax().text() != "pub" => list.push((v.syntax().text_range().start().into(), v.syntax().text_range().end().into(), "pub".to_string())),
        Some(_) => {}
    }
    Ok((decl, forward))
}

/// The call sites the tool's table names (columns file, line, col, end_line, end_col, unit, how): each file calling a
/// trait's method where it sees the trait imports the trait once, after its last use or its module doc. A row of a
/// method in a file whose cut is refused is passed over. Refused, every row's refusal on a line of its own.
fn sites(
    tree: &Tree,
    rows: &BTreeMap<u32, Row>,
    table: &str,
    edits: &mut BTreeMap<String, Vec<(usize, usize, String)>>,
    (modules, imports): (&mut BTreeSet<Place>, &mut Vec<(String, usize, Place)>),
) -> Result<(), String> {
    let mut lines = table.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let Some(head) = lines.next() else { return Ok(()) };
    let head: Vec<&str> = head.split('\t').collect();
    let col = |name: &str| head.iter().position(|c| *c == name).ok_or_else(|| format!("trait uses: no {name} column"));
    let cols = [col("file")?, col("line")?, col("col")?, col("end_line")?, col("end_col")?, col("unit")?, col("how")?];
    let mut imported: BTreeSet<(String, usize, String)> = BTreeSet::new();
    // Each row is judged, and every refusal said at once: a dry run reads them all.
    let mut one = |line: &str| -> Result<(), String> {
        let cells: Vec<&str> = line.split('\t').collect();
        let cell = |i: usize| cells.get(cols[i]).copied().ok_or_else(|| format!("trait uses: {line}: too few columns"));
        let n = |i: usize| cell(i)?.parse::<u32>().map_err(|_| format!("trait uses: {line}: not a position"));
        let (path, from, unit, how) = (cell(0)?, (n(1)?, n(2)?), cell(5)?, cell(6)?);
        let sym = unit_sym(tree, unit).map_err(|e| format!("trait uses: {e}"))?;
        // A method of a file whose cut is refused is in no trait ([`place`]): its refusal is said already.
        if tree.def_key(sym).is_some_and(|k| tree.cut_refused.contains(k)) {
            return Ok(());
        }
        let row = rows.get(&sym).ok_or_else(|| format!("trait uses: {line}: a method in no trait"))?;
        let held = tree.files.iter().filter(|(_, f)| f.path == path).find(|(_, f)| Lines::new(&f.text).offset(from.0, from.1).is_some_and(|s| f.holds(s)));
        let (key, file) = held.ok_or_else(|| format!("trait uses: {line}: no file of the move holds it"))?;
        match how {
            "use" => {}
            // Called by its name in the hub's crate ([`stay`]).
            "in_store" => {
                let lines = Lines::new(&file.text);
                let (s, e) = (lines.offset(from.0, from.1), lines.offset(n(3)?, n(4)?));
                let (Some(s), Some(e)) = (s, e) else { return Err(format!("trait uses: {line}: outside its file")) };
                edits.entry(key.clone()).or_default().push((s, e, format!("{}_in_store", &file.text[s..e])));
                return Ok(());
            }
            // A test that moves ([`crate::test_moves`]): in a tests' module it reads the trait's file there; in a
            // tests' file of its own it imports the trait, as a caller seeing it does.
            "test" => {
                let site = Lines::new(&file.text).offset(from.0, from.1).ok_or_else(|| format!("trait uses: {line}: outside its file"))?;
                let within = file.module.as_ref().map_or(&[][..], |m| m.path.as_slice());
                let moving: Vec<usize> = tree.test_moves.get(path).into_iter().flatten().filter(|t| t.moves).filter_map(|t| crate::test_moves::at(&file.text, within, t)).collect();
                let around = crate::cut::item_around(&file.text, site);
                let in_moving = around.is_some_and(|(s, e)| moving.iter().any(|&at| s <= at && at < e));
                if !in_moving {
                    return Err(format!("trait uses: {line}: a call site of a test that does not move; not built yet"));
                }
                if !tree.tests_cut.contains(path) {
                    return Ok(());
                }
            }
            _ => return Err(format!("trait uses: {line}: a call site {how}; not built yet")),
        }
        let module = crate::tree::module_of(row.file.strip_prefix(&format!("{}/", tree.layout.crates[row.krate].src)).unwrap_or(&row.file))?;
        let place = Place { krate: row.krate, path: module };
        let use_ = format!("use {}::{};\n", tree.canonical(&place, Some(file.to)), row.trait_);
        // From another crate the import goes through the trait's module: `pub`, as a path's module is ([`crate::vis`]).
        let site = Lines::new(&file.text).offset(from.0, from.1).ok_or_else(|| format!("trait uses: {line}: outside its file"))?;
        // It names the trait's crate, by what compiles the call: the manifests' line ([`crate::manifest`]).
        if row.krate != file.to {
            modules.insert(place.clone());
            imports.push((key.clone(), site, place));
        }
        let syntax = SourceFile::parse(&file.text, Edition::Edition2024).tree();
        // The `use` goes in the innermost module written inline around the call (a test's own module), as a file's
        // `use` is not seen there, and one outside tests would be unused there.
        let inline = syntax.syntax().descendants().filter_map(ast::Module::cast).filter_map(|m| m.item_list()).filter(|l| {
            let r = l.syntax().text_range();
            usize::from(r.start()) < site && site < usize::from(r.end())
        });
        let (at, use_) = match inline.last() {
            Some(list) => {
                let open = usize::from(list.syntax().text_range().start()) + 1;
                // After the last use the piece holds: one it does not is in what it leaves out.
                let last_use = list
                    .items()
                    .filter_map(|i| if let ast::Item::Use(u) = i { Some(u) } else { None })
                    .map(|u| usize::from(u.syntax().text_range().end()))
                    .filter(|e| file.holds(e.saturating_sub(1)))
                    .max();
                let first = list.items().next().map_or(open, |i| usize::from(i.syntax().text_range().start()));
                let from_line = file.text[..first].rfind('\n').map_or(0, |i| i + 1);
                let indent = &file.text[from_line..first];
                let indent = if indent.trim().is_empty() && first != open { indent.to_string() } else { "    ".to_string() };
                let at = last_use.map_or_else(|| crate::inner::after_inner(list.syntax(), &file.text, line_end(&file.text, open)), |e| line_end(&file.text, e));
                (at, format!("{indent}{use_}"))
            }
            None => {
                let held_here = |at: usize| file.holds(at);
                let last_use = syntax.items().filter_map(|i| if let ast::Item::Use(u) = i { Some(u) } else { None }).map(|u| usize::from(u.syntax().text_range().end())).filter(|e| held_here(e.saturating_sub(1))).max();
                (last_use.map_or_else(|| crate::inner::after_inner(syntax.syntax(), &file.text, 0), |e| line_end(&file.text, e)), use_)
            }
        };
        if !imported.insert((key.clone(), at, use_.clone())) {
            return Ok(());
        }
        edits.entry(key.clone()).or_default().push((at, at, use_));
        Ok(())
    };
    let refused: Vec<String> = lines.filter_map(|line| one(line).err()).collect();
    if !refused.is_empty() {
        return Err(refused.join("\n"));
    }
    Ok(())
}

/// Places each piece of tests going to another crate below its tests' trait's file there, the trait being that of the
/// moved methods its tests call in that crate. A tests' file of its own's ([`crate::tree::Tree::tests_cut`]): a module
/// of the file's name (`<trait file's folder>/<name>.rs`), declared as it was at home. Another cut file's piece holding
/// tests' modules alone: they join the trait's tests (`<trait file>_tests.rs`, [`tests_beside`]) as a module of the
/// file's name, as the code's tests stay one module per file they test; files of one name joining one trait's tests
/// are each named by their parent module too ([`join_names`]). A piece whose moving tests call no method of
/// that crate's traits (none, or only lower crates': they go up for what else they name) has no trait's file to sit
/// below: it keeps its module path in that crate, a file of its source's name, declared there as it was ([`Landing`]).
/// Refused, every one at once, where those methods are in several trait files there, or two such pieces take one
/// place: each test, its methods and their trait files.
pub fn place_tests(tree: &mut Tree, rows: &BTreeMap<u32, Row>) -> Result<(), String> {
    let mut refused = Vec::new();
    let mut taken: BTreeMap<String, String> = BTreeMap::new();
    // The pieces joining a trait's tests, named once all are known.
    let mut joins: Vec<Join> = Vec::new();
    let mut keys: Vec<(String, bool)> = tree.tests_cut.iter().flat_map(|p| tree.cuts.get(p).cloned().unwrap_or_default()).map(|k| (k, false)).collect();
    let moving = |p: &String| tree.test_moves.get(p).is_some_and(|ts| ts.iter().any(|t| t.moves));
    for (path, pieces) in tree.cuts.iter().filter(|(p, _)| !tree.tests_cut.contains(*p) && moving(p)) {
        keys.extend(pieces.iter().filter(|k| **k != *path && tests_only(&tree.files[*k])).map(|k| (k.clone(), true)));
    }
    for (key, join) in keys {
        let f = &tree.files[&key];
        if f.to == f.krate {
            continue;
        }
        let short = &tree.layout.crates[f.to].short;
        let within = f.module.as_ref().map_or(&[][..], |m| m.path.as_slice());
        let tests: Vec<_> = tree.test_moves.get(&f.path).into_iter().flatten().filter(|t| t.moves && t.to == *short).filter(|t| crate::test_moves::at(&f.text, within, t).is_some_and(|at| f.holds(at))).collect();
        let mut files = BTreeSet::new();
        let mut said = Vec::new();
        for t in &tests {
            let mut its = BTreeSet::new();
            for m in &t.methods {
                let sym = unit_sym(tree, m).map_err(|e| format!("test moves: {e}"))?;
                its.extend(rows.get(&sym).filter(|r| r.krate == f.to).map(|r| r.file.clone()));
            }
            said.push(format!("{} ({}: {})", t.name, t.methods.join(", "), its.iter().cloned().collect::<Vec<_>>().join(", ")));
            files.extend(its);
        }
        let landing = if tests.is_empty() { Landing::Several } else { landing(&files) };
        if landing == Landing::Path {
            let from_src = format!("{}/", tree.layout.crates[f.krate].src);
            let Some(rel) = f.path.strip_prefix(&from_src) else {
                refused.push(format!("{}: a tests' file outside its crate's source", f.path));
                continue;
            };
            let new_path = format!("{}/{rel}", tree.layout.crates[f.to].src);
            // A file landing at that path takes the piece in, its tests' modules at the end ([`join`]).
            let home = tree.files.iter().find(|(k, g)| **k != key && g.new_path == new_path && !tree.gone.contains(*k) && !tree.trait_join.contains_key(*k));
            if let Some((home, _)) = home {
                let (home, module) = (home.clone(), within.to_vec());
                let f = tree.files.get_mut(&key).expect("read above");
                (f.new_path, f.new_module) = (new_path, Some(module));
                tree.trait_join.insert(key, home);
                continue;
            }
            if let Some(other) = taken.insert(new_path.clone(), f.path.clone()) {
                refused.push(format!("{}: its tests going to {short} take {new_path}, as {other}'s do; not built yet", f.path));
                continue;
            }
            let module = within.to_vec();
            let f = tree.files.get_mut(&key).expect("read above");
            (f.new_path, f.new_module) = (new_path, Some(module));
            continue;
        }
        let Landing::Trait(trait_file) = landing else {
            refused.push(format!("{}: its tests going to {short} call methods of {} trait files there; not built yet: {}", f.path, files.len(), said.join("; ")));
            continue;
        };
        let name = f.module.as_ref().and_then(|m| m.path.last()).cloned().ok_or_else(|| format!("{}: a tests' file of no module", f.path))?;
        let src = format!("{}/", tree.layout.crates[f.to].src);
        let mut module = crate::tree::module_of(trait_file.strip_prefix(&src).unwrap_or(&trait_file))?;
        let new_path = if join {
            let folder = trait_file.strip_suffix(".rs").map(|p| format!("{p}/mod.rs"));
            let host = folder.filter(|m| tree.files.values().any(|g| g.new_path == *m)).unwrap_or_else(|| trait_file.clone());
            let Some((new_path, name, folder)) = tests_place(&host) else {
                refused.push(format!("{}: its tests going to {short} join the tests of {trait_file}, not a file of Rust", f.path));
                continue;
            };
            // A folder's tests' place another file or module holds already: by any file landing at its mod.rs.
            let hosts = tree.files.iter().filter(|(k, g)| g.new_path == host && !tree.gone.contains(*k));
            if let Some(there) = folder.then(|| hosts.filter_map(|(_, g)| tests_taken(tree, &g.text, &new_path)).next()).flatten() {
                refused.push(format!("{}: its tests going to {short} join the tests of {trait_file} at {new_path}, and {there}; refused", f.path));
                continue;
            }
            module.push(name);
            joins.push(Join { key: key.clone(), path: f.path.clone(), short: short.clone(), trait_file, new_path, module, home: within.to_vec() });
            continue;
        } else {
            match trait_file.rsplit_once('/') {
                Some((dir, "mod.rs" | "lib.rs")) => format!("{dir}/{name}.rs"),
                _ => format!("{}/{name}.rs", trait_file.strip_suffix(".rs").unwrap_or(&trait_file)),
            }
        };
        module.push(name);
        if let Some(other) = taken.insert(new_path.clone(), f.path.clone()) {
            refused.push(format!("{}: its tests going to {short} take {new_path}, as {other}'s do; not built yet", f.path));
            continue;
        }
        let f = tree.files.get_mut(&key).expect("read above");
        (f.new_path, f.new_module) = (new_path, Some(module));
    }
    let names = join_names(&joins.iter().map(|j| (j.new_path.as_str(), &j.home[..])).collect::<Vec<_>>());
    for (Join { key, path, short, trait_file, new_path, mut module, .. }, name) in joins.into_iter().zip(names) {
        let Some(name) = name else {
            refused.push(format!("{path}: its tests going to {short} join the tests of {trait_file} by a name another's take too; not built yet"));
            continue;
        };
        module.push(name.clone());
        let owns = test_modules(&tree.files[&key]);
        tree.tests_modules.insert(key.clone(), joined_names(&owns, &name));
        let f = tree.files.get_mut(&key).expect("read above");
        (f.new_path, f.new_module) = (new_path, Some(module));
        tree.tests_join.insert(key, (trait_file, name));
    }
    if !refused.is_empty() {
        return Err(refused.join("\n"));
    }
    Ok(())
}

/// Where the tests of a trait whose file is `host` land: its tests' file, that file's module's name, and whether it is
/// a folder's (`<folder>/tests.rs`, module `tests`, beside a folder's mod.rs or lib.rs, as the code's folders keep their
/// tests) or beside a file (`<stem>_tests.rs`, module `<stem>_tests`). None for a path not of Rust.
pub fn tests_place(host: &str) -> Option<(String, String, bool)> {
    match host.rsplit_once('/') {
        Some((dir, "mod.rs" | "lib.rs")) => Some((format!("{dir}/tests.rs"), "tests".to_string(), true)),
        _ => {
            let stem_path = host.strip_suffix(".rs")?;
            let stem = stem_path.rsplit('/').next().unwrap_or(stem_path);
            Some((format!("{stem_path}_tests.rs"), format!("{stem}_tests"), false))
        }
    }
}

/// What already holds a folder's tests' place (`tests`, [`tests_place`]) beside its mod.rs (`text`, as written): a file
/// landing there or at `<folder>/tests/mod.rs` (but a piece of tests joining them), or a module `tests` the file
/// declares that is not an inline module of tests (one of those moves into it). Said for a refusal.
pub fn tests_taken(tree: &Tree, text: &str, tests: &str) -> Option<String> {
    let folder = tests.strip_suffix("/tests.rs")?;
    let places = [tests.to_string(), format!("{folder}/tests/mod.rs")];
    let elsewhere = |k: &String| !tree.gone.contains(k) && !tree.tests_join.contains_key(k);
    if let Some(f) = tree.files.iter().find(|(k, f)| elsewhere(k) && places.contains(&f.new_path)) {
        let (from, to) = (&f.1.path, &f.1.new_path);
        return Some(if from == to { format!("{from} is there") } else { format!("{from} lands at {to}") });
    }
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    file.items().find_map(|i| match i {
        ast::Item::Module(m) if m.name().is_some_and(|n| n.text() == "tests") => {
            let moving = m.item_list().is_some() && ast::HasAttrs::attrs(&m).any(|a| crate::units::test_attr(&a));
            (!moving).then(|| "its file declares a module tests".to_string())
        }
        _ => None,
    })
}

/// A trait file's text less its tests' modules (written inline, under a test's `cfg`), and the file they land in,
/// [`tests_place`]'s (test-moves `move`): its text, each module keeping its name. The trait's file declares it under
/// `cfg(test)`: a folder's as `mod tests;`, a file's by its path, as the code's other tests' files beside theirs are (a
/// file not a module's root would look for its module's files below it); `module`: its name. In a module, `use super::*` at its root reads the trait's file (what it names of
/// its source module is imported as any moved item's is), and a `use` path leaving it (`super` past its root, `crate`)
/// is read from the hub's crate (`hub`: its source module, as the trait's crate names it).
/// None when it holds none.
/// `joined`: other files' tests joining them ([`tests_named`]), after its own.
/// A testing module among them (`testing`, `<name>_testing`) is reached through one `testing` the trait's file
/// declares, re-exporting each, as callers named it: the tests' module is then declared for a `test-utils` build too,
/// each tests' module in it keeping its own `cfg`. Refused where two of them define one name, or the file holds a
/// `testing` already.
pub fn tests_beside(
    text: &str,
    stem: &str,
    (module, folder): (&str, bool),
    hub: &str,
    joined: &[String],
) -> Result<Option<(String, String)>, String> {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let tests: Vec<(usize, usize)> = file
        .items()
        .filter_map(|i| match i {
            ast::Item::Module(m) if m.item_list().is_some() && ast::HasAttrs::attrs(&m).any(|a| crate::units::test_attr(&a)) => {
                let r = m.syntax().text_range();
                Some((usize::from(r.start()), usize::from(r.end())))
            }
            _ => None,
        })
        .collect();
    if tests.is_empty() && joined.is_empty() {
        return Ok(None);
    }
    // What the trait's file binds, which its tests read by `super` ([`rewritten`]): its items but its tests' modules
    // (they move on to the tests' file, their paths read by their own rules) and its uses' leaves. A module it declares
    // otherwise stays in it (census 3: `pub mod holding;`, `pub mod open_steps { … }`, read as `super::holding`).
    let items: Vec<ast::Item> = file.items().collect();
    let moving = |m: &ast::Module| m.item_list().is_some() && ast::HasAttrs::attrs(m).any(|a| crate::units::test_attr(&a));
    let named = items
        .iter()
        .filter(|i| !matches!(i, ast::Item::Module(m) if moving(m)))
        .filter_map(|i| ast::AnyHasName::cast(i.syntax().clone())?.name())
        .map(|n| n.text().to_string());
    let bound = bound_by_uses(named.collect(), &items);
    let mut rest = String::new();
    let mut from = 0;
    let mut modules = Vec::new();
    // The modules the tests' file holds, siblings there.
    let siblings: BTreeSet<String> = file
        .items()
        .filter_map(|i| match i {
            ast::Item::Module(m) if m.item_list().is_some() && ast::HasAttrs::attrs(&m).any(|a| crate::units::test_attr(&a)) => m.name(),
            _ => None,
        })
        .map(|n| n.text().to_string())
        .collect();
    for &(s, e) in &tests {
        rest.push_str(text[from..s].trim_end_matches(['\n', ' ']));
        rest.push('\n');
        modules.push(rewritten(&text[s..e], hub, &bound, &siblings));
        from = e;
    }
    rest.push_str(&text[from..]);
    modules.extend(joined.iter().cloned());
    let path = if folder { String::new() } else { format!("#[path = \"{module}.rs\"]\n") };
    let testing = testing_modules(&modules)?;
    let rest = match testing.is_empty() {
        true => format!("{}\n\n#[cfg(test)]\n{path}mod {module};\n", rest.trim_end()),
        false => {
            let rest = SourceFile::parse(&rest, Edition::Edition2024).tree();
            if rest.items().any(|i| matches!(&i, ast::Item::Module(m) if m.name().is_some_and(|n| n.text() == "testing"))) {
                let modules = testing.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(", ");
                let why = "would be re-exported by its testing, which it declares already; refused";
                return Err(format!("its tests' testing modules ({modules}) {why}"));
            }
            // A module of its crate's helpers alone is re-exported to its crate: a public glob of it re-exports nothing,
            // and a build of the test helpers' feature alone reads none of it (only its crate's tests do).
            let crate_only = "    #[allow(unused_imports, reason = \"its crate's tests read it; the test helpers' build alone reads none\")]\n";
            let reads: String = testing
                .iter()
                .map(|(t, wide)| match wide {
                    true => format!("    pub use super::{module}::{t}::*;\n"),
                    false => format!("{crate_only}    pub(crate) use super::{module}::{t}::*;\n"),
                })
                .collect();
            let gate = "#[cfg(any(test, feature = \"test-utils\"))]";
            let doc = "/// Test support of the trait's sources, beside their tests: as each source named its own.";
            let facade = format!("{doc}\n{gate}\npub mod testing {{\n{reads}}}\n");
            format!("{}\n\n{gate}\n{path}mod {module};\n\n{facade}", rest.to_string().trim_end())
        }
    };
    let doc = module_doc(text)
        .and_then(|(s, e)| text[s..e].trim_end().strip_prefix("//! ")?.strip_suffix(", as an extension trait the move made.").map(str::to_string))
        .map_or_else(
            || format!("//! The tests moved with the methods of `{stem}`."),
            |d| {
                let mut chars = d.chars();
                let first: String = chars.next().into_iter().flat_map(char::to_lowercase).collect();
                format!("//! The tests of {first}{}, moved with them.", chars.as_str())
            },
        );
    Ok(Some((rest, format!("{doc}\n\n{}\n", modules.join("\n\n")))))
}

/// The testing modules (`testing`, `<name>_testing`, public) of a tests' file's modules defining a public item or a
/// crate's (`pub(crate)`), which a caller can name, by name, and whether one of its items is public (re-exported
/// `pub`, else `pub(crate)`); refused where two define one name, as one `testing` re-exporting both would read neither.
fn testing_modules(modules: &[String]) -> Result<Vec<(String, bool)>, String> {
    let mut found: Vec<(String, bool)> = Vec::new();
    let mut defined: BTreeMap<String, String> = BTreeMap::new();
    for text in modules {
        let parsed = SourceFile::parse(text, Edition::Edition2024).tree();
        for m in parsed.items().filter_map(|i| if let ast::Item::Module(m) = i { Some(m) } else { None }) {
            let Some(name) = m.name().map(|n| n.text().to_string()) else { continue };
            if !(name == "testing" || name.ends_with("_testing")) || m.visibility().is_none() {
                continue;
            }
            for item in m.item_list().into_iter().flat_map(|l| l.items()) {
                // A crate's helper alone (`pub(crate)`) is named through it too, from the crate's other files (census 3:
                // playing_testing's `open_at`).
                let vis = ast::AnyHasVisibility::cast(item.syntax().clone())
                    .and_then(|v| v.visibility())
                    .map(|v| v.syntax().text().to_string().split_whitespace().collect::<String>());
                let Some(n) = ast::AnyHasName::cast(item.syntax().clone()).and_then(|n| n.name()) else { continue };
                let wide = vis.as_deref() == Some("pub");
                if !wide && vis.as_deref() != Some("pub(crate)") {
                    continue;
                }
                if let Some(other) = defined.insert(n.text().to_string(), name.clone()).filter(|o| *o != name) {
                    return Err(format!("its tests' {other} and {name} both define {}; refused", n.text()));
                }
                match found.last_mut() {
                    Some((last, w)) if *last == name => *w |= wide,
                    _ => found.push((name.clone(), wide)),
                }
            }
        }
    }
    Ok(found)
}

/// A piece of tests alone's modules (written inline, under a test's `cfg`), each named `name` (its file's name; one of
/// several keeps its own after it), read from the hub's crate as [`tests_beside`]'s are. What a module read through its
/// `use super::*` it takes itself ([`carried`]): the piece's own uses (its source's, private: a glob from another crate
/// carries none) and a glob of its source module (its items and re-exports), as far as it reads them; `source` is the
/// source file's whole text.
pub fn tests_named(text: &str, source: &str, name: &str, hub: &str) -> Vec<String> {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let modules: Vec<ast::Module> = file
        .items()
        .filter_map(|i| match i {
            ast::Item::Module(m) if m.item_list().is_some() && ast::HasAttrs::attrs(&m).any(|a| crate::units::test_attr(&a)) => Some(m),
            _ => None,
        })
        .collect();
    // Each module's own name and the name it joins by.
    let owns: Vec<String> = modules.iter().filter_map(|m| m.name()).map(|n| n.text().to_string()).collect();
    let names = joined_names(&owns, name);
    let mut out = Vec::new();
    for m in &modules {
        let r = m.syntax().text_range();
        let (s, e) = (usize::from(r.start()), usize::from(r.end()));
        let Some(own) = m.name() else { continue };
        let n = own.syntax().text_range();
        let (ns, ne) = (usize::from(n.start()), usize::from(n.end()));
        let named = names.iter().find(|(o, _)| *o == text[ns..ne]).map_or(name, |(_, n)| n.as_str());
        let module = format!("{}{named}{}", &text[s..ns], &text[ne..e]);
        let siblings: Vec<(String, String)> = names.iter().filter(|(o, _)| *o != text[ns..ne]).cloned().collect();
        out.push(sibling_globs(&rewritten(&carried(&file, source, &module, hub), hub, &BTreeSet::new(), &BTreeSet::new()), hub, &siblings));
    }
    out
}

/// A joined tests' module reading a sibling module of its piece by a glob of where that module was (`hub`'s, as
/// [`rewritten`] writes it), each of `siblings` (its own name, the name it joins by): what the piece took of the
/// sibling (a testing helper the plan sends with its users) is beside it now, so it reads the sibling there too, the
/// glob kept for what stayed.
fn sibling_globs(module: &str, hub: &str, siblings: &[(String, String)]) -> String {
    let parsed = SourceFile::parse(module, Edition::Edition2024).tree();
    let Some(list) = parsed.syntax().descendants().find_map(ast::ItemList::cast) else { return module.to_string() };
    let mut inserts = Vec::new();
    for u in list.items().filter_map(|i| if let ast::Item::Use(u) = i { Some(u) } else { None }) {
        let Some(tree) = u.use_tree() else { continue };
        let path: String = tree.syntax().text().to_string().split_whitespace().collect();
        for (own, named) in siblings {
            if path == format!("{hub}::{own}::*") {
                let end = usize::from(u.syntax().text_range().end());
                let at = module[end..].find('\n').map_or(end, |i| end + i + 1);
                inserts.push((at, format!("    use super::{named}::*;\n")));
            }
        }
    }
    let mut out = module.to_string();
    for (at, line) in inserts.into_iter().rev() {
        out.insert_str(at, &line);
    }
    out
}

/// A joined tests' module with what its `use super::*` read in its source module, written at its root before its own
/// items ([`tests_named`]), each only for a name it reads (outside its imports, or in a format string's capture) and
/// neither imports nor defines: an import of the piece's private ones, one name each, written a module deeper
/// (`super::` is its source's parent there, `self::` its source), a re-export to its source's crate alone (`pub(crate)`,
/// census 12's `cover_kept`) as a private one, the glob below reaching no such name from the crate the tests land in;
/// and a glob of its source module, `hub`, for a name of an item at the source's root or of a public re-export there
/// (`source`, its file's whole text). A private glob of the piece is not carried.
fn carried(piece: &SourceFile, source: &str, module: &str, hub: &str) -> String {
    let parsed = SourceFile::parse(module, Edition::Edition2024).tree();
    let Some(list) = parsed.syntax().descendants().find_map(ast::ItemList::cast) else { return module.to_string() };
    let glob = list.items().any(|i| matches!(&i, ast::Item::Use(u) if u.use_tree().is_some_and(|t| t.syntax().text() == "super::*")));
    if !glob {
        return module.to_string();
    }
    let mut had: BTreeSet<String> = BTreeSet::new();
    for item in list.items() {
        match &item {
            ast::Item::Use(u) => had.extend(u.use_tree().map(|t| leaves(&t, "")).unwrap_or_default().into_iter().map(|(_, name)| name)),
            other => had.extend(ast::AnyHasName::cast(other.syntax().clone()).and_then(|n| n.name()).map(|n| n.text().to_string())),
        }
    }
    // What it reads: its identifiers outside its uses, and the names its format strings capture (`{KEPT_BAND_WAVE}`).
    let tokens = || list.syntax().descendants_with_tokens().filter_map(|e| e.into_token());
    let mut read: BTreeSet<String> = tokens()
        .filter(|t| t.kind() == ra_ap_syntax::SyntaxKind::IDENT && !t.parent_ancestors().any(|a| ast::Use::can_cast(a.kind())))
        .map(|t| t.text().to_string())
        .collect();
    read.extend(tokens().filter(|t| t.kind() == ra_ap_syntax::SyntaxKind::STRING).flat_map(|t| crate::cut::format_names(t.text())).map(|(_, n)| n));
    let deeper = |path: &str| match path.strip_prefix("super::") {
        Some(rest) => format!("super::super::{rest}"),
        None => path.strip_prefix("self::").map_or(path.to_string(), |rest| format!("super::{rest}")),
    };
    let mut lines = Vec::new();
    let private = piece
        .items()
        .filter_map(|i| if let ast::Item::Use(u) = i { Some(u) } else { None })
        .filter(|u| u.visibility().is_none_or(|v| v.syntax().text() != "pub"));
    for (path, name) in private.filter_map(|u| u.use_tree()).flat_map(|t| leaves(&t, "")) {
        if name != "*" && read.contains(&name) && had.insert(name.clone()) {
            let last = path.rsplit("::").next().unwrap_or(&path);
            let rename = if last == name { String::new() } else { format!(" as {name}") };
            lines.push(format!("    use {}{rename};\n", deeper(&path)));
        }
    }
    let source = SourceFile::parse(source, Edition::Edition2024).tree();
    let mut theirs: BTreeSet<String> = BTreeSet::new();
    for item in source.items() {
        match &item {
            ast::Item::Use(u) if u.visibility().is_some_and(|v| v.syntax().text() == "pub") => {
                theirs.extend(u.use_tree().map(|t| leaves(&t, "")).unwrap_or_default().into_iter().map(|(_, name)| name));
            }
            ast::Item::Use(_) => {}
            other => theirs.extend(ast::AnyHasName::cast(other.syntax().clone()).and_then(|n| n.name()).map(|n| n.text().to_string())),
        }
    }
    if read.iter().any(|n| theirs.contains(n) && !had.contains(n)) {
        lines.push(format!("    use {hub}::*;\n"));
    }
    if lines.is_empty() {
        return module.to_string();
    }
    // Below the module's inner attributes and docs, which Rust wants before any item.
    let open = usize::from(list.syntax().text_range().start()) + 1;
    let at = module[open..].find('\n').map_or(open, |i| open + i + 1);
    let at = crate::inner::after_inner(list.syntax(), module, at);
    format!("{}{}{}", &module[..at], lines.concat(), &module[at..])
}

/// The names a use tree imports, each with its whole path (`prefix`, the path above it): a glob's name is `*`, a
/// `self` the module's own, a rename its new name.
fn leaves(tree: &ast::UseTree, prefix: &str) -> Vec<(String, String)> {
    let own = tree.path().map(|p| p.syntax().text().to_string().split_whitespace().collect::<String>()).unwrap_or_default();
    let path = match (prefix.is_empty(), own.is_empty()) {
        (_, true) => prefix.to_string(),
        (true, false) => own,
        (false, false) => format!("{prefix}::{own}"),
    };
    if let Some(list) = tree.use_tree_list() {
        return list.use_trees().flat_map(|t| leaves(&t, &path)).collect();
    }
    if tree.star_token().is_some() {
        return vec![(format!("{path}::*"), "*".to_string())];
    }
    let path = path.strip_suffix("::self").map_or(path.clone(), str::to_string);
    let last = path.rsplit("::").next().unwrap_or(&path).to_string();
    let name = tree.rename().and_then(|r| r.name()).map_or(last, |n| n.text().to_string());
    vec![(path, name)]
}

/// Whether a piece holds tests' modules (inline, under a test's `cfg`) and nothing else but imports.
/// Where a piece of tests going to a crate lands, by the trait files there its tests' methods are in.
#[derive(Debug, PartialEq, Eq)]
enum Landing {
    /// Its module path in that crate.
    Path,
    /// Below that trait file.
    Trait(String),
    /// Refused: several trait files.
    Several,
}

/// A piece of tests' [`Landing`], by the trait files in its crate its tests' methods are in: none, its module path.
fn landing(files: &BTreeSet<String>) -> Landing {
    match files.len() {
        0 => Landing::Path,
        1 => Landing::Trait(files.iter().next().cloned().unwrap_or_default()),
        _ => Landing::Several,
    }
}

/// A piece of tests joining a trait's tests ([`place_tests`]): its key, its file, the crate it goes to, the trait file,
/// its place there, its module there less its name, and its module path at home.
struct Join {
    key: String,
    path: String,
    short: String,
    trait_file: String,
    new_path: String,
    module: Vec<String>,
    home: Vec<String>,
}

/// The module names pieces of tests joining a trait's tests take, each by its file there and its module path: its
/// module's name, or, where two in one file would take one, each of those its parent's and its own (`app_labels`),
/// whatever their order; none where a name is still taken twice.
fn join_names(joins: &[(&str, &[String])]) -> Vec<Option<String>> {
    let last = |m: &[String], n: usize| (m.len() >= n).then(|| m[m.len() - n..].join("_"));
    let count = |names: &[Option<String>]| {
        let mut seen: BTreeMap<(&str, String), usize> = BTreeMap::new();
        for ((file, _), name) in joins.iter().zip(names) {
            if let Some(name) = name {
                *seen.entry((*file, name.clone())).or_default() += 1;
            }
        }
        seen
    };
    let own: Vec<Option<String>> = joins.iter().map(|(_, m)| last(m, 1)).collect();
    let seen = count(&own);
    let named: Vec<Option<String>> = joins
        .iter()
        .zip(&own)
        .map(|((file, m), name)| match name {
            Some(n) if seen[&(*file, n.clone())] > 1 => last(m, 2),
            _ => name.clone(),
        })
        .collect();
    let seen = count(&named);
    joins.iter().zip(named).map(|((file, _), name)| name.filter(|n| seen[&(*file, n.clone())] == 1)).collect()
}

/// The names a piece of tests alone's modules take joining its trait's tests, `name` being its file's name there: a
/// lone tests' module takes it, several each take it before their own; a testing module takes it before its own
/// always (`<name>_testing`), as the trait's `testing` re-exports it ([`tests_beside`]). Each with its own name.
pub fn joined_names(owns: &[String], name: &str) -> Vec<(String, String)> {
    let one = owns.len() == 1;
    owns.iter().map(|o| (o.clone(), if one && o != "testing" { name.to_string() } else { format!("{name}_{o}") })).collect()
}

/// The names of the modules of tests (written inline, under a test's `cfg`) a piece holds, in its file's order.
fn test_modules(f: &crate::tree::File) -> Vec<String> {
    let file = SourceFile::parse(&f.text, Edition::Edition2024).tree();
    file.items()
        .filter_map(|i| match i {
            ast::Item::Module(m) if m.item_list().is_some() && ast::HasAttrs::attrs(&m).any(|a| crate::units::test_attr(&a)) => {
                let s = usize::from(m.syntax().text_range().start());
                f.holds(s).then(|| m.name().map(|n| n.text().to_string())).flatten()
            }
            _ => None,
        })
        .collect()
}

fn tests_only(f: &crate::tree::File) -> bool {
    let Some(held) = &f.held else { return false };
    let file = SourceFile::parse(&f.text, Edition::Edition2024).tree();
    let mut any = false;
    for i in file.items() {
        let r = i.syntax().text_range();
        let (s, e) = (usize::from(r.start()), usize::from(r.end()));
        if !held.iter().any(|&(hs, he)| hs < e && s < he) {
            continue;
        }
        match &i {
            ast::Item::Module(m) if m.item_list().is_some() && ast::HasAttrs::attrs(m).any(|a| crate::units::test_attr(&a)) => any = true,
            ast::Item::Use(_) => {}
            _ => return false,
        }
    }
    any
}

/// A tests' module's text, its paths leaving it by `super` read where they led ([`tests_beside`]): each run of
/// `super::` at a path's head, in a use, an expression or a macro call's tokens (a visibility's `super` has no `::`
/// after it). One reaching the source module whose first name the trait's file binds (`bound`: its items' names but
/// its tests' modules', and its uses' leaves) reads it in that file, one `super` more; any other leaving the module is read
/// from the hub's crate; one naming a module the tests' file holds beside it (`siblings`) stays. A glob of the source
/// module at the module's root reads the trait's file. A `crate::` path is
/// as the move wrote it, for the crate the module lands in ([`crate::paths`]): it stays.
fn rewritten(module: &str, hub: &str, bound: &BTreeSet<String>, siblings: &BTreeSet<String>) -> String {
    let file = SourceFile::parse(module, Edition::Edition2024).tree();
    let segments: Vec<&str> = hub.split("::").collect();
    let tokens: Vec<_> = file.syntax().descendants_with_tokens().filter_map(|e| e.into_token()).filter(|t| !t.kind().is_trivia()).collect();
    // The index after a `::` at `i` (one token, or two `:` as a macro call's tokens hold it).
    let sep = |i: usize| match tokens.get(i).map(|t| t.kind()) {
        Some(SyntaxKind::COLON2) => Some(i + 1),
        Some(SyntaxKind::COLON) if tokens.get(i + 1).is_some_and(|t| t.kind() == SyntaxKind::COLON) => Some(i + 2),
        _ => None,
    };
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let at_head = tokens[i].kind() == SyntaxKind::SUPER_KW && !(i > 0 && matches!(tokens[i - 1].kind(), SyntaxKind::COLON2 | SyntaxKind::COLON));
        if !at_head {
            i += 1;
            continue;
        }
        let (mut j, mut supers) = (i, 0);
        while tokens.get(j).is_some_and(|t| t.kind() == SyntaxKind::SUPER_KW)
            && let Some(next) = sep(j + 1)
        {
            supers += 1;
            j = next;
        }
        if supers == 0 {
            i += 1;
            continue;
        }
        let (s, e) = (usize::from(tokens[i].text_range().start()), usize::from(tokens[j].text_range().start()));
        // Its depth below the module moved: 0 at the module's root.
        let depth = tokens[i].parent_ancestors().filter(|n| ast::Module::can_cast(n.kind())).count().saturating_sub(1);
        let next = &tokens[j];
        if supers > depth {
            let above = supers - depth - 1;
            let in_file = next.kind() == SyntaxKind::IDENT && bound.contains(next.text());
            let glob = depth == 0 && next.kind() == SyntaxKind::STAR && tokens[i].parent_ancestors().any(|n| ast::Use::can_cast(n.kind()));
            let sibling = depth == 0 && next.kind() == SyntaxKind::IDENT && siblings.contains(next.text());
            if above == 0 && sibling {
                // A sibling in the tests' file (a source's testing named by its stem, [`tests_by_source`]): as it is.
            } else if above == 0 && (in_file || glob) {
                edits.push((s, e, "super::".repeat(supers + 1)));
            } else if above < segments.len() {
                edits.push((s, e, format!("{}::", segments[..segments.len() - above].join("::"))));
            }
        }
        i = j;
    }
    let mut out = module.to_string();
    for (s, e, t) in edits.into_iter().rev() {
        out.replace_range(s..e, &t);
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use ra_ap_syntax::{Edition, SourceFile};

    use super::{
        Called, Free, Landing, Parted, Refused, carried, doc_above, fenced_use, homes, into_existing, join, join_names, landing,
        module_doc, Ns, one_impl, owner, parted, rewritten, stem_clash, stem_names, tests_beside, words,
    };
    use crate::edit::Lines;

    #[test]
    fn a_stem_clashes_with_its_files_names_of_the_type_namespace() {
        let clash = |text: &str| {
            let kind = |s: usize, e: usize| match &text[s..e] {
                "connect" => Some(Ns::Value),
                "Events" => Some(Ns::Type),
                "listen" => Some(Ns::Type),
                _ => None,
            };
            stem_clash(text, "events", &kind)
        };
        assert_eq!(clash("mod events;\npub use events::connect as events;\n"), Some("the module events".to_string()));
        assert_eq!(clash("pub use events::connect as events;\n"), None, "a function binds the value namespace");
        assert_eq!(clash("pub use other::Events as events;\n"), Some("a type or module as events".to_string()));
        assert_eq!(clash("use crate::listen::{self as events};\n"), Some("a type or module as events".to_string()));
        assert_eq!(clash("pub use other::thing as events;\n"), Some("events, of a kind the index does not say".to_string()));
        assert_eq!(clash("fn events() {}\nconst EVENTS: u8 = 1;\n"), None, "a function's name");
        assert_eq!(clash("struct events;\n"), Some("the struct events".to_string()));
        assert_eq!(clash("use other::*;\nmod listen;\n"), None, "a glob binds nothing a declaration does not shadow");
    }

    #[test]
    fn a_stem_is_the_shortest_end_of_its_path_telling_it_apart() {
        let s = |krate: &str, path: &[&str]| (krate.to_string(), path.iter().map(|p| p.to_string()).collect::<Vec<_>>());
        let three = [s("store", &["userdata"]), s("store", &["userdata", "words"]), s("store", &["userdata", "notes", "words"])];
        assert_eq!(stem_names(&three), ["userdata", "userdata_words", "notes_words"]);
        let crates = [s("store", &["index"]), s("library", &["index"])];
        assert_eq!(stem_names(&crates), ["store_index", "library_index"], "the same path in two crates");
        let within = [s("store", &["words"]), s("store", &["userdata", "words"])];
        assert_eq!(stem_names(&within), ["store_words", "userdata_words"], "a path another's ends with");
    }

    #[test]
    fn a_doc_example_calling_the_method_imports_its_trait() {
        let docs = ["    /// Its file.", "    ///", "    /// ```compile_fail", "    /// cat.file_of(0, 1);", "    /// ```"];
        let more = ["    /// ```no_run", "    /// cat.file_of(3);", "    /// ```", "    /// ```text", "    /// cat.file_of(3)", "    /// ```"];
        let other = ["    /// ```", "    /// other(3);", "    /// ```"];
        let all: Vec<&str> = docs.iter().chain(&more).chain(&other).copied().collect();
        let mut want = all.clone();
        want.insert(6, "    /// # use fix_b::t::BData;");
        want.insert(3, "    /// # use fix_b::t::BData;");
        let of = |name: &str, path: &str, away: bool| Called { name: name.to_string(), path: path.to_string(), away };
        let data = [of("file_of", "fix_b::t::BData", false), of("files", "fix_b::t::BData", false), of("play", "fix_c::t::CData", true)];
        // The doc with each line written in after the one it names.
        let with = |docs: &str| {
            fenced_use(docs, &data).map(|uses| {
                let line = |(i, l): (usize, &str)| [l.to_string()].into_iter().chain(uses.iter().filter(move |(at, _)| *at == i).map(|(_, u)| u.clone())).collect::<Vec<_>>();
                docs.lines().enumerate().flat_map(line).map(|l| format!("{l}\n")).collect::<String>()
            })
        };
        let got = with(&format!("{}\n", all.join("\n")));
        assert_eq!(got, Ok(format!("{}\n", want.join("\n"))), "each Rust fence calling it, none other");
        // A neighbour of its trait: the trait, once, however many of its methods are called.
        let near = "/// ```\n/// cat.files();\n/// cat.file_of(1);\n/// ```\n";
        assert_eq!(with(near), Ok(near.replacen("```\n", "```\n/// # use fix_b::t::BData;\n", 1)));
        // One whose trait another crate holds: refused, at its line.
        assert_eq!(fenced_use("/// It.\n/// ```compile_fail\n/// cat.play();\n/// ```\n", &data), Err((2, "play".to_string())));
    }

    #[test]
    fn a_traits_piece_landing_in_its_file_already_there_is_added_to_its_trait_and_impl() {
        let existing = concat!(
            "//! The incoming catalogue.\n\nuse a::B;\n\npub trait T {\n    fn a(&self);\n}\n\n",
            "impl T for Cat {\n    fn a(&self) {}\n}\n"
        );
        let piece = concat!(
            "//! What it holds.\n\nuse a::B;\nuse c::D;\n\npub trait T {\n    /// B's.\n    fn b(&self) -> D;\n}\n\n",
            "impl T for Cat {\n    fn b(&self) -> D {\n        D\n    }\n}\n\nfn helper() {}\n"
        );
        let want = concat!(
            "//! The incoming catalogue.\n\nuse a::B;\nuse c::D;\n\npub trait T {\n    fn a(&self);\n\n    /// B's.\n",
            "    fn b(&self) -> D;\n}\n\nimpl T for Cat {\n    fn a(&self) {}\n\n",
            "    fn b(&self) -> D {\n        D\n    }\n}\n\n",
            "fn helper() {}\n"
        );
        assert_eq!(into_existing(existing, piece).as_deref(), Ok(want));
        let other = "pub trait U {\n    fn b(&self);\n}\n\nimpl U for Cat {\n    fn b(&self) {}\n}\n";
        assert!(into_existing(existing, other).is_err_and(|e| e.contains("no trait U")), "another trait");
    }

    #[test]
    fn a_pieces_other_impls_of_the_traits_type_join_its_impl_their_attributes_on_each_method() {
        let head = "pub trait T {\n    fn a(&self);\n}\n\nimpl T for Cat {\n    fn a(&self) {}\n";
        let text = format!("{head}}}\n\nfn free() {{}}\n\n#[cfg(test)]\nimpl Cat {{\n    fn b(&self) {{}}\n\n    fn c(&self) {{}}\n}}\n");
        let want = format!("{head}\n    #[cfg(test)]\n    fn b(&self) {{}}\n\n    #[cfg(test)]\n    fn c(&self) {{}}\n}}\n\nfn free() {{}}\n");
        assert_eq!(one_impl(&text), want, "in source order, after the trait's own");
        let other = "impl Dog {\n    fn d(&self) {}\n}\n";
        assert_eq!(one_impl(&format!("{head}}}\n\n{other}")), format!("{head}}}\n\n{other}"), "another type's stays");
        let joined = join(&format!("{head}}}\n"), &["#[cfg(test)]\nimpl Cat {\n    fn b(&self) {}\n}\n".to_string()], &[]).expect("joins");
        assert_eq!(joined, format!("{head}\n    #[cfg(test)]\n    fn b(&self) {{}}\n}}\n"), "another piece's too");
    }

    #[test]
    fn a_pieces_use_cut_for_a_name_bound_otherwise_has_its_reads_written_in_full() {
        let here = ["crate::discography_catalogue".to_string(), "cratarr_catalogue::discography_catalogue".to_string()];
        let body = "pub trait T {\n    fn credits(&self) -> Kept;\n}\n\nimpl T for Cat {\n    fn credits(&self) -> Kept {\n        Kept::default()\n    }\n}\n";
        let first = format!("use cratarr_catalogue::catalogue::credits::Kept;\n\n{body}");
        let holding = "use cratarr_rules::holding::{CopyFacts, Kept};\n\npub fn kept(f: &CopyFacts) -> Kept {\n    Kept::of(f)\n}\n";
        let joined = join(&first, &[holding.to_string()], &here);
        let fun = "pub fn kept(f: &CopyFacts) -> cratarr_rules::holding::Kept {\n    cratarr_rules::holding::Kept::of(f)\n}";
        let want = format!("use cratarr_catalogue::catalogue::credits::Kept;\nuse cratarr_rules::holding::CopyFacts;\n\n{fun}\n\n{body}");
        assert_eq!(joined, Ok(want), "a use of another path to a name the file binds: the piece reads its own in full");
        let plain = "pub trait T {\n    fn a(&self);\n}\n\nimpl T for Cat {\n    fn a(&self) {}\n}\n";
        let said = "pub struct Said {\n    pub at: u32,\n}\n";
        let issues = "use cratarr_domain::facts::{Reference, Said};\n\npub struct Issue {\n    pub years: Vec<Said<i32>>,\n    pub by: Reference,\n}\n";
        let joined = join(plain, &[said.to_string(), issues.to_string()], &here);
        let issue = "pub struct Issue {\n    pub years: Vec<cratarr_domain::facts::Said<i32>>,\n    pub by: Reference,\n}";
        let want = format!("use cratarr_domain::facts::Reference;\n\n{}\n\n{issue}\n\n{plain}", said.trim_end());
        assert_eq!(joined, Ok(want), "a use of a name another piece defines: the piece reads its own in full");
        let own = "use crate::discography_catalogue::T;\n\npub fn t(c: &Cat) {\n    T::a(c)\n}\n";
        let want = format!("pub fn t(c: &Cat) {{\n    T::a(c)\n}}\n\n{plain}");
        assert_eq!(join(plain, &[own.to_string()], &here), Ok(want), "an import of the file's own trait goes, its reads as written");
        let in_macro = "use cratarr_rules::holding::Kept;\n\npub fn all() -> Vec<u32> {\n    vec![Kept::N]\n}\n";
        let joined = join(&first, &[in_macro.to_string()], &here);
        assert!(joined.as_ref().is_err_and(|e| e.contains("cratarr_rules::holding::Kept")), "a read in a macro's body: by hand, {joined:?}");
    }

    /// A cut use's module (census 9: `use cratarr_store::userdata::moved;`, the piece reading `moved::follow_songs`):
    /// a macro's token of its name reads it only as a path's head, `moved::`; a field's name, a field read, a local of
    /// the name (`Followed { moved: 1 }`, `followed.moved`, `vec![moved.clone()]`) read none. A name read otherwise
    /// outside macros (a const, a type, a local) is refused in a macro's body as before.
    #[test]
    fn a_macros_token_of_a_cut_modules_name_reads_it_only_as_a_paths_head() {
        let full = BTreeMap::from([("moved".to_string(), "cratarr_store::userdata::moved".to_string())]);
        let written = |text: &str| super::in_full(text, &SourceFile::parse(text, Edition::Edition2024).tree(), &full);
        let body = "fn f(tx: &Tx) -> Followed {\n    let moved = moved::follow_songs(tx);\n    Followed { moved, apart: 0 }\n}\n";
        let tests = "fn t(followed: Followed) {\n    assert_eq!(followed.moved, 0);\n    assert_eq!(x, Followed { moved: 1, apart: 0 });\n    let moved = q();\n    assert_eq!(y, vec![moved.clone()]);\n}\n";
        let text = format!("{body}\n{tests}");
        let want = format!("{}\n{tests}", body.replace("= moved::", "= cratarr_store::userdata::moved::"));
        assert_eq!(written(&text), Ok(want), "its macros' tokens a field's, a field read's and a local's");
        let path = format!("{body}\nfn u() {{\n    assert_eq!(moved::N, 1);\n}}\n");
        assert!(written(&path).is_err(), "a path headed by it in a macro's body: by hand");
        let full = BTreeMap::from([("KEEP".to_string(), "a::KEEP".to_string())]);
        let text = "fn f() -> u32 {\n    KEEP\n}\nfn t() {\n    assert_eq!(KEEP, 1);\n}\n";
        assert!(super::in_full(text, &SourceFile::parse(text, Edition::Edition2024).tree(), &full).is_err(), "a const: by hand");
    }

    /// A piece's gated use (census 11: `#[cfg(test)] use cratarr_library::change_log::{ChangeKind, Op, Since};`, the
    /// tests' gate on a use only its tests read) beside another piece's plain uses of some of its names: those leave its
    /// braces, plain bound already, and the rest keep the gate, whichever piece the join reads first; one whose every
    /// name a plain use binds goes. Else the gated build binds a name twice (E0252).
    #[test]
    fn a_gated_uses_names_a_plain_use_binds_leave_it() {
        let here = ["crate::app_data".to_string()];
        let plain = "pub trait T {\n    fn a(&self);\n}\n\nimpl T for Cat {\n    fn a(&self) {}\n}\n";
        let gated = "#[cfg(test)]\n// The change log.\nuse lib::log::{Kind, Op, Since};\n\npub fn g() {}\n";
        let used = "use lib::log::{Kind, Op};\n\npub fn u(k: Kind) -> Op {\n    Op::of(k)\n}\n";
        let uses = "use lib::log::Kind;\nuse lib::log::Op;\n#[cfg(test)]\n// The change log.\nuse lib::log::Since;";
        for others in [[gated, used], [used, gated]] {
            let joined = join(plain, &others.map(str::to_string), &here).expect("joins");
            let head: Vec<&str> = joined.lines().take_while(|l| !l.is_empty()).collect();
            assert_eq!(head.join("\n"), uses, "its plain-bound names out of its braces, the rest gated: {others:?}");
        }
        let all = "#[cfg(test)]\nuse lib::log::{Kind, Op};\n\npub fn h() {}\n";
        let joined = join(plain, &[all.to_string(), used.to_string()], &here).expect("joins");
        assert!(!joined.contains("#[cfg(test)]\nuse"), "every name plain-bound: it goes, {joined}");
        let first = format!("#[cfg(test)]\nuse lib::log::{{Kind, Since}};\n\n{plain}");
        let joined = join(&first, &[used.to_string()], &here).expect("joins");
        assert!(joined.starts_with("#[cfg(test)]\nuse lib::log::Since;\nuse lib::log::Kind;\nuse lib::log::Op;\n"), "the first's own too: {joined}");
    }

    #[test]
    fn a_use_under_an_attribute_binds_its_names_beside_the_plain_uses() {
        let here = ["crate::listening_data".to_string(), "fix_listening::listening_data".to_string()];
        let body = "pub trait T {\n    fn a(&self);\n}\n\nimpl T for Cat {\n    fn a(&self) {}\n}\n";
        let test_use = "#[cfg(test)]\nuse rusqlite::params;";
        let first = format!("use rusqlite::{{OptionalExtension, params}};\n\n{body}");
        let joined = join(&first, &[format!("{test_use}\n")], &here).expect("joins");
        assert_eq!(joined, first, "a piece's test use of a name the file binds always goes");
        let joined = join(&format!("{test_use}\n\n{body}"), &["use rusqlite::params;\n".to_string()], &here).expect("joins");
        assert!(!joined.contains(test_use) && joined.matches("use rusqlite::params;").count() == 1, "the plain use stands alone: {joined}");
        let joined = join(&format!("use anyhow::Result;\n\n{body}"), &[format!("{test_use}\n")], &here).expect("joins");
        assert!(joined.contains(test_use), "a test use of a name not bound stays: {joined}");
    }

    #[test]
    fn a_use_through_a_module_of_its_name_stays_and_a_piece_binding_that_name_to_a_module_is_refused() {
        let body = "pub trait T {\n    fn a(&self);\n}\n\nimpl T for Cat {\n    fn a(&self) {}\n}\n";
        let first = format!("mod events;\npub use events::connect as events;\n\n{body}");
        assert_eq!(join(&first, &[], &[]), Ok(first.clone()), "a value read through the module of its name: no clash");
        let again = format!("mod events;\n\n{body}");
        let piece = "pub use events::events as events;\n".to_string();
        let joined = join(&again, &[piece], &[]);
        assert!(joined.as_ref().is_err_and(|e| e.contains("events::events")), "the module's name bound to its submodule: by hand, {joined:?}");
    }

    #[test]
    fn a_use_of_a_module_stays_beside_a_fn_of_its_name_and_one_of_a_type_named_here_goes() {
        let uses = "use crate::change_log;\nuse crate::change_log::Stamp;\n\n";
        let body = "pub trait T {\n    fn a(&self) -> Stamp;\n}\n\nimpl T for Cat {\n    fn a(&self) -> Stamp {\n        change_log::stamp()\n    }\n}\n";
        let first = format!("{uses}{body}");
        let fun = "fn change_log() -> u32 {\n    0\n}";
        let joined = join(&first, &[format!("{fun}\n")], &[]).expect("joins");
        assert_eq!(joined, format!("{uses}{fun}\n\n{body}"), "a module and a fn share a name: the module's use stays");
        let unit = "pub struct Stamp;";
        let joined = join(&first, &[format!("{unit}\n")], &[]).expect("joins");
        assert_eq!(joined, format!("use crate::change_log;\n\n{unit}\n\n{body}"), "a unit struct binds both: its name's use goes");
    }

    #[test]
    fn tests_joining_one_trait_by_one_name_are_each_named_by_their_parent_module_too() {
        let m = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        let (a, b, c, d) = (m(&["catalogue", "labels"]), m(&["app", "labels"]), m(&["app", "other"]), m(&["x", "labels"]));
        let joins = [("t.rs", &a[..]), ("t.rs", &b[..]), ("t.rs", &c[..]), ("u.rs", &d[..])];
        let named = |n: &[&str]| n.iter().map(|x| Some(x.to_string())).collect::<Vec<_>>();
        assert_eq!(join_names(&joins), named(&["catalogue_labels", "app_labels", "other", "labels"]), "both, whatever the order");
        let twice = [("t.rs", &b[..]), ("t.rs", &b[..])];
        assert_eq!(join_names(&twice), vec![None, None], "one name still: refused");
    }

    #[test]
    fn tests_calling_no_method_of_their_crates_traits_keep_their_module_path() {
        let files = |f: &[&str]| f.iter().map(|s| s.to_string()).collect::<BTreeSet<String>>();
        assert_eq!(landing(&files(&[])), Landing::Path, "their methods in lower crates' traits, or none");
        assert_eq!(landing(&files(&["a/t.rs"])), Landing::Trait("a/t.rs".into()));
        assert_eq!(landing(&files(&["a/t.rs", "a/u.rs"])), Landing::Several);
    }

    #[test]
    fn a_tests_module_in_a_parted_piece_goes_with_what_it_names() {
        let text = concat!(
            "pub enum Kind {\n    A,\n}\n\nimpl Cat {\n    pub fn alpha(&self) {}\n    pub fn alpha2(&self) {}\n}\n\n",
            "impl Cat {\n    pub fn beta(&self) -> Kind {\n        Kind::A\n    }\n}\n\n",
            "#[cfg(test)]\nmod kind_tests {\n    use super::Kind;\n\n    #[test]\n    fn a() {\n        let _ = Kind::A;\n    }\n}\n"
        );
        let at = |s: &str, nth: usize, skip: usize| text.match_indices(s).nth(nth).unwrap().0 + skip;
        let end = |s: &str| text.find(s).unwrap() + s.len();
        // Kind 1, its A 2; alpha 3, alpha2 4, beta 5; the test a 6; Cat 9.
        let defs = [(at("Kind", 0, 0), 1), (at("A,", 0, 0), 2), (at("fn alpha(", 0, 3), 3), (at("fn alpha2", 0, 3), 4), (at("fn beta", 0, 3), 5), (at("fn a()", 0, 3), 6)];
        let mut reads = vec![(at("impl Cat", 0, 5), 9), (at("impl Cat", 1, 5), 9), (at("::A", 0, 2), 2), (at("::A", 1, 2), 2)];
        reads.extend((1..5).map(|n| (at("Kind", n, 0), 1)));
        let trait_of = |sym: u32| match sym {
            3 | 4 => Some("Alpha".to_string()),
            5 => Some("Beta".to_string()),
            _ => None,
        };
        let chunks = [(0, end("A,\n}\n")), (end("A,\n}\n"), end("alpha2(&self) {}\n}\n")), (end("alpha2(&self) {}\n}\n"), end("Kind::A\n    }\n}\n")), (end("Kind::A\n    }\n}\n"), text.len())];
        // Kind goes with Beta, which alone names it; its tests with it, though Alpha has more methods.
        let homes = ["Beta", "Alpha", "Beta", "Beta"];
        let want = Parted { spans: chunks.into_iter().zip(homes).map(|(c, h)| (c, h.to_string())).collect(), shared: Default::default() };
        assert_eq!(parted(text, &|_| true, &defs, &reads, &trait_of), Ok(want));
    }

    #[test]
    fn an_impl_of_a_free_type_goes_with_that_type_and_its_reads_reach_through_it() {
        let text = "const LIMIT: usize = 3;\nconst STEP: usize = 1;\n\npub struct Held {\n    n: usize,\n}\n\nimpl Held {\n    pub(crate) fn read() -> Self {\n        Held { n: LIMIT + STEP }\n    }\n}\n\nimpl Cat {\n    pub fn alpha(&self) -> Held {\n        Held::read()\n    }\n}\n\nimpl Cat {\n    pub fn beta(&self) {}\n    pub fn gamma(&self) -> usize {\n        STEP\n    }\n}\n";
        let at = |s: &str, nth: usize, skip: usize| text.match_indices(s).nth(nth).unwrap().0 + skip;
        let end = |s: &str| text.find(s).unwrap() + s.len();
        // LIMIT 1, STEP 2, Held 3, its field n 4, its read 5; alpha 6, beta 7, gamma 8; Cat 9.
        let defs = [(at("LIMIT", 0, 0), 1), (at("STEP", 0, 0), 2), (at("Held", 0, 0), 3), (at("n: usize", 0, 0), 4), (at("fn read", 0, 3), 5), (at("fn alpha", 0, 3), 6), (at("fn beta", 0, 3), 7), (at("fn gamma", 0, 3), 8)];
        let mut reads = vec![(at("LIMIT", 1, 0), 1), (at("STEP", 1, 0), 2), (at("STEP", 2, 0), 2), (at("n: LIMIT", 0, 0), 4), (at("::read", 0, 2), 5), (at("impl Cat", 0, 5), 9), (at("impl Cat", 1, 5), 9)];
        reads.extend((1..5).map(|n| (at("Held", n, 0), 3)));
        let trait_of = |sym: u32| match sym {
            6 => Some("Alpha".to_string()),
            7 | 8 => Some("Beta".to_string()),
            _ => None,
        };
        let chunks = [(0, end("= 3;\n")), (end("= 3;\n"), end("= 1;\n")), (end("= 1;\n"), end("usize,\n}\n")), (end("usize,\n}\n"), end("STEP }\n    }\n}\n")), (end("STEP }\n    }\n}\n"), end("read()\n    }\n}\n")), (end("read()\n    }\n}\n"), text.len())];
        // LIMIT is reached through Held's impl alone (Alpha); STEP by Beta too, which has more methods: Held's impl
        // reads it from Alpha's piece.
        let homes = ["Alpha", "Beta", "Alpha", "Alpha", "Alpha", "Beta"];
        let want = Parted { spans: chunks.into_iter().zip(homes).map(|(c, h)| (c, h.to_string())).collect(), shared: [2].into() };
        assert_eq!(parted(text, &|_| true, &defs, &reads, &trait_of), Ok(want));
        // An impl of two traits' methods, and one of none of a type the piece does not hold, are refused.
        let two = "impl Cat {\n    pub fn alpha(&self) {}\n    pub fn beta(&self) {}\n}\n";
        let defs = [(two.find("alpha").unwrap(), 6), (two.find("beta").unwrap(), 7)];
        assert_eq!(parted(two, &|_| true, &defs, &[], &trait_of), Err((0, Refused::Impl(2))));
        let other = "impl Other {\n    fn f() {}\n}\n";
        assert_eq!(parted(other, &|_| true, &[(other.find("f()").unwrap(), 10)], &[(5, 11)], &trait_of), Err((0, Refused::Impl(0))));
    }

    #[test]
    fn a_free_item_beside_several_traits_goes_with_the_trait_whose_methods_reach_it() {
        let named = |traits: &[&str], items: &[usize]| Free {
            traits: traits.iter().map(|t| t.to_string()).collect(),
            items: items.iter().copied().collect(),
        };
        let methods = BTreeMap::from([("Alpha".to_string(), 2), ("Beta".to_string(), 1)]);
        // A const both name; one Beta names; a private fn Beta reaches through the next, a fn Beta names; one none names.
        let free = [named(&["Alpha", "Beta"], &[]), named(&["Beta"], &[]), named(&[], &[3]), named(&["Beta"], &[]), named(&[], &[])];
        assert_eq!(homes(&methods, &free), ["Alpha", "Beta", "Beta", "Beta", "Alpha"]);
        let tied = BTreeMap::from([("Beta".to_string(), 1), ("Alpha".to_string(), 1)]);
        assert_eq!(homes(&tied, &[named(&["Beta", "Alpha"], &[])]), ["Alpha"], "a tie: the first by name");
        // Alpha names it, Beta through a free item it names: both reach it, and Beta has the most methods.
        let more_beta = BTreeMap::from([("Alpha".to_string(), 1), ("Beta".to_string(), 2)]);
        assert_eq!(homes(&more_beta, &[named(&["Alpha"], &[1]), named(&["Beta"], &[])]), ["Beta", "Beta"]);
    }

    #[test]
    fn a_moved_tests_module_reads_the_trait_files_own_modules_there() {
        // Census 3: store's catalogue/mod.rs's tests read `super::holding` and `super::open_steps`, both declared in
        // the trait's file after the move; read from the hub's old module they named no module there.
        let text = "pub mod holding;\npub mod open_steps {\n    pub fn steps() {}\n}\npub struct Cat;\n\n#[cfg(test)]\nmod tests {\n    use super::holding::Copies;\n    use super::open_steps::steps;\n    use super::Cat;\n    use super::Other;\n}\n";
        let (_, tests) = tests_beside(text, "cat", ("tests", true), "fix_store::catalogue::adding", &[]).expect("not refused").expect("its tests");
        for line in ["use super::super::holding::Copies;", "use super::super::open_steps::steps;", "use super::super::Cat;", "use fix_store::catalogue::adding::Other;"] {
            assert!(tests.contains(line), "{line} in {tests}");
        }
    }

    #[test]
    fn a_moved_tests_module_reads_what_it_left_from_the_hubs_crate_its_crate_paths_kept() {
        let module = "mod tests {\n    use super::*;\n    use super::super::Kind;\n    use crate::x::Y;\n    mod deeper {\n        use super::one;\n        use super::super::super::Other;\n    }\n}";
        let want = "mod tests {\n    use super::super::*;\n    use fix_store::Kind;\n    use crate::x::Y;\n    mod deeper {\n        use super::one;\n        use fix_store::Other;\n    }\n}";
        assert_eq!(rewritten(module, "fix_store::userdata", &BTreeSet::new(), &BTreeSet::new()), want);
    }

    #[test]
    fn a_joined_tests_module_carries_a_private_use_a_format_string_alone_reads() {
        // Census 3's analyses test: `{KEPT_BAND_WAVE}`, bound by the source's private use beside a name read bare.
        let source = "use self::parts::a::{KEPT, MARK};\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn t() {\n        let _ = MARK;\n        let _ = format!(\"{KEPT}\");\n    }\n}\n";
        let piece = SourceFile::parse(source, Edition::Edition2024).tree();
        let module = &source[source.find("mod tests").unwrap()..];
        let got = carried(&piece, source, module, "fix_store::catalogue");
        for line in ["use super::parts::a::KEPT;", "use super::parts::a::MARK;"] {
            assert!(got.contains(line), "{line} in {got}");
        }
    }

    #[test]
    fn a_joined_tests_module_carries_its_uses_below_its_inner_attributes() {
        // Census 3's app tests: a testing module opening with `#![cfg_attr(not(test), allow(..))]`, which Rust wants
        // before any item.
        let source = "use self::parts::a::KEPT;\n\n#[cfg(test)]\nmod tests {\n    // Idle where no test calls it.\n    #![cfg_attr(not(test), allow(dead_code))]\n    use super::*;\n\n    #[test]\n    fn t() {\n        let _ = KEPT;\n    }\n}\n";
        let piece = SourceFile::parse(source, Edition::Edition2024).tree();
        let module = &source[source.find("mod tests").unwrap()..];
        let got = carried(&piece, source, module, "fix_store::catalogue");
        let (attr, line) = (got.find("#![cfg_attr").expect("the attribute kept"), got.find("use super::parts::a::KEPT;").expect("carried"));
        assert!(attr < line, "the attribute first: {got}");
    }

    #[test]
    fn a_traits_doc_names_its_owner_and_its_type_in_words() {
        assert_eq!(words("UserData"), "user data");
        assert_eq!(words("Catalogue"), "catalogue");
        assert_eq!(owner("listening"), "Listening");
        assert_eq!(owner("file-changes"), "File changes");
    }

    #[test]
    fn a_module_doc_is_its_files_leading_inner_doc_lines() {
        assert_eq!(module_doc("//! A.\n//! B.\n\nfn f() {}\n"), Some((0, 13)));
        assert_eq!(module_doc("/// F.\nfn f() {}\n"), None);
    }

    #[test]
    fn a_methods_doc_is_the_doc_lines_right_above_it() {
        let text = "impl T {\n    /// A.\n    /// B.\n    fn f() {}\n}\n";
        let at = text.find("fn f").unwrap();
        assert_eq!(doc_above(text, &Lines::new(text), at), (9, "    /// A.\n    /// B.\n".to_string()));
        assert_eq!(doc_above(text, &Lines::new(text), 0), (0, String::new()), "none above");
    }
}
