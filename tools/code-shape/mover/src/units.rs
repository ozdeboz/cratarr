//! What a unit of the plan is, as the code-shape tool reads the index (its steps/units.py and steps/cfg_test.py): a
//! function or method, a type, a top-level const or static, and a field only when the plan names it; never a module, and
//! never test code. Test code is read by lines, as the tool reads it: a unit is test code when the first line the index
//! says its definition encloses (its item's, docs and attributes included) is a test line ([`TestLines`]). The index
//! names a local item (one in a block, as a function's own types) as it names the module's own, the local items of one
//! name in one module and the module's own item of that name by one symbol: a local item is part of the item holding
//! it ([`Blocks`]).

use std::collections::BTreeSet;

use ra_ap_syntax::{AstNode, Edition, SourceFile, SyntaxKind, SyntaxNode, TextSize, ast};

use crate::edit::Lines;
use crate::index::{Index, Occ};

/// A symbol's descriptors: the symbol as written less its `rust-analyzer cargo <package> <version> `.
pub fn descriptors(symbol: &str) -> Option<&str> {
    symbol.splitn(5, ' ').nth(4)
}

/// Whether the symbol of `descriptors` is a unit; `named`, whether the plan names it (a field is a unit only then). A
/// trait's declared method (`Trait#m().`; an impl's is `impl#[Type]m().`) is its trait's: it cannot go apart from it.
pub fn is_unit(descriptors: &str, named: bool) -> bool {
    let last = descriptors.rsplit('/').next().unwrap_or(descriptors);
    let inner = |s: &str| s.contains('#');
    let trait_method = inner(last) && !last.starts_with("impl#");
    (descriptors.ends_with("().") && !trait_method)
        || (descriptors.ends_with('#') && !inner(&last[..last.len() - 1]))
        || (descriptors.ends_with('.') && (!inner(last) || named))
}

/// An attribute's text without its whitespace.
fn attr_text(attr: &ast::Attr) -> String {
    attr.syntax().text().to_string().chars().filter(|c| !c.is_whitespace()).collect()
}

/// Whether an attribute marks test code: `#[cfg(test)]`, the test-utils feature's `cfg`, `#[test]`, `#[tokio::test]`.
pub(crate) fn test_attr(attr: &ast::Attr) -> bool {
    let text = attr_text(attr);
    let body = text.strip_prefix("#[").and_then(|t| t.strip_suffix(']')).unwrap_or_default();
    let path = body.split('(').next().unwrap_or_default();
    body == "cfg(test)" || body == "cfg(any(test,feature=\"test-utils\"))" || path == "test" || path == "tokio::test"
}

/// A file's test lines (from 0), as the code-shape tool reads them: each item under a test attribute, from that
/// attribute's line to the item's last; and every line from the floor on, the floor being the first `#[cfg(test)]`
/// heading a module written in place with no production item after it (a production item: one whose keyword starts a
/// line, outside every test item).
pub struct TestLines {
    ranges: Vec<(usize, usize)>,
    floor: Option<usize>,
    /// Each item running a test (`#[test]`, `#[tokio::test]`), from its first line (its docs) to its last.
    runs: Vec<(usize, usize)>,
}

impl TestLines {
    pub fn read(text: &str) -> TestLines {
        let file = SourceFile::parse(text, Edition::Edition2024).tree();
        let lines = Lines::new(text);
        let line = |n: &SyntaxNode| lines.line_of(n.text_range().start().into());
        let last = |n: &SyntaxNode| lines.line_of(usize::from(n.text_range().end()).saturating_sub(1));
        let (mut ranges, mut heads, mut items, mut runs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for node in file.syntax().descendants() {
            let Some(item) = ast::Item::cast(node.clone()) else { continue };
            let attrs: Vec<ast::Attr> = ast::HasAttrs::attrs(&item).collect();
            if let Some(a) = attrs.iter().find(|a| test_attr(a)) {
                ranges.push((line(a.syntax()), last(&node)));
            }
            if attrs.iter().any(|a| matches!(attr_text(a).strip_prefix("#[").map(|b| b.split(['(', ']']).next()), Some(Some("test" | "tokio::test")))) {
                runs.push((line(&node), last(&node)));
            }
            let inline = ast::Module::cast(node.clone()).is_some_and(|m| m.item_list().is_some());
            if let Some(a) = attrs.iter().find(|a| attr_text(a) == "#[cfg(test)]").filter(|_| inline) {
                heads.push(line(a.syntax()));
            }
            // Its keyword: the first token after its docs and attributes.
            let keyword = node.children_with_tokens().find(|t| {
                !matches!(t.kind(), SyntaxKind::ATTR | SyntaxKind::COMMENT | SyntaxKind::WHITESPACE)
            });
            if let Some(k) = keyword.filter(|_| production_kind(&item)) {
                let at = usize::from(k.text_range().start());
                if lines.offset(lines.line_of(at) as u32, 0) == Some(at) {
                    items.push(lines.line_of(at));
                }
            }
        }
        let tested = |k: usize| ranges.iter().any(|&(a, b)| a <= k && k <= b);
        let production: Vec<usize> = items.into_iter().filter(|&k| !tested(k)).collect();
        let floor = heads.into_iter().filter(|&i| !production.iter().any(|&k| k > i)).min();
        TestLines { ranges, floor, runs }
    }

    /// Whether a line is in an item running a test, its docs included: never a unit, whatever the code-shape tool counts.
    pub fn runs(&self, line: usize) -> bool {
        self.runs.iter().any(|&(a, b)| a <= line && line <= b)
    }

    pub fn is_test(&self, line: usize) -> bool {
        self.floor.is_some_and(|f| line >= f) || self.ranges.iter().any(|&(a, b)| a <= line && line <= b)
    }
}

/// Whether a file holds a production item outside test code, a module's declaration among them: one of a kind the
/// tool counts ([`production_kind`]), no use, under no test attribute and outside its [`TestLines`].
pub fn holds_production(text: &str) -> bool {
    use ra_ap_syntax::ast::HasModuleItem;
    let (tests, lines) = (TestLines::read(text), Lines::new(text));
    SourceFile::parse(text, Edition::Edition2024).tree().items().any(|i| {
        let at = usize::from(i.syntax().text_range().start());
        production_kind(&i)
            && !matches!(i, ast::Item::Use(_))
            && !ast::HasAttrs::attrs(&i).any(|a| test_attr(&a))
            && !tests.is_test(lines.line_of(at))
    })
}

/// The kinds of item the tool counts as production: functions, impls, types, traits, consts, statics, modules, uses and
/// macro_rules.
fn production_kind(item: &ast::Item) -> bool {
    !matches!(item, ast::Item::ExternBlock(_) | ast::Item::ExternCrate(_) | ast::Item::MacroCall(_) | ast::Item::MacroDef(_))
}

/// A file's blocks (function bodies, and every other block): an item defined in one is a local item, named by no path
/// outside its block, so it goes with the item holding it.
pub struct Blocks(SyntaxNode);

impl Blocks {
    pub fn read(text: &str) -> Blocks {
        Blocks(SourceFile::parse(text, Edition::Edition2024).tree().syntax().clone())
    }

    /// The block declaring the definition whose name starts at byte `at` (the innermost holding it): its bytes.
    pub fn block(&self, at: usize) -> Option<(usize, usize)> {
        let token = self.0.token_at_offset(TextSize::from(at as u32)).right_biased()?;
        let range = token.parent_ancestors().find(|n| n.kind() == SyntaxKind::STMT_LIST)?.text_range();
        Some((range.start().into(), range.end().into()))
    }

    /// Whether the definition whose name starts at byte `at` is in a block.
    pub fn hold(&self, at: usize) -> bool {
        self.block(at).is_some()
    }
}

/// A unit's definition: its descriptors, its occurrence, and whether it is a local item's ([`Blocks`]).
pub struct UnitDef<'a> {
    pub d: &'a str,
    pub o: Occ,
    pub local: bool,
}

/// A file's units: its definitions that are units, each outside test code by the first line it encloses, and outside
/// any item running a test (a test with docs above its attribute among them) (`named`: the descriptors the plan names
/// in it), with their descriptors.
pub fn unit_defs<'a>(index: &'a Index, path: &str, text: &str, named: &BTreeSet<&str>) -> Vec<UnitDef<'a>> {
    let (tests, blocks, lines) = (TestLines::read(text), Blocks::read(text), Lines::new(text));
    let mut out = Vec::new();
    for o in index.files.get(path).into_iter().flatten().filter(|o| o.def) {
        let Some(d) = descriptors(&index.names[o.sym as usize]) else { continue };
        let first = o.first.unwrap_or(o.line) as usize;
        if is_unit(d, named.contains(d)) && !tests.is_test(first) && !tests.runs(first) {
            let local = lines.offset(o.line, o.col).is_some_and(|at| blocks.hold(at));
            out.push(UnitDef { d, o: *o, local });
        }
    }
    out
}

/// A file's units by their descriptors (see [`unit_defs`]): those defined outside a block, and the local items' (defined
/// in blocks alone: of a local item's descriptors and the module's own item's, the module's item is the unit).
pub struct Units {
    pub top: BTreeSet<String>,
    pub local: BTreeSet<String>,
}

/// A plan row's item that is test code ([`test_helper`]).
#[derive(Debug, PartialEq, Eq)]
pub enum Helper {
    /// One in a module of its own (a helper of a test the tables send with it): its modules (from its crate's root)
    /// and its name, as the test-moves table names a test ([`crate::test_moves`]).
    Placed(Vec<String>, String),
    /// One in a test's body (the index names it as its module's item): it goes with the item holding it.
    Carried,
}

/// A plan row's item that is test code ([`Helper`]); none for any other descriptor (a trait impl's member among them).
pub fn test_helper(index: &Index, path: &str, text: &str, d: &str) -> Option<Helper> {
    let defs: Vec<&Occ> = index.files.get(path)?.iter().filter(|o| o.def && descriptors(&index.names[o.sym as usize]) == Some(d)).collect();
    let o = *defs.first()?;
    if !is_unit(d, true) || !TestLines::read(text).is_test(o.first.unwrap_or(o.line) as usize) {
        return None;
    }
    let (blocks, lines) = (Blocks::read(text), Lines::new(text));
    if defs.iter().all(|o| lines.offset(o.line, o.col).is_some_and(|at| blocks.hold(at))) {
        return Some(Helper::Carried);
    }
    let mut modules: Vec<String> = d.split('/').map(String::from).collect();
    let name = helper_name(&modules.pop()?)?;
    (!modules.is_empty()).then_some(Helper::Placed(modules, name))
}

/// A test helper's name as the test-moves table names it, from its descriptors' last segment: a free item's own, or an
/// inherent impl's method as `impl#[Type]method` (a lifted one's row, [`crate::test_moves::at`]); none for another (a
/// trait impl's member, a field, a variant).
fn helper_name(last: &str) -> Option<String> {
    let name = last.strip_suffix("().").or_else(|| last.strip_suffix('#')).or_else(|| last.strip_suffix('.'))?;
    let plain = |s: &str| !s.is_empty() && !s.contains(['#', '[', ']', '`']);
    if let Some(rest) = name.strip_prefix("impl#[") {
        let (ty, method) = rest.split_once(']')?;
        return (last.ends_with("().") && plain(ty) && plain(method)).then(|| name.to_string());
    }
    (!name.contains(['#', '[', '`'])).then(|| name.to_string())
}

/// A file's [`Units`].
pub fn units(index: &Index, path: &str, text: &str, named: &BTreeSet<&str>) -> Units {
    let defs = unit_defs(index, path, text, named);
    let top: BTreeSet<String> = defs.iter().filter(|u| !u.local).map(|u| u.d.to_string()).collect();
    let local = defs.iter().filter(|u| u.local && !top.contains(u.d)).map(|u| u.d.to_string()).collect();
    Units { top, local }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_helpers_name_is_a_free_items_or_an_inherent_impls_methods() {
        assert_eq!(helper_name("build()."), Some("build".to_string()));
        assert_eq!(helper_name("Fixture#"), Some("Fixture".to_string()));
        assert_eq!(helper_name("impl#[Library]build()."), Some("impl#[Library]build".to_string()), "a lifted method's row");
        for d in ["impl#[Library][Display]fmt().", "Kind#Variant.", "Fixture#field."] {
            assert_eq!(helper_name(d), None, "{d}");
        }
    }

    #[test]
    fn a_unit_is_a_function_a_type_or_a_top_level_value() {
        for d in ["serve/foo/most().", "serve/foo/impl#[Foo]new().", "serve/foo/impl#[Foo][Display]fmt().", "a/Tr#", "a/Foo#", "a/MOST."] {
            assert!(is_unit(d, false), "{d}");
        }
        for d in ["serve/foo/", "a/impl#[Foo]", "a/Foo#0.", "a/Kind#Variant.", "a/m!", "a/f().[T]", "a/impl#[Foo]LIMIT."] {
            assert!(!is_unit(d, false), "{d}");
        }
        // A trait's declared method is its trait's: it cannot go apart from it.
        assert!(!is_unit("a/Tr#f().", false), "a trait's method");
        assert!(is_unit("catalogue/Catalogue#facts.", true), "a field the plan names");
    }

    /// Whether the function named `name` in `text` is test code, by its first line (its docs and attributes included,
    /// as the index encloses a definition).
    fn tested(text: &str, name: &str) -> bool {
        let file = SourceFile::parse(text, Edition::Edition2024).tree();
        let at = text.find(&format!("fn {name}")).unwrap() + 3;
        let token = file.syntax().token_at_offset((at as u32).into()).right_biased().unwrap();
        let item = token.parent_ancestors().find(|n| ast::Fn::can_cast(n.kind())).unwrap();
        TestLines::read(text).is_test(Lines::new(text).line_of(item.text_range().start().into()))
    }

    #[test]
    fn test_code_is_each_item_under_a_test_attribute_from_its_attribute_on() {
        let text = "fn a() {}\n#[cfg(test)]\nmod tests {\n    fn b() {}\n}\n#[test]\nfn c() {}\n\
                    #[cfg(any(test, feature = \"test-utils\"))]\npub fn d() {}\n#[cfg(not(test))]\nfn e() {}\n\
                    /// Docs first: its first line is no test line.\n#[cfg(any(test, feature = \"test-utils\"))]\npub fn f() {}\n";
        assert!(!tested(text, "a") && tested(text, "b") && tested(text, "c") && tested(text, "d"));
        assert!(!tested(text, "e") && !tested(text, "f"));
    }

    #[test]
    fn every_line_from_the_tests_module_on_is_a_test_line_when_no_production_follows() {
        let floor = "fn a() {}\n#[cfg(test)]\nmod tests {\n    fn b() {}\n}\n// After the floor: no production item.\nm!();\n";
        let lines = TestLines::read(floor);
        assert_eq!(lines.floor, Some(1));
        assert!(lines.is_test(5) && !lines.is_test(0));
        let more = "#[cfg(test)]\nmod tests {}\nmacro_rules! m { () => {} }\n";
        assert_eq!(TestLines::read(more).floor, None, "a production item after it");
    }

    #[test]
    fn an_item_in_a_block_is_local_and_one_in_a_module_or_an_impl_is_not() {
        let text = "struct Top;\nimpl Top {\n    fn m() {\n        struct InM;\n    }\n}\nfn f() {\n    const C: u8 = 1;\n    \
            struct S {\n        n: u8,\n    }\n    { enum E {} }\n}\nmod inline {\n    fn g() {}\n}\n\
            static L: u8 = { const K: u8 = 2; K };\n";
        let blocks = Blocks::read(text);
        let local = |name: &str| blocks.hold(text.find(name).unwrap());
        let (s, n) = (text.find("S {").unwrap(), text.find("n:").unwrap());
        assert_eq!(blocks.block(s), blocks.block(n), "a local struct's field is declared in the struct's block");
        assert!(blocks.block(text.find("E {}").unwrap()).is_some_and(|(a, b)| s < a && b < text.find("mod inline").unwrap()));
        for name in ["InM", "C:", "S {", "n:", "E {}", "K:"] {
            assert!(local(name), "{name}");
        }
        for name in ["Top;", "m()", "f()", "inline", "g()", "L:"] {
            assert!(!local(name), "{name}");
        }
    }
}
