//! A `macro_rules!` is seen below its definition alone: in its module after it, and in the modules declared there. A
//! caller the move writes where that does not reach (a trait's method in its trait's file, beside the macro's module)
//! reads it by path: the macro is exported after its definition (`pub(crate) use <name>;`), and the caller's file
//! imports it (`use crate::<its module>::<name>;`). Read in the files the move writes, as written: the macro goes to
//! its callers' crate ([`crate::tree`]), so the two are in one crate. A macro of one name defined in two written files
//! of a crate, or exported by `#[macro_export]`, is left as it is; so is a call in an inline module.

use std::collections::BTreeMap;

use ra_ap_syntax::ast::{HasModuleItem, HasName};
use ra_ap_syntax::{AstNode, Edition, SourceFile, ast};

use crate::layout::Layout;

/// The written files' texts (by path) with each macro read beyond its reach exported, and its callers importing it.
pub fn by_path(layout: &Layout, texts: &mut BTreeMap<String, String>) {
    // Each crate's macros, by the crate and name: where each of that name is defined.
    let mut defined: BTreeMap<(usize, String), Vec<Def>> = BTreeMap::new();
    for (path, text) in texts.iter() {
        let Some((k, module)) = module_of(layout, path) else { continue };
        for (name, exported) in macros(text) {
            // One `#[macro_export]`ed is at the crate's root already: none of its name is read by path here.
            let module = (!exported).then(|| module.clone());
            defined.entry((k, name)).or_default().push(Def { path: path.clone(), module });
        }
    }
    let mut imports: Vec<(String, String)> = Vec::new();
    let mut exports: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for ((k, name), at) in &defined {
        let [Def { path: home, module: Some(module) }] = &at[..] else { continue };
        for (path, text) in texts.iter().filter(|(p, _)| *p != home) {
            let Some((kf, caller)) = module_of(layout, path) else { continue };
            if kf != *k || caller.starts_with(module) || !calls_at_top(text, name) || binds(text, name) {
                continue;
            }
            let path_of = if module.is_empty() { format!("crate::{name}") } else { format!("crate::{}::{name}", module.join("::")) };
            imports.push((path.clone(), format!("use {path_of};")));
            exports.entry(home.clone()).or_default().push(name.clone());
        }
    }
    // A macro its file exports by a use already keeps that one.
    exports.retain(|home, names| {
        names.retain(|n| !uses_bind(&texts[home], n));
        !names.is_empty()
    });
    for (path, names) in exports {
        let text = texts.get_mut(&path).expect("a written file");
        *text = exported(text, &names);
    }
    for (path, line) in imports {
        let text = texts.get_mut(&path).expect("a written file");
        *text = with_use(text, &line);
    }
}

/// Where a macro is defined: its file, and its module there (none: exported at the crate's root).
struct Def {
    path: String,
    module: Option<Vec<String>>,
}

/// A file's crate and module path, read from where it is: its crate's library folder's file, `mod.rs` its folder's
/// module and the library's root the crate's. None for a file outside that folder (a test, a build script).
fn module_of(layout: &Layout, path: &str) -> Option<(usize, Vec<String>)> {
    let k = layout.crate_of_file(path)?;
    let krate = &layout.crates[k];
    if *path == krate.lib_file {
        return Some((k, Vec::new()));
    }
    let rel = path.strip_prefix(&format!("{}/", krate.src))?.strip_suffix(".rs")?;
    let mut parts: Vec<String> = rel.split('/').map(str::to_string).collect();
    if parts.last().is_some_and(|p| p == "mod") {
        parts.pop();
    }
    Some((k, parts))
}

/// The `macro_rules!` a file defines at its top: each one's name, and whether it is `#[macro_export]`ed.
fn macros(text: &str) -> Vec<(String, bool)> {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let rules = file.items().filter_map(|i| if let ast::Item::MacroRules(m) = i { Some(m) } else { None });
    rules
        .filter_map(|m| {
            let exported = ast::HasAttrs::attrs(&m).any(|a| a.path().is_some_and(|p| p.syntax().text() == "macro_export"));
            Some((m.name()?.text().to_string(), exported))
        })
        .collect()
}

/// Whether a file calls macro `name` outside every inline module of it.
fn calls_at_top(text: &str, name: &str) -> bool {
    let inline = crate::mods::inline_bodies(&SourceFile::parse(text, Edition::Edition2024).tree());
    crate::cut::macro_calls(text, name).into_iter().any(|at| !inline.iter().any(|&(s, e)| s <= at && at < e))
}

/// Whether a file's top binds `name` already: a macro of its own, or a use binding it ([`uses_bind`]).
fn binds(text: &str, name: &str) -> bool {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let own = file.items().any(|i| matches!(i, ast::Item::MacroRules(m) if m.name().is_some_and(|n| n.text() == name)));
    own || uses_bind(text, name)
}

/// Whether a use at a file's top binds `name`: a leaf whose last segment, or its alias, is it.
fn uses_bind(text: &str, name: &str) -> bool {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let uses = file.items().filter_map(|i| if let ast::Item::Use(u) = i { Some(u) } else { None });
    uses.flat_map(|u| u.syntax().descendants().filter_map(ast::UseTree::cast).collect::<Vec<_>>()).filter(|t| t.use_tree_list().is_none()).any(|t| {
        let bound = t.rename().and_then(|r| r.name()).map(|n| n.text().to_string());
        let last = t.path().and_then(|p| p.segment()).map(|s| s.syntax().text().to_string());
        bound.or(last).is_some_and(|b| b == name)
    })
}

/// A text with each macro of `names` exported right after its definition.
fn exported(text: &str, names: &[String]) -> String {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let mut ends: Vec<(usize, &String)> = file
        .items()
        .filter_map(|i| if let ast::Item::MacroRules(m) = i { Some(m) } else { None })
        .filter_map(|m| {
            let n = m.name()?.text().to_string();
            let name = names.iter().find(|x| **x == n)?;
            Some((usize::from(m.syntax().text_range().end()), name))
        })
        .collect();
    ends.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    ends.dedup();
    let mut out = text.to_string();
    for (at, name) in ends {
        out.insert_str(at, &format!("\npub(crate) use {name};"));
    }
    out
}

/// A text with `line` (a use) after its last top use, else after its module doc, else at its start.
fn with_use(text: &str, line: &str) -> String {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let last = file.items().filter(|i| matches!(i, ast::Item::Use(_))).map(|u| usize::from(u.syntax().text_range().end())).max();
    let at = match last {
        Some(e) => text[e..].find('\n').map_or(text.len(), |i| e + i + 1),
        None => crate::inner::after_inner(file.syntax(), text, 0),
    };
    let mut out = text.to_string();
    let lead = if at > 0 && !out[..at].ends_with('\n') { "\n" } else { "" };
    out.insert_str(at, &format!("{lead}{line}\n"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_use_goes_after_the_last_use_else_after_the_module_doc() {
        assert_eq!(with_use("//! A.\nuse a::B;\n\nfn f() {}\n", "use crate::m::x;"), "//! A.\nuse a::B;\nuse crate::m::x;\n\nfn f() {}\n");
        assert_eq!(with_use("//! A.\n\nfn f() {}\n", "use crate::m::x;"), "//! A.\nuse crate::m::x;\n\nfn f() {}\n");
    }

    #[test]
    fn a_macro_is_exported_after_its_definition() {
        let text = "macro_rules! m {\n    () => {};\n}\n\nfn f() {}\n";
        assert_eq!(exported(text, &["m".to_string()]), "macro_rules! m {\n    () => {};\n}\npub(crate) use m;\n\nfn f() {}\n");
    }

    #[test]
    fn a_use_binding_the_name_or_an_inline_modules_call_needs_no_import() {
        assert!(binds("use crate::a::{m, n};\n", "m"));
        assert!(!binds("use crate::a::mm;\n", "m"));
        assert!(!calls_at_top("mod tests {\n    fn f() {\n        m!();\n    }\n}\n", "m"));
        assert!(calls_at_top("fn f() {\n    m!();\n}\n", "m"));
    }
}
