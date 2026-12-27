//! `cratarr-privacy <range>`: the privacy check over a range of commits (`base..tip`), as a landing brings it. It reads git
//! and the two files `git config` names, hands each commit to the pure check, and prints the findings, one a line, never
//! the name found. `cratarr-privacy --commits <range>`: the commit rules over a range (a message's form, the test that comes
//! with a change, the release note), which read nothing private. `cratarr-privacy --staged`: the staged change's added lines before its commit (the pre-commit hook).
//! `cratarr-privacy --message <file>`: one message before its commit is made (the commit-msg hook), its
//! comments stripped as git strips them. `cratarr-privacy --file <file>`: one file's text before it goes out (an issue's
//! report), every line through the name list, a `#` heading too. `cratarr-privacy --pre-push <remote>`: what a push
//! publishes (the pre-push hook, git's lines on its standard input): each ref's commits no ref of the remote reaches, the
//! public line by names only (`push`), any other by the commit rules too. Exit 0: none; 1: findings; 2: no check could be made (a list read wrong or named without its mailmap, git
//! failing), so a caller never takes an unchecked range for a clean one; 3: the check is not this machine's to make, no list of
//! names being configured. The hooks' calls answer 0 there once what needs no list is checked, and say that names were not.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};

use cratarr_privacy::check::{self, Read, Rules};
use cratarr_privacy::commit;
use cratarr_privacy::list::{ListError, NameList};
use cratarr_privacy::mailmap::Mailmap;
use cratarr_privacy::push;

/// The shape rules' first commit's parent, by its id, in the repository (one line; `#` comments).
const BASELINE: &str = "scripts/privacy-baseline";
/// The bug register's rules' first commit's parent, as [`BASELINE`]: where the file is missing, those rules are off.
const NOTES_BASELINE: &str = "scripts/notes-baseline";
/// The shape and range findings the repository keeps, by commit ([`check::known`]): where the file is missing, none.
const KNOWN: &str = "scripts/privacy-known";

/// The exit where no list of names is configured, so names and identities are another machine's to check.
const NOT_HERE: u8 = 3;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.as_slice() {
        [range] if !range.starts_with('-') && load().is_ok_and(|l| l.is_none()) => {
            not_here();
            return ExitCode::from(NOT_HERE);
        }
        [flag, file] if flag == "--message" => run_message(file),
        [flag, file] if flag == "--file" => run_file(file),
        [flag] if flag == "--staged" => run_staged(),
        [flag, remote] if flag == "--pre-push" => run_pre_push(remote),
        [flag, range] if flag == "--commits" && !range.starts_with('-') => run_commits(std::slice::from_ref(range), false),
        [flag, ours, range] if flag == "--commits" && ours == "--ours" => run_commits(std::slice::from_ref(range), true),
        [range] if !range.starts_with('-') => run(std::slice::from_ref(range), false),
        _ => {
            eprintln!("usage: cratarr-privacy <base>..<tip> | --commits [--ours] <base>..<tip> | --message <file> | --file <file> | --staged | --pre-push <remote>");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(0) => ExitCode::SUCCESS,
        Ok(_) => ExitCode::from(1),
        Err(e) => {
            eprintln!("privacy: no check made: {e}");
            ExitCode::from(2)
        }
    }
}

/// What the private check reads: the settings, the name list and the mailmap.
type Loaded = (check::Settings, NameList, Mailmap);

/// Says that a machine with no list of names left them unchecked.
fn not_here() {
    eprintln!("privacy: names were not checked: this machine holds no list of them");
}

/// The settings, the name list and the mailmap, each read or the reason no check can be made; none where this machine has no list.
fn load() -> Result<Option<Loaded>, String> {
    let Some(settings) = check::settings(&|key| config(key))? else { return Ok(None) };
    // The files' paths stay unprinted: a path can hold a name too.
    let list_text = std::fs::read_to_string(&settings.list).map_err(|_| "the privacy list could not be read".to_string())?;
    let list = NameList::parse(&list_text).map_err(|e| match e {
        ListError::Regex { line } => format!("the privacy list's line {line} is a regex that does not compile"),
        ListError::Unsupported { line } => format!("the privacy list's line {line} is a kind of pattern not read"),
        ListError::Empty => "the privacy list has no pattern".to_string(),
    })?;
    let mailmap_text = std::fs::read_to_string(&settings.mailmap).map_err(|_| "the privacy mailmap could not be read".to_string())?;
    let mailmap = Mailmap::parse(&mailmap_text);
    Ok(Some((settings, list, mailmap)))
}

/// `check`'s findings printed by what this machine holds, their count; none, and said so, where it holds no list.
fn private(check: impl FnOnce(&Rules<'_>) -> Vec<cratarr_privacy::finding::Finding>) -> Result<usize, String> {
    let Some(loaded) = load()? else {
        not_here();
        return Ok(0);
    };
    Ok(shown(&check(&rules(&loaded))))
}

/// What the check reads its rules from, as loaded.
fn rules((settings, list, mailmap): &Loaded) -> Rules<'_> {
    Rules { list, mailmap, by_hand: &settings.by_hand, outside: &settings.outside }
}

/// Findings printed, one a line; their count.
fn shown(found: &[cratarr_privacy::finding::Finding]) -> usize {
    for f in found {
        println!("{f}");
    }
    found.len()
}

/// One message's findings printed; their count.
fn run_message(file: &str) -> Result<usize, String> {
    let raw = std::fs::read_to_string(file).map_err(|_| "the message could not be read".to_string())?;
    let message = git(&["stripspace", "--strip-comments"], Some(&raw))?;
    let trailers = commit::parse_trailers(&git(&["interpret-trailers", "--parse"], Some(&message))?);
    let author = commit::parse_ident(&git(&["var", "GIT_AUTHOR_IDENT"], None)?);
    let names = private(|rules| check::message_check(&message, &trailers, &author, rules))?;
    Ok(names + shown(&check::message_form(&message)))
}

/// One file's findings printed (its lines' names); their count.
fn run_file(file: &str) -> Result<usize, String> {
    let text = std::fs::read_to_string(file).map_err(|_| "the file could not be read".to_string())?;
    private(|rules| check::file_check(&text, rules))
}

/// The staged change's findings printed (its added lines' names); their count.
fn run_staged() -> Result<usize, String> {
    let patch = git(&["-c", "core.quotePath=false", "diff", "--cached", "-p", "-U0", "--no-color", "--no-ext-diff"], None)?;
    private(|rules| check::staged_check(&patch, rules))
}

/// What a push publishes, checked ref by ref (`push::push_checks`): each refused ref named; the findings' count.
fn run_pre_push(remote: &str) -> Result<usize, String> {
    let mut lines = String::new();
    std::io::Read::read_to_string(&mut std::io::stdin(), &mut lines).map_err(|_| "the push's refs could not be read".to_string())?;
    let pushed = push::parse_pushed(&lines).ok_or_else(|| "the push's refs are not in git's shape".to_string())?;
    let baseline = baseline(BASELINE)?.ok_or_else(|| format!("{BASELINE} is missing"))?;
    // The remote's commits held here bound what is new; its refs unread (offline, refused), each ref's old bounds hold.
    let on_remote = git(&["ls-remote", remote], None).ok().map(|out| {
        let mut held: Vec<String> = out.lines().filter_map(|l| l.split_whitespace().next()).map(str::to_string).collect();
        held.sort();
        held.dedup();
        held.retain(|sha| git(&["cat-file", "-e", &format!("{sha}^{{commit}}")], None).is_ok());
        held
    });
    let mut found = 0;
    for c in push::push_checks(&pushed, on_remote.as_deref(), &baseline) {
        let n = run(&c.revs, c.names_only)? + if c.names_only { 0 } else { run_commits(&c.revs, false)? };
        if n > 0 {
            eprintln!("privacy: {} refused by the findings above", c.remote_ref);
        }
        found += n;
    }
    Ok(found)
}

/// The commits of `revs` (as `git log` takes them) checked for what is private, by names only where `names_only`; the findings
/// printed, their count.
fn run(revs: &[String], names_only: bool) -> Result<usize, String> {
    let reads = reads(revs, names_only)?;
    private(|rules| {
        let found = check::check(&reads, rules);
        eprintln!("privacy: {} commits checked, {} findings", reads.len(), found.len());
        found
    })
}

/// The commits of `revs` held to the commit rules; the findings printed, their count. The release note is asked where the
/// machine is the project's, which holds a list of names or is `said` to be (the gate's stage, which holds none), and elsewhere
/// that it wasn't is said.
fn run_commits(revs: &[String], said: bool) -> Result<usize, String> {
    let ours = said || check::settings(&|key| config(key))?.is_some();
    let reads = reads(revs, false)?;
    let found = shown(&check::commits(&reads, ours));
    eprintln!("commits: {} commits read, {found} findings{}", reads.len(), if ours { "" } else { "; not asked: a release note, which is written when a proposal is taken in" });
    Ok(found)
}

/// The commits of `revs` (as `git log` takes them), oldest first, each as the checks read it; where `names_only`, none after a
/// baseline.
fn reads(revs: &[String], names_only: bool) -> Result<Vec<Read>, String> {
    let format = format!("--format={}", commit::LOG_FORMAT);
    let mut args = vec!["log", "--reverse", "--topo-order", format.as_str()];
    args.extend(revs.iter().map(String::as_str));
    let commits = commit::parse_log(&git(&args, None)?);
    let shaped = if names_only { Some(HashSet::new()) } else { after(revs, BASELINE)? };
    // The bug register's rules read none where their start is missing: a line keeping no release-note fragments.
    let noted = if names_only { HashSet::new() } else { after(revs, NOTES_BASELINE)?.unwrap_or_default() };
    let known = if names_only { HashMap::new() } else { known_findings()? };
    let mut reads = Vec::new();
    for c in commits {
        let trailers = commit::parse_trailers(&git(&["interpret-trailers", "--parse"], Some(&c.message))?);
        let patch = git(&["-c", "core.quotePath=false", "diff-tree", "-p", "-U0", "--no-color", "--no-ext-diff", "-m", "--first-parent", "--root", &c.id], None)?;
        let is_shaped = shaped.as_ref().is_none_or(|s| s.contains(&c.id));
        let is_noted = noted.contains(&c.id);
        let kept = known.get(&c.id).cloned().unwrap_or_default();
        reads.push(Read { commit: c, trailers, patch, shaped: is_shaped, noted: is_noted, kept });
    }
    Ok(reads)
}

/// The commits of `revs` after the commit `file` names, all of them where that commit is not held here (a public clone); none where
/// the file is missing (the shape rules then read every commit, the bug register's none).
fn after(revs: &[String], file: &str) -> Result<Option<HashSet<String>>, String> {
    let Some(base) = baseline(file)? else { return Ok(None) };
    let not_base = format!("^{base}");
    let mut args = vec!["rev-list"];
    args.extend(revs.iter().map(String::as_str));
    if git(&["cat-file", "-e", &format!("{base}^{{commit}}")], None).is_ok() {
        args.push(&not_base);
    }
    let ids = git(&args, None)?;
    Ok(Some(ids.lines().map(str::to_string).collect()))
}

/// The commit a baseline `file` names ([`BASELINE`], [`NOTES_BASELINE`]); none where the file is missing.
fn baseline(file: &str) -> Result<Option<String>, String> {
    let Some(text) = at_top(file)? else { return Ok(None) };
    match text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')) {
        Some(base) => Ok(Some(base.to_string())),
        None => Err(format!("{file} names no commit")),
    }
}

/// The findings [`KNOWN`] keeps, by commit; none where the file is missing.
fn known_findings() -> Result<HashMap<String, Vec<String>>, String> {
    let Some(text) = at_top(KNOWN)? else { return Ok(HashMap::new()) };
    check::known(&text).map_err(|line| format!("{KNOWN}'s line {line} is not a commit's full id, a rule's id and why"))
}

/// A file at the repository's top, as read; none where it is missing.
fn at_top(file: &str) -> Result<Option<String>, String> {
    let top = PathBuf::from(git(&["rev-parse", "--show-toplevel"], None)?.trim());
    Ok(std::fs::read_to_string(top.join(file)).ok())
}

/// A config key's values, in git's order; none where it is unset.
fn config(key: &str) -> Vec<String> {
    git(&["config", "--get-all", key], None).map(|out| out.lines().map(str::to_string).collect()).unwrap_or_default()
}

/// git's output for `args`, `input` on its standard input; its failure as the command's words, its own message aside.
fn git(args: &[&str], input: Option<&str>) -> Result<String, String> {
    let mut child = Command::new("git")
        .args(args)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "git could not be run".to_string())?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin.write_all(text.as_bytes()).map_err(|_| "git's input could not be written".to_string())?;
    }
    let out = child.wait_with_output().map_err(|_| "git could not be read".to_string())?;
    if !out.status.success() {
        return Err(format!("git {} failed", args.first().unwrap_or(&"")));
    }
    String::from_utf8(out.stdout).map_err(|_| format!("git {}'s output is not UTF-8", args.first().unwrap_or(&"")))
}
