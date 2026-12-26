//! SCIP symbols as rust-analyzer writes them (`rust-analyzer cargo <package> <version> <descriptors>`), read for what
//! the mover needs: a symbol's package, and the module it is or is defined in. A module's descriptors are its names below
//! the crate's root, each a namespace; the root itself is `crate/`.

use scip::types::descriptor::Suffix;

/// A module before the move: its package, and its names below the crate's root (none for the root).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ModPath {
    pub package: String,
    pub path: Vec<String>,
}

impl ModPath {
    pub fn parent(&self) -> Option<ModPath> {
        let n = self.path.len().checked_sub(1)?;
        Some(ModPath { package: self.package.clone(), path: self.path[..n].to_vec() })
    }
}

/// A symbol read: its package, and its descriptors' names and kinds.
#[derive(Clone, Debug)]
pub struct Sym {
    pub package: String,
    pub descs: Vec<(String, Suffix)>,
}

impl Sym {
    /// A global symbol read; `None` for a local one, or one that does not read.
    pub fn parse(symbol: &str) -> Option<Sym> {
        if symbol.is_empty() || scip::symbol::is_local_symbol(symbol) {
            return None;
        }
        let s = scip::symbol::parse_symbol(symbol).ok()?;
        let descs = s.descriptors.iter().map(|d| (d.name.clone(), d.suffix.enum_value_or_default())).collect();
        Some(Sym { package: s.package.name.clone(), descs })
    }

    fn leading_namespaces(&self) -> usize {
        self.descs.iter().take_while(|(_, s)| *s == Suffix::Namespace).count()
    }

    fn names(&self, n: usize) -> Vec<String> {
        let skip = usize::from(self.descs.first().is_some_and(|(name, _)| name == "crate"));
        self.descs[skip.min(n)..n].iter().map(|(name, _)| name.clone()).collect()
    }

    /// The module this symbol is, when every descriptor is a namespace.
    pub fn module(&self) -> Option<ModPath> {
        let n = self.descs.len();
        (n > 0 && self.leading_namespaces() == n).then(|| ModPath { package: self.package.clone(), path: self.names(n) })
    }

    /// An item a module holds (not a module, nor a member of another item): that module, and the item's name.
    pub fn item(&self) -> Option<(ModPath, String)> {
        let n = self.leading_namespaces();
        (self.descs.len() == n + 1)
            .then(|| (ModPath { package: self.package.clone(), path: self.names(n) }, self.descs[n].0.clone()))
    }

    /// The module the symbol is defined in: its leading namespaces; for a module, its parent; none for a root.
    pub fn home(&self) -> Option<ModPath> {
        match self.module() {
            Some(m) => m.parent(),
            None => Some(ModPath { package: self.package.clone(), path: self.names(self.leading_namespaces()) }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(package: &str, path: &[&str]) -> ModPath {
        ModPath { package: package.into(), path: path.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn a_root_a_module_and_an_item_read_as_rust_analyzer_writes_them() {
        let root = Sym::parse("rust-analyzer cargo fix-a 0.1.0 crate/").unwrap();
        assert_eq!(root.module(), Some(m("fix-a", &[])));
        assert_eq!(root.home(), None);
        let foo = Sym::parse("rust-analyzer cargo fix-a 0.1.0 serve/foo/").unwrap();
        assert_eq!(foo.module(), Some(m("fix-a", &["serve", "foo"])));
        assert_eq!(foo.home(), Some(m("fix-a", &["serve"])));
        let new = Sym::parse("rust-analyzer cargo fix-a 0.1.0 serve/foo/impl#[Foo]new().").unwrap();
        assert_eq!(new.module(), None);
        assert_eq!(new.home(), Some(m("fix-a", &["serve", "foo"])));
        let top = Sym::parse("rust-analyzer cargo fix-c 0.1.0 make().").unwrap();
        assert_eq!(top.home(), Some(m("fix-c", &[])));
        assert!(Sym::parse("local 7").is_none());
    }
}
