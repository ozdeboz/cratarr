//! The workspace's crates: their folders and names, and the crate a file is in. A crate's short name is the code-shape
//! tool's, which the plan uses: `crates/<folder>` is `<folder>`, the root package `server`, `rules` and the crates below it
//! `rules`.

use std::path::{Path, PathBuf};

use toml_edit::DocumentMut;

#[derive(Clone, Debug)]
pub struct Krate {
    /// The code-shape tool's name for it.
    pub short: String,
    /// Its package's name.
    pub package: String,
    /// The name code calls it by: its library's.
    pub lib: String,
    /// Its folder from the workspace's root (empty for the root package).
    pub dir: String,
    /// Its library's root file, and that file's folder.
    pub lib_file: String,
    pub src: String,
    /// Its build script, if it has one: `build.rs`, or the one its `[package] build` names.
    pub build: Option<String>,
    /// Whether the move makes it.
    pub new: bool,
}

pub struct Layout {
    pub root: PathBuf,
    pub crates: Vec<Krate>,
}

/// A path below a folder, the root's folder being empty.
pub fn join(dir: &str, rest: &str) -> String {
    if dir.is_empty() { rest.to_string() } else { format!("{dir}/{rest}") }
}

pub fn read_toml(path: &Path) -> Result<DocumentMut, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    text.parse().map_err(|e| format!("{}: {e}", path.display()))
}

fn short_name(dir: &str) -> String {
    match dir.split('/').collect::<Vec<_>>()[..] {
        [""] => "server".into(),
        ["crates", name, ..] => name.into(),
        [first, ..] => first.into(),
        [] => "server".into(),
    }
}

impl Krate {
    fn read(root: &Path, dir: &str) -> Result<Krate, String> {
        let doc = read_toml(&root.join(join(dir, "Cargo.toml")))?;
        let package = doc
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(|n| n.as_str())
            .ok_or_else(|| format!("{}: no package name", join(dir, "Cargo.toml")))?
            .to_string();
        let lib_table = doc.get("lib");
        let lib = lib_table.and_then(|l| l.get("name")).and_then(|n| n.as_str()).map(String::from);
        let lib = lib.unwrap_or_else(|| package.replace('-', "_"));
        let lib_path = lib_table.and_then(|l| l.get("path")).and_then(|p| p.as_str()).map(String::from);
        let lib_file = match lib_path {
            Some(p) => join(dir, &p),
            None if root.join(join(dir, "src/lib.rs")).exists() => join(dir, "src/lib.rs"),
            None => join(dir, "src/main.rs"),
        };
        let src = lib_file.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default();
        let build = match doc.get("package").and_then(|p| p.get("build")) {
            None => Some(join(dir, "build.rs")),
            Some(b) => b.as_str().map(|p| join(dir, p)).or_else(|| (b.as_bool() == Some(true)).then(|| join(dir, "build.rs"))),
        };
        Ok(Krate { short: short_name(dir), package, lib, dir: dir.to_string(), lib_file, src, build, new: false })
    }

    /// Whether a file is the package's build script.
    pub fn is_build_file(&self, path: &str) -> bool {
        self.build.as_deref() == Some(path)
    }

    /// Whether a file is one of the package's binaries' rather than its library's.
    pub fn is_binary_file(&self, path: &str) -> bool {
        path == join(&self.dir, "src/main.rs") && self.lib_file != path || path.starts_with(&join(&self.dir, "src/bin/"))
    }
}

impl Layout {
    pub fn read(root: &Path) -> Result<Layout, String> {
        let doc = read_toml(&root.join("Cargo.toml"))?;
        let mut dirs: Vec<String> = Vec::new();
        if doc.get("package").is_some() {
            dirs.push(String::new());
        }
        let workspace = doc.get("workspace");
        let strings = |key: &str| -> Vec<String> {
            let list = workspace.and_then(|w| w.get(key)).and_then(|m| m.as_array());
            list.into_iter().flat_map(|a| a.iter()).filter_map(|v| v.as_str()).map(String::from).collect()
        };
        let excluded = strings("exclude");
        for member in strings("members") {
            let member = if member == "." { String::new() } else { member };
            if let Some(parent) = member.strip_suffix("/*") {
                let entries = std::fs::read_dir(root.join(parent)).map_err(|e| format!("{parent}: {e}"))?;
                let mut found: Vec<String> = entries
                    .filter_map(|e| e.ok())
                    .filter(|e| e.path().join("Cargo.toml").exists())
                    .map(|e| format!("{parent}/{}", e.file_name().to_string_lossy()))
                    .collect();
                found.sort();
                dirs.extend(found);
            } else {
                dirs.push(member);
            }
        }
        dirs.retain(|d| !excluded.contains(d));
        let mut seen = std::collections::BTreeSet::new();
        dirs.retain(|d| seen.insert(d.clone()));
        let crates = dirs.iter().map(|d| Krate::read(root, d)).collect::<Result<_, _>>()?;
        Ok(Layout { root: root.to_path_buf(), crates })
    }

    /// The crate a file is in: the one whose folder is the longest that holds it.
    pub fn crate_of_file(&self, path: &str) -> Option<usize> {
        let holds = |k: &Krate| k.dir.is_empty() || path.starts_with(&format!("{}/", k.dir));
        (0..self.crates.len()).filter(|&i| holds(&self.crates[i])).max_by_key(|&i| self.crates[i].dir.len())
    }

    /// The crate the plan names: `crates/<name>`'s first, then any of that short name with that folder, then the only one.
    pub fn by_short(&self, name: &str) -> Option<usize> {
        let all: Vec<usize> = (0..self.crates.len()).filter(|&i| self.crates[i].short == name).collect();
        let at = |dir: &str| all.iter().copied().find(|&i| self.crates[i].dir == dir);
        at(&format!("crates/{name}")).or_else(|| at(name)).or_else(|| at("")).or(match all[..] {
            [only] => Some(only),
            _ => None,
        })
    }

    pub fn by_package(&self, package: &str) -> Option<usize> {
        self.crates.iter().position(|k| k.package == package)
    }

    /// Crates the move renames (the code-shape tool's `renames.tsv`: today's name, its name after, why): the plan names
    /// a renamed crate by its name after. A row naming no crate is refused.
    pub fn rename(&mut self, renames: &str) -> Result<(), String> {
        for line in renames.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
            let mut cells = line.split('\t');
            let (Some(old), Some(new)) = (cells.next(), cells.next()) else {
                return Err(format!("renames: a line without two names: {line}"));
            };
            let i = self.by_short(old).ok_or_else(|| format!("renames: no crate {old}"))?;
            self.crates[i].short = new.to_string();
        }
        Ok(())
    }

    /// A crate the move makes, at `crates/<name>`, its package named as the others are (`<prefix><name>`).
    pub fn add(&mut self, name: &str) -> Result<usize, String> {
        let prefix = self
            .crates
            .iter()
            .find_map(|k| k.dir.strip_prefix("crates/").and_then(|d| k.package.strip_suffix(d)))
            .ok_or("no crate under crates/ to name a new one after")?
            .to_string();
        let package = format!("{prefix}{name}");
        let dir = format!("crates/{name}");
        let src = format!("{dir}/src");
        self.crates.push(Krate {
            short: name.into(),
            lib: package.replace('-', "_"),
            package,
            lib_file: format!("{src}/lib.rs"),
            src,
            dir,
            build: None,
            new: true,
        });
        Ok(self.crates.len() - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_names_are_the_code_shape_tools() {
        assert_eq!(short_name(""), "server");
        assert_eq!(short_name("crates/records"), "records");
        assert_eq!(short_name("rules"), "rules");
        assert_eq!(short_name("rules/assign"), "rules");
    }
}
