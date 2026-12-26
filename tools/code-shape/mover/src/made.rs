//! The crates the move makes, each made as the others are: its folder below `crates/` and its package named as theirs
//! ([`Layout::add`]), the workspace's package keys and lints, what it holds (the rules' new crates) as its manifest's
//! description and its library's first line, and the workspace listing it after its last crate.

use std::collections::BTreeMap;
use std::path::Path;

use toml_edit::DocumentMut;

use crate::layout::{Krate, Layout, join};

/// What the move writes for the crates it makes: their manifests (by path), their libraries' first lines (by the
/// library's path), the root manifest listing them, and the packages it lists.
#[derive(Debug, Default)]
pub struct Made {
    pub files: BTreeMap<String, String>,
    pub docs: BTreeMap<String, String>,
    pub root: Option<String>,
    pub listed: Vec<String>,
}

/// The crates `layout` makes, each said by the rules (`described`: a crate to what it holds).
pub fn make(layout: &Layout, root: &Path, described: &BTreeMap<String, String>) -> Result<Made, String> {
    let mut made = Made::default();
    let new: Vec<&Krate> = layout.crates.iter().filter(|k| k.new).collect();
    if new.is_empty() {
        return Ok(made);
    }
    let text = std::fs::read_to_string(root.join("Cargo.toml")).map_err(|e| format!("Cargo.toml: {e}"))?;
    let doc: DocumentMut = text.parse().map_err(|e| format!("Cargo.toml: {e}"))?;
    let mut listed = text.clone();
    for k in new {
        let what = described
            .get(&k.short)
            .ok_or_else(|| format!("{}: a crate the move makes; the rules' new crates do not say what it holds", k.short))?;
        if root.join(&k.dir).exists() {
            return Err(format!("{}: already there", k.dir));
        }
        if !member(&doc, &k.dir) {
            return Err(format!("{}: no member of the workspace", k.dir));
        }
        let prefix = k.package.strip_suffix(&k.short).unwrap_or_default();
        listed = list(&listed, prefix, &k.package, &k.dir)?;
        made.files.insert(join(&k.dir, "Cargo.toml"), manifest(&doc, &k.package, what));
        made.docs.insert(k.lib_file.clone(), format!("//! {what}\n"));
        made.listed.push(k.package.clone());
    }
    made.root = Some(listed);
    Ok(made)
}

/// Whether the workspace's members take a crate at `dir`: by its folder, or by a `<parent>/*` pattern.
fn member(doc: &DocumentMut, dir: &str) -> bool {
    let parent = dir.rsplit_once('/').map(|(p, _)| p);
    let members = doc.get("workspace").and_then(|w| w.get("members")).and_then(|m| m.as_array());
    members.is_some_and(|a| {
        a.iter().filter_map(|v| v.as_str()).any(|m| m == dir || m.strip_suffix("/*").is_some_and(|p| Some(p) == parent))
    })
}

/// A made crate's manifest: its package's name and what it holds, the workspace's package keys, its lints.
fn manifest(doc: &DocumentMut, package: &str, what: &str) -> String {
    let quoted = toml_edit::Value::from(what).to_string();
    let mut text = format!("[package]\nname = \"{package}\"\ndescription = {}\n", quoted.trim());
    let workspace = doc.get("workspace");
    let keys = workspace.and_then(|w| w.get("package")).and_then(|p| p.as_table_like());
    for (key, _) in keys.into_iter().flat_map(|t| t.iter()) {
        text.push_str(&format!("{key}.workspace = true\n"));
    }
    if workspace.and_then(|w| w.get("lints")).is_some() {
        text.push_str("\n[lints]\nworkspace = true\n");
    }
    text
}

/// The root manifest's text with `<package> = { path = "<dir>" }` in `[workspace.dependencies]`, after the last crate
/// listed there (a `<prefix>` package by its path).
fn list(text: &str, prefix: &str, package: &str, dir: &str) -> Result<String, String> {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let (mut inside, mut at, mut offset) = (false, None, 0);
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        if t.starts_with('[') {
            inside = t == "[workspace.dependencies]";
        } else if inside && t.starts_with(prefix) && t.contains("path = \"") {
            if t.split_once('=').is_some_and(|(name, _)| name.trim() == package) {
                return Err(format!("{package}: listed already"));
            }
            at = Some(offset + line.len());
        }
        offset += line.len();
    }
    let at = at.ok_or_else(|| format!("{package}: the workspace lists no crate of its own to list it after"))?;
    let lead = if text[..at].ends_with('\n') { "" } else { eol };
    Ok(format!("{}{lead}{package} = {{ path = \"{dir}\" }}{eol}{}", &text[..at], &text[at..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_made_crate_is_listed_after_the_last_crate() {
        let text = "[workspace.dependencies]\na-one = { path = \"crates/one\" }\nserde = \"1\"\na-two = { path = \"crates/two\" }\n\
                    toml = \"1\"\n\n[workspace.lints.cargo]\n";
        let out = "[workspace.dependencies]\na-one = { path = \"crates/one\" }\nserde = \"1\"\na-two = { path = \"crates/two\" }\n\
                   a-new = { path = \"crates/new\" }\ntoml = \"1\"\n\n[workspace.lints.cargo]\n";
        assert_eq!(list(text, "a-", "a-new", "crates/new").as_deref(), Ok(out));
        assert!(list(out, "a-", "a-new", "crates/new").is_err(), "listed already");
        assert!(list("[workspace.dependencies]\nserde = \"1\"\n", "a-", "a-new", "crates/new").is_err(), "no crate");
        let crlf = "[workspace.dependencies]\r\na-one = { path = \"crates/one\" }";
        let out = "[workspace.dependencies]\r\na-one = { path = \"crates/one\" }\r\na-new = { path = \"crates/new\" }\r\n";
        assert_eq!(list(crlf, "a-", "a-new", "crates/new").as_deref(), Ok(out), "its line ends, at the file's end");
    }

    #[test]
    fn a_made_crates_manifest_takes_the_workspaces_keys_and_lints() {
        let doc: DocumentMut = "[workspace]\nmembers = [\"crates/*\", \"rules\"]\n\n[workspace.package]\nversion = \"1\"\n\
                                license = \"x\"\n\n[workspace.lints.clippy]\n"
            .parse()
            .unwrap();
        let want = "[package]\nname = \"a-new\"\ndescription = \"What it holds.\"\nversion.workspace = true\n\
                    license.workspace = true\n\n[lints]\nworkspace = true\n";
        assert_eq!(manifest(&doc, "a-new", "What it holds."), want);
        assert!(member(&doc, "crates/new"));
        assert!(member(&doc, "rules"));
        assert!(!member(&doc, "tools/new"));
    }
}
