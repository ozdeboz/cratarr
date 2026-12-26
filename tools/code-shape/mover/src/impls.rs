//! Impls after the move. Rust allows an inherent impl only in its type's crate, and a trait's impl in its trait's crate
//! or its type's: an impl the move would put elsewhere is refused, but for an inherent impl whose receiver becomes its
//! crate's handle ([`crate::receiver`]; a crate with no handle keeps the refusal). An impl is judged by the crates its
//! type and trait are in before the move and after it, each read from the index at its name; one whose type or trait the
//! index does not name in the workspace (a type of std, a type parameter) is judged by what it does name, and one not
//! allowed before is left alone.

use std::collections::{BTreeSet, HashMap};

use ra_ap_syntax::{AstNode, ast};

use crate::paths::{Occurrences, occurrences_at};
use crate::tree::{File, Tree};

/// The symbol a type or trait's path names, by its last name's occurrence.
pub(crate) fn named(ty: Option<ast::Type>, at: &HashMap<(usize, usize), u32>) -> Option<(u32, String)> {
    let ast::Type::PathType(p) = ty? else { return None };
    let name = p.path()?.segment()?.name_ref()?;
    let r = name.syntax().text_range();
    Some((*at.get(&(r.start().into(), r.end().into()))?, name.text().to_string()))
}

/// Whether an impl in crate `here` is allowed, its type and trait in the crates given (`None`: outside the workspace).
pub fn allowed(here: usize, ty: Option<usize>, trait_: Option<Option<usize>>) -> bool {
    match trait_ {
        None => ty == Some(here),
        Some(t) => ty == Some(here) || t == Some(here),
    }
}

/// A file's inherent impls that name a self type, each with it.
pub type TypedImpls = Vec<(ast::Impl, ast::Type)>;

/// A file's inherent impls that name a self type ([`TypedImpls`]) and the file's occurrences ([`occurrences_at`]); none for
/// a file holding no such impl.
pub fn typed_impls(tree: &Tree, file: &File) -> Option<(TypedImpls, Occurrences)> {
    let impls: Vec<_> = file.impls_held(true).into_iter().filter_map(|i| i.self_ty().map(|t| (i, t))).collect();
    (!impls.is_empty()).then(|| (impls, occurrences_at(tree, file)))
}

/// Refuses the move when an impl allowed where it is would not be after it; but for those whose receiver becomes a
/// handle (`handled`: each one's file key and where its self type starts, [`crate::receiver`]).
pub fn kept(tree: &Tree, handled: &BTreeSet<(String, usize)>) -> Result<(), String> {
    let short = |k: Option<usize>| k.map_or("no crate of the workspace".to_string(), |k| tree.layout.crates[k].short.clone());
    for file in tree.files.values().filter(|f| f.lib) {
        let impls = file.impls_held(false);
        if impls.is_empty() {
            continue;
        }
        let at = occurrences_at(tree, file);
        for imp in impls {
            let start = imp.self_ty().map(|t| usize::from(t.syntax().text_range().start()));
            if start.is_some_and(|s| handled.contains(&(file.key.clone(), s))) {
                continue;
            }
            let Some((ty, ty_name)) = named(imp.self_ty(), &at) else { continue };
            let tr = imp.trait_().map(|t| named(Some(t), &at));
            let before = allowed(file.krate, tree.crate_before(ty), tr.clone().map(|t| t.and_then(|(s, _)| tree.crate_before(s))));
            let after = allowed(file.to, tree.crate_after(ty), tr.clone().map(|t| t.and_then(|(s, _)| tree.crate_after(s))));
            if before && !after {
                let what = match &tr {
                    None => format!("an impl of {ty_name}"),
                    Some(t) => format!("an impl of {} for {ty_name}", t.as_ref().map_or("its trait", |(_, n)| n.as_str())),
                };
                let mut why = format!("its type in {}", short(tree.crate_after(ty)));
                if let Some(t) = &tr {
                    why.push_str(&format!(", its trait in {}", short(t.as_ref().and_then(|(s, _)| tree.crate_after(*s)))));
                }
                return Err(format!("{}: {what} would be in {}, {why}", file.path, tree.layout.crates[file.to].short));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::allowed;

    #[test]
    fn an_impl_is_allowed_in_its_types_crate_or_a_traits_in_its_traits() {
        assert!(allowed(1, Some(1), None) && !allowed(1, Some(0), None), "inherent: its type's crate alone");
        assert!(allowed(1, Some(1), Some(None)) && allowed(1, Some(0), Some(Some(1))), "a trait's: either");
        assert!(!allowed(1, Some(0), Some(None)) && !allowed(1, None, Some(Some(0))), "neither");
    }
}
