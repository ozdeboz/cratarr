//! The list of the crates' edges against the owner order (`crate-edges.txt`, beside the workspace or in the folder
//! above it: the server's crate_edges test's, OWN-1's tiers): a crate's production edges (`[dependencies]`) to the
//! workspace's other packages, against the order where the used crate's tier is the user's or above, or either has
//! none. The move keeps the list: an edge it takes away leaves it, and one it makes against the order joins it; an edge
//! it did not make never does, as the list only shrinks. And the crate graph's ratchet (the server's crate_graph test's
//! `LEVELS`, the longest chain of packages, and `HEAVIEST_PERCENT`, its heaviest chain's share of the production lines):
//! lowered where the move lowers it, never raised.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const LIST: &str = "crate-edges.txt";

/// The workspace's production edges against the order (`user -> used`), read from the manifests at `root` as they are
/// now: its own, its `crates/*`' and the rules' (`rules`, `rules/assign`). A package's tier is the spec's for its name
/// after its first `-` (`cratarr-record-writes`, record-writes).
pub fn against(root: &Path, tiers: &BTreeMap<String, usize>) -> Result<BTreeSet<String>, String> {
    let packages: Vec<(String, Vec<String>)> = packages(root)?.into_iter().map(|p| (p.name, p.deps)).collect();
    let names: BTreeSet<&str> = packages.iter().map(|(n, _)| n.as_str()).collect();
    let tier = |name: &str| name.split_once('-').and_then(|(_, short)| tiers.get(short)).copied();
    let mut out = BTreeSet::new();
    for (user, deps) in &packages {
        for used in deps.iter().filter(|d| names.contains(d.as_str())) {
            let up = match (tier(user), tier(used)) {
                (Some(a), Some(b)) => b >= a,
                _ => true,
            };
            if up {
                out.insert(format!("{user} -> {used}"));
            }
        }
    }
    Ok(out)
}

/// The list at `root` (or the folder above it) after the move, the edges against the order having been `before` and
/// being `after`: a listed edge no longer there leaves it, an edge the move made joins it, the rest as written and the
/// list sorted, its comments first. A line per change: the list, `gone` or `made`, the edge. No list, no change.
pub fn follow(root: &Path, before: &BTreeSet<String>, after: &BTreeSet<String>) -> Result<Vec<String>, String> {
    let Some(path) = [root.join(LIST), root.join("..").join(LIST)].into_iter().find(|p| p.exists()) else { return Ok(Vec::new()) };
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (comments, listed): (Vec<&str>, Vec<&str>) = text.lines().filter(|l| !l.trim().is_empty()).partition(|l| l.starts_with('#'));
    let listed: BTreeSet<String> = listed.iter().map(|l| l.trim().to_string()).collect();
    let mut said: Vec<String> = listed.iter().filter(|e| !after.contains(*e)).map(|e| format!("{LIST}\tgone\t{e}")).collect();
    let made: BTreeSet<&String> = after.difference(before).filter(|e| !listed.contains(*e)).collect();
    said.extend(made.iter().map(|e| format!("{LIST}\tmade\t{e}")));
    if said.is_empty() {
        return Ok(said);
    }
    let now: BTreeSet<&String> = listed.iter().filter(|e| after.contains(*e)).chain(made).collect();
    let mut out: String = comments.iter().map(|c| format!("{c}\n")).collect();
    out.extend(now.iter().map(|e| format!("{e}\n")));
    std::fs::write(&path, out).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(said)
}

/// A package of the workspace as its manifest says: its name, what its `[dependencies]` name, and what its
/// `[target.….dependencies]` name.
struct Package {
    name: String,
    deps: Vec<String>,
    target_deps: Vec<String>,
}

/// The workspace's packages at `root`: its own, its `crates/*`' and the rules' (`rules`, `rules/assign`).
fn packages(root: &Path) -> Result<Vec<Package>, String> {
    let mut manifests: Vec<PathBuf> = ["Cargo.toml", "rules/Cargo.toml", "rules/assign/Cargo.toml"].iter().map(|p| root.join(p)).collect();
    if let Ok(entries) = std::fs::read_dir(root.join("crates")) {
        let mut dirs: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path().join("Cargo.toml"))).collect();
        dirs.sort();
        manifests.extend(dirs);
    }
    let keys = |t: Option<&toml_edit::Item>| -> Vec<String> { t.and_then(|d| d.as_table_like()).map(|t| t.iter().map(|(k, _)| k.to_string()).collect()).unwrap_or_default() };
    let mut out = Vec::new();
    for path in manifests.iter().filter(|p| p.exists()) {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{}: {e}", path.display()))?;
        let Some(name) = doc.get("package").and_then(|p| p.get("name")).and_then(|n| n.as_str()) else { continue };
        let targets = doc.get("target").and_then(|t| t.as_table_like());
        let target_deps = targets.map(|t| t.iter().flat_map(|(_, v)| keys(v.get("dependencies"))).collect()).unwrap_or_default();
        out.push(Package { name: name.to_string(), deps: keys(doc.get("dependencies")), target_deps });
    }
    Ok(out)
}

/// The longest chain of the workspace's packages at `root`, counted in packages, by their `[dependencies]` and
/// `[target.….dependencies]` (the crate graph's levels, as the server's crate_graph test measures them); none where the
/// graph holds a cycle.
pub fn levels(root: &Path) -> Result<Option<usize>, String> {
    let packages = packages(root)?;
    let uses: BTreeMap<&str, Vec<&str>> = packages.iter().map(|p| (p.name.as_str(), p.deps.iter().chain(&p.target_deps).map(String::as_str).collect())).collect();
    fn down<'a>(name: &'a str, uses: &BTreeMap<&'a str, Vec<&'a str>>, done: &mut BTreeMap<&'a str, usize>, path: &mut Vec<&'a str>) -> Option<usize> {
        if let Some(&n) = done.get(name) {
            return Some(n);
        }
        if path.contains(&name) {
            return None;
        }
        path.push(name);
        let mut most = 0;
        for used in uses[name].iter().filter(|u| uses.contains_key(*u)) {
            most = most.max(down(used, uses, done, path)?);
        }
        path.pop();
        done.insert(name, most + 1);
        Some(most + 1)
    }
    let mut done = BTreeMap::new();
    let mut most = 0;
    for name in uses.keys() {
        let Some(n) = down(name, &uses, &mut done, &mut Vec::new()) else { return Ok(None) };
        most = most.max(n);
    }
    Ok(Some(most))
}

/// The crate graph's ratchet after the move (`const LEVELS: usize = <n>;` in each `crates/*/tests/crate_graph.rs`),
/// the workspace measuring `levels`: lowered to it where the move lowered them below it; never raised. A line per
/// change: the file, `LEVELS`, the count it was and is.
pub fn lower_levels(root: &Path, levels: usize) -> Result<Vec<String>, String> {
    lower(root, "LEVELS", levels)
}

/// The crate graph's heaviest chain's share of the production lines after the move (`const HEAVIEST_PERCENT: usize =
/// <n>;` in each `crates/*/tests/crate_graph.rs`), measured as that test measures it (`cratarr_test_utils::graph`):
/// lowered to it where the move lowered it below it; never raised. Measured only where a file holds the ratchet.
pub fn lower_heaviest(root: &Path) -> Result<Vec<String>, String> {
    let held = |p: &PathBuf| std::fs::read_to_string(p).is_ok_and(|t| t.contains("const HEAVIEST_PERCENT: usize = "));
    if !graph_files(root).iter().any(held) {
        return Ok(Vec::new());
    }
    let packages = cratarr_test_utils::graph::workspace(root).map_err(|e| format!("the crate graph: {e}"))?;
    lower(root, "HEAVIEST_PERCENT", cratarr_test_utils::graph::shape(&packages)?.heaviest_percent())
}

/// Each `crates/*/tests/crate_graph.rs` under `root`, sorted.
fn graph_files(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root.join("crates")) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path().join("tests/crate_graph.rs"))).filter(|p| p.exists()).collect();
    files.sort();
    files
}

/// `const <name>: usize = <n>;` in each crate graph test ([`graph_files`]) lowered to `now` where it stands above it;
/// never raised. A line per change: the file, `name`, the count it was and is.
fn lower(root: &Path, name: &str, now: usize) -> Result<Vec<String>, String> {
    let head = format!("const {name}: usize = ");
    let mut said = Vec::new();
    for path in graph_files(root) {
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let Some(at) = text.find(&head).map(|i| i + head.len()) else { continue };
        let Some(end) = text[at..].find(';').map(|e| at + e) else { continue };
        let Ok(was) = text[at..end].trim().parse::<usize>() else { continue };
        if now >= was {
            continue;
        }
        std::fs::write(&path, format!("{}{now}{}", &text[..at], &text[end..])).map_err(|e| format!("{}: {e}", path.display()))?;
        // From the root with `/`, as the summary's other paths are, on any platform.
        let rel = path.strip_prefix(root).unwrap_or(&path).display().to_string().replace('\\', "/");
        said.push(format!("{rel}\t{name}\t{was} -> {now}"));
    }
    Ok(said)
}
