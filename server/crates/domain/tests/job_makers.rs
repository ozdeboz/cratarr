//! SCENARIOS-S3 H2 (SRV-1: a request never waits on background work): who makes what may wait on it. A `Job` is made by the runner
//! for the work it runs and by `run::job::background` for a task nothing awaits, never by a request; a `ByHand` only by the hand
//! edits that rebuild the library before they answer (the owner 2026-12-03, until J2). The types keep a request without one from
//! the waits (`run::job`'s `compile_fail`s); this pins who makes one. The server's production code only (`code::walk`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Where a `Job` is made, by the function making it (`<file>::<function>`, which the 0.20 move carries where the function
/// goes): the runner's `run` (a job's work, a schedule's round), `run::job::background`, and the sizing tool (no request: it
/// measures the builds as a job runs them).
const JOB_MAKERS: [&str; 4] =
    ["crates/core/src/run/job.rs::background", "crates/core/src/run/job.rs::background_blocking", "crates/runner/src/jobs.rs::run", "src/sizes.rs::run"];

/// Where a `ByHand` is made, by the function making it: the hand edits that rebuild the library before they answer.
const BY_HAND_MAKERS: [&str; 15] = [
    "crates/api/src/api/library.rs::missing_gone",
    "crates/api/src/api/library.rs::reconnect_track",
    "crates/api/src/api/records.rs::set_overrides",
    "crates/app/src/app/core/artists.rs::after_join",
    "crates/app/src/app/core/artists.rs::set_name",
    "crates/app/src/app/core/credit_hand.rs::apply",
    "crates/app/src/app/core/credit_hand.rs::undo",
    "crates/app/src/app/core/labels.rs::after_label_join",
    "crates/file-changes/src/app/file_runs.rs::reread",
    "crates/file-changes/src/app/file_runs.rs::restore_whole",
    "crates/file-changes/src/app/file_runs.rs::undo_on",
    "crates/record-writes/src/app/covers.rs::give_pictures",
    "crates/records/src/app/covers.rs::set_cover",
    "crates/records/src/app/references.rs::choose_in",
    "crates/requests/src/app/track_fetch.rs::add",
];

fn server() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Each function of the server's production code whose line calls `call`, as `<file>::<function>` (its file by its path from
/// the server's root; `code::enclosing` names it), a call outside any function by its file alone.
fn makers(call: &str) -> BTreeSet<String> {
    let root = server();
    let mut files = cratarr_test_utils::code::walk(root.join("crates")).unwrap();
    files.extend(cratarr_test_utils::code::walk(root.join("src")).unwrap());
    let mut out = BTreeSet::new();
    for (f, text) in files {
        let file = f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        for (n, _) in text.lines().enumerate().filter(|(_, line)| line.contains(call)) {
            out.insert(cratarr_test_utils::code::enclosing(&text, n).map_or_else(|| file.clone(), |function| format!("{file}::{function}")));
        }
    }
    out
}

#[test]
fn only_background_work_makes_a_job() {
    assert_eq!(makers("Job::of_the_runner("), JOB_MAKERS.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>(), "a Job made outside the runner and `background`");
}

#[test]
fn only_the_hand_edits_make_a_by_hand() {
    assert_eq!(makers("ByHand::hand_edit("), BY_HAND_MAKERS.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>(), "a ByHand made outside the hand edits");
}
