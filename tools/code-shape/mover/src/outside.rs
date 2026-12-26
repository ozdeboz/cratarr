//! Outside crates (packages the tree does not hold) follow the files that name them, as do the features those files
//! name. A file names an outside crate by the first segment of a path: a use's, or one written in its code or in an
//! attribute's tokens. A crate a path reaches through another's re-export is not named, and a library may be named
//! apart from its package: the index gives each crate's root as `<package> crate/`. Each naming is read with what
//! compiles it ([`Gate`]), a package's file by its target ([`target_gate`]): a test's, a bench's or an example's as its
//! tests, any other as its library, its build script's not at all (its table is its own, which the move leaves). What
//! a crate needs for a naming is what the crate the naming file came from declares for it ([`needs`]). After the move,
//! a crate gains what its files need and it lacks, and loses what they needed before and need no more. Code the
//! index's build left out (a `cfg(not(test))` item, a feature it did not turn on) names nothing here: the compile is
//! its check. The tree's crates are read with the same gates ([`Reader`], [`tree_need`]), named by the same heads
//! ([`heads`]), and written by the same rule ([`apply`]); an item under a feature brings that feature to the line its
//! crate's head needs (none where the library's code names one with a twin it compiles: [`Reader::def_twinned`]). A
//! derive's path names its crate as written ([`derives`]): the index gives no occurrence for one
//! inside a `cfg_attr`. One of the page's types (ts-rs's `TS` derived) needs, in each build that derives it, the
//! feature that derives the writer of each field's type from another crate of the tree ([`Reader::def_ts_feature`]).

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use ast::HasAttrs;
use ra_ap_syntax::{AstNode, Edition, SourceFile, SyntaxKind, SyntaxNode, SyntaxToken, TextSize, ast};
use scip::types::descriptor::Suffix;
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, TableLike, Value};

use crate::edit::Lines;
use crate::layout::{Krate, join};
use crate::mods;
use crate::tree::Tree;

/// What compiles a naming, from the least to the most restricted: the library's code; a feature's; the tests' and the
/// test helpers' feature's (`any(test, feature = "x")`); the tests' alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gate {
    Lib,
    Feature(String),
    TestsOr(String),
    Tests,
}

impl Gate {
    fn rank(&self) -> u8 {
        match self {
            Gate::Lib => 0,
            Gate::Feature(_) => 1,
            Gate::TestsOr(_) => 2,
            Gate::Tests => 3,
        }
    }

    /// The gate of code under both: the more restricted.
    fn and(self, other: Gate) -> Gate {
        if other.rank() > self.rank() { other } else { self }
    }
}

/// A `cfg` predicate, as far as gates go.
enum Pred {
    Test,
    Feature(String),
    Any(Vec<Pred>),
    All(Vec<Pred>),
    Other,
}

/// A list's top-level parts: split at its commas outside parentheses and strings.
fn parts(s: &str) -> Vec<&str> {
    let (mut out, mut depth, mut quoted, mut start) = (Vec::new(), 0i32, false, 0);
    for (i, c) in s.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// A predicate read from its text, whitespace removed.
fn pred(s: &str) -> Pred {
    if s == "test" {
        return Pred::Test;
    }
    if let Some(name) = s.strip_prefix("feature=\"").and_then(|r| r.strip_suffix('"')) {
        return Pred::Feature(name.to_string());
    }
    let inner = |head: &str| s.strip_prefix(head).and_then(|r| r.strip_suffix(')'));
    if let Some(r) = inner("any(") {
        return Pred::Any(parts(r).into_iter().map(pred).collect());
    }
    if let Some(r) = inner("all(") {
        return Pred::All(parts(r).into_iter().map(pred).collect());
    }
    Pred::Other
}

fn gate(p: &Pred) -> Gate {
    match p {
        Pred::Test => Gate::Tests,
        Pred::Feature(x) => Gate::Feature(x.clone()),
        Pred::All(ps) => ps.iter().map(gate).fold(Gate::Lib, Gate::and),
        Pred::Any(ps) => {
            let tests = ps.iter().any(|p| matches!(p, Pred::Test));
            let features: Vec<&String> = ps.iter().filter_map(|p| if let Pred::Feature(x) = p { Some(x) } else { None }).collect();
            let only = ps.iter().all(|p| matches!(p, Pred::Test | Pred::Feature(_)));
            match (only, tests, &features[..]) {
                (true, true, [x]) => Gate::TestsOr((*x).clone()),
                (true, true, []) => Gate::Tests,
                (true, false, [x]) => Gate::Feature((*x).clone()),
                _ => Gate::Lib,
            }
        }
        Pred::Other => Gate::Lib,
    }
}

/// The gate a `cfg` predicate sets, as written: a platform's, a `not(…)`'s, or any other's is the library's.
pub fn gate_of(predicate: &str) -> Gate {
    let s: String = predicate.chars().filter(|c| !c.is_whitespace()).collect();
    gate(&pred(&s))
}

/// An attribute's path and the tokens in its parentheses, whitespace removed: `cfg` and `test`; `test` and nothing.
fn call(attr: &ast::Attr) -> Option<(String, String)> {
    let text: String = attr.syntax().text().to_string().chars().filter(|c| !c.is_whitespace()).collect();
    let body = text.strip_prefix("#![").or_else(|| text.strip_prefix("#["))?.strip_suffix(']')?;
    match body.find('(') {
        Some(i) => Some((body[..i].to_string(), body[i + 1..].strip_suffix(')')?.to_string())),
        None => Some((body.to_string(), String::new())),
    }
}

/// The gate an item's own attributes set: its `cfg`s, and a test attribute's (`#[test]`, `#[tokio::test]`).
fn own(attrs: impl Iterator<Item = ast::Attr>) -> Gate {
    attrs.filter_map(|a| call(&a)).fold(Gate::Lib, |g, (name, body)| {
        g.and(match name.as_str() {
            "cfg" => gate_of(&body),
            "test" => Gate::Tests,
            n if n.ends_with("::test") => Gate::Tests,
            _ => Gate::Lib,
        })
    })
}

/// The token at `at` and what compiles it within its file: the `cfg`s and test attributes of the items and modules
/// around it, and a `cfg_attr`'s predicate when the token is in that attribute. None in a comment.
fn gate_at(file: &SourceFile, at: usize) -> Option<(Gate, SyntaxToken)> {
    gate_opened(file, at, &BTreeSet::new())
}

/// [`gate_at`], each `#[cfg(test)]` starting at a byte of `opened` read as the test helpers' feature's: the move opens
/// it ([`crate::vis::open_gates`]).
fn gate_opened(file: &SourceFile, at: usize, opened: &BTreeSet<usize>) -> Option<(Gate, SyntaxToken)> {
    let token = file.syntax().token_at_offset(TextSize::from(u32::try_from(at).ok()?)).right_biased()?;
    if token.kind() == SyntaxKind::COMMENT {
        return None;
    }
    let mut g = Gate::Lib;
    for node in token.parent_ancestors() {
        if let Some((name, body)) = ast::Attr::cast(node.clone()).as_ref().and_then(call)
            && name == "cfg_attr"
            && let Some(p) = parts(&body).first()
        {
            g = g.and(gate_of(p));
        }
        if let Some(item) = ast::AnyHasAttrs::cast(node) {
            let open = |a: &ast::Attr| opened.contains(&usize::from(a.syntax().text_range().start()));
            g = g.and(own(item.attrs().filter(|a| !open(a))));
            if item.attrs().any(|a| open(&a)) {
                g = g.and(Gate::TestsOr(crate::vis::TEST_UTILS.to_string()));
            }
        }
    }
    Some((g, token))
}

/// The items beside the one whose name is at `at` that share its kind and name ([`crate::cut::twin_key`]): its twins,
/// which compile only apart, under `cfg`s that part them. Each by its name's offset; none where `at` is not an item's
/// name (a field's, a variant's: those follow their item).
fn twins(file: &SourceFile, at: usize) -> Vec<usize> {
    const LISTS: [SyntaxKind; 3] = [SyntaxKind::SOURCE_FILE, SyntaxKind::ITEM_LIST, SyntaxKind::ASSOC_ITEM_LIST];
    let name = |n: &SyntaxNode| {
        let name = n.children().find_map(ast::Name::cast)?;
        Some(usize::from(name.syntax().text_range().start()))
    };
    let listed = |n: &SyntaxNode| n.parent().is_some_and(|p| LISTS.contains(&p.kind()));
    let Ok(offset) = u32::try_from(at) else { return Vec::new() };
    let Some(token) = file.syntax().token_at_offset(TextSize::from(offset)).right_biased() else { return Vec::new() };
    let Some(item) = token.parent_ancestors().find(listed).filter(|i| name(i) == Some(at)) else { return Vec::new() };
    let Some(key) = crate::cut::twin_key(&item) else { return Vec::new() };
    let beside = item.parent().into_iter().flat_map(|p| p.children());
    beside.filter(|n| *n != item && crate::cut::twin_key(n).as_ref() == Some(&key)).filter_map(|n| name(&n)).collect()
}

/// Whether the library compiles a twin of the item whose name is at `at` ([`twins`]): one its file's gate (`base`) and
/// its own leave to the library's build, as production's twin of a test's.
fn library_twin(file: &SourceFile, base: &Gate, at: usize) -> bool {
    twins(file, at).into_iter().any(|t| gate_at(file, t).is_some_and(|(g, _)| base.clone().and(g) == Gate::Lib))
}

/// Whether the token heads its path: no qualifier before it, and no use tree around its path with a path of its own
/// (a nested use reads on from its parents' paths, however long its own). In tokens the parser leaves unread (a
/// macro's, an attribute's): when no `::` comes before it.
pub(crate) fn heads(token: &SyntaxToken, text: &str, at: usize) -> bool {
    match token.parent_ancestors().find_map(ast::PathSegment::cast) {
        Some(segment) => {
            let path = segment.parent_path();
            let mut top = path.syntax().clone();
            while let Some(up) = top.parent().filter(|p| ast::Path::can_cast(p.kind())) {
                top = up;
            }
            let nested = top.ancestors().filter_map(ast::UseTree::cast).skip(1).any(|t| t.path().is_some());
            path.qualifier().is_none() && !nested
        }
        None => !text[..at].trim_end().ends_with("::"),
    }
}

/// The tree's files read once: each parsed, with its lines; and each library file's gate from its module's declaration
/// and its parents' (a module declared under `#[cfg(test)]` is the tests' alone, with all below it).
pub struct Reader<'t> {
    tree: &'t Tree,
    files: HashMap<&'t str, (SourceFile, Lines)>,
    gates: HashMap<String, Gate>,
    derived: HashMap<&'t str, Vec<Derive>>,
    ts: HashMap<&'t str, Vec<(usize, usize, Gate)>>,
    /// The `#[cfg(test)]`s the move opens, by file: each attribute's first byte ([`Reader::open`]).
    opened: HashMap<String, BTreeSet<usize>>,
    /// The test-only derives of the page's writer the move opens, by file: each attribute's first byte, and the feature
    /// it is opened to ([`Reader::open_ts`]).
    ts_opened: HashMap<String, BTreeMap<usize, String>>,
}

impl<'t> Reader<'t> {
    pub fn new(tree: &'t Tree) -> Reader<'t> {
        let mut files = HashMap::new();
        for f in tree.files.values() {
            files.entry(f.path.as_str()).or_insert_with(|| (SourceFile::parse(&f.text, Edition::Edition2024).tree(), Lines::new(&f.text)));
        }
        let derived: HashMap<&str, Vec<Derive>> = files.iter().map(|(p, (file, _))| (*p, derives(file))).collect();
        let mut reader = Reader { tree, files, gates: HashMap::new(), derived, ts: HashMap::new(), opened: HashMap::new(), ts_opened: HashMap::new() };
        reader.read_gates();
        reader
    }

    /// Each file's gate and each page type's derive's, by what the move opens.
    fn read_gates(&mut self) {
        let tree = self.tree;
        let mut gates = file_gates(tree, &self.files, &self.opened);
        // A file no declaration reaches is a target's root: what compiles it is its target's.
        for f in tree.files.values().filter(|f| !f.lib) {
            if let Some(g) = target_gate(&tree.layout.crates[f.krate], &f.path) {
                gates.entry(f.path.clone()).or_insert(g);
            }
        }
        let mut ts = HashMap::new();
        let none = BTreeSet::new();
        for (p, list) in &self.derived {
            let base = gates.get(*p).cloned().unwrap_or(Gate::Lib);
            let opened = self.opened.get(*p).unwrap_or(&none);
            let ts_opened = self.ts_opened.get(*p);
            let items: Vec<(usize, usize, Gate)> = list
                .iter()
                .filter(|d| d.path.rsplit("::").next() == Some("TS"))
                .filter_map(|d| {
                    let (g, token) = gate_opened(&self.files.get(*p)?.0, d.at, opened)?;
                    // A test-only derive the move opens is its feature's ([`crate::vis::open_ts`]).
                    let attr = token.parent_ancestors().find_map(ast::Attr::cast).map(|a| usize::from(a.syntax().text_range().start()));
                    let g = match attr.and_then(|a| ts_opened?.get(&a)) {
                        Some(x) if g == Gate::Tests => Gate::TestsOr(x.clone()),
                        _ => g,
                    };
                    Some((d.item.0, d.item.1, base.clone().and(g)))
                })
                .collect();
            if !items.is_empty() {
                ts.insert(*p, items);
            }
        }
        self.gates = gates;
        self.ts = ts;
    }

    /// The test-only derives of the page's writer the move opens, each to its crate's writer's feature
    /// ([`crate::vis::open_ts`]): each is read as that feature's.
    pub fn open_ts(&mut self, opened: BTreeMap<String, BTreeMap<usize, String>>) {
        self.ts_opened = opened.into_iter().collect();
        self.read_gates();
    }

    /// The `#[cfg(test)]`s the move opens to the test helpers' feature ([`crate::vis::open_gates`]): the code under each
    /// is read as that feature's, as after the move ([`crate::manifest::update`] reads the builds before it apart).
    pub fn open(&mut self, opened: BTreeMap<String, BTreeSet<usize>>) {
        self.opened = opened.into_iter().collect();
        self.read_gates();
    }

    /// The items of the file at `path` that derive the page's writer (ts-rs's `TS`): each one's span, and what compiles
    /// its derive (its file's gate, its own, its `cfg_attr`'s).
    pub fn ts_items(&self, path: &str) -> &[(usize, usize, Gate)] {
        self.ts.get(path).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The feature that derives the writer of the type a symbol defines (`cfg_attr(feature = "x", derive(TS))`, or
    /// `any(test, feature = "x")`): none when it derives none, derives one always, or for its own crate's tests alone.
    pub fn def_ts_feature(&self, sym: u32) -> Option<String> {
        let (path, i) = self.tree.index.defs.get(&sym)?;
        let o = self.tree.index.files.get(path)?.get(*i)?;
        let at = self.offset(path, o.line, o.col)?;
        match &self.ts_items(path).iter().find(|(s, e, _)| *s <= at && at < *e)?.2 {
            Gate::Feature(x) | Gate::TestsOr(x) => Some(x.clone()),
            Gate::Lib | Gate::Tests => None,
        }
    }

    /// A place's byte offset in the file at `path`.
    pub fn offset(&self, path: &str, line: u32, col: u32) -> Option<usize> {
        self.files.get(path)?.1.offset(line, col)
    }

    /// What compiles the code at `at` in the file at `path` (its file's gate with its own), and its token; none in a
    /// comment.
    pub fn gate_at(&self, path: &str, at: usize) -> Option<(Gate, SyntaxToken)> {
        let none = BTreeSet::new();
        let (g, token) = gate_opened(&self.files.get(path)?.0, at, self.opened.get(path).unwrap_or(&none))?;
        Some((self.gates.get(path).cloned().unwrap_or(Gate::Lib).and(g), token))
    }

    /// Whether the library compiles a twin of the item a symbol defines ([`library_twin`]): one beside it, of its kind
    /// and name, under a `cfg` the library's build keeps (`not(any(test, feature = "x"))` beside `any(test, feature =
    /// "x")`). The index's build read the twin it kept, the tests'; the library's code naming either compiles in every
    /// build, the feature on or off, each build with its own twin.
    pub fn def_twinned(&self, sym: u32) -> bool {
        let twinned = || -> Option<bool> {
            let (path, i) = self.tree.index.defs.get(&sym)?;
            let o = self.tree.index.files.get(path)?.get(*i)?;
            let at = self.offset(path, o.line, o.col)?;
            let base = self.gates.get(path).cloned().unwrap_or(Gate::Lib);
            Some(library_twin(&self.files.get(path.as_str())?.0, &base, at))
        };
        twinned().unwrap_or(false)
    }

    /// The feature the definition of a symbol in the tree is under (`cfg(feature = "x")`, `cfg(any(test, feature =
    /// "x"))`, or its module's); none when it is under none, or not in the tree.
    pub fn def_feature(&self, sym: u32) -> Option<String> {
        let (path, i) = self.tree.index.defs.get(&sym)?;
        let o = self.tree.index.files.get(path)?.get(*i)?;
        match self.gate_at(path, self.offset(path, o.line, o.col)?)?.0 {
            Gate::Feature(x) | Gate::TestsOr(x) => Some(x),
            Gate::Lib | Gate::Tests => None,
        }
    }
}

/// A derive an item asks for: its path as written, whitespace aside (`ts_rs::TS`), where that path starts in its file,
/// and the item's span (its attributes with it).
pub struct Derive {
    pub path: String,
    pub at: usize,
    pub item: (usize, usize),
}

/// The derives a file's items ask for, in `#[derive(..)]` or among a `cfg_attr`'s attributes.
fn derives(file: &SourceFile) -> Vec<Derive> {
    let mut out = Vec::new();
    for item in file.syntax().descendants().filter_map(ast::Adt::cast) {
        let range = item.syntax().text_range();
        let span = (usize::from(range.start()), usize::from(range.end()));
        for attr in item.attrs() {
            // The attribute's text without whitespace, as `call` reads it, and where each of its bytes is in the file.
            let start = usize::from(attr.syntax().text_range().start());
            let (mut compact, mut at) = (String::new(), Vec::new());
            for (i, c) in attr.syntax().text().to_string().char_indices().filter(|(_, c)| !c.is_whitespace()) {
                compact.push(c);
                at.extend((0..c.len_utf8()).map(|k| start + i + k));
            }
            let lists: Vec<&str> = if let Some(list) = compact.strip_prefix("#[derive(").and_then(|s| s.strip_suffix(")]")) {
                vec![list]
            } else if let Some(body) = compact.strip_prefix("#[cfg_attr(").and_then(|s| s.strip_suffix(")]")) {
                parts(body).into_iter().skip(1).filter_map(|p| p.strip_prefix("derive(")?.strip_suffix(')')).collect()
            } else {
                continue;
            };
            for path in lists.into_iter().flat_map(parts).filter(|p| !p.is_empty()) {
                let i = path.as_ptr() as usize - compact.as_ptr() as usize;
                out.push(Derive { path: path.to_string(), at: at[i], item: span });
            }
        }
    }
    out
}

/// The package a manifest declares under a library's name in code: the key that name is written as (`-` as `_`, a
/// renamed one's too), and the package its `package` names, else the key's.
fn extern_package(doc: &DocumentMut, name: &str) -> Option<String> {
    let mut tables: Vec<&dyn TableLike> = TABLES.iter().filter_map(|(t, _)| doc.get(t).and_then(Item::as_table_like)).collect();
    if let Some(targets) = doc.get("target").and_then(Item::as_table_like) {
        for (_, t) in targets.iter() {
            tables.extend(TABLES.iter().filter_map(|(n, _)| t.get(n).and_then(Item::as_table_like)));
        }
    }
    tables
        .into_iter()
        .flat_map(|t| t.iter())
        .find(|(k, _)| k.replace('-', "_") == name)
        .map(|(k, item)| item.get("package").and_then(Item::as_str).unwrap_or(k).to_string())
}

/// What the tree's files name: each file's outside crates (by its key), each with what compiles the naming; a build
/// script names none here ([`target_gate`]).
#[derive(Default)]
pub struct Named {
    pub files: BTreeMap<String, Vec<(String, Gate)>>,
}

/// `was`: each crate's manifest as it was, whose keys name the crates a derive's path heads.
pub fn named(reader: &Reader, was: &[Option<DocumentMut>]) -> Named {
    let tree = reader.tree;
    let mut out = Named::default();
    for (key, f) in tree.files.iter().filter(|(_, f)| !tree.layout.crates[f.krate].is_build_file(&f.path)) {
        let mut found = Vec::new();
        for o in tree.occurrences(f) {
            let Some(sym) = tree.index.sym(o.sym) else { continue };
            let root = matches!(&sym.descs[..], [(name, Suffix::Namespace)] if name == "crate");
            if !root || tree.crate_of_package(&sym.package).is_some() {
                continue;
            }
            let Some(at) = reader.offset(&f.path, o.line, o.col) else { continue };
            let Some((g, token)) = reader.gate_at(&f.path, at) else { continue };
            if heads(&token, &f.text, at) {
                found.push((sym.package.clone(), g));
            }
        }
        // A derive's path names its crate as written, by the key its crate's manifest declares it under; a cut file's,
        // for the piece that holds it.
        let doc = was.get(f.krate).and_then(Option::as_ref);
        let derived = doc.into_iter().flat_map(|_| reader.derived.get(f.path.as_str()).into_iter().flatten());
        for d in derived.filter(|d| f.holds(d.at)) {
            let Some((head, _)) = d.path.trim_start_matches("::").split_once("::") else { continue };
            let Some(package) = doc.and_then(|doc| extern_package(doc, head)) else { continue };
            if tree.crate_of_package(&package).is_some() {
                continue;
            }
            if let Some((g, _)) = reader.gate_at(&f.path, d.at) {
                found.push((package, g));
            }
        }
        for naming in found {
            let list = out.files.entry(key.clone()).or_default();
            if !list.contains(&naming) {
                list.push(naming);
            }
        }
    }
    out
}

type Parsed<'t> = HashMap<&'t str, (SourceFile, Lines)>;

fn file_gates(tree: &Tree, parsed: &Parsed, opened: &HashMap<String, BTreeSet<usize>>) -> HashMap<String, Gate> {
    let mut up: HashMap<String, (String, usize)> = HashMap::new();
    for d in mods::decls(tree) {
        let Some(child) = tree.module_files.get(&d.module) else { continue };
        up.insert(child.clone(), (tree.files[&d.file].path.clone(), d.end.saturating_sub(1)));
    }
    let mut memo = HashMap::new();
    let paths: Vec<String> = up.keys().cloned().collect();
    for path in paths {
        file_gate(&path, &up, parsed, opened, &mut memo);
    }
    memo
}

/// What compiles a package's file, by cargo's layout: a test's, a bench's or an example's (under `tests/`, `benches/`,
/// `examples/`) as its tests, with its dev-dependencies; its library's, its binaries' and any other as its library; its
/// build script's by a table of its own, which the move leaves (none).
pub fn target_gate(k: &Krate, path: &str) -> Option<Gate> {
    if k.is_build_file(path) {
        return None;
    }
    let under = |d: &str| path.starts_with(&format!("{}/", join(&k.dir, d)));
    Some(if ["tests", "benches", "examples"].into_iter().any(under) { Gate::Tests } else { Gate::Lib })
}

fn file_gate(
    path: &str,
    up: &HashMap<String, (String, usize)>,
    parsed: &Parsed,
    opened: &HashMap<String, BTreeSet<usize>>,
    memo: &mut HashMap<String, Gate>,
) -> Gate {
    if let Some(g) = memo.get(path) {
        return g.clone();
    }
    // A declaration's cycle, should one be read, ends here.
    memo.insert(path.to_string(), Gate::Lib);
    let g = match up.get(path) {
        None => Gate::Lib,
        Some((parent, at)) => {
            let none = BTreeSet::new();
            let open = opened.get(parent).unwrap_or(&none);
            let here = parsed.get(parent.as_str()).and_then(|(f, _)| gate_opened(f, *at, open)).map_or(Gate::Lib, |(g, _)| g);
            file_gate(parent, up, parsed, opened, memo).and(here)
        }
    };
    memo.insert(path.to_string(), g.clone());
    g
}

/// A manifest's dependency line: its table (`dependencies` or `dev-dependencies`, either alone or under
/// `target.<cfg>`) and its key.
pub type Line = (Vec<String>, String);

/// What [`apply`] holds for [`crate::forwards`] to settle once every manifest is applied: the library lines a
/// feature's entry still names (`forwards`), and what turned a feature on that the move makes needless (`turned_on`).
#[derive(Debug, Default)]
pub struct Held {
    pub forwards: Vec<Line>,
    pub turned_on: Vec<TurnedOn>,
}

/// What turned a feature on: a dev line with features, or a feature's entry turning on a line's feature (the feature,
/// the entry).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnedOn {
    Line(Line),
    Entry(String, String),
}

/// Where a line goes among those a crate gains: the tree's crates first, by number; then outside crates, in the order
/// the crate they come from writes them.
pub type Order = (u8, usize);

/// What a crate's files need of its manifest: each line, with its order and the line as it is to be written; the lines
/// a path's head names (only a line meets a head, where a feature an item is under may be turned on by another crate);
/// and each feature's entry (`dep:x`, `x/f`) its lines need.
#[derive(Default)]
pub struct Needs {
    pub lines: BTreeMap<Line, (Order, Item)>,
    pub named: BTreeSet<Line>,
    pub entries: BTreeSet<(String, String)>,
}

impl Needs {
    /// A line a path's head needs ([`need`](Self::need)).
    fn put(&mut self, table: Vec<String>, key: &str, order: Order, item: Item) {
        self.need(table, key, order, item, true);
    }

    /// A line needed, merged with the one needed already (from another crate's files): their features together, and
    /// not optional when either is not. `named`: a path's head names its crate; else a feature an item is under alone.
    fn need(&mut self, table: Vec<String>, key: &str, order: Order, item: Item, named: bool) {
        if named {
            self.named.insert((table.clone(), key.to_string()));
        }
        match self.lines.entry((table, key.to_string())) {
            Entry::Vacant(v) => {
                v.insert((order, item));
            }
            Entry::Occupied(mut o) => {
                let have = &mut o.get_mut().1;
                widen_features(have, &item);
                if optional(have) && !optional(&item) {
                    *have = not_optional(have);
                    tidy(have);
                }
            }
        }
    }

    /// Another's needs, merged in.
    pub fn merge(&mut self, other: Needs) {
        for ((table, key), (order, item)) in other.lines {
            self.need(table, &key, order, item, false);
        }
        self.named.extend(other.named);
        self.entries.extend(other.entries);
    }

    /// The keys its lines are written under, in any table.
    fn keys(&self) -> BTreeSet<&str> {
        self.lines.keys().map(|(_, key)| key.as_str()).collect()
    }
}

pub(crate) fn optional(item: &Item) -> bool {
    item.get("optional").and_then(Item::as_bool) == Some(true)
}

/// A line a manifest declares for a package.
struct Declared {
    table: Vec<String>,
    key: String,
    at: usize,
    item: Item,
    dev: bool,
    optional: bool,
}

const TABLES: [(&str, bool); 2] = [("dependencies", false), ("dev-dependencies", true)];

fn read_table(out: &mut Vec<Declared>, table: Vec<String>, t: &dyn TableLike, dev: bool, package: &str) {
    for (at, (key, item)) in t.iter().enumerate() {
        if item.get("package").and_then(Item::as_str).unwrap_or(key) == package {
            out.push(Declared { table: table.clone(), key: key.to_string(), at, item: item.clone(), dev, optional: optional(item) });
        }
    }
}

fn declared(doc: &DocumentMut, package: &str) -> Vec<Declared> {
    let mut out = Vec::new();
    for (name, dev) in TABLES {
        if let Some(t) = doc.get(name).and_then(Item::as_table_like) {
            read_table(&mut out, vec![name.to_string()], t, dev, package);
        }
    }
    if let Some(targets) = doc.get("target").and_then(Item::as_table_like) {
        for (cfg, t) in targets.iter() {
            for (name, dev) in TABLES {
                if let Some(t) = t.get(name).and_then(Item::as_table_like) {
                    read_table(&mut out, vec!["target".to_string(), cfg.to_string(), name.to_string()], t, dev, package);
                }
            }
        }
    }
    out
}

/// A library table's dev table: `dependencies`' `dev-dependencies`, under the same target.
fn dev_table(table: &[String]) -> Vec<String> {
    let mut t = table.to_vec();
    if let Some(last) = t.last_mut() {
        *last = "dev-dependencies".to_string();
    }
    t
}

/// The line, not optional: `x.workspace = true` when nothing else is left.
pub(crate) fn not_optional(item: &Item) -> Item {
    let mut item = item.clone();
    if let Some(t) = item.as_table_like_mut() {
        t.remove("optional");
        if t.len() == 1 && t.get("workspace").and_then(Item::as_bool) == Some(true) {
            return workspace_line();
        }
    }
    item
}

/// `x.workspace = true`'s value.
pub fn workspace_line() -> Item {
    let doc: DocumentMut = "x.workspace = true\n".parse().expect("a dependency's line");
    doc["x"].clone()
}

/// What a naming of `package` under `gate` needs, read from the manifest of the crate the naming file came from: for
/// the library's code, the library's lines (and a feature's `dep:` entry for an optional one under that feature); for
/// the tests', the dev lines (the library's, made dev and not optional, when it has none); for the test helpers', the
/// library's lines that are not optional, else the dev lines, the optional ones and the feature's `dep:` entry. A
/// package it does not declare (the standard library's) needs nothing.
pub fn needs(doc: &DocumentMut, package: &str, gate: &Gate, out: &mut Needs) {
    let all = declared(doc, package);
    let lib: Vec<&Declared> = all.iter().filter(|d| !d.dev).collect();
    let dev: Vec<&Declared> = all.iter().filter(|d| d.dev).collect();
    let tests = |out: &mut Needs| {
        if dev.is_empty() {
            for d in &lib {
                out.put(dev_table(&d.table), &d.key, (1, d.at), not_optional(&d.item));
            }
        }
        for d in &dev {
            out.put(d.table.clone(), &d.key, (1, d.at), d.item.clone());
        }
    };
    let optional = |out: &mut Needs, x: &str| {
        for d in lib.iter().filter(|d| d.optional) {
            out.put(d.table.clone(), &d.key, (1, d.at), d.item.clone());
            out.entries.insert((x.to_string(), format!("dep:{}", d.key)));
        }
    };
    match gate {
        Gate::Lib => {
            for d in &lib {
                out.put(d.table.clone(), &d.key, (1, d.at), d.item.clone());
            }
        }
        Gate::Feature(x) => {
            for d in lib.iter().filter(|d| !d.optional) {
                out.put(d.table.clone(), &d.key, (1, d.at), d.item.clone());
            }
            optional(out, x);
        }
        Gate::Tests => tests(out),
        Gate::TestsOr(x) => {
            let fixed: Vec<&&Declared> = lib.iter().filter(|d| !d.optional).collect();
            if fixed.is_empty() {
                tests(out);
                optional(out, x);
            }
            for d in fixed {
                out.put(d.table.clone(), &d.key, (1, d.at), d.item.clone());
            }
        }
    }
}

/// What a naming of the tree's crate `package` (number `n`) needs, by what compiles it and the feature `def` the named
/// item is under: the library's code, the library line (with that feature); the tests' alone, the dev line (with that
/// feature); a feature's code or the test helpers', the library line optional, the naming code's feature turning it on
/// (`dep:`), as a build without that feature names nothing of it (a line the library's code needs too is not optional:
/// [`Needs::need`]), and for a named item under a feature, the entry by which that feature turns the item's on. The
/// test helpers' have the dev line too, for the crate's own tests (with the item's feature). A naming with no feature
/// is a path's head ([`Needs::named`]); one with a feature, an item's.
pub fn tree_need(package: &str, n: usize, gate: &Gate, def: Option<&str>, out: &mut Needs) {
    let (lib, dev) = (vec!["dependencies".to_string()], vec!["dev-dependencies".to_string()]);
    let named = def.is_none();
    match gate {
        Gate::Lib => out.need(lib, package, (0, n), tree_item(def), named),
        Gate::Tests => out.need(dev, package, (0, n), tree_item(def), named),
        Gate::Feature(y) | Gate::TestsOr(y) => {
            out.need(lib, package, (0, n), optional_tree_item(), named);
            out.entries.insert((y.clone(), format!("dep:{package}")));
            if let Some(x) = def {
                out.entries.insert((y.clone(), format!("{package}/{x}")));
            }
            if matches!(gate, Gate::TestsOr(_)) {
                out.need(dev, package, (0, n), tree_item(def), named);
            }
        }
    }
}

/// A line of the tree's crates a feature turns on: `x = { workspace = true, optional = true }`.
fn optional_tree_item() -> Item {
    let mut t = InlineTable::new();
    t.insert("workspace", Value::from(true));
    t.insert("optional", Value::from(true));
    t.fmt();
    Item::Value(Value::InlineTable(t))
}

/// A line of the tree's crates: `x.workspace = true`; with a feature, `x = { workspace = true, features = ["f"] }`.
pub(crate) fn tree_item(feature: Option<&str>) -> Item {
    let Some(f) = feature else { return workspace_line() };
    let mut features = Array::new();
    features.push(f);
    let mut t = InlineTable::new();
    t.insert("workspace", Value::from(true));
    t.insert("features", Value::Array(features));
    t.fmt();
    Item::Value(Value::InlineTable(t))
}

/// What the move does to a crate's manifest: what its files need before and after it, and the features the files moving
/// in name, each with the crate it came from.
#[derive(Default)]
pub struct Plan {
    pub before: Needs,
    pub after: Needs,
    pub features: Vec<(String, usize)>,
}

/// Each crate's plan, by number: by what the files name before the move (`before`) and after it (`after`, the tests'
/// gates it opens read so). `was`: each crate's manifest as it was (none for one the move makes).
pub fn plans(tree: &Tree, before: &Named, after: &Named, was: &[Option<DocumentMut>]) -> Vec<Plan> {
    let mut plans: Vec<Plan> = tree.layout.crates.iter().map(|_| Plan::default()).collect();
    for (named, after) in [(before, false), (after, true)] {
        for (key, list) in &named.files {
            let f = &tree.files[key];
            let Some(from) = was[f.krate].as_ref() else { continue };
            for (package, gate) in list {
                if after {
                    needs(from, package, gate, &mut plans[f.to].after);
                } else {
                    needs(from, package, gate, &mut plans[f.krate].before);
                }
            }
        }
    }
    for f in tree.files.values().filter(|f| f.lib && f.to != f.krate) {
        for x in crate::manifest::named_features(&f.held_text()) {
            if !plans[f.to].features.contains(&(x.clone(), f.krate)) {
                plans[f.to].features.push((x, f.krate));
            }
        }
    }
    plans
}

/// The order a manifest's tables are written in: a table the move makes goes before the first that comes after it.
const ORDER: [&str; 9] = ["package", "lib", "bin", "features", "dependencies", "dev-dependencies", "build-dependencies", "target", "lints"];

/// The first position a top-level item's tables take (an implicit table's, its children's).
fn first_position(item: &Item) -> Option<isize> {
    match item {
        Item::Table(t) if t.is_implicit() || t.is_dotted() => t.iter().filter_map(|(_, i)| first_position(i)).min(),
        Item::Table(t) => t.position(),
        Item::ArrayOfTables(a) => a.iter().filter_map(Table::position).min(),
        _ => None,
    }
}

/// Moves every table at `at` or after one place on.
fn shift(table: &mut Table, at: isize) {
    for (_, item) in table.iter_mut() {
        match item {
            Item::Table(t) => {
                if let Some(p) = t.position().filter(|&p| p >= at) {
                    t.set_position(Some(p + 1));
                }
                shift(t, at);
            }
            Item::ArrayOfTables(a) => {
                for t in a.iter_mut() {
                    if let Some(p) = t.position().filter(|&p| p >= at) {
                        t.set_position(Some(p + 1));
                    }
                }
            }
            _ => {}
        }
    }
}

fn last_position(table: &Table) -> isize {
    let mut last = table.position().unwrap_or(0);
    for (_, item) in table.iter() {
        match item {
            Item::Table(t) => last = last.max(last_position(t)),
            Item::ArrayOfTables(a) => last = a.iter().filter_map(Table::position).fold(last, isize::max),
            _ => {}
        }
    }
    last
}

/// A new table's position: the first position of the top-level tables [`ORDER`] puts after `name`, made room for; the
/// end, when there are none.
fn room(doc: &mut DocumentMut, name: &str) -> isize {
    let rank = |k: &str| ORDER.iter().position(|o| *o == k);
    let mine = rank(name).unwrap_or(ORDER.len());
    let after = doc.iter().filter(|(k, _)| rank(k).is_some_and(|r| r > mine)).filter_map(|(_, i)| first_position(i)).min();
    match after {
        Some(at) => {
            shift(doc.as_table_mut(), at);
            at
        }
        None => last_position(doc.as_table()) + 1,
    }
}

/// The table at `path` (`dependencies`; `target`, a cfg, `dev-dependencies`), made where [`ORDER`] puts it when the
/// manifest has none, after a blank line.
pub fn table_at<'a>(doc: &'a mut DocumentMut, path: &[String]) -> &'a mut Table {
    let made = |doc: &mut DocumentMut| {
        let mut t = Table::new();
        t.decor_mut().set_prefix("\n");
        t.set_position(Some(room(doc, &path[0])));
        t
    };
    if path.len() == 1 {
        if !doc.contains_key(&path[0]) {
            let t = made(doc);
            doc.insert(&path[0], Item::Table(t));
        }
        return doc[&path[0]].as_table_mut().expect("a manifest's table");
    }
    let exists = doc.get(&path[0]).and_then(|t| t.get(&path[1])).and_then(|t| t.get(&path[2])).is_some();
    let leaf = (!exists).then(|| made(doc));
    let implicit = || {
        let mut t = Table::new();
        t.set_implicit(true);
        Item::Table(t)
    };
    let top = doc.entry(&path[0]).or_insert_with(implicit).as_table_mut().expect("a manifest's table");
    let cfg = top.entry(&path[1]).or_insert_with(implicit).as_table_mut().expect("a manifest's table");
    if let Some(t) = leaf {
        cfg.insert(&path[2], Item::Table(t));
    }
    cfg[&path[2]].as_table_mut().expect("a manifest's table")
}

pub(crate) fn get_table<'a>(doc: &'a DocumentMut, path: &[String]) -> Option<&'a dyn TableLike> {
    let mut item = doc.get(&path[0])?;
    for p in &path[1..] {
        item = item.get(p)?;
    }
    item.as_table_like()
}

pub(crate) fn get_table_mut<'a>(doc: &'a mut DocumentMut, path: &[String]) -> Option<&'a mut dyn TableLike> {
    let mut item = doc.get_mut(&path[0])?;
    for p in &path[1..] {
        item = item.get_mut(p)?;
    }
    item.as_table_like_mut()
}

/// Whether a dev line is there as a library line that is not optional, in the same target, with the features it needs.
fn covered(doc: &DocumentMut, (table, key): &Line, need: &Item) -> bool {
    if table.last().map(String::as_str) != Some("dev-dependencies") {
        return false;
    }
    let mut lib = table.clone();
    *lib.last_mut().expect("a table") = "dependencies".to_string();
    let item = get_table(doc, &lib).and_then(|t| t.get(key));
    item.is_some_and(|i| !optional(i) && features_of(need).is_subset(&features_of(i)))
}

/// A line's features, as written.
pub(crate) fn feature_list(item: &Item) -> Vec<String> {
    let list = item.get("features").and_then(Item::as_array);
    list.into_iter().flat_map(|a| a.iter().filter_map(Value::as_str).map(String::from)).collect()
}

fn features_of(item: &Item) -> BTreeSet<String> {
    feature_list(item).into_iter().collect()
}

/// The features a line lacks, written in, in the order the need writes them (a line written as a dotted key is made
/// inline first); returns those written.
fn widen_features(have: &mut Item, need: &Item) -> Vec<String> {
    let had = features_of(have);
    let missing: Vec<String> = feature_list(need).into_iter().filter(|f| !had.contains(f)).collect();
    if missing.is_empty() {
        return missing;
    }
    inline(have);
    let Some(t) = have.as_table_like_mut() else { return Vec::new() };
    if !t.contains_key("features") {
        t.insert("features", Item::Value(Value::Array(Array::new())));
    }
    let Some(list) = t.get_mut("features").and_then(Item::as_array_mut) else { return Vec::new() };
    for f in &missing {
        list.push(f.as_str());
    }
    list.fmt();
    tidy(have);
    missing
}

/// The comment above a line written as a dotted key (`x.workspace = true`): toml_edit keeps it on the key after the dot.
fn dotted_comment(item: &Item) -> Option<String> {
    let Item::Table(t) = item else { return None };
    let first = t.iter().next()?.0;
    let prefix = t.key(first)?.leaf_decor().prefix()?.as_str()?;
    (t.is_dotted() && !prefix.is_empty()).then(|| prefix.to_string())
}

/// The line `key` of a table, given the features `need` has that it lacks ([`widen_features`]); a dotted line made
/// inline keeps its comment, now on its key. Returns the features written.
pub(crate) fn widen_line(t: &mut Table, key: &str, need: &Item) -> Vec<String> {
    let Some(have) = t.get_mut(key) else { return Vec::new() };
    let comment = dotted_comment(have);
    let added = widen_features(have, need);
    if let (false, Some(comment), Some(mut k)) = (added.is_empty(), comment, t.key_mut(key)) {
        k.leaf_decor_mut().set_prefix(comment);
    }
    added
}

/// A line written as a dotted key (`x.workspace = true`), made inline (`x = { workspace = true }`) to take more keys.
pub(crate) fn inline(item: &mut Item) {
    if let Item::Table(t) = item {
        let mut inline = std::mem::take(t).into_inline_table();
        inline.set_dotted(false);
        *item = Item::Value(Value::InlineTable(inline));
    }
}

/// An inline line written as cargo's own are: `{ workspace = true, features = ["a", "b"] }`.
pub(crate) fn tidy(item: &mut Item) {
    if let Some(t) = item.as_inline_table_mut() {
        t.fmt();
    }
}

/// A feature's entries, as a list of strings.
pub(crate) fn entries(doc: &DocumentMut, feature: &str) -> Vec<String> {
    let list = doc.get("features").and_then(|f| f.get(feature)).and_then(Item::as_array);
    list.into_iter().flat_map(|a| a.iter().filter_map(Value::as_str).map(String::from)).collect()
}

/// Takes out of every feature the entries `keep` refuses; returns them, each with its feature.
pub(crate) fn retain_entries(doc: &mut DocumentMut, keep: impl Fn(&str, &str) -> bool) -> Vec<(String, String)> {
    let mut removed = Vec::new();
    let Some(features) = doc.get_mut("features").and_then(Item::as_table_like_mut) else { return removed };
    for (name, item) in features.iter_mut() {
        let Some(list) = item.as_array_mut() else { continue };
        let gone: Vec<String> = list.iter().filter_map(Value::as_str).filter(|e| !keep(name.get(), e)).map(String::from).collect();
        if !gone.is_empty() {
            list.retain(|v| v.as_str().is_none_or(|e| keep(name.get(), e)));
            list.fmt();
            removed.extend(gone.into_iter().map(|e| (name.get().to_string(), e)));
        }
    }
    removed
}

/// The keys a manifest's library tables list (under any target), and those of its optional lines.
fn listed(doc: &DocumentMut) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut all, mut optional_keys) = (BTreeSet::new(), BTreeSet::new());
    let mut read = |t: &dyn TableLike| {
        for (k, i) in t.iter() {
            all.insert(k.to_string());
            if optional(i) {
                optional_keys.insert(k.to_string());
            }
        }
    };
    if let Some(t) = doc.get("dependencies").and_then(Item::as_table_like) {
        read(t);
    }
    if let Some(targets) = doc.get("target").and_then(Item::as_table_like) {
        for (_, t) in targets.iter() {
            if let Some(t) = t.get("dependencies").and_then(Item::as_table_like) {
                read(t);
            }
        }
    }
    (all, optional_keys)
}

/// Whether cargo takes a feature's entry, by the lines listed: `dep:k` turns on an optional line; `k/f` and `k?/f` a
/// listed line's feature; a plain entry another feature (left as it is).
fn takes(entry: &str, (all, optional_keys): &(BTreeSet<String>, BTreeSet<String>)) -> bool {
    match entry.strip_prefix("dep:") {
        Some(k) => optional_keys.contains(k),
        None => entry.split_once('/').is_none_or(|(k, _)| all.contains(k.trim_end_matches('?'))),
    }
}

/// The keys feature entries name: `dep:k`, `k/f`, `k?/f`, and a plain `k` (an optional line's own feature, or another).
fn entry_keys(doc: &DocumentMut) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(features) = doc.get("features").and_then(Item::as_table_like) else { return out };
    for (_, item) in features.iter() {
        for e in item.as_array().into_iter().flat_map(|a| a.iter().filter_map(Value::as_str)) {
            let key = e.strip_prefix("dep:").unwrap_or_else(|| e.split_once('/').map_or(e, |(k, _)| k.trim_end_matches('?')));
            out.insert(key.to_string());
        }
    }
    out
}

/// The lines a manifest lists under a key, in each dependency table (under any target).
fn lines_of(doc: &DocumentMut, key: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for (name, _) in TABLES {
        if doc.get(name).and_then(|t| t.get(key)).is_some() {
            out.push((vec![name.to_string()], key.to_string()));
        }
    }
    if let Some(targets) = doc.get("target").and_then(Item::as_table_like) {
        for (cfg, t) in targets.iter() {
            for (name, _) in TABLES {
                if t.get(name).and_then(|d| d.get(key)).is_some() {
                    out.push((vec!["target".to_string(), cfg.to_string(), name.to_string()], key.to_string()));
                }
            }
        }
    }
    out
}

/// Writes a crate's plan into its manifest (`was`: every crate's manifest as it was); reports each change. First the
/// feature entries the move makes needless go, but one turning on a line's feature. Then the lines no file names after
/// the move: a line needed before and not after, and every line of a key needed before and nowhere after; unless the
/// crate's other files name its package, or (a library line) a feature entry the move leaves names it, or it is a dev
/// line with features. Those, and the entries left that the manifest has, are held and returned ([`Held`]), for
/// [`crate::forwards`] to settle once every manifest is applied. Then the lines the move makes needed, after the
/// others, the tree's crates first (a dev line is there already as a library line, not optional, with its features);
/// a line there gains the features it lacks, and is no longer optional when every build needs it, and is made optional
/// when only a feature's code or the test helpers' need it after the move (census 12: incoming's library line of
/// requests, which only its `testing` read then: a production build would list it unused); a need the move leaves as it
/// was is not written, nor a dev line the library line met unless the move makes that line optional. Then the features: one a file moving in names and the crate lacks is made with the
/// entries of that file's crate's that it can take (a `dep:` entry its lines need, an entry of a line it lists, a
/// feature of its own), its comment with it; one it has gains them, and one held among them is held no more. Then each
/// entry the move makes needed is written.
/// Last, an entry cargo would refuse goes: one naming a line no longer listed, a `dep:` one naming a line not optional.
pub fn apply(
    doc: &mut DocumentMut,
    short: &str,
    plan: &Plan,
    was: &[Option<DocumentMut>],
    report: &mut Vec<String>,
) -> Held {
    let needless: BTreeSet<&(String, String)> = plan.before.entries.difference(&plan.after.entries).collect();
    let goes_now = |x: &str, e: &str| needless.contains(&(x.to_string(), e.to_string()));
    // The lines entries name, those the move makes needless aside: such an entry keeps no line.
    let named = {
        let mut without = doc.clone();
        retain_entries(&mut without, |x, e| !goes_now(x, e));
        entry_keys(&without)
    };
    // An entry turning on a line's feature is held, as a dev line with features is: what turned a feature on. Only one
    // the manifest has: the plan's needs are the code's, and a manifest may lack one.
    let turning = |e: &str| !e.starts_with("dep:") && e.contains('/');
    let mut held = Held::default();
    let features = doc.get("features").and_then(Item::as_table_like);
    let names: Vec<String> = features.map(|t| t.iter().map(|(k, _)| k.to_string()).collect()).unwrap_or_default();
    for x in names {
        let here = entries(doc, &x).into_iter().filter(|e| turning(e.as_str()) && goes_now(x.as_str(), e.as_str()));
        held.turned_on.extend(here.map(|e| TurnedOn::Entry(x.clone(), e)));
    }
    let mut removed = retain_entries(doc, |x, e| turning(e) || !goes_now(x, e));
    let after_keys = plan.after.keys();
    let mut goes: BTreeSet<Line> = plan.before.lines.keys().filter(|l| !plan.after.lines.contains_key(*l)).cloned().collect();
    for key in plan.before.keys().difference(&after_keys) {
        goes.extend(lines_of(doc, key));
    }
    for (table, key) in goes {
        let Some(t) = get_table_mut(doc, &table) else { continue };
        if !t.contains_key(&key) {
            continue;
        }
        let last = table.last().map(String::as_str);
        if named.contains(&key) && last == Some("dependencies") {
            held.forwards.push((table, key));
            continue;
        }
        if last == Some("dev-dependencies") && t.get(&key).is_some_and(|i| !feature_list(i).is_empty()) {
            held.turned_on.push(TurnedOn::Line((table, key)));
            continue;
        }
        t.remove(&key);
        report.push(format!("{short}: {} no longer lists {key}", table.join(".")));
    }
    // A need the move left as it was is met as it was: unless no table lists its crate now (this apply took its lines),
    // or a path's head names it now where none did before (only a line meets a head), or it is a dev line its library
    // line met that the move makes optional (the tests then lack it in every build but the feature's).
    let made_optional = |(table, key): &Line| {
        let mut lib = table.clone();
        *lib.last_mut().expect("a table") = "dependencies".to_string();
        let now = plan.after.lines.get(&(lib.clone(), key.clone())).is_some_and(|(_, i)| optional(i));
        now && plan.before.lines.get(&(lib, key.clone())).is_some_and(|(_, i)| !optional(i))
    };
    let unchanged = |line: &Line, item: &Item| {
        let headed = plan.after.named.contains(line) && !plan.before.named.contains(line);
        let was = plan.before.lines.get(line);
        let dev = line.0.last().map(String::as_str) == Some("dev-dependencies");
        !headed
            && !(dev && made_optional(line))
            && !lines_of(doc, &line.1).is_empty()
            && was.is_some_and(|(_, was)| features_of(item).is_subset(&features_of(was)) && optional(item) == optional(was))
    };
    let mut adds: Vec<(&Line, &(Order, Item))> = plan.after.lines.iter().filter(|(line, (_, item))| !unchanged(line, item)).collect();
    adds.sort_by_key(|((table, key), (order, _))| (table.clone(), *order, key.clone()));
    for (line, (_, item)) in adds {
        let (table, key) = line;
        if covered(doc, line, item) {
            continue;
        }
        let at = table.join(".");
        let t = table_at(doc, table);
        if !t.contains_key(key) {
            t.insert(key, item.clone());
            report.push(format!("{short}: {at} lists {key}"));
            continue;
        }
        let added = widen_line(t, key, item);
        if !added.is_empty() {
            report.push(format!("{short}: {at} {key} gains features {}", added.join(", ")));
        }
        if let Some(have) = t.get_mut(key)
            && optional(have)
            && !optional(item)
        {
            *have = not_optional(have);
            tidy(have);
            report.push(format!("{short}: {at} {key} is no longer optional"));
        }
        if let Some(have) = t.get_mut(key)
            && !optional(have)
            && optional(item)
        {
            inline(have);
            if let Some(line) = have.as_inline_table_mut() {
                line.insert("optional", Value::from(true));
            }
            tidy(have);
            report.push(format!("{short}: {at} {key} is optional"));
        }
    }
    let lines = listed(doc);
    for (x, from) in &plan.features {
        let Some(source) = was[*from].as_ref() else { continue };
        let own = |doc: &DocumentMut, e: &str| -> bool {
            let needed = e.strip_prefix("dep:").is_none_or(|k| plan.after.entries.contains(&(x.clone(), format!("dep:{k}"))));
            let plain = !e.starts_with("dep:") && !e.contains('/');
            needed && takes(e, &lines) && (!plain || doc.get("features").and_then(|f| f.get(e)).is_some())
        };
        let wanted: Vec<String> = entries(source, x).into_iter().filter(|e| own(doc, e)).collect();
        held.turned_on.retain(|t| !matches!(t, TurnedOn::Entry(y, e) if y == x && wanted.contains(e)));
        let features = table_at(doc, &["features".to_string()]);
        if !features.contains_key(x) {
            features.insert(x, Item::Value(Value::Array(Array::new())));
            let comment = source.get("features").and_then(Item::as_table).and_then(|t| t.key(x)).map(|k| k.leaf_decor().clone());
            if let (Some(comment), Some(mut k)) = (comment, features.key_mut(x)) {
                *k.leaf_decor_mut() = comment;
            }
            report.push(format!("{short}: has feature {x}, as {} has", short_of(was, *from)));
        }
        if let Some(list) = features.get_mut(x).and_then(Item::as_array_mut) {
            for e in wanted {
                if !list.iter().any(|v| v.as_str() == Some(e.as_str())) {
                    list.push(e.as_str());
                    report.push(format!("{short}: feature {x} turns on {e}"));
                }
            }
            list.fmt();
        }
    }
    // The entries the move makes needed, and a `dep:` one needed before that turns on a line the move made optional
    // (the manifest lacked it while the line was not).
    let optional_keys = listed(doc).1;
    let wanted = |(x, e): &&(String, String)| {
        !plan.before.entries.contains(&(x.clone(), e.clone()))
            || e.strip_prefix("dep:").is_some_and(|k| optional_keys.contains(k) && !entries(doc, x).contains(e))
    };
    let writes: Vec<&(String, String)> = plan.after.entries.iter().filter(wanted).filter(|(_, e)| takes(e, &lines)).collect();
    for (x, e) in writes {
        let features = table_at(doc, &["features".to_string()]);
        if !features.contains_key(x) {
            features.insert(x, Item::Value(Value::Array(Array::new())));
            report.push(format!("{short}: has feature {x}"));
        }
        if let Some(list) = features.get_mut(x).and_then(Item::as_array_mut)
            && !list.iter().any(|v| v.as_str() == Some(e.as_str()))
        {
            list.push(e.as_str());
            list.fmt();
            report.push(format!("{short}: feature {x} turns on {e}"));
        }
    }
    removed.extend(retain_entries(doc, |_, e| takes(e, &lines)));
    for (x, e) in removed {
        report.push(format!("{short}: feature {x} no longer turns on {e}"));
    }
    drop_empty(doc);
    // An entry held that went with its line is nothing held.
    held.turned_on.retain(|t| if let TurnedOn::Entry(x, e) = t { entries(doc, x).contains(e) } else { true });
    held
}

/// The package a crate's manifest names, for a report.
fn short_of(was: &[Option<DocumentMut>], k: usize) -> String {
    let name = was[k].as_ref().and_then(|d| d.get("package")).and_then(|p| p.get("name")).and_then(Item::as_str);
    name.unwrap_or("its crate").to_string()
}

/// Dependency tables left with no line go, as do targets left with none.
pub(crate) fn drop_empty(doc: &mut DocumentMut) {
    for (name, _) in TABLES {
        if doc.get(name).and_then(Item::as_table_like).is_some_and(|t| t.is_empty()) {
            doc.remove(name);
        }
    }
    let Some(targets) = doc.get_mut("target").and_then(Item::as_table_mut) else { return };
    for (_, t) in targets.iter_mut() {
        if let Some(t) = t.as_table_mut() {
            t.retain(|_, i| i.as_table_like().is_none_or(|l| !l.is_empty()));
        }
    }
    targets.retain(|_, t| t.as_table_like().is_none_or(|t| !t.is_empty()));
    if doc.get("target").and_then(Item::as_table_like).is_some_and(|t| t.is_empty()) {
        doc.remove("target");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packages_file_is_compiled_as_its_target_is_its_tests_with_their_dev_lines_its_build_script_by_its_own_table() {
        let k = Krate {
            short: "a".into(),
            package: "fix-a".into(),
            lib: "fix_a".into(),
            dir: "crates/a".into(),
            lib_file: "crates/a/src/lib.rs".into(),
            src: "crates/a/src".into(),
            build: Some("crates/a/build.rs".into()),
            new: false,
        };
        let files = ["src/lib.rs", "src/x.rs", "src/main.rs", "src/bin/t.rs", "tests/t.rs", "tests/common/mod.rs", "benches/b.rs", "examples/e.rs"];
        let read: Vec<Option<Gate>> = files.iter().map(|p| target_gate(&k, &format!("crates/a/{p}"))).collect();
        let (lib, tests) = (Some(Gate::Lib), Some(Gate::Tests));
        assert_eq!(read, [lib.clone(), lib.clone(), lib.clone(), lib.clone(), tests.clone(), tests.clone(), tests.clone(), tests]);
        assert_eq!(target_gate(&k, "crates/a/build.rs"), None, "a build script's table is its own");
        assert_eq!(target_gate(&k, "crates/a/testsuite/t.rs"), lib, "a folder is read by its whole name");
    }

    #[test]
    fn a_predicate_gates_as_the_crates_cfgs_read() {
        let feature = |x: &str| Gate::Feature(x.to_string());
        let or = |x: &str| Gate::TestsOr(x.to_string());
        let vectors = [
            ("test", Gate::Tests),
            ("any(test, feature = \"test-utils\")", or("test-utils")),
            ("any(feature = \"ts\", test)", or("ts")),
            ("feature = \"ts\"", feature("ts")),
            ("all(test, unix)", Gate::Tests),
            ("not(test)", Gate::Lib),
            ("not(any(test, feature = \"test-utils\"))", Gate::Lib),
            ("unix", Gate::Lib),
            ("target_os = \"linux\"", Gate::Lib),
            ("any(unix, test)", Gate::Lib),
            ("any(feature = \"a\", feature = \"b\")", Gate::Lib),
        ];
        for (p, want) in vectors {
            assert_eq!(gate_of(p), want, "{p}");
        }
    }

    #[test]
    fn a_twin_the_library_compiles_is_beside_its_item_of_its_kind_and_name_and_kept_by_the_librarys_build() {
        let text = "\
#[cfg(not(any(test, feature = \"test-utils\")))]
pub static PACE: u32 = 10;
#[cfg(any(test, feature = \"test-utils\"))]
pub static PACE: u32 = 0;
#[cfg(any(test, feature = \"test-utils\"))]
pub fn alone() {}
#[cfg(feature = \"a\")]
pub fn either() {}
#[cfg(feature = \"b\")]
pub fn either() {}
pub mod m {
    #[cfg(not(test))]
    pub fn f() {}
    #[cfg(test)]
    pub fn f() {}
}
pub struct S {
    #[cfg(test)]
    pub x: u8,
}
impl S {
    #[cfg(not(test))]
    pub fn g() {}
    #[cfg(test)]
    pub fn g() {}
}
#[cfg(test)]
pub const Q: u32 = 0;
#[cfg(not(test))]
pub static Q: u32 = 0;
";
        let file = SourceFile::parse(text, Edition::Edition2024).tree();
        // The name after `head`'s first word, at its `n`th writing.
        let at = |head: &str, n: usize| {
            text.match_indices(head).nth(n).expect("written").0 + head.find(' ').expect("two words") + 1
        };
        assert_eq!(twins(&file, at("static PACE", 1)), vec![at("static PACE", 0)], "production's twin");
        let lib = |head: &str, n: usize| library_twin(&file, &Gate::Lib, at(head, n));
        assert!(lib("static PACE", 1), "the library compiles production's twin");
        let tests_file = Gate::TestsOr("test-utils".into());
        assert!(!library_twin(&file, &tests_file, at("static PACE", 1)), "not in a file only the tests compile");
        assert!(!lib("fn alone", 0), "no twin");
        assert!(!lib("fn either", 0), "a twin under another feature: the library compiles neither");
        assert!(lib("fn f(", 1), "in a module's items");
        assert!(lib("fn g(", 1), "in an impl's items");
        assert!(!lib("pub x", 0), "a field is no item: it follows its struct");
        assert!(!lib("const Q", 0), "an item of another kind is no twin");
    }

    /// The gate and whether it heads its path, for the token starting the `n`th `name` in `text`.
    fn read(text: &str, name: &str, n: usize) -> (Gate, bool) {
        let at = text.match_indices(name).nth(n).expect("the name is there").0;
        let file = SourceFile::parse(text, Edition::Edition2024).tree();
        let (g, token) = gate_at(&file, at).expect("not a comment");
        (g, heads(&token, text, at))
    }

    #[test]
    fn a_crates_root_is_named_by_a_paths_first_segment_with_what_compiles_it() {
        let text = concat!(
            "use thing::Thing;\n",
            "use axum::{http, Json};\n",
            "use tower::{util::ServiceExt};\n",
            "use {serde::Serialize, axum::{response::IntoResponse}};\n",
            "// thing in a comment\n",
            "pub fn f() -> u32 { wrap::inner::x() + ::sum::all() }\n",
            "#[cfg_attr(any(test, feature = \"test-utils\"), derive(ts_rs::TS))]\n",
            "pub struct S;\n",
            "#[cfg(test)]\n",
            "mod tests {\n",
            "    #[test]\n",
            "    fn t() { assert!(probe::p(serde_json::json!(1))); }\n",
            "}\n",
            "#[cfg(feature = \"extra\")]\n",
            "pub fn more() { extra::go() }\n",
        );
        assert_eq!(read(text, "thing", 0), (Gate::Lib, true), "a use's first segment");
        assert_eq!(read(text, "axum", 0), (Gate::Lib, true));
        assert_eq!(read(text, "http", 0), (Gate::Lib, false), "a nested use reads on from its parent's path");
        assert_eq!(read(text, "util", 0), (Gate::Lib, false), "however long its own");
        assert_eq!(read(text, "serde", 0), (Gate::Lib, true), "a list with no path before it");
        assert_eq!(read(text, "response", 0), (Gate::Lib, false), "a list in it, after a path");
        let at = text.match_indices("thing").nth(1).unwrap().0;
        assert!(gate_at(&SourceFile::parse(text, Edition::Edition2024).tree(), at).is_none(), "a comment names nothing");
        assert_eq!(read(text, "wrap", 0), (Gate::Lib, true));
        assert_eq!(read(text, "inner", 0), (Gate::Lib, false), "a re-export's crate is no segment of its own");
        assert_eq!(read(text, "sum", 0), (Gate::Lib, true), "a path from the crates' root");
        assert_eq!(read(text, "ts_rs", 0), (Gate::TestsOr("test-utils".into()), true), "an attribute's tokens, by its predicate");
        assert_eq!(read(text, "probe", 0), (Gate::Tests, true));
        assert_eq!(read(text, "serde_json", 0), (Gate::Tests, true), "a macro's tokens");
        assert_eq!(read(text, "extra::", 0), (Gate::Feature("extra".into()), true));
    }

    /// A line's value, keys and values whitespace-free: `{workspace=true,optional=true}`, `"1"`.
    fn show(item: &Item) -> String {
        let bare = |s: String| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        match item.as_table_like() {
            Some(t) => format!("{{{}}}", t.iter().map(|(k, v)| format!("{k}={}", bare(v.to_string()))).collect::<Vec<_>>().join(",")),
            None => bare(item.to_string()),
        }
    }

    fn lines(needs: &Needs) -> Vec<String> {
        let mut out: Vec<String> = needs.lines.iter().map(|((t, k), (_, i))| format!("{} {k} {}", t.join("."), show(i))).collect();
        out.extend(needs.entries.iter().map(|(x, e)| format!("{x} += {e}")));
        out
    }

    #[test]
    fn a_naming_needs_what_its_crate_declares_for_what_compiles_it() {
        let doc: DocumentMut = concat!(
            "[dependencies]\n",
            "plain.workspace = true\n",
            "opt = { workspace = true, optional = true }\n",
            "both = \"1\"\n",
            "[dev-dependencies]\n",
            "opt.workspace = true\n",
            "probe = { workspace = true, features = [\"x\"] }\n",
            "[target.'cfg(unix)'.dependencies]\n",
            "both = \"1\"\n",
        )
        .parse()
        .unwrap();
        let read = |package: &str, gate: Gate| {
            let mut n = Needs::default();
            needs(&doc, package, &gate, &mut n);
            lines(&n)
        };
        let or = || Gate::TestsOr("test-utils".to_string());
        assert_eq!(read("plain", Gate::Lib), ["dependencies plain {workspace=true}"]);
        assert_eq!(read("plain", Gate::Tests), ["dev-dependencies plain {workspace=true}"], "made dev");
        assert_eq!(read("plain", or()), ["dependencies plain {workspace=true}"], "not optional: the library's line serves both");
        assert_eq!(
            read("opt", or()),
            ["dependencies opt {workspace=true,optional=true}", "dev-dependencies opt {workspace=true}", "test-utils += dep:opt"]
        );
        assert_eq!(read("opt", Gate::Feature("extra".into())), ["dependencies opt {workspace=true,optional=true}", "extra += dep:opt"]);
        assert_eq!(read("probe", Gate::Tests), ["dev-dependencies probe {workspace=true,features=[\"x\"]}"]);
        assert_eq!(read("both", Gate::Lib), ["dependencies both \"1\"", "target.cfg(unix).dependencies both \"1\""], "every target's");
        assert!(read("std", Gate::Lib).is_empty(), "a package not declared needs nothing");
    }

    #[test]
    fn two_crates_needs_of_one_line_merge_and_a_line_every_build_needs_is_turned_on_by_no_feature() {
        let parse = |s: &str| -> DocumentMut { s.parse().unwrap() };
        let first = parse("[dependencies]\ntokio = { workspace = true, optional = true, features = [\"fs\"] }\n");
        let second = parse("[dependencies]\ntokio = { workspace = true, features = [\"net\"] }\n");
        let mut plan = Plan::default();
        needs(&first, "tokio", &Gate::Feature("extra".into()), &mut plan.after);
        needs(&second, "tokio", &Gate::Lib, &mut plan.after);
        assert_eq!(lines(&plan.after), ["dependencies tokio {workspace=true,features=[\"fs\",\"net\"]}", "extra += dep:tokio"]);
        let mut doc = parse(concat!(
            "[package]\nname = \"t\"\n\n",
            "[features]\nextra = [\"dep:tokio\", \"tokio/rt\", \"gone/x\", \"other\"]\nother = []\n\n",
            "[dependencies]\ntokio = { workspace = true, optional = true }\n",
        ));
        let mut report = Vec::new();
        apply(&mut doc, "t", &plan, &[], &mut report);
        let want = concat!(
            "[package]\nname = \"t\"\n\n",
            "[features]\nextra = [\"tokio/rt\", \"other\"]\nother = []\n\n",
            "[dependencies]\ntokio = { workspace = true, features = [\"fs\", \"net\"] }\n",
        );
        assert_eq!(doc.to_string(), want);
        let said = [
            "t: dependencies tokio gains features fs, net",
            "t: dependencies tokio is no longer optional",
            "t: feature extra no longer turns on dep:tokio",
            "t: feature extra no longer turns on gone/x",
        ];
        assert_eq!(report, said);
    }

    #[test]
    fn an_entry_held_is_one_the_manifest_had_and_no_feature_a_file_moving_in_brings_wants() {
        let parse = |s: &str| -> DocumentMut { s.parse().unwrap() };
        let mut plan = Plan::default();
        // Needless, each: the code that needed it before needs it no more.
        let needless = [("tu", "k/tu"), ("tu", "k/x"), ("tu", "m/ts")];
        plan.before.entries.extend(needless.map(|(x, e)| (x.to_string(), e.to_string())));
        // A file moving in names tu, its crate's (number 1) feature turning on k's and m's.
        plan.features.push(("tu".to_string(), 1));
        let source = "[package]\nname = \"s\"\n[features]\ntu = [\"k/tu\", \"m/ts\"]\n[dependencies]\nk = {}\nm = {}\n";
        let was = [None, Some(parse(source))];
        let text = "[package]\nname = \"t\"\n[features]\ntu = [\"k/tu\", \"k/x\"]\n[dependencies]\nk = {}\nm = {}\n";
        let mut doc = parse(text);
        let mut report = Vec::new();
        let held = apply(&mut doc, "t", &plan, &was, &mut report);
        // k/tu, there and wanted, stays; m/ts, wanted, is written; k/x, there and wanted by none, alone is held.
        assert_eq!(held.turned_on, [TurnedOn::Entry("tu".to_string(), "k/x".to_string())]);
        assert_eq!(entries(&doc, "tu"), ["k/tu", "k/x", "m/ts"]);
        assert_eq!(report, ["t: feature tu turns on m/ts"]);
    }

    #[test]
    fn a_derive_is_read_where_it_is_written_in_a_derive_or_among_a_cfg_attrs_attributes() {
        let text = concat!(
            "#[derive(Debug, ts_rs::TS)]\nstruct A;\n",
            "#[cfg_attr(any(test, feature = \"x\"), derive(Clone, ts_rs :: TS), ts(export))]\nenum B {\n    V,\n}\n",
            "#[cfg_attr(test, ts(export))]\nstruct C;\n",
        );
        let file = SourceFile::parse(text, Edition::Edition2024).tree();
        let found = derives(&file);
        let read: Vec<(&str, &str, &str)> = found
            .iter()
            .map(|d| (d.path.as_str(), &text[d.at..d.at + d.path.split("::").next().unwrap().len()], &text[d.item.0..d.item.1]))
            .collect();
        let a = "#[derive(Debug, ts_rs::TS)]\nstruct A;";
        let b = "#[cfg_attr(any(test, feature = \"x\"), derive(Clone, ts_rs :: TS), ts(export))]\nenum B {\n    V,\n}";
        assert_eq!(read, [("Debug", "Debug", a), ("ts_rs::TS", "ts_rs", a), ("Clone", "Clone", b), ("ts_rs::TS", "ts_rs", b)]);
        let doc: DocumentMut = "[dependencies]\nts-rs = { workspace = true, optional = true }\nmine = { package = \"theirs\" }\n".parse().unwrap();
        assert_eq!(extern_package(&doc, "ts_rs").as_deref(), Some("ts-rs"));
        assert_eq!(extern_package(&doc, "mine").as_deref(), Some("theirs"), "a renamed key is the name in code");
        assert_eq!(extern_package(&doc, "theirs"), None);
    }

    #[test]
    fn a_need_the_move_left_is_met_again_where_its_crates_lines_went_or_a_head_names_it_now() {
        let run = |doc: &str, plan: &Plan| {
            let mut doc: DocumentMut = doc.parse().unwrap();
            let mut report = Vec::new();
            apply(&mut doc, "a", plan, &[], &mut report);
            (doc.to_string(), report)
        };
        let package = "[package]\nname = \"a\"\n\n";
        // The library's line goes with the file that needed it; the tests' need, as it was, is met by a dev line.
        let mut plan = Plan::default();
        tree_need("fix-p", 1, &Gate::Lib, None, &mut plan.before);
        tree_need("fix-p", 1, &Gate::Tests, None, &mut plan.before);
        tree_need("fix-p", 1, &Gate::Tests, None, &mut plan.after);
        let (text, report) = run(&format!("{package}[dependencies]\nfix-p.workspace = true\n"), &plan);
        assert_eq!(text, format!("{package}[dev-dependencies]\nfix-p.workspace = true\n"));
        assert_eq!(report, ["a: dependencies no longer lists fix-p", "a: dev-dependencies lists fix-p"]);
        // A feature of b's the library used, turned on by another crate, while only the tests named b: a head naming b
        // in the library now needs its line.
        let mut plan = Plan::default();
        tree_need("fix-b", 2, &Gate::Lib, Some("f"), &mut plan.before);
        tree_need("fix-b", 2, &Gate::Tests, None, &mut plan.before);
        tree_need("fix-b", 2, &Gate::Lib, Some("f"), &mut plan.after);
        tree_need("fix-b", 2, &Gate::Lib, None, &mut plan.after);
        tree_need("fix-b", 2, &Gate::Tests, None, &mut plan.after);
        let dev = "[dev-dependencies]\nfix-b.workspace = true\n";
        let (text, report) = run(&format!("{package}{dev}"), &plan);
        assert_eq!(text, format!("{package}[dependencies]\nfix-b = {{ workspace = true, features = [\"f\"] }}\n\n{dev}"));
        assert_eq!(report, ["a: dependencies lists fix-b"]);
        // The same feature, still turned on by another crate and named by no head: nothing is written.
        let mut plan = Plan::default();
        tree_need("fix-b", 2, &Gate::Lib, Some("f"), &mut plan.before);
        tree_need("fix-b", 2, &Gate::Lib, Some("f"), &mut plan.after);
        let (text, report) = run(&format!("{package}{dev}"), &plan);
        assert_eq!((text, report.len()), (format!("{package}{dev}"), 0));
    }

    #[test]
    fn a_tree_crates_naming_needs_a_line_by_what_compiles_it_and_the_named_items_feature() {
        let read = |gate: Gate, def: Option<&str>| {
            let mut n = Needs::default();
            tree_need("fix-d", 3, &gate, def, &mut n);
            lines(&n)
        };
        let or = || Gate::TestsOr("test-utils".to_string());
        assert_eq!(read(Gate::Lib, None), ["dependencies fix-d {workspace=true}"]);
        assert_eq!(read(Gate::Tests, None), ["dev-dependencies fix-d {workspace=true}"], "the tests' alone: a dev line");
        let helper = "dev-dependencies fix-d {workspace=true,features=[\"test-utils\"]}";
        assert_eq!(read(Gate::Tests, Some("test-utils")), [helper], "a helper: its feature on the dev line");
        let optional = "dependencies fix-d {workspace=true,optional=true}";
        let on = "test-utils += dep:fix-d";
        let head = [optional, "dev-dependencies fix-d {workspace=true}", on];
        assert_eq!(read(or(), None), head, "a helper: the line optional, its feature turning it on; a dev line");
        let from_helper = [optional, helper, on, "test-utils += fix-d/test-utils"];
        assert_eq!(read(or(), Some("test-utils")), from_helper, "a helper's helper: the entry, and the dev line for its own tests");
        assert_eq!(read(Gate::Feature("ts".into()), Some("ts")), [optional, "ts += dep:fix-d", "ts += fix-d/ts"]);
    }

    #[test]
    fn a_dotted_line_gaining_features_is_written_inline_with_its_comment() {
        let mut doc: DocumentMut = "[dev-dependencies]\n# Its comment.\nfix-d.workspace = true\nfix-e.workspace = true\n".parse().unwrap();
        let t = doc["dev-dependencies"].as_table_mut().unwrap();
        assert_eq!(widen_line(t, "fix-d", &tree_item(Some("test-utils"))), ["test-utils"]);
        assert!(widen_line(t, "fix-d", &tree_item(Some("test-utils"))).is_empty(), "a line with the features gains none");
        let want = "[dev-dependencies]\n# Its comment.\nfix-d = { workspace = true, features = [\"test-utils\"] }\nfix-e.workspace = true\n";
        assert_eq!(doc.to_string(), want);
    }

    #[test]
    fn a_table_the_move_makes_goes_where_the_order_puts_it() {
        let mut doc: DocumentMut = "[package]\nname = \"b\"\n\n[dependencies]\nx = \"1\"\n\n[lints]\nworkspace = true\n".parse().unwrap();
        table_at(&mut doc, &["features".to_string()]).insert("t", Item::Value(Value::Array(Array::new())));
        table_at(&mut doc, &["dev-dependencies".to_string()]).insert("y", workspace_line());
        let want = "[package]\nname = \"b\"\n\n[features]\nt = []\n\n[dependencies]\nx = \"1\"\n\n[dev-dependencies]\ny.workspace = true\n\n[lints]\nworkspace = true\n";
        assert_eq!(doc.to_string(), want);
    }
}
