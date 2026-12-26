//! The tree before and after the move: each file's crate and path, each module's crate after the move, and the path that
//! names a module from a crate. Module paths are mirrored: a file keeps its path below its crate's source folder, and a
//! module its names below the crate's root; only the crate changes. A whole file the rules place elsewhere
//! (`places.tsv`) is the exception: its module is named by its place, and the modules written in it go with it; so is
//! the piece the plan sends whole of a placed file its tests cut.
//!
//! A file the plan moves item by item, every unit of it to one crate, moves as a whole file: what holds no unit (its uses,
//! its tests) goes with what does. A file whose units part ways is cut ([`crate::cut`]): each crate they end in gets a
//! piece of it, in the same module there; the piece in the file's own crate keeps its path.
//!
//! A local item (one in a block, as a function's own types) goes with the item holding it ([`crate::units::Blocks`]),
//! the plan naming one elsewhere refused. The index gives the local items of one name in one module one symbol, the
//! module's own item of that name included: in a cut file each takes a symbol of its own, which crosses no crate
//! ([`Tree::split_locals`]).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use ra_ap_syntax::{AstNode, Edition, SourceFile, ast};

use crate::deletions::GONE;
use crate::edit::Lines;
use crate::index::{Index, Occ};
use crate::layout::{Layout, join};
use crate::plan::{Row, Unit};
use crate::syms::ModPath;
use crate::units::{Blocks, Helper, Units, test_helper, unit_defs, units};

/// A module after the move: its crate (its number in the layout) and its names below the crate's root.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Place {
    pub krate: usize,
    pub path: Vec<String>,
}

impl Place {
    pub fn parent(&self) -> Option<Place> {
        let n = self.path.len().checked_sub(1)?;
        Some(Place { krate: self.krate, path: self.path[..n].to_vec() })
    }
}

pub struct File {
    /// Its key in the tree: its path as read; a cut file's piece in another crate than the first piece's, that path and
    /// the crate's name (`path#crate`).
    pub key: String,
    /// Its path as read, from the workspace's root.
    pub path: String,
    pub text: String,
    /// Its crate before the move.
    pub krate: usize,
    /// Whether it is in its crate's library (else in a test, bench, example or binary of its package).
    pub lib: bool,
    /// The module it is the body of.
    pub module: Option<ModPath>,
    /// That module's names below its crate's root after the move.
    pub new_module: Option<Vec<String>>,
    /// Its crate and path after the move.
    pub to: usize,
    pub new_path: String,
    /// The bytes of its text it holds, in order: all of them (`None`), or a cut file's piece's.
    pub held: Option<Vec<(usize, usize)>>,
    /// Within them, the leaves of uses with braces it does not need, taken out of their braces.
    pub dropped: Vec<(usize, usize)>,
}

impl File {
    /// Whether it holds byte `at` of its text.
    pub fn holds(&self, at: usize) -> bool {
        let inside = |r: &[(usize, usize)]| r.iter().any(|&(s, e)| s <= at && at < e);
        self.held.as_ref().is_none_or(|h| inside(h)) && !inside(&self.dropped)
    }

    /// The impls in the text it holds, each read from its own parse; with `inherent`, those of no trait alone.
    pub fn impls_held(&self, inherent: bool) -> Vec<ast::Impl> {
        let syntax = SourceFile::parse(&self.text, Edition::Edition2024).tree();
        let held = |i: &ast::Impl| !(inherent && i.trait_().is_some()) && self.holds(i.syntax().text_range().start().into());
        syntax.syntax().descendants().filter_map(ast::Impl::cast).filter(held).collect()
    }

    /// The text it holds.
    pub fn held_text(&self) -> String {
        match &self.held {
            None => self.text.clone(),
            Some(h) => h.iter().map(|&(s, e)| &self.text[s..e]).collect(),
        }
    }
}

pub struct Tree {
    pub layout: Layout,
    pub index: Index,
    /// Every indexed file in the workspace, by its path as read.
    pub files: BTreeMap<String, File>,
    /// Each module's file: its body's, or the file its inline body is in.
    pub module_files: HashMap<ModPath, String>,
    /// Each module's symbol, and each item's by the module holding it and its name (the first defined, where two share
    /// one): a path the index reads nowhere, one written in a string, is resolved by these.
    pub module_syms: HashMap<ModPath, u32>,
    pub item_syms: HashMap<(ModPath, String), u32>,
    /// Each cut file's pieces, by its path as read: their keys, the first piece's first.
    pub cuts: BTreeMap<String, Vec<String>>,
    /// Each definition in a cut file: the key of the piece holding it (a local item's aside).
    pub cut_defs: HashMap<u32, String>,
    /// Each cut file's spans its deleted units held (the piece the plan never makes), by its path as read: a guard
    /// list's calls in them go with them ([`crate::named::lists`]).
    pub cut_gone: HashMap<String, Vec<(usize, usize)>>,
    /// The cut files' local items' symbols, their fields' and variants' too, one for each block declaring one
    /// ([`Tree::split_locals`]): no path outside its block names one, so it is in no crate a crossing reads
    /// ([`Tree::crate_before`]).
    pub local: HashSet<u32>,
    /// Each crate's tier, by its name after the renames (the spec's; none, no tiers).
    pub tiers: BTreeMap<String, usize>,
    /// The files the plan deletes whole, by their paths as read, and the files of the modules declared in them
    /// ([`crate::deletions`]): read as they stand, written nowhere, their declarations taken away.
    pub gone: BTreeSet<String>,
    /// The tests the test-moves table places, by file ([`crate::test_moves`]): the cut sends each where it says.
    pub test_moves: BTreeMap<String, Vec<crate::test_moves::Placed>>,
    /// The files cut by their tests alone: tests' files of their own, no unit of theirs moving
    /// ([`crate::traits::place_tests`]).
    pub tests_cut: BTreeSet<String>,
    /// The files the plan moves whole that are cut by their tests, to the crate the plan sends them to: their units and
    /// the tests staying with them go there, at the path a whole move gives.
    pub moved_cut: BTreeMap<String, String>,
    /// The pieces of tests alone joining their trait's tests' file, by key: that trait's file, and the name their
    /// modules take there ([`crate::traits::place_tests`]).
    pub tests_join: BTreeMap<String, (String, String)>,
    /// Those pieces' modules, by key: each module's own name and the name it takes in the trait's tests
    /// ([`crate::traits::joined_names`]).
    pub tests_modules: BTreeMap<String, Vec<(String, String)>>,
    /// The pieces of a trait's methods joining its first piece's file, by key: that first piece's key
    /// ([`crate::traits::join`]).
    pub trait_join: BTreeMap<String, String>,
    /// Whether a test-moves table is given: then it names every test of a file the move cuts ([`crate::test_moves::all`]).
    pub tests_named: bool,
    /// The files whose cut is refused, left as read: their refusal is said, so the stages after it pass over them.
    pub cut_refused: BTreeSet<String>,
    /// The files holding an owner's methods bound for its trait ([`crate::traits::files`]): one the plan moves whole is
    /// cut, as one whose tests part ways, so its methods' piece can take the trait's file.
    pub trait_files: BTreeSet<String>,
    /// The free items of pieces parted by their traits that another trait's piece names ([`crate::traits`]'s `part`):
    /// the visibility step makes them `pub`, as code in another module reads them.
    pub trait_shared: BTreeSet<u32>,
    /// The pieces holding a source's own items beside a trait's folder's mod.rs, by key: each one's module doc
    /// ([`crate::traits`]'s `own_apart`).
    pub stems: BTreeMap<String, String>,
}

/// The files the plan cuts, by path: the crate each unit it names goes to (none: deleted), by the unit's descriptors.
type Cuts = BTreeMap<String, BTreeMap<String, Option<String>>>;

/// The helpers of tests the plan names, by their files, each placed as a test the test-moves table moves.
type Helpers = Vec<(String, crate::test_moves::Placed)>;

/// A symbol's blocks declaring it in a cut file, by their bytes, each with the symbol its item takes.
type Declared = Vec<((usize, usize), u32)>;

/// The refusal of a plan moving local item `d` of file `path` to `to`, apart from the item holding it (going to `holder`).
fn apart(path: &str, d: &str, holder: &str, to: &str) -> String {
    format!("{path}#{d}: a local item goes with the item holding it, to {holder}; the plan moves it to {to}")
}

impl Tree {
    pub fn read(root: &Path, index: Index) -> Result<Tree, String> {
        let layout = Layout::read(root)?;
        let mut files = BTreeMap::new();
        for path in index.files.keys() {
            let Some(krate) = layout.crate_of_file(path) else { continue };
            let Ok(text) = std::fs::read_to_string(root.join(path)) else { continue };
            let k = &layout.crates[krate];
            let lib = path.starts_with(&format!("{}/", k.src)) && !k.is_binary_file(path);
            let module = if lib { index.file_module(path) } else { None };
            let new_module = module.as_ref().map(|m| m.path.clone());
            let (key, new_path) = (path.clone(), path.clone());
            let (to, held, dropped) = (krate, None, Vec::new());
            let file = File { key, path: path.clone(), text, krate, lib, module, new_module, to, new_path, held, dropped };
            files.insert(path.clone(), file);
        }
        let (mut module_files, mut module_syms, mut item_syms) = (HashMap::new(), HashMap::new(), HashMap::new());
        for (path, occs) in &index.files {
            for o in occs.iter().filter(|o| o.def) {
                let Some(sym) = index.sym(o.sym) else { continue };
                if let Some(m) = sym.module() {
                    module_files.entry(m.clone()).or_insert_with(|| path.clone());
                    module_syms.entry(m).or_insert(o.sym);
                } else if let Some(item) = sym.item() {
                    item_syms.entry(item).or_insert(o.sym);
                }
            }
        }
        let (cuts, cut_defs, cut_gone, tiers, local) = (BTreeMap::new(), HashMap::new(), HashMap::new(), BTreeMap::new(), HashSet::new());
        let gone = BTreeSet::new();
        let (test_moves, tests_cut, moved_cut, tests_join) = (BTreeMap::new(), BTreeSet::new(), BTreeMap::new(), BTreeMap::new());
        let (tests_named, cut_refused, trait_files, trait_join) = (false, BTreeSet::new(), BTreeSet::new(), BTreeMap::new());
        let (trait_shared, stems, tests_modules) = (BTreeSet::new(), BTreeMap::new(), BTreeMap::new());
        Ok(Tree {
            layout,
            index,
            files,
            module_files,
            module_syms,
            item_syms,
            cuts,
            cut_defs,
            cut_gone,
            tiers,
            local,
            gone,
            test_moves,
            tests_cut,
            moved_cut,
            tests_join,
            tests_modules,
            tests_named,
            cut_refused,
            trait_files,
            trait_join,
            trait_shared,
            stems,
        })
    }

    /// Each unit of the plan to its crate: a whole file keeps its path below the source folder of the crate it goes to,
    /// or takes the place the rules give it (`places`: by its path as read, its path below that folder); a cut file's
    /// pieces keep theirs. A file the plan places nowhere goes with the file declaring its module (a child, a `#[path]`
    /// test module).
    /// Returns the refusals of files it leaves as they were read (a cut's, a test move's), every one, for the run to say
    /// with the stages' after it: a dry run reads them all.
    pub fn place(&mut self, rows: &[Row], places: &BTreeMap<String, String>) -> Result<Vec<String>, String> {
        let (mut rows, mut cuts, helpers) = self.sort(rows)?;
        // A tests' module's helper the plan names goes as a test the test-moves table moves ([`Tree::sort`]).
        for (path, placed) in helpers {
            self.test_moves.entry(path).or_default().push(placed);
        }
        // The crates' roots losing every unit: a crate left with nothing else, its own staying or others' arriving under
        // its name after the renames, the move would empty, and it drops none.
        let roots: Vec<(String, usize)> = cuts
            .iter()
            .filter(|(_, named)| named.values().all(Option::is_none))
            .filter_map(|(p, _)| self.files.get(p).filter(|f| root_of(f)).map(|f| (p.clone(), f.krate)))
            .collect();
        // A file whose tests part ways ([`crate::test_moves`]) is cut by them, as one whose units part ways: one the
        // plan moves whole, its every unit going where the plan sends it. A file the plan moves whole holding trait
        // methods is cut the same way ([`Tree::trait_files`]). Refusals here are said with the cuts'.
        let tests_moving: BTreeSet<String> = self.test_moves.iter().filter(|(p, ts)| ts.iter().any(|t| t.moves) && !cuts.contains_key(*p)).map(|(p, _)| p.clone()).collect();
        let whole = |p: &String| rows.iter().any(|r| matches!(&r.unit, Unit::File(q) if q == p));
        let traits_moving: BTreeSet<String> = self.trait_files.iter().filter(|p| !cuts.contains_key(*p) && whole(p)).cloned().collect();
        let mut refused = Vec::new();
        for path in tests_moving.union(&traits_moving).cloned().collect::<Vec<_>>() {
            let Some(file) = self.files.get(&path) else {
                refused.push(format!("{path}: in the test moves, not in the index"));
                continue;
            };
            let Some(i) = rows.iter().position(|r| matches!(&r.unit, Unit::File(p) if *p == path)) else {
                // A file holding production code (units, a module's declarations) is cut as any other, it staying and
                // its tests going where the table says; only one of tests alone is cut by them ([`Tree::by_reach`]),
                // its items following its tests.
                let alone = self.tests_file(file) || !crate::units::holds_production(&file.text);
                cuts.insert(path.clone(), BTreeMap::new());
                if alone {
                    self.tests_cut.insert(path);
                }
                continue;
            };
            let Some(to) = rows[i].to.clone() else {
                let what = if tests_moving.contains(&path) { "a test moving" } else { "a trait's methods moving" };
                refused.push(format!("{path}: {what} out of a file the plan deletes; not built yet"));
                continue;
            };
            let Units { top, .. } = units(&self.index, &path, &file.text, &BTreeSet::new());
            cuts.insert(path.clone(), top.into_iter().map(|d| (d, Some(to.clone()))).collect());
            self.moved_cut.insert(path, to);
            rows.remove(i);
        }
        let rows = &rows;
        let mut elsewhere = Vec::new();
        for row in rows {
            let path = match &row.unit {
                Unit::File(path) => path,
                Unit::Item { file, descriptors } => return Err(format!("{file}#{descriptors}: items do not move yet")),
            };
            let file = self.files.get(path).ok_or_else(|| format!("{path}: in the plan, not in the index"))?;
            let from = &self.layout.crates[file.krate];
            if from.short != row.from {
                return Err(format!("{path}: the plan moves it from {}; it is in {}", row.from, from.short));
            }
            if !file.lib {
                return Err(format!("{path}: only a library's files move yet"));
            }
            // A file the plan deletes ([`crate::deletions`]) stays in the tree as read, written nowhere.
            let Some(to) = row.to.as_deref() else {
                if places.contains_key(path) {
                    return Err(format!("{path}: the rules place it, and the plan deletes it"));
                }
                self.gone.insert(path.clone());
                continue;
            };
            let rel = path.strip_prefix(&format!("{}/", from.src)).ok_or_else(|| format!("{path}: outside {}", from.src))?;
            let rel = rel.to_string();
            let to = match self.layout.by_short(to) {
                Some(i) => i,
                None => self.layout.add(to)?,
            };
            let (new_path, new_module) = match places.get(path) {
                None => (join(&self.layout.crates[to].src, &rel), None),
                Some(place) => {
                    if to == self.files[path].krate {
                        return Err(format!("{path}: placed within its own crate; not built yet"));
                    }
                    let module = module_of(place).map_err(|e| format!("{path}: {e}"))?;
                    (join(&self.layout.crates[to].src, place), Some(module))
                }
            };
            let file = self.files.get_mut(path).expect("found above");
            (file.to, file.new_path) = (to, new_path);
            if let Some(m) = new_module {
                file.new_module = Some(m);
                elsewhere.push(path.clone());
            }
        }
        for p in places.keys() {
            // A file the plan moves whole, cut by its tests: its piece the plan sends there takes the place.
            if let Some(to) = self.moved_cut.get(p) {
                if self.layout.by_short(to) == self.files.get(p).map(|f| f.krate) {
                    return Err(format!("{p}: placed within its own crate; not built yet"));
                }
                elsewhere.push(p.clone());
                continue;
            }
            if !rows.iter().any(|r| matches!(&r.unit, Unit::File(f) if f == p)) {
                return Err(format!("{p}: the rules place it; the plan moves it as no whole file"));
            }
        }
        // A placed file's module's modules in files of their own would need places of their own.
        for p in &elsewhere {
            let own = self.files[p].module.clone().expect("a library's file");
            let inside = |f: &File| {
                f.path != *p && f.module.as_ref().is_some_and(|m| m.package == own.package && m.path.starts_with(&own.path))
            };
            if let Some(f) = self.files.values().find(|f| inside(f)) {
                return Err(format!("{}: in {p}'s module, which the rules place elsewhere; not built yet", f.path));
            }
        }
        refused.extend(self.cut(&cuts, places).err());
        let placed: BTreeSet<&String> = rows.iter().filter_map(|r| if let Unit::File(p) = &r.unit { Some(p) } else { None }).collect();
        refused.extend(crate::deletions::follow_declarers(self, &placed).err());
        loop {
            let mut follow = Vec::new();
            for (path, f) in self.files.iter().filter(|(p, f)| f.lib && f.held.is_none() && !placed.contains(p)) {
                let declarer = f.module.as_ref().and_then(|m| self.declarer(m)).and_then(|d| self.files.get(d));
                if let Some(d) = declarer.filter(|d| d.to != f.to) {
                    follow.push((path.clone(), d.to));
                }
            }
            if follow.is_empty() {
                break;
            }
            for (path, to) in follow {
                let src = &self.layout.crates[self.files[&path].krate].src;
                let rel = path.strip_prefix(&format!("{src}/")).expect("a library's file is below its source folder");
                let new_path = join(&self.layout.crates[to].src, rel);
                let file = self.files.get_mut(&path).expect("read above");
                (file.to, file.new_path) = (to, new_path);
            }
        }
        // A place is free: no other module of the crate it goes to is there after the move.
        for p in &elsewhere {
            let f = &self.files[p];
            let own = f.module.as_ref().expect("a library's file");
            let at = Place { krate: f.to, path: f.new_module.clone().expect("placed") };
            if self.module_files.keys().any(|m| m != own && self.place_of(m).as_ref() == Some(&at)) {
                return Err(format!("{p}: {} has a module {} there", self.layout.crates[f.to].short, at.path.join("::")));
            }
        }
        for (root, k) in roots {
            let kept = self.files.values().any(|f| f.to == k && f.path != root && !self.gone.contains(&f.path));
            if !kept {
                refused.push(format!("{root}: the plan empties crate {}; dropping a crate is not built yet", self.layout.crates[k].short));
            }
        }
        Ok(refused)
    }

    /// The plan's rows, the item rows of a file whose every unit goes to one crate as that file's row; the files to
    /// cut, those whose units part ways (some stay, or they go to several crates); and the helpers of tests it names, test
    /// code no unit is ([`test_helper`]), each to be placed as a moving test is.
    /// A file whose rows name only such helpers is cut with no unit named, its every unit staying.
    fn sort(&self, rows: &[Row]) -> Result<(Vec<Row>, Cuts, Helpers), String> {
        let (mut out, mut cuts, mut helpers) = (Vec::new(), Cuts::new(), Helpers::new());
        // The rows naming no unit, every one: a round of the tables reads them all at once.
        let mut none = Vec::new();
        let mut items: BTreeMap<&String, Vec<(&String, &Row)>> = BTreeMap::new();
        for row in rows {
            match &row.unit {
                Unit::File(_) => out.push(row.clone()),
                Unit::Item { file, descriptors } => items.entry(file).or_default().push((descriptors, row)),
            }
        }
        for (path, named) in items {
            let file = self.files.get(path).ok_or_else(|| format!("{path}: in the plan, not in the index"))?;
            let ds: BTreeSet<&str> = named.iter().map(|(d, _)| d.as_str()).collect();
            let Units { top, local } = units(&self.index, path, &file.text, &ds);
            let (named, rest): (Vec<_>, Vec<_>) = named.into_iter().partition(|(d, _)| top.contains(*d) || local.contains(*d));
            for (d, r) in rest {
                let (modules, name) = match test_helper(&self.index, path, &file.text, d) {
                    Some(Helper::Placed(modules, name)) => (modules, name),
                    // A test's local item goes with its test: the row places nothing.
                    Some(Helper::Carried) => continue,
                    None => {
                        none.push(format!("{path}#{d}: in the plan, not a unit of the file the index reads"));
                        continue;
                    }
                };
                let Some(to) = r.to.clone() else {
                    none.push(format!("{path}#{d}: a test's helper the plan deletes; not built yet"));
                    continue;
                };
                helpers.push((path.clone(), crate::test_moves::Placed { modules, name, to, moves: true, methods: Vec::new() }));
            }
            if !none.is_empty() {
                continue;
            }
            if named.is_empty() {
                // A file whose rows name only its tests' helpers, holding units, is cut by them as any other, its
                // units staying: no file of tests alone ([`Tree::by_reach`]), which would send them after its tests.
                if (!top.is_empty() || !local.is_empty()) && helpers.iter().any(|(p, _)| p == path) {
                    cuts.insert(path.clone(), BTreeMap::new());
                }
                continue;
            }
            let short = &self.layout.crates[file.krate].short;
            if let Some((d, r)) = named.iter().find(|(_, r)| r.from != *short) {
                return Err(format!("{path}#{d}: the plan moves it from {}; it is in {short}", r.from));
            }
            // Where the file goes is its units' outside blocks: a local item goes with the item holding it. A file whose
            // every unit the plan deletes is deleted whole; one losing some is cut, its deleted units' piece made nowhere.
            let (inner, outer): (Vec<_>, Vec<_>) = named.iter().partition(|(d, _)| local.contains(*d));
            let to: BTreeSet<Option<&str>> = outer.iter().map(|(_, r)| r.to.as_deref()).collect();
            // A crate's root stays with its crate, and a file declaring a module's own file keeps declaring it: each
            // whose every unit the plan deletes loses them as a cut does.
            let deleted = to.len() == 1 && to.contains(&None);
            if to.len() != 1 || outer.len() < top.len() || (deleted && (root_of(file) || declares(&file.text))) {
                cuts.insert(path.clone(), named.iter().map(|(d, r)| (d.to_string(), r.to.clone())).collect());
                continue;
            }
            let first = outer[0].1;
            let whole = first.to.as_deref();
            if let Some((d, r)) = inner.iter().find(|(_, r)| r.to.as_deref() != whole) {
                return Err(apart(path, d, whole.unwrap_or("-"), r.to.as_deref().unwrap_or("-")));
            }
            out.push(Row { unit: Unit::File(path.clone()), from: first.from.clone(), to: first.to.clone(), why: first.why.clone() });
        }
        if !none.is_empty() {
            return Err(none.join("\n"));
        }
        Ok((out, cuts, helpers))
    }

    /// Cuts each file whose units part ways into its pieces, one per crate they end in: the piece in the file's own
    /// crate first (else the one holding the most units), keeping the file's path; each other at the file's path below
    /// its crate's source folder, in the same module there.
    /// Refused, every file's refusal on a line of its own: a dry run reads them all.
    fn cut(&mut self, cuts: &Cuts, places: &BTreeMap<String, String>) -> Result<(), String> {
        let mut refused = Vec::new();
        for (path, named) in cuts {
            if let Err(why) = self.cut_one(path, named, places, cuts) {
                self.cut_refused.insert(path.clone());
                refused.push(why);
            }
        }
        if !refused.is_empty() {
            return Err(refused.join("\n"));
        }
        Ok(())
    }

    /// Cuts one file into its pieces ([`Tree::cut`]); one refused stays as it was read, for the stages after this one.
    fn cut_one(
        &mut self,
        path: &str,
        named: &BTreeMap<String, Option<String>>,
        places: &BTreeMap<String, String>,
        cuts: &Cuts,
    ) -> Result<(), String> {
        if places.contains_key(path) && !self.moved_cut.contains_key(path) {
            return Err(format!("{path}: the rules place it, and the plan cuts it; not built yet"));
        }
        let file = self.files.remove(path).expect("read in sort");
        let cut = self.pieces_of(path, &file, named, cuts, places.get(path).map(String::as_str));
        if cut.is_err() {
            self.files.insert(path.to_string(), file);
        }
        cut
    }

    /// A file's pieces, made in the tree ([`Tree::cut_one`]); the one the plan moving the file whole sends to its
    /// crate at the place the rules give the file (`place`), if any ([`piece_path`]).
    fn pieces_of(
        &mut self,
        path: &str,
        file: &File,
        named: &BTreeMap<String, Option<String>>,
        cuts: &Cuts,
        place: Option<&str>,
    ) -> Result<(), String> {
        if !file.lib {
            return Err(format!("{path}: only a library's files are cut yet"));
        }
        let src = format!("{}/", self.layout.crates[file.krate].src);
        let rel = path.strip_prefix(&src).ok_or_else(|| format!("{path}: outside {src}"))?.to_string();
        let lines = Lines::new(&file.text);
        self.split_locals(path, &file.text, &lines);
        let ds: BTreeSet<&str> = named.keys().map(String::as_str).collect();
        // Where each chunk goes is its units' outside blocks; a local item the plan names is held to its below (of
        // a local item's descriptors and the module's own item's, the plan names the module's item).
        let defs = unit_defs(&self.index, path, &file.text, &ds);
        let top: BTreeSet<&str> = defs.iter().filter(|u| !u.local).map(|u| u.d).collect();
        let (mut units, mut locals) = (Vec::new(), Vec::new());
        for u in &defs {
            let d = u.d;
            let at = lines.offset(u.o.line, u.o.col).ok_or_else(|| format!("{path}#{d}: outside the file as read"))?;
            if u.local {
                locals.extend(named.get(d).filter(|_| !top.contains(d)).map(|short| (at, d, short)));
                continue;
            }
            let to = match named.get(d) {
                None => file.krate,
                Some(None) => GONE,
                Some(Some(short)) => match self.layout.by_short(short) {
                    Some(i) => i,
                    None => self.layout.add(short)?,
                },
            };
            units.push((at, to));
        }
        // Where what stays with the file goes: its crate, or where the plan moving it whole sends it.
        let home = match self.moved_cut.get(path) {
            Some(short) => match self.layout.by_short(short) {
                Some(i) => i,
                None => self.layout.add(short)?,
            },
            None => file.krate,
        };
        // The tests the test-moves table places go where it says, their helpers with them ([`crate::test_moves`]): a
        // staying one too where it names a crate, else its file's crate as read ([`test_crate`]).
        let within = file.module.as_ref().map_or(&[][..], |m| m.path.as_slice());
        let mut fixed = Vec::new();
        for t in self.test_moves.get(path).into_iter().flatten() {
            let at = crate::test_moves::at(&file.text, within, t).ok_or_else(|| format!("{path}: test {}: in the test moves, not in the file", t.name))?;
            let to = test_crate(t, file.krate, |s| self.layout.by_short(s)).map_err(|e| format!("{path}: {e}"))?;
            fixed.push((at, to));
        }
        // A test the table does not name is the table's to mend: refused by its name, every one.
        if self.tests_named {
            let named: BTreeSet<usize> = fixed.iter().map(|&(at, _)| at).collect();
            let missing: Vec<String> = crate::test_moves::all(&file.text)
                .into_iter()
                .filter(|(at, _)| !named.contains(at))
                .map(|(_, name)| format!("{path}: test {name}: not in the test moves"))
                .collect();
            if !missing.is_empty() {
                return Err(missing.join("\n"));
            }
        }
        // A file of tests alone: its items are each a unit of the index's, none the plan's; a test goes where the table
        // says (home where it says nothing), a helper with the tests reaching it.
        if self.tests_cut.contains(path) {
            self.by_reach(path, &file.text, &mut units, &fixed, file.krate)?;
        }
        // A macro holding no unit is cut as one of its callers' units (0.20's cuts): it is seen below its definition
        // alone, so it keeps its place there.
        let mut all = units.clone();
        for (name, start, end) in crate::cut::macro_rules(&file.text) {
            if units.iter().any(|&(at, _)| start <= at && at < end) {
                continue;
            }
            if let Some(to) = self.callers(path, file, (&name, start, end), &units, cuts)? {
                all.push((start, to));
            }
        }
        // A helper the plan names inside an item holding units (a testing module in an inline module) parts that item
        // as a unit does ([`crate::cut::chunks`]): the item would go whole with its units, taking it along.
        for &(at, k) in &fixed {
            if crate::cut::item_around(&file.text, at).is_some_and(|(s, e)| units.iter().any(|&(u, _)| s <= u && u < e)) {
                all.push((at, k));
            }
        }
        all.sort_unstable();
        let mut chunks = crate::cut::chunks(path, &file.text, &all)?;
        let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
        for &(_, k) in &units {
            *counts.entry(k).or_default() += 1;
        }
        // Each crate a placed test goes to has a piece; a file of tests alone keeps its home's.
        for &(_, k) in &fixed {
            counts.entry(k).or_default();
        }
        // A file cut holding no unit (its declarations, its tests and their helpers) keeps its home's piece: its module
        // stays, with what no placed test or helper takes away.
        if units.is_empty() && !self.tests_cut.contains(path) {
            counts.entry(home).or_default();
        }
        let crates = piece_crates(counts, home, root_of(file) || declares(&file.text));
        let all = self.index.files.get(path).map_or(&[][..], Vec::as_slice);
        let occs: Vec<(usize, &str)> = all
            .iter()
            .filter(|o| !o.def)
            .filter_map(|o| Some((lines.offset(o.line, o.col)?, self.index.names[o.sym as usize].as_str())))
            .collect();
        // What follows what it names goes after it: each name of the file's own definitions, and where that is (a
        // local item's aside: the block naming it holds it).
        let defined: HashMap<u32, usize> = all
            .iter()
            .filter(|o| o.def && !self.local.contains(&o.sym))
            .filter_map(|o| Some((o.sym, lines.offset(o.line, o.col)?)))
            .collect();
        let mut names: Vec<(usize, usize)> = all
            .iter()
            .filter(|o| !o.def)
            .filter_map(|o| Some((lines.offset(o.line, o.col)?, *defined.get(&o.sym)?)))
            .collect();
        // A format string's capture names an item of the file the index does not say it names: the one of that name
        // in the innermost module around the capture holding one (census 1: a test's `"{ANNOTATION_BEFORE}"` reached
        // its tests' module's const, which then went with another crate's test alone).
        names.extend(captured_defs(&file.text, &defined, |sym| self.index.names[sym as usize].as_str()));
        let known: Vec<(&str, Option<usize>)> =
            self.layout.crates.iter().map(|k| (k.short.as_str(), self.tiers.get(&k.short).copied())).collect();
        crate::cut::follow_fixed(path, &file.text, &mut chunks, crates[0], &names, &known, &fixed)?;
        for (at, d, short) in locals {
            let holder = crate::cut::goes_at(&chunks, at);
            let wanted = match short {
                None => Some(GONE),
                Some(short) => self.layout.by_short(short),
            };
            if holder.is_none() || holder != wanted.map(crate::cut::Goes::To) {
                let holder = match holder {
                    Some(crate::cut::Goes::To(GONE)) => "-",
                    Some(crate::cut::Goes::To(k)) => self.layout.crates[k].short.as_str(),
                    _ => "no one crate",
                };
                return Err(apart(path, d, holder, short.as_deref().unwrap_or("-")));
            }
        }
        let pieces = crate::cut::pieces(&file.text, &chunks, &occs, &crates);
        let left = crate::inner::allowed_dead_code(&file.text);
        let mut keys = Vec::new();
        for ((n, &to), crate::cut::Piece { held, dropped }) in crates.iter().enumerate().zip(pieces) {
            if to == GONE {
                self.cut_gone.entry(path.to_string()).or_default().extend(held);
                continue;
            }
            // Every piece has the file's head; one leaving its crate, less the dead code it allows.
            let held = if to == file.krate { held } else { crate::inner::less(held, &left) };
            let key = if n == 0 { path.to_string() } else { format!("{path}#{}", self.layout.crates[to].short) };
            let moved = place.filter(|_| to == home && self.moved_cut.contains_key(path));
            let src = &self.layout.crates[to].src;
            let (new_path, new_module) = piece_path(path, src, &rel, to == file.krate, moved).map_err(|e| format!("{path}: {e}"))?;
            let piece = File {
                key: key.clone(),
                path: path.to_string(),
                text: file.text.clone(),
                krate: file.krate,
                lib: true,
                module: file.module.clone(),
                new_module: new_module.or_else(|| file.new_module.clone()),
                to,
                new_path,
                held: Some(held),
                dropped,
            };
            self.files.insert(key.clone(), piece);
            keys.push(key);
        }
        // Each definition to the piece holding it (one every piece holds: the first's), a local item's aside.
        let defs = self.index.files.get(path).into_iter().flatten();
        for o in defs.filter(|o| o.def && self.index.sym(o.sym).is_some() && !self.local.contains(&o.sym)) {
            let Some(at) = lines.offset(o.line, o.col) else { continue };
            if let Some(key) = keys.iter().find(|k| self.files[*k].holds(at)) {
                self.cut_defs.insert(o.sym, key.clone());
            }
        }
        self.cuts.insert(path.to_string(), keys);
        Ok(())
    }

    /// The crates of a file of tests alone's units ([`Tree::tests_cut`]): a test (an item under a test attribute) to its
    /// place in `fixed`, else `home`; any other item with the tests reaching it, through the items naming it in the file,
    /// `home` where none does. Refused where those go to several crates: the item, and each test reaching it.
    fn by_reach(&self, path: &str, text: &str, units: &mut [(usize, usize)], fixed: &[(usize, usize)], home: usize) -> Result<(), String> {
        use ra_ap_syntax::AstNode;
        use ra_ap_syntax::ast::HasModuleItem;
        let syntax = ra_ap_syntax::SourceFile::parse(text, ra_ap_syntax::Edition::Edition2024).tree();
        let items: Vec<(usize, usize, bool)> = syntax
            .items()
            .map(|i| {
                let r = i.syntax().text_range();
                let test = ra_ap_syntax::ast::HasAttrs::attrs(&i).any(|a| crate::units::test_attr(&a));
                (usize::from(r.start()), usize::from(r.end()), test)
            })
            .collect();
        let of = |at: usize| items.iter().position(|&(s, e, _)| s <= at && at < e);
        let lines = Lines::new(text);
        let occs = self.index.files.get(path).map_or(&[][..], Vec::as_slice);
        let defined: HashMap<u32, usize> = occs.iter().filter(|o| o.def).filter_map(|o| Some((o.sym, lines.offset(o.line, o.col)?))).collect();
        // Who names whom: an item naming another of the file's.
        let mut named_by: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); items.len()];
        for o in occs.iter().filter(|o| !o.def) {
            let (Some(at), Some(&def)) = (lines.offset(o.line, o.col), defined.get(&o.sym)) else { continue };
            if let (Some(i), Some(j)) = (of(at), of(def))
                && i != j
            {
                named_by[j].insert(i);
            }
        }
        let place = |i: usize| -> Option<usize> {
            items[i].2.then(|| fixed.iter().find(|&&(at, _)| items[i].0 <= at && at < items[i].1).map_or(home, |&(_, k)| k))
        };
        let mut refused = Vec::new();
        for u in units.iter_mut() {
            let Some(i) = of(u.0) else { continue };
            if let Some(k) = place(i) {
                u.1 = k;
                continue;
            }
            // The tests reaching it, through the items naming it, over and over.
            let (mut seen, mut todo) = (BTreeSet::from([i]), vec![i]);
            while let Some(x) = todo.pop() {
                todo.extend(named_by[x].iter().copied().filter(|&y| seen.insert(y)));
            }
            let tests: Vec<usize> = seen.into_iter().filter(|&x| items[x].2).collect();
            let to: BTreeSet<usize> = tests.iter().filter_map(|&x| place(x)).collect();
            match to.len() {
                0 => u.1 = home,
                1 => u.1 = *to.first().expect("one"),
                _ => {
                    let line = lines.line_of(u.0) + 1;
                    let by = tests.iter().map(|&x| format!("line {} to {}", lines.line_of(items[x].0) + 1, place(x).map_or("?", |k| self.layout.crates[k].short.as_str()))).collect::<Vec<_>>().join(", ");
                    refused.push(format!("{path}: line {line}: a helper of tests going to several crates ({by}); copying it is not built yet"));
                }
            }
        }
        if !refused.is_empty() {
            return Err(refused.join("\n"));
        }
        Ok(())
    }

    /// The crate the units calling a cut file's macro go to: those of the file (its units, `units`) and those of the
    /// files of its module's modules, where it is seen; a file the plan cuts too by the unit holding each call, one it
    /// moves whole by its crate. None when nothing calls it; refused when they go to several crates, or a call is in an
    /// item holding no unit.
    fn callers(
        &self,
        path: &str,
        file: &File,
        (name, start, end): (&str, usize, usize),
        units: &[(usize, usize)],
        cuts: &Cuts,
    ) -> Result<Option<usize>, String> {
        let line = Lines::new(&file.text).line_of(start) + 1;
        let mut to = BTreeSet::new();
        // Each call by the units of the item holding it.
        let by_units = |from: &str, text: &str, calls: Vec<usize>, units: &[(usize, usize)]| -> Result<Vec<usize>, String> {
            let mut to = Vec::new();
            for at in calls {
                let (s, e) = crate::cut::item_around(text, at).ok_or_else(|| format!("{path}: line {line}: macro {name} called outside an item in {from}"))?;
                let here: Vec<usize> = units.iter().filter(|&&(u, _)| s <= u && u < e).map(|&(_, k)| k).collect();
                if here.is_empty() {
                    return Err(format!("{path}: line {line}: macro {name} called from an item holding no unit in {from}; not built yet"));
                }
                to.extend(here);
            }
            Ok(to)
        };
        let calls = crate::cut::macro_calls(&file.text, name).into_iter().filter(|&at| at < start || end <= at).collect();
        to.extend(by_units(path, &file.text, calls, units)?);
        let own = file.module.as_ref();
        let below = |f: &File| match (&f.module, own) {
            (Some(m), Some(o)) => m != o && m.package == o.package && m.path.starts_with(&o.path),
            _ => false,
        };
        let mut read = BTreeSet::new();
        for f in self.files.values().filter(|f| f.lib && f.path != path && below(f)) {
            // A cut file's pieces share its text: read once.
            if !read.insert(f.path.as_str()) {
                continue;
            }
            let calls = crate::cut::macro_calls(&f.text, name);
            if calls.is_empty() {
                continue;
            }
            let Some(named) = cuts.get(&f.path) else {
                to.insert(f.to);
                continue;
            };
            let ds: BTreeSet<&str> = named.keys().map(String::as_str).collect();
            let lines = Lines::new(&f.text);
            let mut its = Vec::new();
            for u in unit_defs(&self.index, &f.path, &f.text, &ds).iter().filter(|u| !u.local) {
                let Some(at) = lines.offset(u.o.line, u.o.col) else { continue };
                let k = match named.get(u.d) {
                    None => f.krate,
                    Some(None) => GONE,
                    Some(Some(short)) => self.layout.by_short(short).ok_or_else(|| {
                        format!("{path}: line {line}: macro {name} called from {}, whose units go to {short}, a crate not made yet; not built yet", f.path)
                    })?,
                };
                its.push((at, k));
            }
            to.extend(by_units(&f.path, &f.text, calls, &its)?);
        }
        match to.len() {
            0 => Ok(None),
            1 => Ok(to.first().copied()),
            _ => {
                let all = to.iter().map(|&k| self.layout.crates.get(k).map_or("?", |c| c.short.as_str())).collect::<Vec<_>>().join(", ");
                Err(format!("{path}: line {line}: a macro_rules called from units going to {all}; it cannot go to all"))
            }
        }
    }

    /// Gives each local item of a cut file a symbol of its own ([`Tree::local`]), one for each block declaring it: the
    /// index gives the local items of one name in one module one symbol, the module's own item of that name included.
    /// An occurrence of that symbol in a block declaring it is that block's item's (the innermost's), as Rust reads the
    /// name there; any other, the module's item's, which keeps the symbol.
    fn split_locals(&mut self, path: &str, text: &str, lines: &Lines) {
        let blocks = Blocks::read(text);
        let Some(occs) = self.index.files.get_mut(path) else { return };
        let mut declared: HashMap<u32, Declared> = HashMap::new();
        for (i, o) in occs.iter().enumerate() {
            if !o.def || self.index.syms[o.sym as usize].is_none() {
                continue;
            }
            let Some(block) = lines.offset(o.line, o.col).and_then(|at| blocks.block(at)) else { continue };
            let taken = declared.entry(o.sym).or_default();
            if taken.iter().any(|(b, _)| *b == block) {
                continue;
            }
            let n = u32::try_from(self.index.names.len()).expect("symbols numbered in a u32");
            self.index.names.push(self.index.names[o.sym as usize].clone());
            self.index.syms.push(self.index.syms[o.sym as usize].clone());
            self.index.defs.insert(n, (path.to_string(), i));
            self.local.insert(n);
            taken.push((block, n));
        }
        for o in occs.iter_mut() {
            let (Some(taken), Some(at)) = (declared.get(&o.sym), lines.offset(o.line, o.col)) else { continue };
            let inner = taken.iter().filter(|((s, e), _)| *s <= at && at < *e).min_by_key(|((s, e), _)| e - s);
            if let Some(&(_, n)) = inner {
                o.sym = n;
            }
        }
        // The module's item keeps the symbol, defined by its first definition left here; local items alone leave none.
        for &sym in declared.keys() {
            if self.index.defs.get(&sym).is_some_and(|(f, _)| f == path) {
                match occs.iter().position(|o| o.def && o.sym == sym) {
                    Some(i) => self.index.defs.insert(sym, (path.to_string(), i)),
                    None => self.index.defs.remove(&sym),
                };
            }
        }
    }

    /// Whether only tests compile a file: its module's declaration (`mod name;`) is under a test attribute, so its items
    /// are test code whatever their own attributes say.
    fn tests_file(&self, file: &File) -> bool {
        use ra_ap_syntax::AstNode;
        use ra_ap_syntax::ast::{HasAttrs, HasName, Module};
        let Some(m) = &file.module else { return false };
        let (Some(name), Some(parent)) = (m.path.last(), self.declarer(m).and_then(|k| self.files.get(k))) else { return false };
        let parsed = ra_ap_syntax::SourceFile::parse(&parent.text, ra_ap_syntax::Edition::Edition2024).tree();
        parsed.syntax().descendants().filter_map(Module::cast).any(|d| {
            d.item_list().is_none() && d.name().is_some_and(|n| n.text() == name.as_str()) && d.attrs().any(|a| crate::units::test_attr(&a))
        })
    }

    /// The file declaring a module: its nearest enclosing module's (an inline one's is the file it is written in).
    pub(crate) fn declarer(&self, m: &ModPath) -> Option<&String> {
        let mut path = m.path.clone();
        while path.pop().is_some() {
            if let Some(f) = self.module_files.get(&ModPath { package: m.package.clone(), path: path.clone() }) {
                return Some(f);
            }
        }
        None
    }

    pub fn crate_of_package(&self, package: &str) -> Option<usize> {
        self.layout.by_package(package)
    }

    /// A module a cut file holds inline (none for any other): the piece holding it whole, where its definition and all
    /// its items went (census 3: library.rs's testing, read by its tests' file from the piece its items went with), and
    /// with `false` the piece its definition went to where it is parted between pieces (census 3: follow.rs's testing).
    pub fn inline_piece(&self, m: &ModPath) -> Option<(&String, bool)> {
        let path = self.module_files.get(m)?;
        let inline = self.files.get(path).is_some_and(|f| f.module.as_ref() != Some(m)) && self.cuts.contains_key(path);
        let key = self.module_syms.get(m).and_then(|sym| self.cut_defs.get(sym)).filter(|_| inline)?;
        let defs = self.index.files.get(path).into_iter().flatten().filter(|o| o.def);
        let inside = |o: u32| self.index.sym(o).and_then(|s| s.home()).is_some_and(|h| h.package == m.package && h.path.starts_with(&m.path));
        // Its items' definitions in the file: none where its module is declared there alone (`pub mod home;`, which
        // the index may give as its definition) and its body is a file of its own.
        let pieces: Vec<Option<&String>> = defs.filter(|o| inside(o.sym)).map(|o| self.cut_defs.get(&o.sym)).collect();
        if pieces.is_empty() {
            return None;
        }
        let whole = pieces.iter().all(|k| k.is_none_or(|k| k == key));
        Some((key, whole))
    }

    /// Whether piece `key` holds a part of a module its cut file holds inline, parted between pieces: a definition of
    /// one of its items (census 3: playlists.rs's testing, its service gone up beside the stores left home).
    pub fn holds_part(&self, m: &ModPath, key: &str) -> bool {
        let Some(path) = self.module_files.get(m) else { return false };
        let inside = |o: u32| self.index.sym(o).and_then(|s| s.home()).is_some_and(|h| h.package == m.package && h.path.starts_with(&m.path));
        self.index.files.get(path).into_iter().flatten().filter(|o| o.def && inside(o.sym)).any(|o| self.cut_defs.get(&o.sym).is_some_and(|k| k == key))
    }

    /// Where a module of the tree is after the move: its names below its file's module follow that module's; one a cut
    /// file holds inline whole, its piece's ([`Tree::inline_piece`]).
    pub fn place_of(&self, m: &ModPath) -> Option<Place> {
        let path = self.module_files.get(m)?;
        let key = self.inline_piece(m).filter(|&(_, whole)| whole).map_or(path, |(k, _)| k);
        let file = self.files.get(key)?;
        let path = match (&file.module, &file.new_module) {
            (Some(was), Some(now)) if m.path.starts_with(&was.path) => {
                now.iter().chain(&m.path[was.path.len()..]).cloned().collect()
            }
            _ => m.path.clone(),
        };
        Some(Place { krate: file.to, path })
    }

    /// The crate a symbol's definition is in, before the move: its package's; none for a cut file's local item
    /// ([`Tree::local`]), which crosses no crate.
    pub fn crate_before(&self, sym: u32) -> Option<usize> {
        if self.local.contains(&sym) {
            return None;
        }
        self.crate_of_package(&self.index.sym(sym)?.package)
    }

    /// The crate a symbol's definition is in after the move: its file's (its piece's, in a cut file).
    pub fn crate_after(&self, sym: u32) -> Option<usize> {
        self.crate_before(sym)?;
        Some(self.files.get(self.def_key(sym)?)?.to)
    }

    /// The key of the file holding a symbol's definition: its piece's, in a cut file.
    pub fn def_key(&self, sym: u32) -> Option<&String> {
        self.cut_defs.get(&sym).or_else(|| self.index.defs.get(&sym).map(|(file, _)| file))
    }

    /// Where a definition in a cut file is after the move: its piece's module, or a module written in place below it.
    pub fn cut_place(&self, sym: u32) -> Option<Place> {
        self.place_in(self.cut_defs.get(&sym)?, sym)
    }

    /// Where a definition in the file of key `key` is after the move: its file's (its piece's) module, or a module written
    /// in place below it.
    pub fn place_in(&self, key: &str, sym: u32) -> Option<Place> {
        let file = self.files.get(key)?;
        let home = self.index.sym(sym)?.home()?;
        let rest = home.path.strip_prefix(file.module.as_ref()?.path.as_slice())?;
        let module = file.new_module.as_ref()?;
        // A piece of tests joining its trait's tests: each of its modules by the name it takes there, a testing one's
        // items through the trait's `testing`, its tests' module being private ([`crate::traits::tests_beside`]).
        if let (Some(names), [own, more @ ..]) = (self.tests_modules.get(key), rest)
            && let Some((_, named)) = names.iter().find(|(o, _)| o == own)
        {
            let tests = &module[..module.len() - 1];
            let (above, named) = match own == "testing" {
                true => (&tests[..tests.len() - 1], "testing".to_string()),
                false => (tests, named.clone()),
            };
            let path = above.iter().cloned().chain([named]).chain(more.iter().cloned()).collect();
            return Some(Place { krate: file.to, path });
        }
        Some(Place { krate: file.to, path: module.iter().chain(rest).cloned().collect() })
    }

    /// The file or piece of path `path` holding the span from line and column `from` to `to` (as a table of calls gives
    /// them, 1-based): its key and the span's byte offsets.
    pub fn span_held(&self, path: &str, from: (u32, u32), to: (u32, u32)) -> Option<(String, usize, usize)> {
        self.files.iter().filter(|(_, f)| f.path == path).find_map(|(key, f)| {
            let lines = Lines::new(&f.text);
            let (s, e) = (lines.offset(from.0, from.1)?, lines.offset(to.0, to.1)?);
            (s <= e && f.holds(s)).then(|| (key.clone(), s, e))
        })
    }

    /// A file's occurrences: those in the text it holds.
    pub fn occurrences(&self, file: &File) -> Vec<Occ> {
        let all = self.index.files.get(&file.path).map_or(&[][..], Vec::as_slice);
        if file.held.is_none() {
            return all.to_vec();
        }
        let lines = Lines::new(&file.text);
        all.iter().filter(|o| lines.offset(o.line, o.col).is_some_and(|at| file.holds(at))).copied().collect()
    }

    /// The path that names a module from code in crate `from` (`None`: from outside every library, as a test is).
    pub fn canonical(&self, to: &Place, from: Option<usize>) -> String {
        let head = if from == Some(to.krate) { "crate".to_string() } else { self.layout.crates[to.krate].lib.clone() };
        std::iter::once(head).chain(to.path.iter().cloned()).collect::<Vec<_>>().join("::")
    }
}

/// The crates a cut file's pieces go to (`counts`: its units by crate), the first keeping the file's path, its module
/// and what no unit holds (its declarations): home first, else the crate holding the most units; the deleted units'
/// last. A file losing every unit to the deletions keeps a piece at home, as does a crate's root and a file declaring
/// a module's own file (`keeps_home`) with no unit staying: its declarations stay with their crate, and the files they
/// declare follow no other crate's piece.
fn piece_crates(mut counts: BTreeMap<usize, usize>, home: usize, keeps_home: bool) -> Vec<usize> {
    if keeps_home || counts.keys().all(|&k| k == GONE) {
        counts.entry(home).or_default();
    }
    let mut crates: Vec<usize> = counts.keys().copied().collect();
    crates.sort_by_key(|k| (*k == GONE, *k != home, std::cmp::Reverse(counts[k]), *k));
    crates
}

/// The crate a test the test-moves table places goes to: the table's, a staying test's too (its file's crate after
/// the move, where the table names it); one the table gives none (a blank, or `b1b`), `home`: its file's crate as
/// read, as its file's other tests leave it.
fn test_crate(t: &crate::test_moves::Placed, home: usize, by_short: impl Fn(&str) -> Option<usize>) -> Result<usize, String> {
    if t.to.is_empty() {
        return Ok(home);
    }
    by_short(&t.to).ok_or_else(|| format!("test {} goes to {}, a crate not made yet; not built yet", t.name, t.to))
}

/// Where a cut file's piece lands, and the module it names there where that changes: a piece staying in the file's
/// crate (`stays`) at the file's path; the piece the plan moving the file whole sends to its crate (`src`, that
/// crate's source folder) at the place the rules give the file (`place`), its module named from it; any other at the
/// file's path below `src` (`rel`), in the same module.
fn piece_path(path: &str, src: &str, rel: &str, stays: bool, place: Option<&str>) -> Result<(String, Option<Vec<String>>), String> {
    match place {
        _ if stays => Ok((path.to_string(), None)),
        Some(p) => Ok((join(src, p), Some(module_of(p)?))),
        None => Ok((join(src, rel), None)),
    }
}

/// Whether a file is its crate's root (its module is the crate's own).
fn root_of(file: &File) -> bool {
    file.module.as_ref().is_some_and(|m| m.path.is_empty())
}

/// Whether a file's text declares a module whose own file is elsewhere (`mod name;`).
fn declares(text: &str) -> bool {
    use ra_ap_syntax::ast::HasModuleItem;
    let file = ra_ap_syntax::SourceFile::parse(text, ra_ap_syntax::Edition::Edition2024).tree();
    file.items().any(|i| matches!(i, ra_ap_syntax::ast::Item::Module(m) if m.item_list().is_none()))
}

/// The module a place names below its crate's root: its folders, then its file's name (a `mod.rs` names its folder).
pub(crate) fn module_of(place: &str) -> Result<Vec<String>, String> {
    let stem = place.strip_suffix(".rs").ok_or_else(|| format!("{place}: a place is a file of Rust"))?;
    let mut path: Vec<String> = stem.split('/').map(String::from).collect();
    if path.last().is_some_and(|n| n == "mod") {
        path.pop();
    }
    let name = |n: &String| {
        n.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    if path.is_empty() || path == ["lib"] || path == ["main"] || !path.iter().all(name) {
        return Err(format!("{place}: not a module's file below a source folder"));
    }
    Ok(path)
}

/// Each format capture of `text` with the definition it reads (its bytes, the definition's): of the file's own
/// definitions (`defined`, by symbol; `name` its symbol's text) one whose last name is the capture's, a const's or a
/// static's (`…/NAME.`), in the innermost inline module around the capture holding one, else the file's top. None where
/// no such definition is there, as a local's.
fn captured_defs<'a>(text: &str, defined: &HashMap<u32, usize>, name: impl Fn(u32) -> &'a str) -> Vec<(usize, usize)> {
    let caps = crate::paths::format_captures(text);
    if caps.is_empty() {
        return Vec::new();
    }
    let modules = crate::mods::inline_bodies(&SourceFile::parse(text, Edition::Edition2024).tree());
    // The innermost module body around `at`; the file's top as (0, len).
    let around = |at: usize| modules.iter().copied().filter(|&(s, e)| s <= at && at < e).min_by_key(|&(s, e)| e - s).unwrap_or((0, text.len()));
    let mut out = Vec::new();
    for (at, cap) in caps {
        let suffix = format!("/{cap}.");
        let named: Vec<usize> = defined.iter().filter(|(sym, _)| name(**sym).ends_with(&suffix)).map(|(_, &d)| d).collect();
        // From the capture's module outwards: the first holding a definition of the name directly.
        let mut scope = around(at);
        loop {
            if let Some(&d) = named.iter().find(|&&d| around(d) == scope) {
                out.push((at, d));
                break;
            }
            if scope == (0, text.len()) {
                break;
            }
            scope = around(scope.0.saturating_sub(1));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{GONE, module_of, piece_crates, piece_path, test_crate};

    #[test]
    fn a_place_names_its_module_by_its_folders_and_its_name() {
        assert_eq!(module_of("ids/served.rs"), Ok(vec!["ids".to_string(), "served".to_string()]));
        assert_eq!(module_of("wire/mod.rs"), Ok(vec!["wire".to_string()]));
        for bad in ["lib.rs", "mod.rs", "ids/served", "../x.rs", "/x.rs", "a-b.rs", "x//y.rs"] {
            assert!(module_of(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_cut_crate_root_keeps_its_home_piece_first_with_no_unit_staying() {
        let counts = |c: &[(usize, usize)]| c.iter().copied().collect::<BTreeMap<usize, usize>>();
        // A root whose two units go to crates 3 and 2: its declarations stay home, 5.
        assert_eq!(piece_crates(counts(&[(3, 1), (2, 1)]), 5, true), vec![5, 2, 3], "a root");
        assert_eq!(piece_crates(counts(&[(3, 1), (2, 2)]), 5, false), vec![2, 3], "a file declaring nothing goes");
        assert_eq!(piece_crates(counts(&[(3, 1), (5, 1)]), 5, true), vec![5, 3], "home holding a unit");
        assert_eq!(piece_crates(counts(&[(GONE, 2)]), 5, false), vec![5, GONE], "every unit deleted");
    }

    #[test]
    fn a_placed_files_piece_moved_whole_lands_at_its_place() {
        let (path, src) = ("crates/a/src/app/s_tests.rs", "crates/b/src");
        let at = |stays: bool, place: Option<&str>| piece_path(path, src, "app/s_tests.rs", stays, place);
        let placed = Ok(("crates/b/src/app/a_s_tests.rs".to_string(), Some(vec!["app".to_string(), "a_s_tests".to_string()])));
        assert_eq!(at(false, Some("app/a_s_tests.rs")), placed, "the piece the plan sends whole: at its place");
        assert_eq!(at(false, None), Ok(("crates/b/src/app/s_tests.rs".to_string(), None)), "unplaced");
        assert_eq!(at(true, None), Ok((path.to_string(), None)), "staying");
        assert!(at(false, Some("app/x.txt")).is_err(), "a place that is no file of Rust");
    }

    #[test]
    fn a_staying_test_goes_to_the_crate_the_table_says_else_its_files_home() {
        let placed = |to: &str, moves: bool| crate::test_moves::Placed {
            modules: vec!["a".into(), "tests".into()],
            name: "t".into(),
            to: to.into(),
            moves,
            methods: vec![],
        };
        let by_short = |s: &str| ["a", "b"].iter().position(|k| *k == s);
        assert_eq!(test_crate(&placed("b", false), 0, by_short), Ok(1), "staying, its file moved whole to b");
        assert_eq!(test_crate(&placed("b", true), 0, by_short), Ok(1), "moving to b");
        assert_eq!(test_crate(&placed("", false), 1, by_short), Ok(1), "no crate in the table: its file's as read");
        let said = "test t goes to c, a crate not made yet; not built yet".to_string();
        assert_eq!(test_crate(&placed("c", false), 0, by_short), Err(said));
    }
}
