//! Files named by their paths in strings. A plain string whose text is a tree file's path from the workspace's root,
//! alone or before `::` and a name (as the scans' lists write `<file>::<function>`), names that file: when the file
//! moves whole, the string names it where it goes ([`changes`]); so does one written from the crates' folder (its
//! path without the folder's name, as a guard's list may hold it), and a guard's list at the workspace's root
//! (`tests/*.txt`, a line per file: `FILE | CALL | COUNT | WHY`, [`lists`]). An array of plain strings sorted before the move is
//! sorted again, as the guards reading such lists may hold them sorted. A path written from somewhere else, an
//! include's (`include_str!`, `include_bytes!`, `include!`) from its file's folder and one joined to
//! `CARGO_MANIFEST_DIR` (by a `concat!` of the two, or `Path::new(..).join`) from its crate's, leads after the move to
//! what it led to, where that went, written from where its file goes ([`written`]). A cut file's path followed by an
//! item's name (`<file>::<name>`) names the piece holding that item; one named bare, by a string or by another file's
//! include or `CARGO_MANIFEST_DIR` path, names the one piece holding what the library compiles, written from where
//! the naming file goes ([`meant`]): a piece of tests or helpers alone is never what a path means. With several such
//! pieces it stays as written, said; with none, it names its home piece where that keeps the file's path, and stays as
//! written; else it is refused: which piece it means is not built yet. A path so kept is
//! reported with the units cut away from its file ([`Kept`]), as a guard reading the file reads its home piece only. A
//! piece's own file, written from itself (a scan's include of its file), is that piece. Not read here: a folder's path
//! (it stays), words around a path, and a path joined to `CARGO_MANIFEST_DIR` kept in a binding first.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ra_ap_syntax::{AstNode, Edition, SourceFile, SyntaxKind, SyntaxToken, ast};
use scip::types::descriptor::Suffix;

use crate::edit::Lines;
use crate::layout::join;
use crate::outside::{Gate, Reader};
use crate::tree::{File, Tree};
use crate::units::descriptors;

/// A cut file's definitions a name after its path can mean ([`nameable`]), its local items' too: each one's names (its
/// descriptors'), and the new path of the piece holding it.
pub type Defs = Vec<(Vec<String>, String)>;

/// Where the move takes the tree's files: each one moving whole, from its path to its new one; each cut one's
/// definitions, by its path; the cut ones whose home piece keeps the path, each with the units cut away from it; each
/// cut one's pieces holding what the library compiles (no test, no test's helper), by their new paths; each cut one as the
/// guard lists count it; the names of the methods made a trait's, for the needles naming them.
#[derive(Debug, Default)]
pub struct Moves {
    pub whole: HashMap<String, String>,
    pub cut: HashMap<String, Defs>,
    /// Of each cut file's definitions, those the library compiles: what a guard list's row can mean ([`item_moved`]).
    pub library: HashMap<String, Defs>,
    pub kept: HashMap<String, String>,
    pub production: HashMap<String, Vec<String>>,
    pub counted: HashMap<String, Counted>,
    /// The methods the move makes a trait's that no other public function shares a name with ([`trait_fns`]).
    pub trait_fns: HashSet<String>,
}

/// A cut file as the guard lists count it ([`lists`]): its text with what no guard counts blanked (comments, literals,
/// code only a test build compiles), each piece's spans of it, with the piece's new path, and the spans of the units the
/// plan deletes.
#[derive(Debug, Default)]
pub struct Counted {
    pub code: String,
    pub spans: Vec<(usize, usize, String)>,
    pub gone: Vec<(usize, usize)>,
}

/// The cut file at `path` (its pieces `keys`) as the guard lists count it.
fn counted(tree: &Tree, reader: &Reader, path: &str, keys: &[String]) -> Counted {
    let text = &tree.files[&keys[0]].text;
    let parsed = SourceFile::parse(text, Edition::Edition2024).tree();
    let mut code = String::with_capacity(text.len());
    for token in parsed.syntax().descendants_with_tokens().filter_map(|e| e.into_token()) {
        let start: usize = token.text_range().start().into();
        let counts = match token.kind() {
            SyntaxKind::WHITESPACE => true,
            SyntaxKind::COMMENT | SyntaxKind::DOC_COMMENT | SyntaxKind::INNER_DOC_COMMENT | SyntaxKind::OUTER_DOC_COMMENT => false,
            SyntaxKind::STRING | SyntaxKind::BYTE_STRING | SyntaxKind::C_STRING | SyntaxKind::CHAR | SyntaxKind::BYTE => false,
            _ => reader.gate_at(path, start).is_some_and(|(gate, _)| matches!(gate, Gate::Lib | Gate::Feature(_))),
        };
        if counts {
            code.push_str(token.text());
        } else {
            // Its bytes blanked one for one: the pieces' spans are bytes of the text.
            code.push_str(&" ".repeat(token.text().len()));
        }
    }
    let spans = keys
        .iter()
        .map(|k| &tree.files[k])
        .flat_map(|f| f.held.clone().unwrap_or_else(|| vec![(0, text.len())]).into_iter().map(|(s, e)| (s, e, f.new_path.clone())))
        .collect();
    Counted { code, spans, gone: tree.cut_gone.get(path).cloned().unwrap_or_default() }
}


/// What a bare path to a cut file means ([`meant`]): a piece of it, by its new path; the path as written, with why for
/// the run's report; or nothing yet, refused.
#[derive(Debug, PartialEq, Eq)]
enum Meant {
    Piece(String),
    Kept(String),
    Refused,
}

/// The bare paths kept to a cut file, as the run reports them: each one's file and line, the cut file, the units cut
/// away from it.
pub type Kept = Vec<String>;

/// The tree's moves, by its files' paths (`reader`: what compiles each definition, for the production pieces).
pub fn moving(tree: &Tree, reader: &Reader) -> Moves {
    let mut cut: HashMap<String, Defs> = tree.cuts.keys().map(|p| (p.clone(), Vec::new())).collect();
    for (&sym, key) in &tree.cut_defs {
        let (Some(s), Some(piece)) = (tree.index.sym(sym).filter(|s| nameable(&s.descs)), tree.files.get(key)) else { continue };
        let names = s.descs.iter().map(|(name, _)| name.clone()).collect();
        cut.entry(piece.path.clone()).or_default().push((names, piece.new_path.clone()));
    }
    // A local item, left out of the definitions above as it goes with the item around it, is in that item's piece.
    let mut lines: HashMap<&String, Lines> = HashMap::new();
    for &sym in &tree.local {
        let (Some((path, i)), Some(s)) = (tree.index.defs.get(&sym), tree.index.sym(sym)) else { continue };
        let (Some(keys), Some(o)) = (tree.cuts.get(path), tree.index.files.get(path).and_then(|occs| occs.get(*i))) else {
            continue;
        };
        let at = lines.entry(path).or_insert_with(|| Lines::new(&tree.files[&keys[0]].text)).offset(o.line, o.col);
        let Some(piece) = at.and_then(|at| keys.iter().map(|k| &tree.files[k]).find(|f| f.holds(at))) else { continue };
        let names = s.descs.iter().map(|(name, _)| name.clone()).collect();
        cut.entry(path.clone()).or_default().push((names, piece.new_path.clone()));
    }
    let whole = tree
        .files
        .values()
        .filter(|f| f.new_path != f.path && !cut.contains_key(&f.path))
        .map(|f| (f.path.clone(), f.new_path.clone()))
        .collect();
    // A cut file whose home piece (its first) keeps its path: a bare path to it names that piece. The units of its
    // other pieces are cut away from it.
    let mut kept = HashMap::new();
    for (path, keys) in &tree.cuts {
        let Some(home) = keys.first().filter(|k| tree.files.get(*k).is_some_and(|f| f.new_path == *path)) else { continue };
        let away: BTreeSet<String> = tree
            .cut_defs
            .iter()
            .filter(|&(_, key)| key != home && keys.contains(key))
            .filter_map(|(&sym, _)| descriptors(&tree.index.names[sym as usize]).map(|d| format!("{path}#{d}")))
            .collect();
        kept.insert(path.clone(), away.into_iter().collect::<Vec<_>>().join(", "));
    }
    // Each piece holding a definition the library compiles: no test's, no test helper's.
    let mut production: HashMap<String, BTreeSet<String>> = HashMap::new();
    let mut library: HashMap<String, Defs> = HashMap::new();
    for (&sym, key) in &tree.cut_defs {
        let (Some(piece), Some((path, i))) = (tree.files.get(key), tree.index.defs.get(&sym)) else { continue };
        let Some(o) = tree.index.files.get(path).and_then(|occs| occs.get(*i)) else { continue };
        let at = reader.offset(path, o.line, o.col);
        if at.and_then(|at| reader.gate_at(path, at)).is_some_and(|(gate, _)| gate == Gate::Lib) {
            production.entry(piece.path.clone()).or_default().insert(piece.new_path.clone());
            if let Some(s) = tree.index.sym(sym).filter(|s| nameable(&s.descs)) {
                let names = s.descs.iter().map(|(name, _)| name.clone()).collect();
                library.entry(piece.path.clone()).or_default().push((names, piece.new_path.clone()));
            }
        }
    }
    let production = production.into_iter().map(|(path, pieces)| (path, pieces.into_iter().collect())).collect();
    let counted = tree.cuts.iter().map(|(path, keys)| (path.clone(), counted(tree, reader, path, keys))).collect();
    Moves { whole, cut, library, kept, production, counted, trait_fns: HashSet::new() }
}

/// The names of the methods the move makes a trait's (`methods`, by their symbols) that no other public function of the
/// tree shares (`pub fn <name>(` starting as many lines of its files as read as there are such methods): a test's needle
/// naming one names that method alone.
pub fn trait_fns(tree: &Tree, methods: impl Iterator<Item = u32>) -> HashSet<String> {
    let mut named: HashMap<String, usize> = HashMap::new();
    for sym in methods {
        if let Some(name) = tree.index.sym(sym).and_then(|s| s.descs.last()).map(|(name, _)| name.clone()) {
            *named.entry(name).or_default() += 1;
        }
    }
    let texts: BTreeMap<&str, &str> = tree.files.values().map(|f| (f.path.as_str(), f.text.as_str())).collect();
    // A declaration starts its line; a needle naming one is in a string.
    let declared = |name: &str| texts.values().flat_map(|t| t.lines()).filter(|l| l.trim_start().starts_with(&format!("pub fn {name}("))).count();
    named.into_iter().filter(|(name, n)| declared(name) == *n).map(|(name, _)| name).collect()
}

/// A string naming a method made a trait's as public (`pub fn <name>(`), as it names it now: without its `pub`.
fn unpub(text: &str, names: &HashSet<String>) -> Option<String> {
    if !text.contains("pub fn ") {
        return None;
    }
    let now = names.iter().fold(text.to_string(), |t, name| t.replace(&format!("pub fn {name}("), &format!("fn {name}(")));
    (now != text).then_some(now)
}

/// What a bare path to the cut file `path` means: its one piece holding what the library compiles, a piece of tests or
/// helpers alone never what a path means; with several, the path as written, said; with none, its home piece where
/// that keeps the path, the units cut away from it said; else refused.
fn meant(moves: &Moves, path: &str) -> Meant {
    match moves.production.get(path).map(Vec::as_slice) {
        Some([piece]) if piece != path => return Meant::Piece(piece.clone()),
        Some(several @ [_, _, ..]) => return Meant::Kept(format!("several production pieces: {}", several.join(", "))),
        _ => {}
    }
    moves.kept.get(path).map_or(Meant::Refused, |away| Meant::Kept(format!("cut away: {away}")))
}

/// The line of `file` byte `at` is on, from 1.
fn line(file: &File, at: usize) -> usize {
    file.text[..at].matches('\n').count() + 1
}

/// Whether a name after a file's path can mean the definition of `descs`: a guard's row names what holds code (a function,
/// a method, a static, a const), so no field or variant of a type (`Row#song.`, `Kind#Song#`), whose name a function's may
/// be (census 14: library.rs's `fn song`, and a row's field `song` in another piece).
fn nameable(descs: &[(String, Suffix)]) -> bool {
    !matches!(descs, [.., (_, Suffix::Type), (_, Suffix::Term | Suffix::Type)])
}

/// The refusal of a path to a cut file named bare.
fn bare(file: &File, at: usize, path: &str) -> String {
    format!("{}: line {}: a path to {path}, cut; which piece it means is not built yet", file.path, line(file, at))
}

/// The new path of the one piece of a cut file holding the item `name` names (`a::b`, its last names); else why not.
fn piece_holding<'m>(defs: &'m Defs, name: &str) -> Result<&'m String, &'static str> {
    let names: Vec<&str> = name.split("::").collect();
    let ends = |d: &Vec<String>| d.len() >= names.len() && d[d.len() - names.len()..].iter().zip(&names).all(|(a, b)| a == b);
    let pieces: BTreeSet<&String> = defs.iter().filter(|(d, _)| ends(d)).map(|(_, piece)| piece).collect();
    match pieces.into_iter().collect::<Vec<_>>()[..] {
        [piece] => Ok(piece),
        [] => Err("no piece of the cut file holds"),
        _ => Err("several pieces of the cut file hold"),
    }
}

/// A plain string's text: none for a raw, byte or C string, or one holding an escape.
fn plain(token: &SyntaxToken) -> Option<&str> {
    let inner = token.text().strip_prefix('"')?.strip_suffix('"')?;
    (token.kind() == SyntaxKind::STRING && !inner.contains('\\')).then_some(inner)
}

/// The changes that make each string in `file` naming a file that moves name it where it goes: bytes of the text as
/// read, and what they become. A string naming a cut file names the piece holding the item named after it (written from
/// the workspace or from the crates' folder); bare, the piece it means ([`meant`]); one naming an item beside its file's
/// bare path kept in one function stays, as that path does. A string naming a method made a trait's as public names it without its `pub` ([`trait_fns`]).
pub fn changes(file: &File, moves: &Moves, kept: &mut Kept) -> Result<Vec<(usize, usize, String)>, String> {
    let moving = &moves.whole;
    let needles = !moves.trait_fns.is_empty() && file.text.contains("pub fn ");
    if !needles && ((moving.is_empty() && moves.cut.is_empty()) || !file.text.contains(".rs")) {
        return Ok(Vec::new());
    }
    // Each path written from the crates' folder: its folder's name off, where it goes there as well.
    let short: HashMap<&str, &str> = moving
        .iter()
        .filter_map(|(from, to)| {
            let ((dir, from), (dir_to, to)) = (from.split_once('/')?, to.split_once('/')?);
            (dir == dir_to).then_some((from, to))
        })
        .collect();
    // Each cut file's path written from the crates' folder, for a string naming an item of it.
    let short_cut: HashMap<&str, &str> = moves.cut.keys().filter_map(|k| Some((k.split_once('/')?.1, k.as_str()))).collect();
    let parsed = SourceFile::parse(&file.text, Edition::Edition2024).tree();
    let mut after: BTreeMap<usize, (usize, String)> = BTreeMap::new();
    // The bare paths to cut files kept as written, and the strings naming an item of one, by the function holding them.
    let mut kept_bare: HashSet<(Option<usize>, String)> = HashSet::new();
    let mut items: Vec<(Option<usize>, usize, String)> = Vec::new();
    for token in parsed.syntax().descendants_with_tokens().filter_map(|e| e.into_token()) {
        let start: usize = token.text_range().start().into();
        let in_fn = token.parent_ancestors().find_map(ast::Fn::cast).map(|f| usize::from(f.syntax().text_range().start()));
        let Some(text) = plain(&token).filter(|_| file.holds(start)) else { continue };
        let end: usize = token.text_range().end().into();
        if let Some(now) = unpub(text, &moves.trait_fns) {
            after.insert(start, (end, now));
            continue;
        }
        let (path, name) = text.split_once("::").map_or((text, None), |(p, n)| (p, Some(n)));
        if let Some(new) = moving.get(path).map(String::as_str).or_else(|| short.get(path).copied()) {
            let now = name.map_or_else(|| new.to_string(), |n| format!("{new}::{n}"));
            after.insert(start, (end, now));
        } else if let Some(defs) = moves.cut.get(path) {
            // Bare, it names the piece it means, else stays as written, said.
            let Some(name) = name else {
                match meant(moves, path) {
                    Meant::Piece(piece) => {
                        after.insert(start, (end, piece));
                    }
                    Meant::Kept(why) => {
                        kept.push(format!("{}:{}\t{path}\t{why}", file.path, line(file, start)));
                        kept_bare.insert((in_fn, path.to_string()));
                    }
                    Meant::Refused => return Err(bare(file, start, path)),
                }
                continue;
            };
            let piece = piece_holding(defs, name).map_err(|how| {
                format!("{}: line {}: {path}::{name}: {how} {name}", file.path, line(file, start))
            })?;
            if piece != path {
                after.insert(start, (end, format!("{piece}::{name}")));
                items.push((in_fn, start, path.to_string()));
            }
        } else if let (Some(name), Some(&full)) = (name, short_cut.get(path)) {
            // An item of a cut file named from the crates' folder: the piece holding it, from there as well.
            let piece = piece_holding(&moves.cut[full], name).map_err(|how| {
                format!("{}: line {}: {path}::{name}: {how} {name}", file.path, line(file, start))
            })?;
            if piece != full {
                let dir = &full[..full.len() - path.len()];
                after.insert(start, (end, format!("{}::{name}", piece.strip_prefix(dir).unwrap_or(piece))));
                items.push((in_fn, start, full.to_string()));
            }
        }
    }
    // An item's path in a function keeping its file's path bare names what that bare path names, a file the test makes
    // up: it stays as written, said.
    for (in_fn, start, path) in items {
        if kept_bare.contains(&(in_fn, path.clone())) {
            after.remove(&start);
            kept.push(format!("{}:{}\t{path}\tan item's path beside its file's, kept", file.path, line(file, start)));
        }
    }
    Ok(placed(&parsed, after))
}

/// The changes making each string at a key of `after` (its start: its end, its text after) read so, in `parsed`: an
/// array of plain strings sorted before is sorted again.
fn placed(parsed: &SourceFile, after: BTreeMap<usize, (usize, String)>) -> Vec<(usize, usize, String)> {
    let mut changes = Vec::new();
    let mut sorted = HashSet::new();
    for array in parsed.syntax().descendants().filter_map(ast::ArrayExpr::cast) {
        if array.semicolon_token().is_some() {
            continue;
        }
        let strings: Option<Vec<(usize, usize, String)>> = array
            .exprs()
            .map(|e| match e {
                ast::Expr::Literal(l) => {
                    let t = l.token();
                    plain(&t).map(|text| (t.text_range().start().into(), t.text_range().end().into(), text.to_string()))
                }
                _ => None,
            })
            .collect();
        let Some(strings) = strings.filter(|s| s.iter().any(|(at, ..)| after.contains_key(at))) else { continue };
        if !strings.windows(2).all(|w| w[0].2 <= w[1].2) {
            continue;
        }
        let mut now: Vec<String> = strings.iter().map(|(at, _, was)| after.get(at).map_or_else(|| was.clone(), |a| a.1.clone())).collect();
        now.sort();
        for ((start, end, was), text) in strings.iter().zip(now) {
            sorted.insert(*start);
            if *was != text {
                changes.push((*start, *end, format!("\"{text}\"")));
            }
        }
    }
    let alone = after.into_iter().filter(|(at, _)| !sorted.contains(at));
    changes.extend(alone.map(|(start, (end, now))| (start, end, format!("\"{now}\""))));
    changes
}

/// The strings in `texts` (the move's written files, by path) naming an item by the trait's file it moved into
/// (`<file>::<name>`, [`changes`]) whose test went on beside that file (`tests`: each tests' file and its text, by
/// [`crate::traits::tests_beside`]'s name, `<file stem>_tests.rs`): each names that tests' file, where its function is,
/// and not the trait's. An array of plain strings sorted before is sorted again.
pub fn beside(texts: &mut BTreeMap<String, String>, tests: &BTreeMap<String, (String, String)>) {
    let holds = |text: &str, name: &str| text.contains(&format!("fn {name}("));
    let mains: HashMap<String, (&String, &String)> = tests.iter().map(|(path, (host, text))| (host.clone(), (path, text))).collect();
    if mains.is_empty() {
        return;
    }
    let main_texts: HashMap<String, String> = mains.keys().filter_map(|m| Some((m.clone(), texts.get(m)?.clone()))).collect();
    for (_, text) in texts.iter_mut().filter(|(p, _)| p.ends_with(".rs")) {
        let parsed = SourceFile::parse(text, Edition::Edition2024).tree();
        let mut after = BTreeMap::new();
        for token in parsed.syntax().descendants_with_tokens().filter_map(|e| e.into_token()) {
            let Some((file, name)) = plain(&token).and_then(|t| t.split_once("::")) else { continue };
            let Some((tests_path, tests_text)) = mains.get(file) else { continue };
            let last = name.rsplit("::").next().unwrap_or(name);
            if holds(tests_text, last) && !main_texts.get(file).is_some_and(|t| holds(t, last)) {
                after.insert(usize::from(token.text_range().start()), (usize::from(token.text_range().end()), format!("{tests_path}::{name}")));
            }
        }
        if after.is_empty() {
            continue;
        }
        let mut changes = placed(&parsed, after);
        changes.sort();
        for (s, e, t) in changes.into_iter().rev() {
            text.replace_range(s..e, &t);
        }
    }
}

/// The guard lists at the workspace's root (`root`'s `tests/*.txt`), as the move leaves them ([`followed`]). A line per
/// change: the list, the path, where it went (with the call and its count, for a cut file's line).
pub fn lists(root: &std::path::Path, moves: &Moves) -> Result<Vec<String>, String> {
    let Ok(entries) = std::fs::read_dir(root.join("tests")) else { return Ok(Vec::new()) };
    let mut paths: Vec<std::path::PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "txt")).collect();
    paths.sort();
    let mut said = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let list = format!("tests/{}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        if let Some(out) = followed(&list, &text, moves, &mut said) {
            std::fs::write(&path, out).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(said)
}

/// A guard list's text after the move, where the move changes it; what changed said, by the list's name `list`. Each line
/// naming a file that moves whole first (`FILE | CALL | COUNT | WHY`, or the path alone) names it where it goes, the
/// rest of the line as written. A line naming a cut file is split by its pieces: one line per piece holding the call,
/// with its count there ([`sites`]), where those counts and the calls of the units the plan deletes (which go with
/// them) make the one listed; else it stays as written, said. Two lines
/// of one file and call the move brings together are one, their counts added, the first's why kept; two of one
/// file and call before it stay two (a route asked twice, a status where the count stands). A list whose lines were
/// sorted is sorted again, its comments (`#`) and blank lines where they were. A line naming an item of a file first
/// (`<file>::<name>`) names it where it goes ([`item_moved`]), the rest of the line as written; one no one piece of a cut
/// file holds stays as written, said.
fn followed(list: &str, text: &str, moves: &Moves, said: &mut Vec<String>) -> Option<String> {
    let data = |l: &str| !l.trim().is_empty() && !l.starts_with('#');
    let before: Vec<&str> = text.lines().filter(|l| data(l)).collect();
    let sorted = before.windows(2).all(|w| w[0] <= w[1]);
    // A line's file and call, where it is a counted one.
    let key = |l: &str| {
        let (file, rest) = l.split_once(" | ").filter(|_| data(l))?;
        counted_line(rest).map(|(call, _, _)| (file.trim().to_string(), call.to_string()))
    };
    let mut lines: Vec<String> = Vec::new();
    // Each line's file and call before the move.
    let mut was: Vec<Option<(String, String)>> = Vec::new();
    for line in text.lines() {
        let (file, rest) = line.split_once(" | ").map_or((line.trim(), None), |(f, r)| (f.trim(), Some(r)));
        if !data(line) {
            lines.push(line.to_string());
        } else if let Some((path, name)) = file.split_once("::") {
            match item_moved(path, name, moves) {
                Ok(Some(new)) => {
                    let new = format!("{new}::{name}");
                    said.push(format!("{list}\t{file}\t{new}"));
                    lines.push(rest.map_or_else(|| new.clone(), |r| format!("{new} | {r}")));
                }
                Ok(None) => lines.push(line.to_string()),
                Err(how) => {
                    said.push(format!("{list}\t{path}\tkept\t{name}: {how} {name}"));
                    lines.push(line.to_string());
                }
            }
        } else if let Some(new) = moves.whole.get(file) {
            said.push(format!("{list}\t{file}\t{new}"));
            lines.push(rest.map_or_else(|| new.clone(), |r| format!("{new} | {r}")));
        } else if let (Some(counted), Some((call, count, why))) = (moves.counted.get(file), rest.and_then(counted_line)) {
            let (found, deleted, outside) = sites(counted, call);
            let placed: usize = found.values().sum();
            if placed + deleted != count || outside > 0 {
                said.push(format!("{list}\t{file}\tkept\t{call}: {placed} in its pieces, {count} listed"));
                lines.push(line.to_string());
            } else if deleted == 0 && found.len() == 1 && found.contains_key(file) {
                lines.push(line.to_string());
            } else {
                for (piece, n) in found {
                    said.push(format!("{list}\t{file}\t{piece}\t{call} {n}"));
                    lines.push(format!("{piece} | {call} | {n} | {why}"));
                }
                // A deleted unit's calls go with it: the line lowered by them, gone where no piece holds one.
                if deleted > 0 {
                    said.push(format!("{list}\t{file}\tdeleted\t{call} {deleted}"));
                }
            }
        } else if let Some(now) = rest.filter(|r| !r.contains(" | ")).and_then(|r| copies(list, file, r, moves, said)) {
            lines.push(format!("{file} | {now}"));
        } else {
            lines.push(line.to_string());
        }
        was.resize(lines.len(), key(line));
    }
    // Two lines of one file and call the move brings together: one, counted together. Two that were of one before stay two.
    let mut first: HashMap<(String, String), (usize, HashSet<Option<(String, String)>>)> = HashMap::new();
    let mut merged = Vec::new();
    for i in 0..lines.len() {
        let Some(key) = key(&lines[i]) else { continue };
        let Some((_, count, _)) = lines[i].split_once(" | ").and_then(|(_, rest)| counted_line(rest)) else { continue };
        let Some((at, from)) = first.get_mut(&key) else {
            first.insert(key, (i, HashSet::from([was[i].clone()])));
            continue;
        };
        if !from.insert(was[i].clone()) {
            continue;
        }
        let at = *at;
        let Some((head, tail)) = lines[at].split_once(" | ") else { continue };
        let Some((_, held, why)) = counted_line(tail) else { continue };
        let line = format!("{head} | {} | {} | {why}", key.1, held + count);
        lines[at] = line;
        said.push(format!("{list}\t{}\tmerged\t{}", key.0, key.1));
        merged.push(i);
    }
    for i in merged.into_iter().rev() {
        lines.remove(i);
    }
    if sorted {
        let at: Vec<usize> = (0..lines.len()).filter(|&i| data(&lines[i])).collect();
        let mut kept: Vec<String> = at.iter().map(|&i| lines[i].clone()).collect();
        kept.sort();
        for (&i, line) in at.iter().zip(kept) {
            lines[i] = line;
        }
    }
    let mut out = lines.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    (out != text).then_some(out)
}

/// Where the item `name` of the file at `path` goes: a file moving whole's new path; a cut file's piece holding it
/// ([`piece_holding`]), else why not; none where it stays. Where several pieces hold the name, a list's row means the one
/// the library compiles, as the lists count production code alone, never a test's helper of that name (census 14:
/// library.rs's `credit()` and its testing's); two of those stay unsaid which.
fn item_moved<'m>(path: &str, name: &str, moves: &'m Moves) -> Result<Option<&'m String>, &'static str> {
    let new = match (moves.whole.get(path), moves.cut.get(path)) {
        (Some(new), _) => new,
        (None, Some(defs)) => piece_holding(defs, name).or_else(|how| moves.library.get(path).and_then(|library| piece_holding(library, name).ok()).ok_or(how))?,
        (None, None) => return Ok(None),
    };
    Ok((new != path).then_some(new))
}

/// A list line's files holding the value `name` (`FILE, FILE`, from the workspace's root or from a folder above it),
/// where the move changes them: a file moving whole named where it goes, a cut one by the piece holding the value; a cut
/// one no one piece holds the value of stays as written, said.
fn copies(list: &str, name: &str, files: &str, moves: &Moves, said: &mut Vec<String>) -> Option<String> {
    let moved = |field: &str| -> Option<(String, String)> {
        let keys = moves.whole.keys().chain(moves.cut.keys());
        let path = keys.filter(|k| field == k.as_str() || field.ends_with(&format!("/{k}"))).max_by_key(|k| k.len())?;
        Some((field[..field.len() - path.len()].to_string(), path.clone()))
    };
    let mut changed = false;
    let mut out = Vec::new();
    for field in files.split(", ") {
        let Some((above, path)) = moved(field.trim()) else {
            out.push(field.to_string());
            continue;
        };
        let new = match (moves.whole.get(&path), moves.cut.get(&path)) {
            (Some(new), _) => new.clone(),
            (None, Some(defs)) => match piece_holding(defs, name) {
                Ok(piece) => piece.clone(),
                Err(how) => {
                    said.push(format!("{list}\t{path}\tkept\t{name}: {how} {name}"));
                    out.push(field.to_string());
                    continue;
                }
            },
            (None, None) => unreachable!("a key of one of the two"),
        };
        if new != path {
            said.push(format!("{list}\t{path}\t{new}"));
            changed = true;
        }
        out.push(format!("{above}{new}"));
    }
    changed.then(|| out.join(", "))
}

/// A list line's call, count and why, after its file (`CALL | COUNT | WHY`); none where its count is no number.
fn counted_line(rest: &str) -> Option<(&str, usize, &str)> {
    let mut parts = rest.splitn(3, " | ");
    let (call, count, why) = (parts.next()?, parts.next()?, parts.next()?);
    Some((call.trim(), count.trim().parse().ok()?, why))
}

/// Where `call`'s sites in a cut file land ([`Counted`]): each piece's count, by its new path, how many lie in units the
/// plan deletes, and how many in no piece. A call starting or ending with a word's letter is one only where the code
/// beside it is none.
fn sites(counted: &Counted, call: &str) -> (BTreeMap<String, usize>, usize, usize) {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let (left, right) = (call.chars().next().is_some_and(word), call.chars().next_back().is_some_and(word));
    let code = &counted.code;
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    let (mut deleted, mut outside) = (0, 0);
    for (at, _) in code.match_indices(call) {
        if (left && code[..at].chars().next_back().is_some_and(word)) || (right && code[at + call.len()..].chars().next().is_some_and(word)) {
            continue;
        }
        match counted.spans.iter().find(|(s, e, _)| *s <= at && at < *e) {
            Some((_, _, piece)) => *found.entry(piece.clone()).or_default() += 1,
            None if counted.gone.iter().any(|(s, e)| *s <= at && at < *e) => deleted += 1,
            None => outside += 1,
        }
    }
    (found, deleted, outside)
}

/// `path` with its `.` and `..` resolved; a `..` above where it starts is kept.
fn normal(path: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if out.last().is_some_and(|l| *l != "..") => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out.join("/")
}

/// The folder holding `path`, the workspace's root being empty.
fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// `to` written from the folder `from`, both from the workspace's root: up to the folder they share, then down.
fn relative(from: &str, to: &str) -> String {
    let from: Vec<&str> = from.split('/').filter(|s| !s.is_empty()).collect();
    let to: Vec<&str> = to.split('/').filter(|s| !s.is_empty()).collect();
    let shared = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut parts = vec![".."; from.len() - shared];
    parts.extend(&to[shared..]);
    if parts.is_empty() { ".".to_string() } else { parts.join("/") }
}

/// The plain strings in `file` holding a path written from somewhere else, each with whether it is written from the
/// crate's folder (else from the file's): `include_str!("path")` (or `include_bytes!`, `include!`),
/// `concat!(env!("CARGO_MANIFEST_DIR"), "path")`, and `Path::new(env!("CARGO_MANIFEST_DIR")).join("path")` (or
/// `PathBuf::from`). Read from the file's tokens, as a macro's arguments (an assert's) are tokens only.
fn paths_written(file: &File) -> Vec<(SyntaxToken, bool)> {
    let parsed = SourceFile::parse(&file.text, Edition::Edition2024).tree();
    let tokens: Vec<SyntaxToken> =
        parsed.syntax().descendants_with_tokens().filter_map(|e| e.into_token()).filter(|t| !t.kind().is_trivia()).collect();
    let text = |i: usize| tokens.get(i).map_or("", |t| t.text());
    let joined = |from: usize, to: usize| -> String { tokens[from..to].iter().map(|t| t.text()).collect() };
    let manifest = "env!(\"CARGO_MANIFEST_DIR\")";
    let heads = ["Path::new", "PathBuf::from", "std::path::Path::new", "std::path::PathBuf::from"];
    let mut found = Vec::new();
    for (i, t) in tokens.iter().enumerate() {
        let closes = text(i + 1) == ")" || (text(i + 1) == "," && text(i + 2) == ")");
        if t.kind() != SyntaxKind::STRING || i < 3 || !closes {
            continue;
        }
        let include = matches!(text(i - 3), "include_str" | "include_bytes" | "include");
        if text(i - 1) == "(" && text(i - 2) == "!" && include {
            found.push((t.clone(), false));
        } else if text(i - 1) == "," && i >= 9 && joined(i - 9, i - 1) == format!("concat!({manifest}") {
            found.push((t.clone(), true));
        } else if text(i - 1) == "(" && text(i - 2) == "join" && text(i - 3) == "." {
            let dot = i - 3;
            let receiver = |j: usize| heads.iter().any(|h| joined(j, dot) == format!("{h}({manifest})"));
            if (dot.saturating_sub(16)..dot).any(|j| receiver(j) && !text(j.wrapping_sub(1)).ends_with(':')) {
                found.push((t.clone(), true));
            }
        }
    }
    found
}

/// The bytes of the `include_str!` around `path` where a source-reading test reads it, the include the one argument of a
/// call of `production` (`cratarr_test_utils::code::production(include_str!(…))`): what the test reads is the file's
/// production code, wherever its pieces go.
fn read_as_source(path: &SyntaxToken) -> Option<(usize, usize)> {
    let call = path.parent_ancestors().find_map(ast::MacroCall::cast)?;
    let named = call.path().and_then(|p| p.segment()).is_some_and(|s| s.syntax().text() == "include_str");
    let args = call.syntax().parent().and_then(ast::MacroExpr::cast)?.syntax().parent().and_then(ast::ArgList::cast)?;
    let outer = args.syntax().parent().and_then(ast::CallExpr::cast)?;
    let callee = match outer.expr()? {
        ast::Expr::PathExpr(p) => p.path()?.segment()?.syntax().text().to_string(),
        _ => return None,
    };
    let r = call.syntax().text_range();
    (named && callee == "production" && args.args().count() == 1).then(|| (usize::from(r.start()), usize::from(r.end())))
}

/// The one piece of a cut file ([`Counted`]) whose production code holds every string the function around `path` (a
/// string naming the file, an include's or one joined to its crate's folder) holds that the file's production code
/// holds: the piece that function reads. None where no string of it is in that code, or the strings found leave no
/// piece or several.
fn asked(counted: &Counted, path: &SyntaxToken) -> Option<String> {
    let function = path.parent_ancestors().find_map(ast::Fn::cast)?;
    let mut pieces: Option<BTreeSet<&String>> = None;
    for token in function.syntax().descendants_with_tokens().filter_map(|e| e.into_token()).filter(|t| t != path) {
        let Some(text) = plain(&token).filter(|t| !t.trim().is_empty()) else { continue };
        let holding: BTreeSet<&String> = counted
            .code
            .match_indices(text)
            .filter_map(|(at, _)| counted.spans.iter().find(|(s, e, _)| *s <= at && at < *e).map(|(_, _, piece)| piece))
            .collect();
        if holding.is_empty() {
            continue;
        }
        pieces = Some(match pieces {
            Some(was) => was.intersection(&holding).copied().collect(),
            None => holding,
        });
    }
    match pieces?.into_iter().collect::<Vec<_>>()[..] {
        [piece] => Some(piece.clone()),
        _ => None,
    }
}

/// The changes that make each path `file` writes from its folder (an include's) or from its crate's (one joined to
/// `CARGO_MANIFEST_DIR`) lead after the move to what it led to: `dirs` are its crate's folder before the move and
/// after it. A path whose text still leads there is left as written; one to `file`'s own file leads to the piece holding
/// what its function asks of it ([`asked`]), else to its own piece; one to another cut file to the piece it means
/// ([`meant`]), else to the one its function asks of, else stays as written, said, where a piece keeps that file's path:
/// an include of a file no longer there is refused.
pub fn written(file: &File, moves: &Moves, dirs: (&str, &str), kept: &mut Kept) -> Result<Vec<(usize, usize, String)>, String> {
    if !file.text.contains("include") && !file.text.contains("CARGO_MANIFEST_DIR") {
        return Ok(Vec::new());
    }
    let mut changes = Vec::new();
    for (token, from_crate) in paths_written(file) {
        let start: usize = token.text_range().start().into();
        let Some(text) = plain(&token).filter(|_| file.holds(start)) else { continue };
        let slash = text.starts_with('/');
        if slash && !from_crate {
            continue;
        }
        let rest = text.trim_start_matches('/');
        let (before, after) = if from_crate { dirs } else { (folder(&file.path), folder(&file.new_path)) };
        let target = normal(&join(before, rest));
        // The one piece holding what the function around the path asks of it, where its strings say so ([`asked`]).
        let asked = || moves.counted.get(&target).and_then(|c| asked(c, &token));
        // A source-reading test of a cut file reads every production piece of it, in its source's order.
        let several = moves.production.get(&target).filter(|p| p.len() > 1 && target != file.path && !from_crate);
        if let (Some(pieces), Some((s, e))) = (several, read_as_source(&token)) {
            let spans = moves.counted.get(&target).map_or(&[][..], |c| c.spans.as_slice());
            let first = |p: &String| spans.iter().filter(|(.., q)| q == p).map(|(s, ..)| *s).min();
            let mut pieces = pieces.clone();
            pieces.sort_by_key(|p| first(p).unwrap_or(usize::MAX));
            let reads: Vec<String> = pieces.iter().map(|p| format!("include_str!(\"{}\")", relative(after, p))).collect();
            changes.push((s, e, format!("concat!({})", reads.join(", "))));
            continue;
        }
        let goes = if target == file.path {
            asked().unwrap_or_else(|| file.new_path.clone())
        } else if moves.cut.contains_key(&target) || moves.kept.contains_key(&target) {
            match meant(moves, &target) {
                Meant::Piece(piece) => piece,
                _ if let Some(piece) = asked() => piece,
                Meant::Kept(why) if moves.kept.contains_key(&target) => {
                    kept.push(format!("{}:{}\t{target}\t{why}", file.path, line(file, start)));
                    target
                }
                Meant::Kept(_) | Meant::Refused => return Err(bare(file, start, &target)),
            }
        } else {
            moves.whole.get(&target).cloned().unwrap_or(target)
        };
        if normal(&join(after, rest)) == goes {
            continue;
        }
        let now = relative(after, &goes);
        changes.push((start, token.text_range().end().into(), format!("\"{}{now}\"", if slash { "/" } else { "" })));
    }
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(text: &str, path: &str, new_path: &str) -> File {
        File {
            key: path.into(),
            path: path.into(),
            text: text.into(),
            krate: 0,
            lib: false,
            module: None,
            new_module: None,
            to: 0,
            new_path: new_path.into(),
            held: None,
            dropped: Vec::new(),
        }
    }

    fn file(text: &str) -> File {
        moved(text, "crates/a/tests/scans.rs", "crates/a/tests/scans.rs")
    }

    fn made(text: &str, changes: Vec<(usize, usize, String)>) -> String {
        let mut out = text.to_string();
        let mut changes = changes;
        changes.sort();
        for (s, e, t) in changes.into_iter().rev() {
            out.replace_range(s..e, &t);
        }
        out
    }

    #[test]
    fn a_string_naming_a_file_that_moves_names_where_it_goes_and_a_sorted_list_stays_sorted() {
        let whole = HashMap::from([("crates/a/src/k.rs".to_string(), "crates/b/src/k.rs".to_string())]);
        let moves = Moves { whole, ..Moves::default() };
        let text = "const L: [&str; 3] = [\"crates/a/src/k.rs::x\", \"crates/a/src/m.rs::y\", \"crates/a/src/z.rs\"];\n\
                    const P: (&str, u8) = (\"crates/a/src/k.rs\", 1);\n\
                    const N: [&str; 3] = [\"crates/a/src\", \"see crates/a/src/k.rs\", r\"crates/a/src/k.rs\"];\n\
                    const U: [&str; 2] = [\"crates/a/src/z.rs\", \"crates/a/src/k.rs\"];\n";
        let out = made(text, changes(&file(text), &moves, &mut Vec::new()).unwrap());
        let want = "const L: [&str; 3] = [\"crates/a/src/m.rs::y\", \"crates/a/src/z.rs\", \"crates/b/src/k.rs::x\"];\n\
                    const P: (&str, u8) = (\"crates/b/src/k.rs\", 1);\n\
                    const N: [&str; 3] = [\"crates/a/src\", \"see crates/a/src/k.rs\", r\"crates/a/src/k.rs\"];\n\
                    const U: [&str; 2] = [\"crates/a/src/z.rs\", \"crates/b/src/k.rs\"];\n";
        assert_eq!(out, want, "a list not sorted before stays in its order");
    }

    #[test]
    fn a_path_written_from_a_file_or_its_crate_leads_where_it_led() {
        let whole = HashMap::from([
            ("crates/a/src/n.rs".to_string(), "crates/c/src/n.rs".to_string()),
            ("crates/a/src/k.rs".to_string(), "crates/b/src/k.rs".to_string()),
        ]);
        let cut = HashMap::from([("crates/a/src/cut.rs".to_string(), Vec::new())]);
        let moves = Moves { whole, cut, ..Moves::default() };
        let text = "const W: &str = include_str!(\"w.txt\");\n\
                    const N: &str = include_str!( \"n.rs\", );\n\
                    const S: &str = include_str!(\"k.rs\");\n\
                    const O: &str = include_str!(concat!(env!(\"OUT_DIR\"), \"/o.rs\"));\n\
                    fn t() {\n\
                        let _ = concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/src/n.rs\");\n\
                        let _ = concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/src/\", \"n.rs\");\n\
                        let _ = std::path::PathBuf::from(env!(\"CARGO_MANIFEST_DIR\")).join(\"src/n.rs\");\n\
                        let _ = Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"..\");\n\
                        let _ = Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"../../web/a.json\");\n\
                        let _ = Path::new(\"x\").join(\"src/n.rs\");\n\
                    }\n";
        let k = moved(text, "crates/a/src/k.rs", "crates/b/src/k.rs");
        let want = "const W: &str = include_str!(\"../../a/src/w.txt\");\n\
                    const N: &str = include_str!( \"../../c/src/n.rs\", );\n\
                    const S: &str = include_str!(\"k.rs\");\n\
                    const O: &str = include_str!(concat!(env!(\"OUT_DIR\"), \"/o.rs\"));\n\
                    fn t() {\n\
                        let _ = concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../c/src/n.rs\");\n\
                        let _ = concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/src/\", \"n.rs\");\n\
                        let _ = std::path::PathBuf::from(env!(\"CARGO_MANIFEST_DIR\")).join(\"../c/src/n.rs\");\n\
                        let _ = Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"..\");\n\
                        let _ = Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"../../web/a.json\");\n\
                        let _ = Path::new(\"x\").join(\"src/n.rs\");\n\
                    }\n";
        assert_eq!(made(text, written(&k, &moves, ("crates/a", "crates/b"), &mut Vec::new()).unwrap()), want);
        let cut = moved("\n\nconst C: &str = include_str!(\"cut.rs\");\n", "crates/a/src/k.rs", "crates/b/src/k.rs");
        let said = "crates/a/src/k.rs: line 3: a path to crates/a/src/cut.rs, cut; which piece it means is not built yet";
        assert_eq!(written(&cut, &moves, ("crates/a", "crates/b"), &mut Vec::new()).err().as_deref(), Some(said));
        assert_eq!(relative("crates/b/src", "crates/a/src/w.txt"), "../../a/src/w.txt");
        assert_eq!(normal("crates/core/../../../web/x.json"), "../web/x.json");
        assert_eq!(relative("crates/domain", "../web/x.json"), "../../../web/x.json");
    }

    #[test]
    fn a_name_after_a_cut_files_path_finds_the_one_piece_holding_it() {
        let names = |n: &str| n.split('/').map(String::from).collect::<Vec<_>>();
        let defs = vec![
            (names("util/go"), "crates/b/src/util.rs".to_string()),
            (names("util/tests/go_is_two"), "crates/b/src/util.rs".to_string()),
            (names("util/keep_tests/is_one"), "crates/a/src/util.rs".to_string()),
            (names("util/tests/is_one"), "crates/b/src/util.rs".to_string()),
        ];
        assert_eq!(piece_holding(&defs, "go"), Ok(&"crates/b/src/util.rs".to_string()));
        assert_eq!(piece_holding(&defs, "keep_tests::is_one"), Ok(&"crates/a/src/util.rs".to_string()));
        assert_eq!(piece_holding(&defs, "is_one"), Err("several pieces of the cut file hold"));
        assert_eq!(piece_holding(&defs, "gone"), Err("no piece of the cut file holds"));
    }

    #[test]
    fn a_bare_path_to_a_cut_file_means_its_one_production_piece() {
        let p = |s: &str| s.to_string();
        let moves = Moves {
            kept: HashMap::from([(p("a/k.rs"), p("a/k.rs#x().")), (p("a/t.rs"), p("a/t.rs#y()."))]),
            production: HashMap::from([
                (p("a/r.rs"), vec![p("b/r.rs")]),
                (p("a/c.rs"), vec![p("b/c.rs"), p("d/c.rs")]),
                (p("a/k.rs"), vec![p("a/k.rs")]),
            ]),
            ..Moves::default()
        };
        assert_eq!(meant(&moves, "a/r.rs"), Meant::Piece(p("b/r.rs")), "its one production piece, its tests' left");
        assert_eq!(meant(&moves, "a/c.rs"), Meant::Kept(p("several production pieces: b/c.rs, d/c.rs")), "two");
        assert_eq!(meant(&moves, "a/k.rs"), Meant::Kept(p("cut away: a/k.rs#x().")), "one keeping its path");
        assert_eq!(meant(&moves, "a/t.rs"), Meant::Kept(p("cut away: a/t.rs#y().")), "none, its home keeping the path");
        assert_eq!(meant(&moves, "a/h.rs"), Meant::Refused, "neither");
    }

    #[test]
    fn two_lines_of_one_file_and_call_after_the_move_are_one() {
        let whole = HashMap::from([("crates/a/src/x.rs".to_string(), "crates/b/src/y.rs".to_string())]);
        let moves = Moves { whole, ..Moves::default() };
        let text = "# FILE | CALL | COUNT | WHY\ncrates/a/src/x.rs | f( | 2 | state: x's\ncrates/b/src/y.rs | f( | 1 | state: y's\ncrates/b/src/y.rs | g( | 1 | state: y's\n";
        let mut said = Vec::new();
        let want = "# FILE | CALL | COUNT | WHY\ncrates/b/src/y.rs | f( | 3 | state: x's\ncrates/b/src/y.rs | g( | 1 | state: y's\n";
        assert_eq!(followed("tests/l.txt", text, &moves, &mut said).as_deref(), Some(want));
        assert_eq!(said, ["tests/l.txt\tcrates/a/src/x.rs\tcrates/b/src/y.rs", "tests/l.txt\tcrates/b/src/y.rs\tmerged\tf("]);
        assert_eq!(followed("tests/l.txt", want, &moves, &mut said), None, "a list the move leaves alone is not written");
    }

    #[test]
    fn two_lines_side_by_side_before_the_move_stay_two() {
        // A route asked twice, its answer's status where another list has its count (the landing's scan: 200 and 200, made 400).
        let whole = HashMap::from([("crates/a/src/x.rs".to_string(), "crates/b/src/y.rs".to_string())]);
        let moves = Moves { whole, ..Moves::default() };
        let asked = "POST /api/open | /api/open | 200 | - | by its id\nPOST /api/open | /api/open | 200 | - | by its name\n";
        assert_eq!(followed("tests/l.txt", asked, &moves, &mut Vec::new()), None, "no line of it names what moves");
        let text = format!("{asked}crates/a/src/x.rs | f( | 2 | state: x's\n");
        let want = format!("{asked}crates/b/src/y.rs | f( | 2 | state: x's\n");
        assert_eq!(followed("tests/l.txt", &text, &moves, &mut Vec::new()), Some(want), "beside a line that moves");
        let twice = "crates/a/src/x.rs | f( | 2 | state: one\ncrates/a/src/x.rs | f( | 1 | state: another\n";
        let want = twice.replace("a/src/x.rs", "b/src/y.rs");
        assert_eq!(followed("tests/l.txt", twice, &moves, &mut Vec::new()), Some(want), "two that move together");
    }
}
