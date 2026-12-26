//! The mover's one entry: a plan applied to a workspace (a copy of the tree: the mover changes it in place). In order:
//! the plan's units to their crates; the crates it makes; each file's paths, and the files named by their paths in
//! strings; the visibility the move needs; the module declarations; the files written, those the plan deletes
//! removed; the manifests.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::edit::Edits;
use crate::mods::{is_stub, join_stub};
use crate::index::Index;
use crate::tree::Tree;
use crate::vis::Widening;
use crate::{accessors, deletions, gate_lists, impls, imports, lifts, made, manifest, mods, named, outside, paths, plan, receiver, traits, vis};

/// What a move did, for its report.
#[derive(Debug, Default)]
pub struct Summary {
    /// Files moved: from, to.
    pub moved: Vec<(String, String)>,
    /// Files the move made.
    pub created: Vec<String>,
    pub widened: Vec<Widening>,
    /// A line per manifest change.
    pub manifests: Vec<String>,
    /// The accessors the hubs gained, for the ratchet: each one's crate, hub and field.
    pub accessors: Vec<(String, String, String)>,
    /// What the plan deleted: whole files (their modules' files with them), then items (`<file>#<descriptors>`).
    pub deleted: Vec<String>,
    /// The compiler's import fixes made in the files the move wrote ([`imports`]): each file, `added` or `dropped`, the
    /// import; and each round's counts, first errors and unused imports outside those files.
    pub imports: Vec<String>,
    /// The bare paths to a cut file left as written, its home piece keeping the path ([`named`]): each one's file and
    /// line, the cut file, the units cut away from it. A guard reading the file by its path reads the home piece only.
    pub kept: Vec<String>,
    /// The guard lists' lines naming a file that moved whole ([`named::lists`]): each list, the path, where it went.
    pub lists: Vec<String>,
    /// What the gate's lists need to follow the move (moves keep every list): their steps' arguments.
    pub gate_lists: gate_lists::GateLists,
    /// The crate-edges list's changes ([`crate::edges::follow`]): the list, gone or made, the edge; and the crate graph's
    /// levels and heaviest chain's share lowered ([`crate::edges::lower_levels`], [`crate::edges::lower_heaviest`]): the
    /// file, `LEVELS` or `HEAVIEST_PERCENT`, the count it was and is.
    pub edges: Vec<String>,
    /// The trait methods keeping their bodies in their hub's crate (`<name>_in_store`, [`traits`]), B1b's list to
    /// clear: each one's unit, once.
    pub in_store: Vec<String>,
}

/// The code-shape tool's tables a plan is read with: the crates renamed in the move, by their names after it
/// (`renames.tsv`), the whole files given another place than their own path in the crate they go to (`places.tsv`), and
/// what each crate the move makes holds (`new-crates.tsv`).
#[derive(Debug, Default)]
pub struct Rules {
    pub renames: String,
    pub places: String,
    pub crates: String,
    /// The server's spec, for the tiers its crates stand on (OWN-1's sentence); none, no tiers.
    pub spec: String,
    /// Each crate's owner handle, by its struct's unit (`handles.tsv`, [`crate::receiver`]); none, no receiver moves.
    pub handles: String,
    /// The call sites whose receivers become handles, and what each becomes (`calls.tsv`, [`crate::receiver`]).
    pub calls: String,
    /// The field holding each handle's hub (`hubs.tsv`, [`crate::accessors`]): its moved methods reach the hub through it.
    pub hubs: String,
    /// What the tool lifts to a free function (`lifts.tsv`: a unit, its crate, why): none bound for a handle.
    pub lifts: String,
    /// The call sites of those methods (`lifts-calls.tsv`, [`crate::lifts`]).
    pub lifts_calls: String,
    /// Each owner's methods on a hub, moved into its extension trait (`traits.tsv`: a method's unit, its trait, the
    /// owner's crate, the trait's file, why).
    pub traits: String,
    /// Their call sites (`trait-uses.tsv`: a file, the method name's span as the index gives it, the unit, `use` where
    /// the caller sees the trait, `in_store` where it does not, why).
    pub trait_uses: String,
    /// Where each test of a moved method goes (`test-moves.tsv`: a test's unit, its file, `stay`, `move` or `b1b`, the
    /// crate it goes to, the moved methods it calls, why).
    pub test_moves: String,
    /// B1a, the move's first half: each method bound for a handle stays where it is, and all else moves.
    pub hold_hubs: bool,
    /// The command the import fixes' check runs by ([`imports::fix`]): empty, `cargo`; `none`, no import fixes.
    pub check: String,
    /// Clippy's cognitive_complexity report of the tree before the move (`--complexity-report`: the gate's
    /// `.gate/complexity/server.json` at the base): where each listed function is, by which a cut file's name the list
    /// gives two pieces follows the piece holding it ([`gate_lists::scored`]). Empty: such a name stays as listed.
    pub complexity: String,
}

/// Applies `plan` (the code-shape tool's `target-units.tsv`) to the workspace at `root`, whose index (rust-analyzer's
/// SCIP of that same tree) is `index`.
pub fn apply(root: &Path, index: &Path, plan: &str) -> Result<Summary, String> {
    apply_ruled(root, index, plan, &Rules::default())
}

/// As [`apply`], the plan read with the rules' tables.
pub fn apply_ruled(root: &Path, index: &Path, plan: &str, rules: &Rules) -> Result<Summary, String> {
    let parsed = plan::parse(plan)?;
    let ruled = plan::places(&rules.places)?;
    let mut tree = Tree::read(root, Index::read(index)?)?;
    tree.layout.rename(&rules.renames)?;
    tree.tiers = crate::tiers::read(&rules.spec)?;
    // The crates' edges against the order before the move, for the list of them to follow it ([`crate::edges`]).
    let edges_before = crate::edges::against(root, &tree.tiers)?;
    tree.test_moves = crate::test_moves::read(&rules.test_moves)?;
    tree.tests_named = !rules.test_moves.trim().is_empty();
    // B1a: the methods bound for handles stay where they are, and the receivers, call sites and accessors wait for B1b.
    let rows = if rules.hold_hubs { crate::hold::rows(&tree, &parsed, &rules.handles, &rules.lifts)? } else { parsed };
    let (handles, calls, hubs) = if rules.hold_hubs { ("", "", "") } else { (&*rules.handles, &*rules.calls, &*rules.hubs) };
    // A trait's method still called in its hub's crate keeps its body there ([`traits`]): its plan row set aside.
    let staying = traits::staying(&rules.trait_uses)?;
    let kept = |r: &plan::Row| !matches!(&r.unit, plan::Unit::Item { file, descriptors } if staying.contains(&format!("{file}#{descriptors}")));
    let rows: Vec<plan::Row> = rows.into_iter().filter(kept).collect();
    // Refusals of what the stages leave as it was go on to the next stages, said with theirs before a file is
    // touched: a dry run reads them all. A stage refusing what the next ones need stops there, saying them all.
    tree.trait_files = traits::files(&tree, &rules.traits, &staying)?;
    let mut refused = tree.place(&rows, &ruled)?;
    // The pieces holding an owner's trait methods take its trait's file as their place, before any path is read.
    let trait_rows = traits::place(&mut tree, &rules.traits, &staying).map_err(|e| with(&refused, e))?;
    refused.extend(traits::place_tests(&mut tree, &trait_rows).err());
    let crates = plan::table(&rules.crates, "new crates").map_err(|e| with(&refused, e))?;
    let made = made::make(&tree.layout, root, &crates).map_err(|e| with(&refused, e))?;
    let receivers = receiver::plan(&tree, handles, calls).map_err(|e| with(&refused, e))?;
    let lifts = lifts::plan(&tree, &rules.lifts, &receivers.impls, &rules.lifts_calls).map_err(|e| with(&refused, e))?;
    // Text the stages copy (a trait's declarations, an accessor's type), filled once the paths change ([`Copies`]).
    let mut copies = crate::edit::Copies::default();
    let traits = traits::plan(&tree, &trait_rows, &lifts.methods, &rules.trait_uses, &mut copies).map_err(|e| with(&refused, e))?;
    // The fields the lifted bodies and the traits' bodies read, each through an accessor.
    let mut read = lifts.read.clone();
    for (hub, fields) in &traits.read {
        read.entry(*hub).or_default().extend(fields.clone());
    }
    let accessors = accessors::plan(&tree, hubs, &receivers.moved, &read, &mut copies).map_err(|e| with(&refused, e))?;
    refused.extend(impls::kept(&tree, &receivers.impls.iter().chain(&lifts.impls).chain(&traits.impls).cloned().collect()).err());
    // What compiles each file's code, read once: for the re-exports and the manifests.
    let reader = outside::Reader::new(&tree);
    // The re-exports the move takes away, read before any file's paths: a path through one reads its item where it is.
    let going = paths::going(&tree, &reader).map_err(|e| with(&refused, e))?;
    // Each item's re-exports and the private modules, for the paths reaching an item behind one ([`paths::Facades`]).
    let facades = paths::facades(&tree);
    // The bindings paths read through, before the move and after it, for a use its readers left ([`paths::Through`]).
    let through = paths::through(&tree);
    let arrivals = paths::arrivals(&tree);
    // The modules' declarations, whose gates a use read below its module takes ([`mods::decls`] parses every file).
    let decls = mods::decls(&tree);
    let mut edits: BTreeMap<String, Edits> = BTreeMap::new();
    let mut touched = BTreeMap::new();
    // A deleted file is written nowhere, so nothing of it is read for the move ([`deletions`]).
    for (path, file) in tree.files.iter().filter(|(path, _)| !tree.gone.contains(*path)) {
        // A file's paths refused leave it out: the others' are read, every refusal said at once.
        let t = match paths::prefixes(&tree, file, (&going, &facades, &through, &arrivals, &decls), &reader) {
            Ok(t) => t,
            Err(e) => {
                refused.push(e);
                continue;
            }
        };
        // A leaf's prefix in a use with braces changes with its use; another's here, with a renamed name after it.
        let alone = t.prefixes.iter().filter(|p| !p.in_use);
        let alone = alone.flat_map(|p| p.text.clone().map(|t| (p.start, p.end, t)).into_iter().chain(p.anchor.clone()));
        for (start, end, text) in alone.chain(t.uses.iter().flat_map(|u| u.edits.iter().cloned())) {
            edits.entry(path.clone()).or_default().replace(start, end, text);
        }
        for (at, text) in &t.inserts {
            edits.entry(path.clone()).or_default().insert(*at, text.clone());
        }
        touched.insert(path.clone(), t);
    }
    // A trait's import for its method's call names the trait's crate, as a path's module does ([`traits::plan`]).
    for (key, site, place) in &traits.uses {
        if let Some(t) = touched.get_mut(key) {
            t.prefixes.push(paths::Prefix::inserted(*site, place.clone()));
        }
    }
    // The receivers becoming handles, and the call sites reaching them; the lifted methods, and theirs; the traits.
    // Each writes its bytes whole: one over a path takes the place of the path's prefix changed above (one path, one
    // edit, the item's own).
    copies.make(|key, s, e| {
        let text = &tree.files[key].text;
        edits.get(key).map_or_else(|| Ok(text[s..e].to_string()), |x| x.within(text, s, e))
    })?;
    let mut written: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();
    for (key, list) in receivers.edits.iter().chain(&accessors.edits).chain(&lifts.edits).chain(&traits.edits) {
        for (start, end, text) in list {
            edits.entry(key.clone()).or_default().over(*start, *end, copies.fill(text));
            written.entry(key.clone()).or_default().push((*start, *end));
        }
    }
    // A hub's field kept private behind its accessor, read by other moved code no stage wrote: it reads the accessor too.
    let kept: BTreeSet<u32> = [&accessors.fields, &lifts.fields, &traits.fields].into_iter().flatten().copied().collect();
    for (key, list) in accessors::reads_outside(&tree, &kept, &written).map_err(|e| with(&refused, e))? {
        for (start, end, text) in list {
            edits.entry(key.clone()).or_default().replace(start, end, text);
        }
    }
    // A string naming a file that moves whole names it where it goes; a path written from a file's folder or its
    // crate's leads where it led.
    let mut moves = named::moving(&tree, &reader);
    moves.trait_fns = named::trait_fns(&tree, trait_rows.keys().copied());
    let mut kept = named::Kept::new();
    for (key, file) in tree.files.iter().filter(|(key, _)| !tree.gone.contains(*key)) {
        let dirs = (tree.layout.crates[file.krate].dir.as_str(), tree.layout.crates[file.to].dir.as_str());
        let named = named::changes(file, &moves, &mut kept).and_then(|n| Ok(n.into_iter().chain(named::written(file, &moves, dirs, &mut kept)?)));
        let named = match named {
            Ok(n) => n,
            Err(e) => {
                refused.push(e);
                continue;
            }
        };
        for (start, end, text) in named {
            edits.entry(key.clone()).or_default().replace(start, end, text);
        }
    }
    // A cut file's piece leaves out what it does not hold.
    for (key, file) in &tree.files {
        let Some(held) = &file.held else { continue };
        let mut at = 0;
        for &(s, e) in held.iter().chain([(file.text.len(), file.text.len())].iter()) {
            if s > at {
                edits.entry(key.clone()).or_default().replace(at, s, "");
            }
            at = at.max(e);
        }
    }
    if !refused.is_empty() {
        return Err(refused.join("\n"));
    }
    // A crate naming one above it, which depends on it, is refused before any file is written.
    manifest::cycles(&tree, &reader, &touched)?;
    let mut needed = vis::needed(&tree, &touched);
    for place in &traits.modules {
        needed.add_modules(place);
    }
    // A hub's field read through its accessor stays private; a trait's method is as public as its trait.
    for set in [&mut needed.items, &mut needed.in_crate] {
        set.retain(|s| ![&accessors.fields, &lifts.fields, &traits.fields, &traits.methods].iter().any(|kept| kept.contains(s)));
    }
    // A free item of a piece parted by its traits that another trait's file names is seen from there ([`Tree::trait_shared`]).
    needed.items.extend(tree.trait_shared.iter().copied());
    vis::reach(&tree, &mut needed, &traits.methods);
    let mut summary = Summary { gate_lists: gate_lists::follow(&tree, &gate_lists::scored(&rules.complexity)), accessors: accessors.made.clone(), in_store: staying.iter().cloned().collect(), kept, ..Summary::default() };
    vis::widen_items(&tree, &needed, &mut edits, &mut summary.widened)?;
    // What compiles the code after the move: its tests' gates another crate's tests read opened.
    let mut opened = outside::Reader::new(&tree);
    opened.open_ts(vis::open_ts(&tree, &reader, &mut edits, &mut summary.widened)?);
    opened.open(vis::open_gates(&tree, &needed, &mut edits, &mut summary.widened)?);
    // The stems an item of which code of their crate past the trait's folder reads, widened or public already
    // ([`vis::Needed::past`]), or another crate, or another trait's file ([`Tree::trait_shared`], in `needed.items`).
    let past: std::collections::BTreeSet<String> = (tree.cut_defs.iter())
        .filter(|(sym, key)| tree.stems.contains_key(*key) && (needed.past.contains(sym) || needed.items.contains(sym)))
        .map(|(_, key)| key.clone())
        .collect();
    let mut created = mods::redeclare(&tree, &needed.modules, &past, &mut edits, &mut summary.widened)?;
    // A made crate's library starts with what it holds, before the modules declared in it; its manifest is made with it.
    for (lib, doc) in &made.docs {
        let decls = created.remove(lib).unwrap_or_default();
        created.insert(lib.clone(), format!("{doc}{decls}"));
    }
    created.extend(made.files.clone());
    let trait_files: std::collections::BTreeSet<&str> = trait_rows.values().map(|r| r.file.as_str()).collect();
    let (joins, into) = places(root, &tree, &created, &trait_files)?;
    // A trait's file where it lands: the table's path, or the folder's mod.rs a trait of several sources is made in.
    let at_trait = |p: &str| trait_files.contains(p) || p.strip_suffix("/mod.rs").is_some_and(|d| trait_files.contains(format!("{d}.rs").as_str()));
    let text = |key: &String| -> Result<String, String> {
        let file = &tree.files[key];
        let t = edits.get(key).map_or(Ok(file.text.clone()), |e| e.apply(&file.text).map_err(|e| format!("{key}: {e}")))?;
        // A trait's first piece holding several impls of its methods makes them one ([`traits::one_impl`]).
        let t = if traits.several.contains(key) { traits::one_impl(&t) } else { t };
        // A lifted member beside members staying methods leaves their impl ([`lifts::lifted_out`]).
        let t = lifts.parted.get(key).map_or_else(|| t.clone(), |names| lifts::lifted_out(&t, names));
        // A piece starts where its first chunk does: after the blank lines that chunk opens with.
        let t = if file.held.is_some() { t.trim_start_matches('\n').to_string() } else { t };
        // A source's own items beside its trait's mod.rs open with what they are ([`traits`]'s `own_apart`).
        Ok(match tree.stems.get(key) {
            // Its uses right below its doc, as a made file's; a blank line before anything else; one line's end.
            Some(doc) => format!("{doc}{}{}\n", if t.starts_with("use ") { "" } else { "\n" }, t.trim_end()),
            None => t,
        })
    };
    // Every text is made before a file is touched; then the files that move leave their places, and each text is
    // written where it lands (a file may land where another left).
    let mut landing = BTreeMap::new();
    let mut tests_files = BTreeMap::new();
    // A piece of tests alone joining its trait's tests: its modules, by its file's name, found by the tests' file they
    // land in ([`traits::place_tests`]).
    let mut joined: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut late: Vec<String> = Vec::new();
    for (key, (_, name)) in &tree.tests_join {
        let file = &tree.files[key];
        let m = file.module.as_ref().ok_or_else(|| format!("{key}: a tests' piece of no module"))?;
        let hub = tree.canonical(&crate::tree::Place { krate: file.krate, path: m.path.clone() }, Some(file.to));
        match text(key) {
            Ok(t) => joined.entry(file.new_path.clone()).or_default().extend(traits::tests_named(&t, &file.text, name, &hub)),
            Err(e) => late.push(e),
        }
    }
    // A trait's other pieces join its first's ([`traits::join`]); a trait's file of one piece is joined too, so a use
    // binding a name it defines goes (an import of its own trait, made for a call its free items hold).
    let with_others = |key: &String, t: String| -> Result<String, String> {
        let keys: Vec<&String> = std::iter::once(key).chain(tree.trait_join.iter().filter(|(_, home)| *home == key).map(|(k, _)| k)).collect();
        let others = keys[1..].iter().map(|k| text(k)).collect::<Result<Vec<_>, _>>()?;
        // Each piece's tests' modules written in place by its source's stem, where two or more hold some.
        let sources: Vec<(String, Vec<String>)> = keys
            .iter()
            .map(|k| &tree.files[*k])
            .map(|f| (tree.layout.crates[f.krate].short.clone(), f.module.as_ref().map(|m| m.path.clone()).unwrap_or_default()))
            .collect();
        let stems = traits::stem_names(&sources);
        let pieces: Vec<(String, String)> = stems.iter().cloned().zip(std::iter::once(t).chain(others)).collect();
        let mut texts = traits::tests_by_source(&pieces).map_err(|e| format!("{key}: {e}"))?.into_iter();
        let t = texts.next().unwrap_or_default();
        let others: Vec<String> = texts.collect();
        let file = &tree.files[key];
        let home = at_trait(&file.new_path);
        // The paths naming the joined file's module: from its crate, and from any other.
        let place = file.new_module.clone().map(|path| crate::tree::Place { krate: file.to, path });
        let here: Vec<String> = place.iter().flat_map(|p| [tree.canonical(p, Some(file.to)), tree.canonical(p, None)]).collect();
        // A refusal names the trait's file and the pieces joining in it.
        let named = |e: String| format!("{} ({}): {e}", file.new_path, keys.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(", "));
        let t = if others.is_empty() && !home { t } else { traits::join(&t, &others, &here).map_err(named)? };
        // Its tests staying in it, its sources' testing modules named apart are reached through one `testing`.
        let beside = file.held.is_some() && home && traits::tests_place(&file.new_path).is_some();
        Ok(if beside || keys.len() < 2 { t } else { traits::with_testing(&t, &stems) })
    };
    let added: std::collections::BTreeSet<&String> = into.values().collect();
    let written_whole = |path: &&String| !tree.gone.contains(*path) && !tree.tests_join.contains_key(*path) && !tree.trait_join.contains_key(*path);
    // A refusal of one file is gathered and the rest goes on: all are said before any file is touched.
    for (path, file) in tree.files.iter().filter(|(path, _)| written_whole(path) && !added.contains(*path)) {
        let mut one = || -> Result<(), String> {
            match joins.get(&file.new_path) {
                Some((_, stub)) if stub == path => {}
                Some((full, stub)) => {
                    landing.insert(file.new_path.clone(), join_stub(&text(full)?, &text(stub)?));
                }
                None => {
                    let t = text(path)?;
                    let t = if file.to == file.krate { t } else { with_allows(&tree, file, &t) };
                    let t = with_others(path, t)?;
                    // A trait's piece landing in its trait's file already there is added to it ([`traits::into_existing`]).
                    let t = match into.get(path) {
                        Some(piece) => traits::into_existing(&t, &with_others(piece, text(piece)?)?).map_err(|e| format!("{path}: {piece}: {e}"))?,
                        None => t,
                    };
                    // A trait file's piece holding tests: they land beside it ([`traits::tests_beside`]).
                    let hub = file.module.as_ref().filter(|_| file.held.is_some() && at_trait(&file.new_path));
                    if let (Some(m), Some((tests_path, module, folder))) = (hub, traits::tests_place(&file.new_path)) {
                        let hub = tree.canonical(&crate::tree::Place { krate: file.krate, path: m.path.clone() }, Some(file.to));
                        let named = if folder { file.new_path.rsplit_once('/').map_or("", |(d, _)| d) } else { &file.new_path[..] };
                        let stem = named.trim_end_matches(".rs").rsplit('/').next().unwrap_or_default();
                        let more = joined.remove(&tests_path).unwrap_or_default();
                        let beside = traits::tests_beside(&t, stem, (&module, folder), &hub, &more);
                        let beside = beside.map_err(|e| format!("{}: {e}", file.new_path))?;
                        if let Some((rest, tests)) = beside {
                            if let Some(there) = folder.then(|| traits::tests_taken(&tree, &t, &tests_path)).flatten() {
                                return Err(format!("{}: its tests would be {tests_path}, and {there}; refused", file.new_path));
                            }
                            landing.insert(file.new_path.clone(), rest);
                            tests_files.insert(tests_path, (file.new_path.clone(), tests));
                            return Ok(());
                        }
                    }
                    if file.new_path != *path || t != file.text {
                        landing.insert(file.new_path.clone(), t);
                    }
                }
            }
            Ok(())
        };
        if let Err(e) = one() {
            late.push(e);
        }
    }
    late.extend(joined.keys().map(|tests_file| format!("{tests_file}: tests join it, and no piece of their trait is written; not built yet")));
    // A module declared where a use binds its name clashes, whichever stage wrote either ([`traits::declared_and_used`]).
    for (path, text) in landing.iter().chain(&created).filter(|(p, _)| p.ends_with(".rs")) {
        let ns = |segs: &[String]| traits::leaf_ns(&tree.index, segs);
        late.extend(traits::declared_and_used(text, &ns).into_iter().map(|name| format!("{path}: {name} is bound by a use and declared a module; refused")));
    }
    if !late.is_empty() {
        return Err(late.join("\n"));
    }
    let mut left = std::collections::BTreeSet::new();
    for file in tree.files.values().filter(|f| f.new_path != f.path) {
        if left.insert(&file.path) {
            std::fs::remove_file(root.join(&file.path)).map_err(|e| format!("{}: {e}", file.path))?;
        }
        summary.moved.push((file.path.clone(), file.new_path.clone()));
    }
    // A deleted file leaves its place, as one moving does ([`deletions`]).
    for path in &tree.gone {
        std::fs::remove_file(root.join(path)).map_err(|e| format!("{path}: {e}"))?;
        summary.deleted.push(path.clone());
    }
    summary.deleted.extend(deletions::items(&rows, &tree));
    // A string naming a test moved beside its trait's file names the tests' file ([`named::beside`]).
    named::beside(&mut landing, &tests_files);
    // And the gate's lists' moves name it there too.
    summary.gate_lists.beside(&tests_files, &landing);
    named::beside(&mut created, &tests_files);
    created.extend(tests_files.into_iter().map(|(path, (_, text))| (path, text)));
    // A macro's callers written beyond its reach read it by path ([`crate::macros`]).
    let mut code: BTreeMap<String, String> =
        landing.iter().chain(&created).filter(|(p, _)| p.ends_with(".rs")).map(|(p, t)| (p.clone(), t.clone())).collect();
    crate::macros::by_path(&tree.layout, &mut code);
    for (path, text) in code {
        if let Some(t) = landing.get_mut(&path).or(created.get_mut(&path)) {
            *t = text;
        }
    }
    for (path, text) in landing.iter().chain(&created) {
        write(root, path, text)?;
    }
    if let Some(text) = &made.root {
        write(root, "Cargo.toml", text)?;
    }
    summary.lists = named::lists(root, &moves)?;
    summary.created.extend(created.into_keys());
    summary.manifests = made.listed.iter().map(|p| format!("workspace: lists {p}")).collect();
    summary.manifests.extend(manifest::update(&tree, &reader, &opened, &touched)?);
    // The imports the index cannot settle, by the compiler's fixes in the files the move wrote.
    let written = landing.keys().chain(&summary.created).cloned().collect();
    summary.imports = imports::fix(root, &written, &rules.check)?;
    // The lists of the crates' graph, by the manifests as the import fixes leave them.
    summary.edges = crate::edges::follow(root, &edges_before, &crate::edges::against(root, &tree.tiers)?)?;
    // The crate graph's levels, lowered where the move lowered them ([`crate::edges::lower_levels`]).
    if let Some(levels) = crate::edges::levels(root)? {
        summary.edges.extend(crate::edges::lower_levels(root, levels)?);
    }
    // Its heaviest chain's share, as the crate graph's test measures it ([`crate::edges::lower_heaviest`]).
    summary.edges.extend(crate::edges::lower_heaviest(root)?);
    Ok(summary)
}

/// Where two files would be at one path after the move: a file and its module's stub join (the file, the stub), the
/// stub's items going into the file; a trait's piece landing in its trait's file (`trait_files`) already there is added
/// to it (the file, the piece: [`traits::into_existing`]); any other two are refused, as is a file landing where one
/// the mover does not read stays, and a file the move makes where any stays or lands (one may be made where a file
/// leaves).
fn places(root: &Path, tree: &Tree, created: &BTreeMap<String, String>, trait_files: &std::collections::BTreeSet<&str>) -> Result<(Joins, BTreeMap<String, String>), String> {
    let mut at: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for f in tree.files.values().filter(|f| !tree.tests_join.contains_key(&f.key) && !tree.trait_join.contains_key(&f.key)) {
        at.entry(f.new_path.as_str()).or_default().push(f.key.as_str());
    }
    let (mut joins, mut into) = (BTreeMap::new(), BTreeMap::new());
    let mut refused = Vec::new();
    for (path, there) in &at {
        let stub = |p: &str| is_stub(&tree.files[p].held_text());
        match there[..] {
            [one] if one != *path && root.join(path).exists() && !tree.files.contains_key(*path) => refused.push(format!("{path}: already there")),
            [_] => {}
            [x, y] if stub(x) != stub(y) => {
                let (full, stub) = if stub(y) { (x, y) } else { (y, x) };
                joins.insert(path.to_string(), (full.to_string(), stub.to_string()));
            }
            [x, y] if !stub(x) && !stub(y) && (x == *path || y == *path) && trait_files.contains(path) => {
                let (file, piece) = if x == *path { (x, y) } else { (y, x) };
                into.insert(file.to_string(), piece.to_string());
            }
            [x, y] if !stub(x) && !stub(y) && (x == *path || y == *path) => refused.push(format!("{path}: already there")),
            _ => refused.push(format!("{path}: {} files would be there ({})", there.len(), there.join(", "))),
        }
    }
    for path in created.keys() {
        let leaves = tree.files.values().any(|f| f.path == *path && f.new_path != *path);
        if at.contains_key(path.as_str()) || (root.join(path).exists() && !leaves) {
            refused.push(format!("{path}: already there"));
        }
    }
    if !refused.is_empty() {
        return Err(refused.join("\n"));
    }
    Ok((joins, into))
}

/// A file and its module's stub, joining at one path after the move: by the path, the file's key and the stub's.
type Joins = BTreeMap<String, (String, String)>;

/// The refusals gathered so far, and a stage's stopping the run ([`apply_ruled`]).
fn with(refused: &[String], last: String) -> String {
    refused.iter().cloned().chain([last]).collect::<Vec<_>>().join("\n")
}

fn write(root: &Path, path: &str, text: &str) -> Result<(), String> {
    let full = root.join(path);
    if let Some(dir) = full.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{path}: {e}"))?;
    }
    std::fs::write(&full, text).map_err(|e| format!("{path}: {e}"))
}

/// A file's text landing in another crate (`text`, of `file`), with the lints its source's modules above it allow
/// (each one's `#![allow(..)]`, its line as written): the reason they gave holds for the code that leaves, which a module
/// there does not allow. Written after its doc, each once. Dead code they allow is not
/// ([`crate::inner::allowed_dead_code`]): the compile there says what is dead.
fn with_allows(tree: &crate::tree::Tree, file: &crate::tree::File, text: &str) -> String {
    use ra_ap_syntax::ast::HasAttrs;
    use ra_ap_syntax::{AstNode, Edition, SourceFile};
    let Some(module) = &file.module else { return text.to_string() };
    let mut lines: Vec<String> = Vec::new();
    for n in 0..module.path.len() {
        let above = tree.files.values().find(|f| f.krate == file.krate && f.key == f.path && f.module.as_ref().is_some_and(|m| m.path == module.path[..n]));
        let Some(above) = above else { continue };
        let left = crate::inner::allowed_dead_code(&above.text);
        let above: String = crate::inner::less(vec![(0, above.text.len())], &left).iter().map(|&(s, e)| &above.text[s..e]).collect();
        for attr in SourceFile::parse(&above, Edition::Edition2024).tree().attrs().filter(|a| a.excl_token().is_some()) {
            let at = usize::from(attr.syntax().text_range().start());
            let squeezed: String = attr.syntax().text().to_string().split_whitespace().collect();
            let line = above[at..].lines().next().unwrap_or_default().trim_end().to_string();
            if squeezed.starts_with("#![allow(") && !text.contains(&line) && !lines.contains(&line) {
                lines.push(line);
            }
        }
    }
    if lines.is_empty() {
        return text.to_string();
    }
    let doc: usize = text.split_inclusive('\n').take_while(|l| l.starts_with("//!")).map(str::len).sum();
    match doc {
        0 => format!("{}\n\n{text}", lines.join("\n")),
        _ => format!("{}{}\n{}", &text[..doc], lines.join("\n"), &text[doc..]),
    }
}
