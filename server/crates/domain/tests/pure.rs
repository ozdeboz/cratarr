//! The crate's own rule (src/lib.rs, DOMAIN-CORE §14): pure. No file, clock, network, thread or runtime in its modules, and
//! no dependency but the rules crate, serde and the pure helpers named, so it stays below the store and is tested in seconds.

use std::path::Path;

/// What a server has and the domain may not: a file, the network, a clock, a thread, the process around them, a runtime.
const NOT_HERE: [&str; 13] =
    ["std::fs", "std::net", "std::time", "std::thread", "std::env", "std::process", "SystemTime", "Instant", "tokio", "anyhow", "rusqlite", "async ", ".await"];

#[test]
fn the_domain_reads_no_file_no_clock_and_no_network() {
    // Its production code, the module tree's (`code::walk`): a module's own tests may keep time and read the shared cases.
    let files = cratarr_test_utils::code::walk(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap();
    assert!(!files.is_empty());
    for (file, rules) in files {
        for word in NOT_HERE {
            assert!(!rules.contains(word), "{word} in {}", file.display());
        }
    }
}

/// What the domain may depend on: the rules and assign, serde, and two helpers as pure as they are, md-5 (an id's hash) and
/// thiserror (a refusal's message), which the 0.20 move brings with the ids and the refusals (the owner, 2026-12-22).
const MAY: [&str; 5] = ["cratarr-assign", "cratarr-rules", "md-5", "serde", "thiserror"];

#[test]
fn the_domain_depends_on_the_rules_assign_serde_and_pure_helpers_alone() {
    let manifest = include_str!("../Cargo.toml").replace('\r', "");
    let (_, rest) = manifest.split_once("[dependencies]\n").unwrap();
    let dependencies = rest.split_once("\n[").map_or(rest, |(dependencies, _)| dependencies);
    // `name.workspace = true` or `name = "1"`: the name is what comes before the first dot, space or equals sign. An optional one
    // is built only by a feature: ts-rs, for the page's generated types (TY1, TY5), and nothing that runs.
    let lines: Vec<&str> = dependencies.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let name = |l: &&str| l.split([' ', '.', '=']).next().unwrap_or(l).to_string();
    let always: Vec<String> = lines.iter().filter(|l| !l.contains("optional = true")).map(name).collect();
    let optional: Vec<String> = lines.iter().filter(|l| l.contains("optional = true")).map(name).collect();
    // assign (PAIR01's solver) is pure as the rules are, its own crate beside them (the crate graph's ratchet).
    for must in ["cratarr-assign", "cratarr-rules", "serde"] {
        assert!(always.iter().any(|d| d == must), "{must}: the domain's own");
    }
    let other: Vec<&String> = always.iter().filter(|d| !MAY.contains(&d.as_str())).collect();
    assert!(other.is_empty(), "the domain stays pure: no app, store or runtime crate: {other:?}");
    assert_eq!(optional, ["ts-rs"], "the generated types' alone, by the `ts` feature");
}
