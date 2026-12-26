//! The handle as receiver (docs/versions/0.20.md, "The mover"): an inherent impl's piece the plan puts in a crate other
//! than its type's names that crate's owner handle as its receiver, where the tool's handles table gives the crate one
//! (each crate's handle by its struct's unit); without one the impl stays refused ([`crate::impls::kept`]). Only the
//! receiver changes: the members' bodies stay as written but for their `Self`. `Self::m` names where `m` is after the
//! move: as written on the same handle, another handle by its path, the hub by its path where `m` stays with it; any
//! other `Self` (the hub built or returned) is refused, a finding for the tool. The call sites follow by the tool's
//! table (a file, the receiver's span as the index gives positions, the text it becomes): the mover writes each as the
//! table says, and routes none itself.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ra_ap_syntax::ast::HasGenericParams;
use ra_ap_syntax::{AstNode, SyntaxKind, ast};

use crate::edit::Lines;
use crate::impls::{named, typed_impls};
use crate::tree::{File, Place, Tree};
use crate::units::descriptors;

/// What the move writes for the handles: each impl whose receiver becomes one (its file's key, where its self type
/// starts), each such impl's file key, where it starts, its hub and its handle (for [`crate::accessors`]), and each
/// change by file key (bytes of the text as read, and what they become).
#[derive(Debug, Default)]
pub struct Receivers {
    pub impls: BTreeSet<(String, usize)>,
    pub moved: Vec<(String, usize, u32, u32)>,
    pub edits: BTreeMap<String, Vec<(usize, usize, String)>>,
}

/// Where a symbol is after the move: its file's (its piece's) module, or a module written in place below it.
fn place_after(tree: &Tree, sym: u32) -> Option<Place> {
    tree.place_in(tree.def_key(sym)?, sym)
}

/// The path naming the item `sym` after the move, from code in crate `from`.
fn path_to(tree: &Tree, sym: u32, from: usize) -> Result<String, String> {
    let name = tree.index.sym(sym).and_then(|s| s.item()).map(|(_, n)| n);
    match (name, place_after(tree, sym)) {
        (Some(name), Some(place)) => Ok(format!("{}::{name}", tree.canonical(&place, Some(from)))),
        _ => Err(format!("{}: where it is after the move is not read", tree.index.names[sym as usize])),
    }
}

/// The symbol an item's unit (`<file>#<descriptors>`) names, as the index defines it.
pub(crate) fn unit_sym(tree: &Tree, unit: &str) -> Result<u32, String> {
    let (file, d) = unit.split_once('#').ok_or_else(|| format!("{unit}: not an item's unit"))?;
    let mut defs = tree.index.files.get(file).into_iter().flatten().filter(|o| o.def).map(|o| o.sym);
    defs.find(|&s| descriptors(&tree.index.names[s as usize]) == Some(d)).ok_or_else(|| format!("{unit}: the index defines no such item"))
}

/// Each crate's handle by the tool's table (a crate by its name after the move, its struct's unit): its symbol.
fn handles(tree: &Tree, table: &str) -> Result<HashMap<usize, u32>, String> {
    let mut out = HashMap::new();
    for (krate, unit) in crate::plan::table(table, "handles")? {
        let k = tree.layout.by_short(&krate).ok_or_else(|| format!("handles: {krate}: no crate of that name"))?;
        out.insert(k, unit_sym(tree, &unit).map_err(|e| format!("handles: {krate}: {e}"))?);
    }
    Ok(out)
}

/// The receivers the move rewrites to handles (`table`: the tool's handles table) and the call sites the tool's
/// `calls` table writes.
pub fn plan(tree: &Tree, table: &str, calls: &str) -> Result<Receivers, String> {
    let handles = handles(tree, table)?;
    let mut out = Receivers::default();
    for (key, file) in tree.files.iter().filter(|(_, f)| f.lib) {
        let Some(&handle) = handles.get(&file.to) else { continue };
        let Some((impls, at)) = typed_impls(tree, file) else { continue };
        for (imp, ty) in impls {
            let Some((hub, _)) = named(Some(ty.clone()), &at) else { continue };
            if tree.crate_before(hub) != Some(file.krate) || tree.crate_after(hub) == Some(file.to) {
                continue;
            }
            let line = Lines::new(&file.text).line_of(ty.syntax().text_range().start().into()) + 1;
            let bare = matches!(&ty, ast::Type::PathType(p) if p.path().is_some_and(|p| p.qualifier().is_none()));
            if !bare || imp.generic_param_list().is_some() || ty.syntax().descendants().any(|n| ast::GenericArgList::can_cast(n.kind())) {
                return Err(format!("{}: line {line}: a receiver written `{ty}`: only a type's bare name is rewritten yet", file.path));
            }
            let r = ty.syntax().text_range();
            out.impls.insert((key.clone(), r.start().into()));
            out.moved.push((key.clone(), imp.syntax().text_range().start().into(), hub, handle));
            let edits = out.edits.entry(key.clone()).or_default();
            edits.push((r.start().into(), r.end().into(), path_to(tree, handle, file.to)?));
            selves(tree, file, &imp, (hub, handle), &at, &handles, edits)?;
        }
    }
    sites(tree, calls, &mut out)?;
    Ok(out)
}

/// The changes to each `Self` in a member of `imp` its piece holds, the impl going from its hub to `handle`.
fn selves(
    tree: &Tree,
    file: &File,
    imp: &ast::Impl,
    (hub, handle): (u32, u32),
    at: &HashMap<(usize, usize), u32>,
    handles: &HashMap<usize, u32>,
    edits: &mut Vec<(usize, usize, String)>,
) -> Result<(), String> {
    let lines = Lines::new(&file.text);
    let Some(list) = imp.assoc_item_list() else { return Ok(()) };
    let tokens = list.syntax().descendants_with_tokens().filter_map(|e| e.into_token());
    for token in tokens.filter(|t| t.kind() == SyntaxKind::SELF_TYPE_KW) {
        let start = usize::from(token.text_range().start());
        if !file.holds(start) {
            continue;
        }
        // `Self::m`: the path `Self`, qualifying the path naming m.
        let inner = token.parent().and_then(|n| n.ancestors().find_map(ast::Path::cast));
        let outer = inner.as_ref().and_then(|p| p.syntax().parent()).and_then(ast::Path::cast);
        let member = outer.filter(|o| o.qualifier().as_ref() == inner.as_ref()).and_then(|o| o.segment()?.name_ref());
        let (Some(inner), Some(m)) = (inner, member) else {
            let short = &tree.layout.crates[file.to].short;
            let name = tree.index.sym(handle).and_then(|s| s.item()).map(|(_, n)| n).unwrap_or_default();
            let line = lines.line_of(start) + 1;
            return Err(format!(
                "{}: line {line}: a method going to {short}'s handle ({name}) names its hub as Self: building or returning it",
                file.path
            ));
        };
        let r = m.syntax().text_range();
        let Some(&sym) = at.get(&(r.start().into(), r.end().into())) else {
            return Err(format!("{}: line {}: Self::{m}, which the index does not read", file.path, lines.line_of(start) + 1));
        };
        let goes = tree.crate_after(sym);
        let to = match goes.and_then(|k| handles.get(&k)) {
            _ if goes == Some(file.to) => continue,
            Some(&other) if tree.crate_before(sym) != goes => other,
            _ => hub,
        };
        let r = inner.syntax().text_range();
        edits.push((r.start().into(), r.end().into(), path_to(tree, to, file.to)?));
    }
    Ok(())
}

/// The call sites the tool's table writes (columns file, line, col, end_line, end_col, text; positions as the index
/// gives them), each in the file or piece holding it.
fn sites(tree: &Tree, table: &str, out: &mut Receivers) -> Result<(), String> {
    let mut rows = table.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let Some(head) = rows.next() else { return Ok(()) };
    let head: Vec<&str> = head.split('\t').collect();
    let col = |name: &str| head.iter().position(|c| *c == name).ok_or_else(|| format!("calls: no {name} column"));
    let cols = [col("file")?, col("line")?, col("col")?, col("end_line")?, col("end_col")?, col("text")?];
    for row in rows {
        let cells: Vec<&str> = row.split('\t').collect();
        let cell = |i: usize| cells.get(cols[i]).copied().ok_or_else(|| format!("calls: {row}: too few columns"));
        let n = |i: usize| cell(i)?.parse::<u32>().map_err(|_| format!("calls: {row}: not a position"));
        let (path, from, to) = (cell(0)?, (n(1)?, n(2)?), (n(3)?, n(4)?));
        let (key, s, e) = tree.span_held(path, from, to).ok_or_else(|| format!("calls: {row}: no file of the move holds it"))?;
        out.edits.entry(key).or_default().push((s, e, cell(5)?.to_string()));
    }
    Ok(())
}
