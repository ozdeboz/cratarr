//! What a push publishes, and how it is checked (the owner, 2026-12-14, by question): only the commits new to the remote,
//! none of its refs reaching them, so a tag on a commit already published publishes nothing; and the public line (its main
//! and its version tags: one snapshot a release) by names only, a message's form being development's, a release's tree
//! proven for the release tier instead. Pure: git's pre-push lines and the remote's commits in, one check a ref out; what
//! reads git and runs the checks calls it.

/// git's id for "no commit": a deletion's local side, a new ref's remote side.
pub const ZERO: &str = "0000000000000000000000000000000000000000";

/// One ref a push sends, as git's pre-push hook reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pushed {
    pub local_ref: String,
    pub local_sha: String,
    pub remote_ref: String,
    pub remote_sha: String,
}

/// One pushed ref's check: the revisions whose commits it publishes (as `git log` takes them) and whether by names only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushCheck {
    pub remote_ref: String,
    pub revs: Vec<String>,
    pub names_only: bool,
}

/// git's pre-push lines (`<local ref> <local sha> <remote ref> <remote sha>`, one a ref); None where a line has another
/// shape, so a push read wrong is never taken for one with nothing to check.
pub fn parse_pushed(text: &str) -> Option<Vec<Pushed>> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| match line.split_whitespace().collect::<Vec<_>>().as_slice() {
            [local_ref, local_sha, remote_ref, remote_sha] => Some(Pushed {
                local_ref: local_ref.to_string(),
                local_sha: local_sha.to_string(),
                remote_ref: remote_ref.to_string(),
                remote_sha: remote_sha.to_string(),
            }),
            _ => None,
        })
        .collect()
}

/// Whether a remote ref is the public line: its main, or a version's tag (`v` and three numbers).
pub fn public_line(remote_ref: &str) -> bool {
    remote_ref == "refs/heads/main"
        || remote_ref.strip_prefix("refs/tags/v").is_some_and(|version| {
            let parts: Vec<&str> = version.split('.').collect();
            parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        })
}

/// Each pushed ref's check, a deletion none. `on_remote`: the remote's commits this repository holds (its refs as it lists
/// them), each bounding what is new; None where they could not be read, the ref's own old commit bounding it then, or for a
/// new ref the baseline, as before.
pub fn push_checks(pushed: &[Pushed], on_remote: Option<&[String]>, baseline: &str) -> Vec<PushCheck> {
    pushed
        .iter()
        .filter(|p| p.local_sha != ZERO)
        .map(|p| {
            let revs = match on_remote {
                Some(held) => {
                    let mut bounds: Vec<String> = held.iter().map(|sha| format!("^{sha}")).collect();
                    bounds.sort();
                    bounds.dedup();
                    std::iter::once(p.local_sha.clone()).chain(bounds).collect()
                }
                None => {
                    let from = if p.remote_sha == ZERO { baseline } else { &p.remote_sha };
                    vec![format!("{from}..{}", p.local_sha)]
                }
            };
            PushCheck { remote_ref: p.remote_ref.clone(), revs, names_only: public_line(&p.remote_ref) }
        })
        .collect()
}
