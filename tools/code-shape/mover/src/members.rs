//! An inherent impl whose members the plan parts (a method going to its owner's handle, the rest staying): it splits
//! as a private tests' module splits by its tests ([`crate::cut`]), each piece holding the impl's braces (its header's
//! lines and its closing line) around its own members. A member's chunk runs from the end of the line the member before
//! it ends on to the end of its own last line, so its docs and the blank lines before it go with it; one holding no
//! unit goes with its twin ([`crate::cut::twin`]), as an item does, or else follows what it names in the file (a macro's
//! call: [`crate::cut::follow`], home when it names nothing there). A trait's impl does not part: Rust holds it whole.

use std::collections::BTreeSet;

use ra_ap_syntax::{AstNode, ast};

use crate::cut::{Chunk, Goes, line_end, runs, twin};
use crate::edit::Lines;

/// An inherent impl's own chunks, between the line its `{` ends and the line its `}` starts, each going where its units
/// go (`units`: each unit's definition, a byte offset, and the crate it goes to); members on one line are one chunk.
/// One holding no unit and no twin follows what it names ([`Goes::Follows`]). Refused: a trait's impl, braces sharing a
/// line with a member, and a chunk holding units going to several crates.
pub fn split(path: &str, text: &str, imp: &ast::Impl, units: &[(usize, usize)]) -> Result<Vec<Chunk>, String> {
    let lines = Lines::new(text);
    let line = |at: usize| lines.line_of(at) + 1;
    let at = usize::from(imp.syntax().text_range().start());
    if imp.trait_().is_some() {
        return Err(format!("{path}: line {}: a trait's impl holds units going to several crates; Rust holds it whole", line(at)));
    }
    let apart = || format!("{path}: line {}: an impl's braces share a line with a member; splitting it is not built yet", line(at));
    let list = imp.assoc_item_list().ok_or_else(apart)?;
    let members: Vec<(usize, usize, ast::AssocItem)> = list
        .assoc_items()
        .map(|i| (usize::from(i.syntax().text_range().start()), usize::from(i.syntax().text_range().end()), i))
        .collect();
    let open = line_end(text, list.l_curly_token().ok_or_else(apart)?.text_range().end().into());
    let close = usize::from(list.r_curly_token().ok_or_else(apart)?.text_range().start());
    let runs = runs(text, &members, open);
    match (members.first(), runs.last()) {
        (Some(first), Some(last)) if first.0 >= open && last.1 <= close => {}
        _ => return Err(apart()),
    }
    let tos: Vec<BTreeSet<usize>> = runs
        .iter()
        .map(|(_, _, run)| units.iter().filter(|&&(u, _)| run.iter().any(|(s, e, _)| *s <= u && u < *e)).map(|&(_, k)| k).collect())
        .collect();
    let mut out = Vec::new();
    for (n, (start, end, run)) in runs.iter().enumerate() {
        let goes = match tos[n].iter().copied().collect::<Vec<_>>()[..] {
            [k] => Goes::To(k),
            [] => twin(n, &runs, &tos).map_or(Goes::Follows, Goes::To),
            _ => return Err(format!("{path}: line {}: one item holds units going to several crates; not built yet", line(run[0].0))),
        };
        out.push(Chunk { start: *start, end: *end, goes, inner: Vec::new() });
    }
    Ok(out)
}
