//! B1a, the move's first half (docs/versions/0.20.md, "The mover"): the plan less the methods bound for an owner's handle.
//! Such a method is an inherent impl's member whose hub stays (the plan sends neither the hub's file nor its item to the
//! method's crate), going to a crate the handles table gives a handle, and not among the tool's lifts (those become free
//! functions, not methods on a handle). Each stays where it is. A whole file holding one goes as its other units' rows:
//! the cut keeps the hub's impl in its file and moves the rest. B1b moves the held methods onto the handles.

use std::collections::{BTreeMap, BTreeSet};

use ra_ap_syntax::{AstNode, Edition, SourceFile, ast};

use crate::edit::Lines;
use crate::impls::named;
use crate::paths::occurrences_at;
use crate::plan::{Row, Unit, table};
use crate::tree::Tree;
use crate::units::{descriptors, unit_defs};

/// `rows` less the methods bound for a handle (`handles`: the tool's handles table; `lifts`: its lifts table). No
/// handles table is a refusal: the hold would keep nothing back, every handle-bound method moving in B1a.
pub fn rows(tree: &Tree, rows: &[Row], handles: &str, lifts: &str) -> Result<Vec<Row>, String> {
    let handled: BTreeSet<String> = table(handles, "handles")?.into_keys().collect();
    if handled.is_empty() {
        return Err("--b1a needs the handles table (the plan tool's handles.tsv): with none the hold keeps nothing back".into());
    }
    let lifted: BTreeSet<String> = table(lifts, "lifts")?.into_keys().collect();
    let mut wholes: BTreeMap<&str, Option<&str>> = BTreeMap::new();
    let mut items: BTreeMap<(&str, &str), Option<&str>> = BTreeMap::new();
    for r in rows {
        match &r.unit {
            Unit::File(p) => wholes.insert(p, r.to.as_deref()),
            Unit::Item { file, descriptors } => items.insert((file, descriptors), r.to.as_deref()),
        };
    }
    // Whether the plan sends a hub to `to` with its methods: its file whole, or its item.
    let along = |hub: u32, to: &str| {
        let Some((file, _)) = tree.index.defs.get(&hub) else { return false };
        let d = descriptors(&tree.index.names[hub as usize]).unwrap_or_default();
        wholes.get(file.as_str()).or_else(|| items.get(&(file.as_str(), d))).copied().flatten() == Some(to)
    };
    let mut held: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    let mut out = Vec::new();
    for r in rows {
        let Some(to) = r.to.as_deref().filter(|to| handled.contains(*to) && **to != r.from) else {
            out.push(r.clone());
            continue;
        };
        let path = match &r.unit {
            Unit::File(p) | Unit::Item { file: p, .. } => p,
        };
        let key = (path.clone(), to.to_string());
        if !held.contains_key(&key) {
            let found = members(tree, path, to, &along).into_iter().filter(|d| !lifted.contains(&format!("{path}#{d}")));
            held.insert(key.clone(), found.collect());
        }
        let here = &held[&key];
        match &r.unit {
            Unit::Item { descriptors, .. } if here.contains(descriptors) => {}
            Unit::File(_) if !here.is_empty() => {
                let file = &tree.files[path];
                let defs = unit_defs(&tree.index, path, &file.text, &BTreeSet::new());
                let rest: BTreeSet<&str> = defs.iter().filter(|u| !u.local && !here.contains(u.d)).map(|u| u.d).collect();
                for d in rest {
                    let unit = Unit::Item { file: path.clone(), descriptors: d.to_string() };
                    out.push(Row { unit, from: r.from.clone(), to: r.to.clone(), why: r.why.clone() });
                }
            }
            _ => out.push(r.clone()),
        }
    }
    Ok(out)
}

/// The descriptors of the units in `path`'s inherent impls whose hub, a type of the file's crate, does not go to `to`.
fn members(tree: &Tree, path: &str, to: &str, along: &dyn Fn(u32, &str) -> bool) -> Vec<String> {
    let Some(file) = tree.files.get(path) else { return Vec::new() };
    let syntax = SourceFile::parse(&file.text, Edition::Edition2024).tree();
    let at = occurrences_at(tree, file);
    let stays = |i: &ast::Impl| {
        let hub = named(i.self_ty(), &at).map(|(hub, _)| hub);
        i.trait_().is_none() && hub.is_some_and(|h| tree.crate_before(h) == Some(file.krate) && !along(h, to))
    };
    let impls = syntax.syntax().descendants().filter_map(ast::Impl::cast).filter(stays);
    let ranges: Vec<(usize, usize)> = impls.map(|i| (i.syntax().text_range().start().into(), i.syntax().text_range().end().into())).collect();
    let lines = Lines::new(&file.text);
    let inside = |at: usize| ranges.iter().any(|&(s, e)| s <= at && at < e);
    let defs = unit_defs(&tree.index, path, &file.text, &BTreeSet::new());
    defs.iter().filter(|u| !u.local && lines.offset(u.o.line, u.o.col).is_some_and(inside)).map(|u| u.d.to_string()).collect()
}
