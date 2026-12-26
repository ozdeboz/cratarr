//! The deletions (docs/versions/0.20.md, "The mover"): a unit the plan sends nowhere (`-`). A whole file goes, the files
//! of the modules declared in it with it, and its declaration leaves the file declaring it ([`crate::mods`]). An item
//! goes as a cut's piece that is never made ([`GONE`]), what follows it in its file going with it (an impl naming it,
//! [`crate::cut::follow`]); the pieces made keep the uses they need, as in any cut. A use's leaf naming a deleted item,
//! a re-export's among them, goes too ([`named`], read by [`crate::paths::prefixes`]). A crate only a deleted file
//! named leaves its manifest ([`crate::manifest::tree_needs`]), and what it alone read keeps its visibility
//! ([`crate::vis::needed`]). A test naming a deleted item goes with it, as any code naming one does.

use std::collections::BTreeSet;

use crate::plan::{Row, Unit};
use crate::tree::Tree;

/// The crate a deleted unit goes to in a cut: none, so the piece holding its chunks is never made.
pub const GONE: usize = usize::MAX;

/// The files of the modules declared in a deleted file go with it, over and over. A file the plan places itself
/// (`placed`: one it moves whole; a cut file's piece) in a deleted file's module goes where the plan sends it, declared
/// there as any file moving is; one it keeps in that module's crate is refused, every one at once.
pub fn follow_declarers(tree: &mut Tree, placed: &BTreeSet<&String>) -> Result<(), String> {
    let mut refused = BTreeSet::new();
    loop {
        let mut more = Vec::new();
        for f in tree.files.values().filter(|f| f.lib && !tree.gone.contains(&f.path)) {
            let Some(declarer) = f.module.as_ref().and_then(|m| tree.declarer(m)) else { continue };
            if !tree.gone.contains(declarer) {
                continue;
            }
            if placed.contains(&f.path) || f.held.is_some() {
                if f.to == f.krate {
                    refused.insert(format!("{}: in the module of {declarer}, which the plan deletes; the plan keeps it", f.path));
                }
                continue;
            }
            more.push(f.path.clone());
        }
        if more.is_empty() {
            break;
        }
        tree.gone.extend(more);
    }
    match refused.is_empty() {
        true => Ok(()),
        false => Err(refused.into_iter().collect::<Vec<_>>().join("\n")),
    }
}

/// Whether the plan deletes a symbol's definition: it is in a file deleted whole, or in a cut file and no piece made
/// holds it (each definition a piece holds is in [`Tree::cut_defs`]; a local item's stays with the item holding it).
pub fn named(tree: &Tree, sym: u32) -> bool {
    if tree.local.contains(&sym) {
        return false;
    }
    tree.index.defs.get(&sym).is_some_and(|(path, _)| {
        tree.gone.contains(path) || (tree.cuts.contains_key(path) && !tree.cut_defs.contains_key(&sym))
    })
}

/// The items the plan deletes from files it keeps (`<file>#<descriptors>`), for the move's report.
pub fn items(rows: &[Row], tree: &Tree) -> Vec<String> {
    rows.iter()
        .filter(|r| r.to.is_none())
        .filter_map(|r| match &r.unit {
            Unit::Item { file, descriptors } if !tree.gone.contains(file) => Some(format!("{file}#{descriptors}")),
            _ => None,
        })
        .collect()
}
