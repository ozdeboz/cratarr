//! The fixture tests' shared steps: a fixture's workspace copied and indexed by rust-analyzer as the real tree is, moved
//! by its plan, then held to its expected files (`out/`), its gone files (`gone.txt`) and a passing `cargo check`, of
//! every target and of the libraries and binaries alone: a test's dependency turns on features (`test-utils`) that
//! would hide a production build's errors.

use std::path::{Path, PathBuf};
use std::process::Command;

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let (p, q) = (e.path(), to.join(e.file_name()));
        if p.is_dir() {
            copy_dir(&p, &q)
        } else {
            std::fs::copy(&p, &q).unwrap();
        }
    }
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            all.extend(files_under(&p))
        } else {
            all.push(p)
        }
    }
    all.sort();
    all
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

/// A fresh copy of fixture `name`'s workspace, indexed as the real tree is: its folder and its index.
fn indexed(name: &str) -> (PathBuf, PathBuf) {
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&work);
    copy_dir(&fixture(name).join("in"), &work);
    let index = work.join("index.scip");
    let out = Command::new("rust-analyzer")
        .args(["scip", ".", "--output"])
        .arg(&index)
        .current_dir(&work)
        .output()
        .expect("rust-analyzer runs (rustup component add rust-analyzer)");
    assert!(out.status.success(), "rust-analyzer scip: {}", String::from_utf8_lossy(&out.stderr));
    (work, index)
}

/// The moved workspace holds each of the fixture's expected files exactly, none of gone.txt's, and checks.
fn holds(name: &str, work: &Path) {
    let out = fixture(name).join("out");
    for f in files_under(&out) {
        let rel = f.strip_prefix(&out).unwrap();
        let want = std::fs::read_to_string(&f).unwrap();
        // A file the move did not make reads as empty: the assertion names it.
        let got = std::fs::read_to_string(work.join(rel)).unwrap_or_default();
        assert_eq!(got, want, "{}", rel.display());
    }
    for gone in std::fs::read_to_string(fixture(name).join("gone.txt")).unwrap().lines() {
        assert!(!work.join(gone).exists(), "{gone} is still there");
    }
    for targets in [&["--all-targets"][..], &["--lib", "--bins"]] {
        let check = Command::new("cargo")
            .args(["check", "--workspace", "--quiet"])
            .args(targets)
            .current_dir(work)
            .env("CARGO_TARGET_DIR", work.join("target"))
            .output()
            .unwrap();
        assert!(check.status.success(), "cargo check {}: {}", targets.join(" "), String::from_utf8_lossy(&check.stderr));
    }
}

/// Fixture `name` moved by its plan, with its rules' tables where it has them: the moved workspace, and what the move said.
pub fn moved(name: &str) -> (PathBuf, Result<cratarr_mover::run::Summary, String>) {
    let (work, index) = indexed(name);
    let read = |file: &str| std::fs::read_to_string(fixture(name).join(file)).unwrap_or_default();
    let rules = cratarr_mover::run::Rules {
        renames: read("renames.tsv"),
        places: read("places.tsv"),
        crates: read("new-crates.tsv"),
        spec: read("spec.md"),
        handles: read("handles.tsv"),
        calls: read("calls.tsv"),
        hubs: read("hubs.tsv"),
        lifts: read("lifts.tsv"),
        lifts_calls: read("lifts-calls.tsv"),
        traits: read("traits.tsv"),
        trait_uses: read("trait-uses.tsv"),
        test_moves: read("test-moves.tsv"),
        hold_hubs: fixture(name).join("b1a").exists(),
        check: String::new(),
        complexity: read("complexity.json"),
    };
    let moved = cratarr_mover::run::apply_ruled(&work, &index, &read("plan.tsv"), &rules);
    (work, moved)
}

/// Fixture `name` moved by its plan holds what it expects.
#[allow(dead_code, reason = "each test binary uses one of these")]
pub fn moves_as_expected(name: &str) {
    let (work, moved) = moved(name);
    // A refusal is the move failing, by an assertion (as the gate's red run reads a failure).
    assert_eq!(moved.as_ref().err(), None, "the plan applies");
    holds(name, &work);
}

/// Fixture `name` moved by its plan holds what it expects; what the move said.
#[allow(dead_code, reason = "each test binary uses one of these")]
pub fn summary(name: &str) -> cratarr_mover::run::Summary {
    let (work, moved) = moved(name);
    let summary = moved.unwrap_or_else(|e| panic!("the plan applies: {e}"));
    holds(name, &work);
    summary
}

/// Fixture `name`'s plan is refused, saying `why`.
#[allow(dead_code, reason = "each test binary uses one of these")]
pub fn refuses(name: &str, why: &str) {
    let (_, moved) = moved(name);
    let said = moved.err().unwrap_or_default();
    assert_eq!(said.contains(why).then_some(why), Some(why), "refused: {said}");
}

/// Fixture `name`'s plan is refused, saying `why` and nothing else: no stage after the refusing one misreads what it
/// left as it was.
#[allow(dead_code, reason = "each test binary uses one of these")]
pub fn refuses_only(name: &str, why: &str) {
    let (_, moved) = moved(name);
    assert_eq!(moved.err().unwrap_or_default(), why);
}
