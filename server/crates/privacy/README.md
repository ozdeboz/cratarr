# cratarr-privacy

Privacy checked as code (0.20, `docs/plans.md`): one checker for the places a change can carry a name out. The name
list and the mailmap stay outside the repository; the checker, the tree check and any history rewrite read the same
files. A finding names the commit, the place and the rule (`<commit> <place>: <rule>`), never the name it found.

## Running it

- `cratarr-privacy <base>..<tip>`: every commit of the range. Its identities, its message's names and the lines it
  adds, over the whole range. Its shape for the commits after `scripts/privacy-baseline`'s commit: the subject (at
  most 72 characters, then a blank line), Red-Test (a Red followed on its line by a commit naming one of its tests, or by
  one that names it by its commit in a `Red: <at least 12 characters of its id> ("<its subject>")` trailer, the kernel's
  `Fixes:` form; no test named by a commit that changes no file), the release note (a commit changing what a person sees writes a
  `docs/changes/<id>.md` fragment, names one in `Note: <id>`, or says why not in `No-Note:`), and the attribution
  trailers. The bug register's rules for the commits after `scripts/notes-baseline`'s commit, and for none where that
  file is missing: each `Fixes:` value is `#` and an issue's number; a fix (a commit with `Fixes:`, neither a Red nor a
  merge) names its Red in `Red:` and carries exactly that Red's issues, a Red with issues being named so by a later
  commit; a fix writes its fragment or names one in `Note:`, `No-Note:` excusing none. A finding of these rules on a
  commit that landed before its rule is kept by `scripts/privacy-known`, one a line: the commit's full id, the rule's
  id and why. A name's or an identity's never is, and a line in another form makes no check.
- `cratarr-privacy --message <file>`: one message before its commit is made, for the commit-msg hook.
- `cratarr-privacy --file <file>`: one file's text before it goes out, every line through the name list, a `#`
  heading too (`--message` strips those as comments): an issue's report before it is posted.
- `cratarr-privacy --staged`: the staged change's added lines before its commit, for the pre-commit hook.

Both hooks refuse the commit when no check can be made (2026-12-11: a hook that let an unchecked commit through, the
binary not yet built, passed names that only the gate found hours later). Install the binary first
(`cargo install --path server/crates/privacy`); `--no-verify` remains the way past them, the gate the enforcement.

Exit 0: no finding. 1: findings, printed one a line. 2: no check made (unconfigured, a list read wrong, git
failing). Every caller reads 2 as not passed.

## Setting it up on a machine

Point git at the two files, kept outside every repository and every image, and name the emails a commit made by hand
is authored by (one value each, the key repeated):

```sh
git config cratarr.privacyList /path/outside/the/repository/names.txt
git config cratarr.privacyMailmap /path/outside/the/repository/mailmap.txt
git config --add cratarr.privacyByHand you@example.org
git config core.hooksPath scripts/hooks
```

The list is git filter-repo's `--replace-text` format: a pattern per line (plain or `literal:` for the text exactly,
`regex:` for a regex), `==>` and a replacement after it if wanted, `#` comments. `glob:` is refused, and so is a list
with no pattern. The mailmap is git's: its left-hand identities are the ones allowed to author and commit.

The hooks (`scripts/hooks`):

- `commit-msg`: the message's own check, feedback for the writer. Findings refuse the commit. With no check made, it
  warns and lets the commit through, since the gate reads it again. `--no-verify` skips it, so it is never the
  enforcement.
- `pre-push`: the new commits of each pushed ref, a new branch's from the baseline. Findings, or no check made, refuse
  the push.

Both run `cratarr-privacy` where it is installed, otherwise `cargo run` from this repository.

## In the gate

The gate's fast tier (`scripts/gate.sh`'s privacy step, the Dockerfile's privacy stage, `scripts/privacy-gate.sh`)
runs it over the range from the baseline (or `GATE_PRIVACY_BASE`) to the commit, a peer's bundle included before it
is merged, and gitleaks over the same range for secrets, redacted. The history comes in as the `repo` build context,
the repository's git directory bind-mounted. The list, the mailmap and the by-hand emails come in as BuildKit
secrets (`privacy-list`, `privacy-mailmap`, `privacy-by-hand`), taken from the machine's git config, never a file
of a layer. Without the list or the mailmap the check exits 2, and the step fails.
