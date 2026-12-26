//! What a push publishes and how it is checked, by hand-written cases (the owner, 2026-12-14, by question).

use cratarr_privacy::push::{self, PushCheck, Pushed, ZERO};

const BASE: &str = "bbbb000000000000000000000000000000000000";
const MAIN: &str = "aaaa000000000000000000000000000000000000";
const SNAP: &str = "cccc000000000000000000000000000000000000";
const WORK: &str = "dddd000000000000000000000000000000000000";

fn pushed(local_sha: &str, remote_ref: &str, remote_sha: &str) -> Pushed {
    Pushed { local_ref: "refs/heads/x".into(), local_sha: local_sha.into(), remote_ref: remote_ref.into(), remote_sha: remote_sha.into() }
}

fn check(remote_ref: &str, revs: &[&str], names_only: bool) -> PushCheck {
    PushCheck { remote_ref: remote_ref.into(), revs: revs.iter().map(|r| r.to_string()).collect(), names_only }
}

#[test]
fn a_tag_on_a_commit_already_published_publishes_nothing_new() {
    let on_remote = [MAIN.to_string(), SNAP.to_string()];
    let checks = push::push_checks(&[pushed(SNAP, "refs/tags/v0.19.5", ZERO)], Some(&on_remote), BASE);
    assert_eq!(checks, vec![check("refs/tags/v0.19.5", &[SNAP, &format!("^{MAIN}"), &format!("^{SNAP}")], true)]);
}

#[test]
fn a_new_branch_is_checked_from_what_the_remote_holds_never_the_baseline() {
    let on_remote = [MAIN.to_string()];
    let checks = push::push_checks(&[pushed(WORK, "refs/heads/work", ZERO)], Some(&on_remote), BASE);
    assert_eq!(checks, vec![check("refs/heads/work", &[WORK, &format!("^{MAIN}")], false)]);
}

#[test]
fn a_release_snapshot_on_main_is_checked_for_names_only() {
    let on_remote = [MAIN.to_string()];
    let checks = push::push_checks(&[pushed(SNAP, "refs/heads/main", MAIN)], Some(&on_remote), BASE);
    assert_eq!(checks, vec![check("refs/heads/main", &[SNAP, &format!("^{MAIN}")], true)]);
}

#[test]
fn a_deletion_publishes_nothing() {
    assert_eq!(push::push_checks(&[pushed(ZERO, "refs/heads/work", WORK)], Some(&[]), BASE), vec![]);
}

#[test]
fn without_the_remotes_commits_a_ref_is_bounded_as_before() {
    let checks = push::push_checks(&[pushed(WORK, "refs/heads/work", ZERO), pushed(SNAP, "refs/heads/main", MAIN)], None, BASE);
    assert_eq!(
        checks,
        vec![check("refs/heads/work", &[&format!("{BASE}..{WORK}")], false), check("refs/heads/main", &[&format!("{MAIN}..{SNAP}")], true)]
    );
}

#[test]
fn the_pre_push_lines_are_read_one_a_ref() {
    let text = format!("refs/heads/main {SNAP} refs/heads/main {MAIN}\nrefs/tags/v0.19.5 {SNAP} refs/tags/v0.19.5 {ZERO}\n");
    let read = push::parse_pushed(&text).expect("two lines of git's shape");
    assert_eq!(read.len(), 2);
    assert_eq!(read[1], Pushed { local_ref: "refs/tags/v0.19.5".into(), local_sha: SNAP.into(), remote_ref: "refs/tags/v0.19.5".into(), remote_sha: ZERO.into() });
    assert_eq!(push::parse_pushed(""), Some(vec![]));
    assert_eq!(push::parse_pushed("refs/heads/main only-three fields\n"), None);
}

#[test]
fn the_public_line_is_main_and_the_versions_tags() {
    for (remote_ref, public) in [
        ("refs/heads/main", true),
        ("refs/tags/v0.19.5", true),
        ("refs/tags/v1.0.0", true),
        ("refs/heads/main2", false),
        ("refs/heads/release/0.19", false),
        ("refs/tags/v0.19", false),
        ("refs/tags/vnext", false),
        ("refs/tags/guards-before-redtest-fix", false),
    ] {
        assert_eq!(push::public_line(remote_ref), public, "{remote_ref}");
    }
}
