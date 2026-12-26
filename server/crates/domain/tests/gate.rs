//! The gate (0.19, decision 0114: proof as code): one command the repository holds, `scripts/gate.sh`, from a clean checkout
//! of a commit, made of steps that each run alone (0.20). The tiers by purpose: check (the quick checks and the test steps a
//! diff reaches), landing (every step a merge needs: every server test, `scripts/server-tests.sh`, the image's test stage's
//! one list; the images, the browser suite and the commit's red run, its `Red-Test:` trailers) and release. Its results stay
//! on the machine, in git notes of the commit's tree (`refs/notes/gate`), never pushed.

use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn read(path: &str) -> String {
    // A missing file fails, named: read as empty, a "does not contain" passes on no file at all (0.20's first landing gate,
    // 2026-12-10: the image's proof stage had never copied four of them).
    let full = repo().join(path);
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{}: {e} (the Dockerfile's proof stage copies what these tests read)", full.display())).replace('\r', "")
}

#[test]
fn the_gate_is_one_command_in_the_repository() {
    let gate = read("scripts/gate.sh");
    for mode in ["check | landing | release)", "steps)", "proven)"] {
        assert!(gate.contains(mode), "the gate's {mode}");
    }
    assert!(gate.contains("worktree add --quiet --detach"), "from a clean checkout of the commit");
    assert!(gate.contains("Red-Test"), "the commit's red run, by its trailer");
    assert!(gate.contains("notes --ref=gate append"), "its results kept in git notes");
    assert!(!gate.contains("git push"), "never pushed");
    let tests = read("scripts/server-tests.sh");
    assert!(tests.contains("cargo nextest run --profile ci --locked --workspace"), "every server test on nextest");
    let dockerfile = read("Dockerfile");
    for stage in [" AS test-report\n", " AS pure\n", " AS complexity-report\n"] {
        assert!(dockerfile.contains(stage), "the Dockerfile's{stage}");
    }
}

/// The gate by steps (0.20, plans.md): each step runs alone, `scripts/gate.sh steps <step,...> <commit>`, its result kept on
/// the gate note of the commit's tree, and a tier is proven when every step it requires is green there, however the results
/// were reached. The tiers are by purpose (check, landing, release) and say their steps through scripts/gate/tiers.mjs, the
/// check tier the ones its diff reaches (scripts/gate/reach.mjs), which may be widened, never narrowed.
#[test]
fn the_gate_runs_by_steps_and_keeps_each_on_the_tree() {
    let gate = read("scripts/gate.sh");
    assert!(gate.contains("scripts/gate/tiers.mjs required"), "a tier's steps from the one map");
    assert!(gate.contains("scripts/gate/tiers.mjs unproven"), "a tier proven by its steps' results");
    assert!(gate.contains("rev-parse --verify \"$sha^{tree}\""), "results by the commit's tree");
    assert!(gate.contains("notes --ref=gate append -F - \"$tree\""), "kept on the tree's note");
    assert!(gate.contains("GATE_WIDEN"), "the check tier widened by the one running it");
    assert!(!gate.contains("fast)") && !gate.contains("full)"), "the tiers by purpose replace fast and full");
    for file in ["CONTRIBUTING.md", ".github/workflows/ci.yml"] {
        assert!(!read(file).contains("gate.sh fast") && !read(file).contains("gate.sh full"), "{file} names the tiers by purpose");
    }
}

/// The gate's tiers and gaps (0.20, plans.md; the owner, by question): the dependencies' check and the one-line edits run in
/// a landing only where its diff reaches them (the lock, a crate's manifest, a file moved between crates, so the diff keeps
/// its moves), and weekly in the scheduled set, which never blocks: a failure there is a finding, not a failure.
#[test]
fn the_weekly_set_never_blocks_and_the_triggered_steps_wait_for_their_reach() {
    let gate = read("scripts/gate.sh");
    assert!(gate.contains("scheduled)"), "the weekly set, a mode of its own");
    assert!(gate.contains("scripts/gate/tiers.mjs scheduled"), "its steps from the one map");
    assert!(gate.contains("a finding, not a failure"), "it never blocks");
    assert!(gate.contains("diff --name-status -M"), "the diff keeps its moves, for the edits' trigger");
    assert!(gate.contains("contract)"), "the weekly contract)");
}

/// The page's browser tests, both runs in the landing tier (0.20's tiers and gaps): the stand-in's beside the real server's,
/// each file on the runs its first line names (web/tests/e2e-runs.test.ts).
#[test]
fn the_browser_step_runs_the_stand_in_beside_the_real_server() {
    let gate = read("scripts/gate.sh");
    assert!(gate.contains("sh scripts/browser-e2e.sh"), "the real server's run");
    assert!(gate.contains("js node e2e/standin-run.mjs"), "the stand-in's run");
}

/// A small fix reruns only the steps it can reach, both runs on the commit's note (0.20's tiers and gaps; the owner: proportional
/// proofs, throughout): a tier run carries from the base's tree the green steps its diff cannot reach. And the weekly set holds
/// the one-line edits to their median: a rebuild over it by a quarter is a finding (scripts/gate/timing.mjs).
#[test]
fn a_fix_carries_what_it_cannot_reach_and_slow_rebuilds_are_found() {
    let gate = read("scripts/gate.sh");
    assert!(gate.contains("scripts/gate/tiers.mjs carried"), "the steps a fix carries, from the one map");
    assert!(gate.contains("carried from tree"), "kept on the commit's note, saying whence");
    assert!(gate.contains("scripts/gate/timing.mjs"), "the edits held to their median, weekly");
}

/// The gate's builds within a machine's means (the owner, by question, after the edits step never passed on a 32-core machine:
/// every core, full debug info, its WSL hung): every proof stage at GATE_JOBS jobs (8 unless named), the edits built without
/// debug info, as a developer's loop is, and their times a series of their own, by their settings, so the median compares like
/// with like.
#[test]
fn the_gates_builds_keep_to_a_job_limit_and_the_edits_to_their_series() {
    let docker = read("Dockerfile");
    let proof = &docker[docker.find(" AS proof\n").expect("the proof stage")..];
    let proof = &proof[..proof[1..].find("\nFROM ").unwrap_or(proof.len())];
    assert!(proof.contains("ARG CARGO_BUILD_JOBS=8") && proof.contains("ENV CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS"), "the proof stages' limit");
    assert!(read("scripts/gate.sh").contains("--build-arg \"CARGO_BUILD_JOBS=${GATE_JOBS:-8}\""), "the gate's builds limited");
    assert!(docker.contains("CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 EDITS_SERIES="), "the edits without debug info, a series");
    assert!(read("scripts/gate/edits.sh").contains("series=$EDITS_SERIES"), "each edit's line names its series");
}

/// The release tier's own steps (RELEASING.md; SRV-12): the candidate, the image saying the release's version, with its
/// notes for people, started on empty data with no network; the rehearsal, the candidate started twice on a copy of
/// production's data that scripts/gate/scrub.mjs made, its personal data replaced, the counts held by rows.mjs.
#[test]
fn the_release_tier_proves_a_candidate_and_rehearses_its_upgrade() {
    let gate = read("scripts/gate.sh");
    assert!(!gate.contains("not built yet\" && return 1; }\n"), "no release step left unbuilt");
    for part in ["--version", "docs/whats-new-", "--network none", "GATE_REHEARSAL_COPY", "scripts/gate/rows.mjs check"] {
        assert!(gate.contains(part), "gate.sh: {part}");
    }
    let scrub = read("scripts/gate/scrub.mjs");
    for part in ["readOnly: true", "VACUUM INTO", "randomBytes"] {
        assert!(scrub.contains(part), "scrub.mjs: {part}");
    }
    let fields = read("scripts/gate/scrub-fields.txt");
    for line in ["table sessions:sessions drop", "table sessions:api_keys drop", "column *.user account", "column plays.at time"] {
        assert!(fields.lines().any(|l| l == line), "scrub-fields.txt: {line}");
    }
}

/// Mutation testing on the pure core (0.20, decision 0114): cargo-mutants, one version pinned, on the rules and the domain,
/// a landing's diff of them; the misses held to mutants-known.txt, a list that only shrinks (scripts/gate/mutants.mjs).
#[test]
fn the_pure_cores_mutants_are_found_weekly_against_a_shrinking_list() {
    let docker = read("Dockerfile");
    for stage in [" AS mutants-tool\n", " AS mutants-run\n", " AS mutants-report\n"] {
        assert!(docker.contains(stage), "the Dockerfile's{stage}");
    }
    assert!(docker.contains("cargo install --locked --version 27.1.0 cargo-mutants"), "one version pinned");
    // A slice a week, its shards side by side (the weekly set's second run, 2026-12-12: 7,715 mutants one at a time, more
    // than a day): each shard in place in its own copy of the tree (cargo-mutants runs no jobs in place, and its copy of
    // server/ alone loses the ../vendor, ../shared and ../web files the tests read), without debug info.
    assert!(docker.contains("sh /app/scripts/gate/mutants-run.sh /app /report"), "the stage runs the shards' script");
    let run = read("scripts/gate/mutants-run.sh");
    for part in ["cargo mutants --in-place", "--package \"cratarr-$package\"", "for package in rules domain", "--shard", "--test-tool nextest", "CARGO_PROFILE_TEST_DEBUG=0", "wait"] {
        assert!(run.contains(part), "mutants-run.sh: {part}");
    }
    let gate = read("scripts/gate.sh");
    // A landing tests the mutants in its own diff of the pure core (the owner, 2026-12-12: no weekly pass of them all).
    assert!(gate.contains("--in-diff /diff/changes.diff"), "a landing's mutants: its diff's");
    assert!(docker.contains("--mount=type=bind,from=mutantsdiff,target=/diff"), "the diff into the stage");
    let tiers = read("scripts/gate/tiers.mjs");
    assert!(tiers.contains("export const SCHEDULED = ['deny', 'edits', 'contract', 'coverage'];"), "no weekly pass");
    assert!(gate.contains("take mutants-report mutants"), "the misses taken out");
    assert!(gate.contains("scripts/gate/mutants.mjs"), "held to the list");
    // A mutant built as an edit is (the sample of 2026-12-12: 19 s a build from scratch, under the image's sccache and no
    // incremental builds), and run against the behaviour tests alone (its 10 slowest tests, 78% of the time, were guards).
    // The tests chosen for its build too (cargo-mutants' --cargo-arg; a --cargo-test-arg reaches the run alone, and the
    // build linked every guard), and stopped at a mutant's first failure (the second sample: each caught mutant of the rules
    // ran all 404 tests, 13.5 s, under the proofs' fail-fast = false).
    for part in ["CARGO_INCREMENTAL=1", "RUSTC_WRAPPER=", "server/tests/mutants-tests.txt", "--cargo-arg=--test", "NEXTEST_PROFILE=mutants"] {
        assert!(run.contains(part), "mutants-run.sh: {part}");
    }
}

/// The rules' WebAssembly exports (wasm-brake, wasm-index) are compiled out of the server: built in where the rules' mutants are
/// built and where the pure core's tests run, so the tests that call them as the page does run, and catch their mutants (tier 5's
/// landing: 6 missed in two exports no test was built with; the owner, 2026-12-14).
#[test]
fn the_rules_webassembly_exports_are_built_where_their_tests_and_mutants_run() {
    let run = read("scripts/gate/mutants-run.sh");
    assert!(run.contains("--features=wasm-brake,wasm-index"), "mutants-run.sh: the rules' exports built in");
    let tests = read("scripts/server-tests.sh");
    assert!(tests.contains("--features cratarr-rules/wasm-brake,cratarr-rules/wasm-index"), "the pure step: the rules' exports built in");
}

/// Each test file of the pure core is classified for its mutants (server/tests/mutants-tests.txt): behaviour, run against
/// every mutant, or guard, never.
#[test]
fn each_pure_core_test_file_is_classified_for_the_mutants() {
    let list = read("server/tests/mutants-tests.txt");
    let mut listed: Vec<String> = list
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            assert!(f.len() == 3 && ["behaviour", "guard"].contains(&f[2]), "mutants-tests.txt: {l}");
            format!("{} {}", f[0], f[1])
        })
        .collect();
    let mut files = Vec::new();
    for (package, dir) in [("domain", "server/crates/domain/tests"), ("rules", "server/rules/tests")] {
        for entry in std::fs::read_dir(repo().join(dir)).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            if let Some(stem) = name.strip_suffix(".rs") {
                files.push(format!("{package} {stem}"));
            }
        }
    }
    let nextest = read("server/.config/nextest.toml");
    assert!(nextest.contains("[profile.mutants]\nfail-fast = true"), "a mutant's run stops at its first failure");
    listed.sort();
    files.sort();
    assert_eq!(listed, files, "server/tests/mutants-tests.txt: each test file once");
}

/// The stand-in held to the real server's answers (0.20's tiers and gaps): the weekly contract step asks both the same calls
/// on the real server the browser suite starts, and compares their shapes (web/e2e/contract.mjs).
#[test]
fn the_contract_step_holds_the_stand_in_to_the_real_server() {
    let gate = read("scripts/gate.sh");
    assert!(gate.contains("E2E_FILES=e2e/contract.check.mjs sh scripts/browser-e2e.sh"), "on the browser suite's real server");
    assert!(read("scripts/browser-e2e.sh").contains("E2E_SERVER=$SERVER"), "the real server's address, for the contract");
    assert!(read("web/e2e/contract.check.mjs").contains("drift("), "the run compares the shapes");
}

/// The red step (0.20, plans.md): over every commit of the range that names a test, not the tip alone, each commit's tests on
/// it and on the commit before; each kind of test by its own runner (scripts/gate/red.mjs: the server's in the Dockerfile's
/// red stage, the page's, the desktop app's and the gate's own in Node, Android's unit tests in Gradle). A range naming none
/// has nothing to prove red: a commit's shape (a Red-Test or a No-Red) is the privacy check's. The range's commits are
/// red.mjs's list, but what a release tag holds: a released commit was judged, or not, as it landed (the owner, 2026-12-13).
#[test]
fn the_red_step_runs_every_commit_of_the_range_by_each_kinds_runner() {
    let gate = read("scripts/gate.sh");
    assert!(gate.contains("js node scripts/gate/red.mjs list \"$REPO\" \"$base\" \"$sha\""), "the range's commits from the one plan");
    let red = read("scripts/gate/red.mjs");
    assert!(red.contains("'--no-merges'"), "every commit of the range, its merges aside");
    assert!(red.contains("`${base}..${tip}`"), "the range, not the tip alone");
    assert!(red.contains("'--not', '--tags=v*'"), "a commit a release tag holds left out");
    assert!(gate.contains("js node scripts/gate/red.mjs"), "each value's kind from the one plan");
    assert!(gate.contains("desktop) cd desktop && js npm ci && js node --test"), "the desktop app's tests");
    assert!(gate.contains("android) cd android && ./gradlew --console=plain testDebugUnitTest --tests"), "Android's unit tests");
    assert!(!gate.contains("red_args"), "the kinds are red.mjs's alone");
    assert!(read("scripts/gate/red.test.mjs").contains("each kind of test by its own runner"), "the plan's vectors");
}

/// The generated files (0.20, plans.md): the page's types and the rules bridge made in the build, from the commit's sources and
/// no folder mounted (Git Bash's docker passes /c/... paths WSL cannot mount), checked by the gate's generated step with their
/// diff and written by one command from any shell.
#[test]
fn the_generated_files_are_made_in_the_build_and_checked() {
    let gate = read("scripts/gate.sh");
    assert!(gate.contains("generated() { sh scripts/generated.sh --check; }"), "the generated step");
    let generated = read("scripts/generated.sh");
    assert!(generated.contains("--target generated-report"), "made by the Dockerfile's stage");
    assert!(generated.contains("diff -r"), "a difference shown, not only named");
    assert!(!generated.contains("-v \"$(pwd)"), "no folder mounted");
    let docker = read("Dockerfile");
    for stage in [" AS generated-types\n", " AS generated-bridge\n", " AS generated-report\n"] {
        assert!(docker.contains(stage), "the Dockerfile's{stage}");
    }
}

/// 0.19's two gaps modern practice names (0.19.md): every package building alone, its tests too (cargo-hack, each member its
/// own `cargo check` with its own features: a whole-workspace build's unified features hid the store's broken lone build), and
/// the supply chain (cargo-deny against server/deny.toml), in the gate: the deny stage in the fast tier (it compiles nothing),
/// both in the full tier's one list. Red first: the lone builds were checked without their tests, and the fast tier had no deny.
#[test]
fn every_package_builds_alone_and_the_supply_chain_is_checked() {
    let tests = read("scripts/server-tests.sh");
    assert!(tests.contains("step hack cargo hack check --locked --workspace --all-targets"), "each package alone, its tests too");
    assert!(tests.contains("step deny cargo deny --locked check"), "the dependencies, in the full tier");
    let gate = read("scripts/gate.sh");
    assert!(gate.contains("step deny deny"), "the dependencies, in the fast tier");
    assert!(read("Dockerfile").contains(" AS deny\n"), "the deny stage");
    let deny = read("server/deny.toml");
    for checked in ["[advisories]", "[licenses]", "\"AGPL-3.0-or-later\"", "[bans]", "multiple-versions = \"deny\"", "[sources]", "unknown-git = \"deny\""] {
        assert!(deny.contains(checked), "deny.toml: {checked}");
    }
}

/// Decision 0117: each codebase's complexity is its tool's own rules, at error, its old findings held by the tool's own mechanism.
/// The server's is Clippy's `complexity` group with `too_many_lines`, from the one lint table every package takes, an `#[expect]`
/// on each function over a limit: no score and no list of ours.
#[test]
fn each_codebases_complexity_is_its_tools_own() {
    let table = read("server/Cargo.toml");
    assert!(table.contains("complexity = { level = \"deny\", priority = -1 }"), "Clippy's group, at error, below its lints' own lines");
    assert!(table.contains("too_many_lines = \"deny\""), "and the pedantic group's one on a function's length");
    let limits = read("server/clippy.toml");
    let nesting = limits.lines().find_map(|l| l.strip_prefix("excessive-nesting-threshold = ")).and_then(|n| n.parse::<u32>().ok());
    assert!(nesting.is_some_and(|n| n > 0), "excessive_nesting reads nothing until it is given a limit: {nesting:?}");
    assert!(!limits.contains("cognitive-complexity"), "the score its maintainers keep out of use");
    let docker = read("Dockerfile");
    let clippy = docker.lines().find(|l| l.contains("cargo clippy ")).expect("the server's Clippy run");
    assert!(!clippy.contains("-A clippy::all") && !clippy.contains("cognitive_complexity"), "the lint table decides, not the command line");
    let gate = read("scripts/gate.sh");
    assert!(gate.contains("scripts/gate/held.mjs") && !gate.contains("complexity.mjs"), "the tools' answers, no ratchet of ours");
    let eslint = read("web/eslint.config.js");
    assert!(eslint.contains("'sonarjs/cognitive-complexity': ['error', 15]"), "the page's limit, an error");
    assert!(read("web/eslint-suppressions.json").contains("\"sonarjs/cognitive-complexity\""), "the page's held findings");
    assert!(read("android/detekt.yml").contains("CognitiveComplexMethod:\n    active: true\n    threshold: 15"), "Android's limit");
    assert!(read("android/detekt-baseline.xml").contains("<SmellBaseline>"), "Android's held findings");
    assert!(docker.contains("--baseline android/detekt-baseline.xml"), "detekt held to its baseline");
    assert!(docker.contains("--create-baseline"), "a fresh baseline beside it, for the stale entries");
}

/// Timing kept as a series (the owner, 2026-12-06): every step's seconds and the crates it compiled in the commit's git note,
/// and at every landing November's one-line edits (decision 0106's, by the crate's height) timed under the same conditions,
/// one comparable line an edit: the full tier's edits step, the Dockerfile's edits stage on its own target, incremental and
/// with no compile cache between (a developer's edit loop, as 2026-12-06's measure was). Both tiers on the project's own
/// machines (the owner, 2026-12-07): GitHub's checks run neither.
#[test]
fn timing_is_kept_as_a_series() {
    let gate = read("scripts/gate.sh");
    assert!(gate.contains("$name $s ${took}s $crates crates compiled"), "a step's line: its seconds and crates");
    assert!(gate.contains("step edits edits"), "the edits timed at every landing (the full tier)");
    assert!(!gate.contains("GitHub's checks run it"), "the fast tier on the project's own machines");
    let edits = read("scripts/gate/edits.sh");
    for crate_file in ["rules/src/lib.rs", "crates/store/src/lib.rs", "crates/records/src/lib.rs", "crates/api/src/lib.rs"] {
        assert!(edits.contains(crate_file), "an edit at {crate_file}");
    }
    assert!(edits.contains("cargo build --workspace") && edits.contains("cargo test --workspace --no-run"), "each edit built, and its tests");
    let docker = read("Dockerfile");
    assert!(docker.contains(" AS edits-run\n") && docker.contains(" AS edits-report\n"), "the edits stage, its report taken out");
    assert!(docker.contains("id=cratarr-edits-target"), "its own target, so the other stages' builds never warm it");
    assert!(docker.contains("CARGO_INCREMENTAL=1 RUSTC_WRAPPER= sh /app/scripts/gate/edits.sh"), "incremental, no compile cache between");
}

/// The two route checks (0.20's gate item, the owner 2026-12-12): every route called by a client or declared as reached from
/// outside, and every route's coverage read from the requests the server tests and the browser suite sent; each a list that
/// only shrinks.
#[test]
fn the_routes_are_called_and_covered_by_the_test_runs_requests() {
    let gate = read("scripts/gate.sh");
    assert!(gate.contains("callers) step callers callers"), "the callers, a step");
    assert!(gate.contains("routes) step routes routes"), "the coverage, a step");
    assert!(gate.contains("E2E_ROUTES_HEARD="), "the browser suite's requests heard");
    assert!(gate.contains("lists.mjs check uncalled") && gate.contains("lists.mjs check untested"), "each a shrinking list");
    assert!(read("scripts/server-tests.sh").contains("CRATARR_ROUTES_HEARD="), "the server tests' requests heard");
    // A step this run carried is in its own summary, not yet in the tree's note (written at the run's end): the guards'
    // merge into trunk, 2026-12-12, carried the server tests and found no requests.
    let heard_of = &gate[gate.find("heard_of() {").unwrap()..];
    let heard_of = &heard_of[..heard_of.find("\n}\n").unwrap()];
    assert!(heard_of.contains("\"$OUT/summary\""), "this run's own carries read");
}

/// A browser run installs the page's packages itself (the weekly set's first run, 2026-12-12: the contract step, run without
/// the page step, found no Vite and tested nothing; the browser step alone failed so on 2026-12-11).
#[test]
fn a_browser_run_installs_the_pages_packages_itself() {
    let gate = read("scripts/gate.sh");
    for step in ["browser() {", "contract() {"] {
        let body = &gate[gate.find(step).unwrap_or_else(|| panic!("{step}"))..];
        let body = &body[..body.find("\n}").unwrap_or(body.len())];
        assert!(body.contains("page_packages"), "{step} installs the page's packages before the page is served");
    }
}

/// The Android step stops the Gradle daemons it started (2026-12-12, twice: the landing's Android step left a Gradle and a
/// Kotlin daemon, 1.5 GB, and the machine ran out of memory in the browser step after it).
#[test]
fn the_android_step_stops_its_gradle_daemons() {
    let gate = read("scripts/gate.sh");
    let android = &gate[gate.find("android() {").unwrap()..];
    let android = &android[..android.find('\n').unwrap()];
    assert!(android.contains("./gradlew --stop"), "{android}");
}

/// Every ignored test says why (the owner, 2026-12-13): `#[ignore = "<why>"]`, never a bare `#[ignore]`; Clippy's
/// `ignore_without_reason` warned in every package (the workspace's lints), so the warnings' list holds a new one.
#[test]
fn every_ignored_test_says_why() {
    let files = cratarr_test_utils::code::every_rust_file(repo().join("server")).unwrap();
    let mut bare = Vec::new();
    for path in &files {
        let text = std::fs::read_to_string(path).unwrap();
        for (n, line) in text.lines().enumerate() {
            if line.trim() == "#[ignore]" {
                bare.push(format!("{}:{}", path.strip_prefix(repo()).unwrap_or(path).display(), n + 1));
            }
        }
    }
    assert!(files.len() > 100, "the server's sources read: {}", files.len());
    assert_eq!(bare, Vec::<String>::new(), "each ignored test with its reason: #[ignore = \"…\"]");
    assert!(read("server/Cargo.toml").contains("ignore_without_reason = \"warn\""), "Clippy's lint, every package's");
}
