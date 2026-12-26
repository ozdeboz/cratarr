//! `cratarr-mover --root <workspace> --index <index.scip> --plan <target-units.tsv> [--renames <renames.tsv>] [--places
//! <places.tsv>] [--crates <new-crates.tsv>] [--spec <server.md>] [--handles <handles.tsv>] [--calls <calls.tsv>]
//! [--hubs <hubs.tsv>] [--lifts <lifts.tsv>] [--lifts-calls <lifts-calls.tsv>] [--traits <traits.tsv>] [--trait-uses
//! <trait-uses.tsv>] [--test-moves <test-moves.tsv>] [--b1a] [--check <command>|none] [--complexity-report <server.json>]`: the plan applied to the workspace in place (a copy of the tree, never a worktree), and
//! what it did printed. The plan is read with the code-shape tool's rules: it names crates by their names after the
//! renames, a whole file the places name goes to its place there, a crate the move makes holds what the new crates say,
//! the spec says each crate's tier, a method going to a crate with a handle goes to that handle, its callers reach it
//! as the call sites say, and it reaches its hub through the handle's field the hubs table names; a method the lifts
//! table lists becomes a free function, its callers calling it as the lifts' call sites say; a method the traits table
//! lists moves into its owner's extension trait. With `--b1a`, the move's first half: each method bound for a handle
//! stays where it is (none the lifts name), and all else moves. With `--check`, the import fixes' check runs by that
//! command (`{root}` in it the workspace's path), or not at all (`none`). With `--complexity-report`, Clippy's
//! cognitive_complexity report of the tree before the move places a cut file's listed closure by its line. After it, a `gate` line per step of the
//! gate's lists (moves keep every list): its arguments after `node`, paths from the repository's root, where the
//! workspace is `--prefix` (else its own folder's name), and a split measured by jscpd's report, `--clones-report`.

use std::path::Path;
use std::process::ExitCode;

use cratarr_mover::run::Rules;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let (Some(root), Some(index), Some(plan)) = (get("--root"), get("--index"), get("--plan")) else {
        eprintln!("usage: cratarr-mover --root <workspace> --index <index.scip> --plan <target-units.tsv>");
        return ExitCode::from(2);
    };
    let read = |path: &str| std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"));
    let table = |flag: &str| get(flag).map(|p| read(&p)).transpose().map(Option::unwrap_or_default);
    let texts = (|| Ok::<_, String>((read(&plan)?, Rules { renames: table("--renames")?, places: table("--places")?, crates: table("--crates")?, spec: table("--spec")?, handles: table("--handles")?, calls: table("--calls")?, hubs: table("--hubs")?, lifts: table("--lifts")?, lifts_calls: table("--lifts-calls")?, traits: table("--traits")?, trait_uses: table("--trait-uses")?, test_moves: table("--test-moves")?, hold_hubs: args.iter().any(|a| a == "--b1a"), check: get("--check").unwrap_or_default(), complexity: table("--complexity-report")? })))();
    let (plan, rules) = match texts {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    match cratarr_mover::run::apply_ruled(Path::new(&root), Path::new(&index), &plan, &rules) {
        Ok(s) => {
            for (from, to) in &s.moved {
                println!("moved\t{from}\t{to}");
            }
            for path in &s.created {
                println!("made\t{path}");
            }
            for w in &s.widened {
                println!("widened\t{}\t{}\t{}", w.file, w.name, if w.was.is_empty() { "private" } else { &w.was });
            }
            for (krate, hub, field) in &s.accessors {
                println!("accessor\t{krate}\t{hub}\t{field}");
            }
            for line in &s.manifests {
                println!("manifest\t{line}");
            }
            for unit in &s.deleted {
                println!("deleted\t{unit}");
            }
            for line in &s.imports {
                println!("import\t{line}");
            }
            for line in &s.kept {
                println!("kept path\t{line}");
            }
            for line in &s.lists {
                println!("list\t{line}");
            }
            for line in &s.edges {
                println!("edges\t{line}");
            }
            for unit in &s.in_store {
                println!("in_store\t{unit}");
            }
            let own = || -> Option<String> { Some(Path::new(&root).canonicalize().ok()?.file_name()?.to_string_lossy().into_owned()) };
            let prefix = get("--prefix").or_else(own).unwrap_or_default();
            let prefix = if prefix.is_empty() { prefix } else { format!("{}/", prefix.trim_end_matches('/')) };
            let report = get("--clones-report").unwrap_or_else(|| "<report>".to_string());
            for step in s.gate_lists.args(&prefix, &report) {
                println!("gate\t{}", step.join("\t"));
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
