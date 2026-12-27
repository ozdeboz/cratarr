//! `cratarr-privacy` itself, run in a repository of the test's own: what it answers on a machine that holds no list of names, on
//! one whose list cannot be read, and in a clone with no history before a release's one commit. git alone is run beside it; the
//! machine's own git settings are left out.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The exit when the check is not this machine's to make: no green, and no failure of what was checked.
const NOT_HERE: i32 = 3;

/// A folder of its own, gone after the test.
struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `program` run in `at` with no git settings but the repository's, `input` on its standard input: its status and all it said.
fn run(at: &Path, program: &str, args: &[&str], input: &str) -> (i32, String) {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(at)
        .env("HOME", at)
        .env("XDG_CONFIG_HOME", at)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env_remove("GIT_CONFIG_COUNT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("it runs");
    std::io::Write::write_all(&mut child.stdin.take().expect("its input"), input.as_bytes()).expect("its input is written");
    let out = child.wait_with_output().expect("it ends");
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.code().unwrap_or(-1), said)
}

impl Repo {
    /// A repository named `name` with one commit, `One release` with no trailer, then `subject` changing a source file.
    fn new(name: &str, subject: &str) -> Repo {
        let dir = std::env::temp_dir().join(format!("privacy-binary-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("its folder");
        let repo = Repo(dir);
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["config", "user.name", "Someone Outside"]);
        repo.git(&["config", "user.email", "someone@example.net"]);
        repo.commit("a.rs", "One release");
        repo.commit("b.rs", subject);
        repo
    }

    fn commit(&self, file: &str, message: &str) {
        std::fs::write(self.0.join(file), format!("fn {}() {{}}\n", &file[..1])).expect("its file");
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }

    fn git(&self, args: &[&str]) -> String {
        let (status, said) = run(&self.0, "git", args, "");
        assert_eq!(status, 0, "git {args:?}: {said}");
        said.trim().to_string()
    }

    fn privacy(&self, args: &[&str], input: &str) -> (i32, String) {
        run(&self.0, env!("CARGO_BIN_EXE_cratarr-privacy"), args, input)
    }
}

const GOOD: &str = "A change\n\nwhy\n\nNo-Red: a word";

#[test]
fn with_no_list_the_check_is_not_this_machines_and_no_green() {
    let repo = Repo::new("none", GOOD);
    let (status, said) = repo.privacy(&["HEAD^..HEAD"], "");
    assert_eq!(status, NOT_HERE, "{said}");
    assert!(said.contains("names were not checked"), "{said}");
}

#[test]
fn a_list_named_and_not_read_or_named_without_its_mailmap_is_refused() {
    let repo = Repo::new("unread", GOOD);
    let gone = repo.0.join("gone.txt");
    repo.git(&["config", "cratarr.privacyList", &gone.to_string_lossy()]);
    assert_eq!(repo.privacy(&["HEAD^..HEAD"], "").0, 2, "no mailmap named");
    repo.git(&["config", "cratarr.privacyMailmap", &gone.to_string_lossy()]);
    for args in [&["HEAD^..HEAD"][..], &["--staged"], &["--message", "a.rs"], &["--file", "a.rs"]] {
        let (status, said) = repo.privacy(args, "");
        assert_eq!(status, 2, "{args:?}: {said}");
    }
}

#[test]
fn with_no_list_the_hooks_say_so_and_go_on_with_the_rest() {
    let repo = Repo::new("hooks", GOOD);
    std::fs::write(repo.0.join("good"), GOOD).expect("a message");
    std::fs::write(repo.0.join("long"), "word ".repeat(20)).expect("a message");
    for args in [&["--staged"][..], &["--message", "good"], &["--file", "good"]] {
        let (status, said) = repo.privacy(args, "");
        assert_eq!(status, 0, "{args:?}: {said}");
        assert!(said.contains("names were not checked"), "{args:?}: {said}");
    }
    let (status, said) = repo.privacy(&["--message", "long"], "");
    assert_eq!((status, said.contains("subject-long")), (1, true), "{said}");
}

#[test]
fn a_push_with_no_list_is_held_to_the_commit_rules() {
    let (good, bad) = (Repo::new("push", GOOD), Repo::new("push-bad", "A change with no test"));
    for (repo, want) in [(&good, 0), (&bad, 1)] {
        let (old, new) = (repo.git(&["rev-parse", "HEAD^"]), repo.git(&["rev-parse", "HEAD"]));
        std::fs::create_dir_all(repo.0.join("scripts")).expect("its folder");
        std::fs::write(repo.0.join("scripts/privacy-baseline"), format!("{old}\n")).expect("its baseline");
        let line = format!("refs/heads/mine {new} refs/heads/mine {old}\n");
        let (status, said) = repo.privacy(&["--pre-push", "nowhere"], &line);
        assert_eq!(status, want, "{said}");
        assert!(said.contains("names were not checked"), "{said}");
    }
}

/// The baselines name commits a public clone does not hold: every commit of the range is after them.
#[test]
fn a_baseline_that_is_not_there_leaves_every_commit_after_it() {
    let repo = Repo::new("baseline", "A change with no test");
    std::fs::create_dir_all(repo.0.join("scripts")).expect("its folder");
    std::fs::write(repo.0.join("scripts/privacy-baseline"), format!("{}\n", "0123456789".repeat(4))).expect("its baseline");
    let (status, said) = repo.privacy(&["--commits", "HEAD^..HEAD"], "");
    assert_eq!((status, said.contains("no-red-test")), (1, true), "{said}");
    let (status, said) = repo.privacy(&["--commits", "HEAD^"], "");
    assert_eq!(status, 0, "a release's one commit, by its form alone: {said}");
}
