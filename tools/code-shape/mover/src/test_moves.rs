//! The test-moves table ([`crate::run::Rules::test_moves`], docs/versions/0.20.md, "The mover": the tests): where each
//! test calling a moved method goes. `stay` keeps it in its file's crate, its call sites importing the trait; `move` sends
//! it to its owner's crate, beside the trait's file ([`crate::traits::tests_beside`]); `b1b` keeps it home with its file
//! for B1b to settle, its call sites the trait-uses table's. A test is found by its file's syntax: its modules below the
//! file's, then its name. The table names every test of a file the move cuts ([`all`]).

use std::collections::BTreeMap;

use ra_ap_syntax::ast::{HasModuleItem, HasName};
use ra_ap_syntax::{AstNode, Edition, SourceFile, ast};

/// A test the table places: its modules (from its crate's root), its name, the crate it goes to, whether it moves, and
/// the moved methods it calls (their units).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub modules: Vec<String>,
    pub name: String,
    pub to: String,
    pub moves: bool,
    pub methods: Vec<String>,
}

/// The tests the table places, by their files.
pub fn read(table: &str) -> Result<BTreeMap<String, Vec<Placed>>, String> {
    let mut out: BTreeMap<String, Vec<Placed>> = BTreeMap::new();
    let mut lines = table.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let Some(head) = lines.next() else { return Ok(out) };
    let head: Vec<&str> = head.split('\t').collect();
    let col = |name: &str| head.iter().position(|c| *c == name).ok_or_else(|| format!("test moves: no {name} column"));
    let (test, file, how, krate, methods) = (col("test")?, col("file")?, col("how")?, col("crate")?, col("methods")?);
    for line in lines {
        let cells: Vec<&str> = line.split('\t').collect();
        let cell = |i: usize| cells.get(i).copied().ok_or_else(|| format!("test moves: {line}: too few columns"));
        // A b1b row waits at home with its file, whatever crate it says: B1b settles it.
        let (moves, home) = match cell(how)? {
            "move" => (true, false),
            "stay" => (false, false),
            "b1b" => (false, true),
            other => return Err(format!("test moves: {line}: a test going {other}?")),
        };
        let (_, descriptors) = cell(test)?.split_once('#').ok_or_else(|| format!("test moves: {line}: a test with no descriptors"))?;
        let mut modules: Vec<String> = descriptors.split('/').map(str::to_string).collect();
        let name = modules.pop().and_then(|s| s.strip_suffix("().").map(str::to_string));
        let name = name.ok_or_else(|| format!("test moves: {line}: a test that is no function"))?;
        let methods = cell(methods)?.split(',').filter(|m| !m.is_empty()).map(str::to_string).collect();
        let to = if home { String::new() } else { cell(krate)?.to_string() };
        out.entry(cell(file)?.to_string()).or_default().push(Placed { modules, name, to, moves, methods });
    }
    Ok(out)
}

/// A file's tests (functions under `#[test]`, at any depth): where each one's name is, and that name.
pub fn all(text: &str) -> Vec<(usize, String)> {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let test = |a: &ast::Attr| {
        let t: String = a.syntax().text().to_string().split_whitespace().collect();
        t == "#[test]" || t.starts_with("#[tokio::test")
    };
    file.syntax()
        .descendants()
        .filter_map(ast::Fn::cast)
        .filter(|f| ast::HasAttrs::attrs(f).any(|a| test(&a)))
        .filter_map(|f| f.name().map(|n| (usize::from(n.syntax().text_range().start()), n.text().to_string())))
        .collect()
}

/// Where a test's name is in its file's text (`within`: the file's own module): its modules below the file's, each
/// written inline, then its function. None where the file holds no such test.
pub fn at(text: &str, within: &[String], placed: &Placed) -> Option<usize> {
    let below = placed.modules.strip_prefix(within)?;
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let mut items: Vec<ast::Item> = file.items().collect();
    for m in below {
        let list = items.iter().find_map(|i| match i {
            ast::Item::Module(x) if x.name().is_some_and(|n| n.text() == m.as_str()) => x.item_list(),
            _ => None,
        })?;
        items = list.items().collect();
    }
    // A method of an inherent impl of a type named so (`impl#[Type]method`, a lifted one's row): where its name starts.
    if let Some((ty, method)) = placed.name.strip_prefix("impl#[").and_then(|r| r.split_once(']')) {
        let of_type = |imp: &ast::Impl| {
            imp.trait_().is_none()
                && matches!(imp.self_ty(), Some(ast::Type::PathType(p)) if p.path().and_then(|p| p.segment()?.name_ref()).is_some_and(|n| n.text() == ty))
        };
        let impls = items.iter().filter_map(|i| if let ast::Item::Impl(imp) = i { Some(imp) } else { None }).filter(|imp| of_type(imp));
        let mut fns = impls.flat_map(|imp| imp.assoc_item_list().into_iter().flat_map(|l| l.assoc_items()));
        let name = fns.find_map(|m| if let ast::AssocItem::Fn(f) = m { f.name().filter(|n| n.text() == method) } else { None })?;
        return Some(usize::from(name.syntax().text_range().start()));
    }
    // A test, or a helper the plan sends with one (a function, a type, a const or static).
    let name = items.iter().find_map(|i| {
        let n = match i {
            ast::Item::Fn(f) => f.name(),
            ast::Item::Const(c) => c.name(),
            ast::Item::Static(s) => s.name(),
            ast::Item::Struct(s) => s.name(),
            ast::Item::Enum(e) => e.name(),
            ast::Item::TypeAlias(t) => t.name(),
            _ => None,
        };
        n.filter(|n| n.text() == placed.name.as_str())
    })?;
    Some(usize::from(name.syntax().text_range().start()))
}

#[cfg(test)]
mod tests {
    use super::{Placed, at, read};

    #[test]
    fn a_test_is_read_by_its_modules_and_name_and_a_b1b_one_stays_home() {
        let table = "test\tfile\thow\tcrate\tmethods\twhy\nx.rs#a/tests/t().\tx.rs\tmove\tb\tm,n\t\nx.rs#a/tests/u().\tx.rs\tb1b\tc\t\t\n";
        let read = read(table).unwrap();
        let methods = vec!["m".into(), "n".into()];
        let placed = Placed { modules: vec!["a".into(), "tests".into()], name: "t".into(), to: "b".into(), moves: true, methods };
        let home = Placed { modules: vec!["a".into(), "tests".into()], name: "u".into(), to: String::new(), moves: false, methods: vec![] };
        assert_eq!(read["x.rs"], vec![placed.clone(), home], "b1b's, B1b's to settle, wait at home, a crate said or not");
        let text = "fn t() {}\nmod tests {\n    fn t() {}\n}\n";
        assert_eq!(at(text, &["a".to_string()], &placed), Some(text.rfind("t()").unwrap()));
        assert_eq!(at(text, &["c".to_string()], &placed), None, "another module's file");
    }

    #[test]
    fn a_helper_that_is_an_inherent_impls_method_is_found_in_that_impl() {
        let text = "pub mod testing {\n    impl Library {\n        pub fn build(&self) {}\n    }\n    impl Other {\n        pub fn build(&self) {}\n    }\n}\n";
        let placed = Placed { modules: vec!["a".into(), "testing".into()], name: "impl#[Library]build".into(), to: "b".into(), moves: true, methods: vec![] };
        assert_eq!(at(text, &["a".to_string()], &placed), Some(text.find("build").unwrap()));
        let other = Placed { name: "impl#[Other]build".into(), ..placed };
        assert_eq!(at(text, &["a".to_string()], &other), Some(text.rfind("build").unwrap()));
    }
}
