//! The crates' dependency-edge ratchet (0.20's tiers and gaps, promised by 0.19's dependency gate): each crate's edges by the
//! owner order, OWN-1's tiers (docs/reference/spec/server.md, read from its own sentence: one home), a crate using only
//! lower tiers. The edges that do not yet are listed in `crate-edges.txt`, a list that only shrinks: a new one fails, and one
//! gone fails until the list drops it. A crate OWN-1 does not name has no tier, so every edge to or from it is listed until
//! the moves (0.20's B1) place it or dissolve it. Production edges alone (`[dependencies]`): a test's own are free.
//!
//!   CRATE_EDGES=start cargo test -p cratarr-domain --test crate_edges     writes the list from the edges now

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const LIST: &str = "crate-edges.txt";

fn server() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    // A missing file fails, named: read as empty, the spec's tiers are only "not found" (0.20's first landing gate, 2026-12-10).
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e} (the Dockerfile's proof stage copies what these tests read)", path.display())).replace('\r', "")
}

/// OWN-1's tiers, from its sentence "… stands on one of <n> tiers: <tiers>. A crate uses only lower tiers.": each crate's
/// package to its tier, counted from 0 at the bottom. The count is a word the sentence keeps in step with its list, so any
/// word reads (as the code-shape tool's judge reads it).
fn tiers(spec: &str) -> BTreeMap<String, usize> {
    let flat = spec.split_whitespace().collect::<Vec<_>>().join(" ");
    let lead = flat.find("stands on one of ").map(|i| i + "stands on one of ".len()).expect("OWN-1's tiers");
    let start = lead + flat[lead..].find(" tiers: ").map(|i| i + " tiers: ".len()).expect("OWN-1's tiers");
    let end = start + flat[start..].find(". A crate uses only lower tiers").expect("the tiers' end");
    let mut tiers = BTreeMap::new();
    for (tier, names) in flat[start..end].split(';').enumerate() {
        for name in names.split(',').flat_map(|n| n.split(" and ")).map(str::trim).filter(|n| !n.is_empty()) {
            tiers.insert(format!("cratarr-{name}"), tier);
        }
    }
    tiers
}

/// A manifest's package name and the Cratarr packages its `[dependencies]` name.
fn manifest(text: &str) -> (String, Vec<String>) {
    let mut section = String::new();
    let mut name = String::new();
    let mut deps = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.to_string();
        } else if section == "[package]" && line.starts_with("name") {
            name = line.split('"').nth(1).unwrap_or_default().to_string();
        } else if section == "[dependencies]" && line.starts_with("cratarr-") {
            let end = line.find(|c: char| c == ' ' || c == '=' || c == '.').unwrap_or(line.len());
            deps.push(line[..end].to_string());
        }
    }
    (name, deps)
}

/// Every production edge of the workspace's packages: (user, used).
fn edges() -> BTreeSet<(String, String)> {
    let root = server();
    let mut manifests = vec![root.join("Cargo.toml"), root.join("rules/Cargo.toml"), root.join("rules/assign/Cargo.toml")];
    for entry in std::fs::read_dir(root.join("crates")).unwrap() {
        let path = entry.unwrap().path().join("Cargo.toml");
        if path.exists() {
            manifests.push(path);
        }
    }
    let mut found = BTreeSet::new();
    for path in manifests {
        let (name, deps) = manifest(&read(&path));
        assert!(!name.is_empty(), "a package's name in {}", path.display());
        found.extend(deps.into_iter().map(|d| (name.clone(), d)));
    }
    found
}

/// The edges that break the owner order: up or across a tier, or to or from a crate with none.
fn against_the_order(edges: &BTreeSet<(String, String)>, tiers: &BTreeMap<String, usize>) -> BTreeSet<String> {
    edges
        .iter()
        .filter(|(user, used)| match (tiers.get(user), tiers.get(used)) {
            (Some(a), Some(b)) => b >= a,
            _ => true,
        })
        .map(|(user, used)| format!("{user} -> {used}"))
        .collect()
}

#[test]
fn the_tiers_are_own_1s_twelve() {
    let tiers = tiers(&read(&server().join("../docs/reference/spec/server.md")));
    assert_eq!(tiers.values().collect::<BTreeSet<_>>().len(), 12, "twelve tiers");
    assert_eq!(tiers.get("cratarr-rules"), Some(&0), "the rules at the bottom");
    assert_eq!(tiers.get("cratarr-media"), tiers.get("cratarr-store"), "store and media, one tier");
    assert_eq!(tiers.get("cratarr-crates"), tiers.get("cratarr-discover"), "discover and crates, one tier");
    assert!(tiers["cratarr-discover"] < tiers["cratarr-playing"], "playing above them");
    assert_eq!(tiers.get("cratarr-server"), Some(&11), "the server at the top");
}

/// Health stands on none of the owners on its own tier (OWN-1, code shape's cuts 28-30): what it reads of Incoming, Play On and
/// the requests comes through its host, in views of its own.
#[test]
fn health_reaches_none_of_its_tier() {
    let tier = ["cratarr-incoming", "cratarr-playing", "cratarr-requests"];
    let found: Vec<_> = edges().into_iter().filter(|(from, to)| from == "cratarr-health" && tier.contains(&to.as_str())).collect();
    assert!(found.is_empty(), "health's production edges across its tier: {found:?}");
}

#[test]
fn a_manifests_production_edges_are_read() {
    let text = "[package]\nname = \"cratarr-x\"\n\n[dependencies]\ncratarr-rules.workspace = true\ncratarr-store = { path = \"../store\" }\nserde = \"1\"\n\n[dev-dependencies]\ncratarr-test-utils.workspace = true\n";
    assert_eq!(manifest(text), ("cratarr-x".to_string(), vec!["cratarr-rules".to_string(), "cratarr-store".to_string()]));
}

#[test]
fn no_crate_edge_breaks_the_owner_order_but_those_listed_and_the_list_only_shrinks() {
    let tiers = tiers(&read(&server().join("../docs/reference/spec/server.md")));
    let found = against_the_order(&edges(), &tiers);
    let path = server().join("..").join(LIST);
    if std::env::var("CRATE_EDGES").as_deref() == Ok("start") {
        let mut text = String::from(concat!(
            "# The crates' edges that break the owner order (OWN-1's tiers): up or across a tier, or to or from a crate with no\n",
            "# tier. A list that only shrinks (server/crates/domain/tests/crate_edges.rs); each goes with 0.20's moves (B1).\n",
        ));
        for edge in &found {
            text.push_str(edge);
            text.push('\n');
        }
        std::fs::write(&path, text).unwrap();
        return;
    }
    let listed: BTreeSet<String> =
        read(&path).lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect();
    let new: Vec<_> = found.difference(&listed).collect();
    let gone: Vec<_> = listed.difference(&found).collect();
    assert!(new.is_empty(), "edges up or across a tier, or to a crate with none (OWN-1: an interface below them): {new:?}");
    assert!(gone.is_empty(), "edges gone: drop them from {LIST} (the list only shrinks): {gone:?}");
}
