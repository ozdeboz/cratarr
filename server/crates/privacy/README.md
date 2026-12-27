# cratarr-privacy

What a change carries out, checked as code (0.20, `docs/plans.md`): one checker with two parts, each a step of the gate
(the owner, 2026-12-26). The commit rules read nothing private and answer anywhere. The private part reads a name list and a
mailmap that stay outside the repository, the same files the tree check and any history rewrite read; a machine that holds
none says that names were not checked. A finding names the commit, the place and the rule (`<commit> <place>: <rule>`), never the
name it found. Secrets are a third step, not this checker's: `scripts/secrets-gate.sh`, by gitleaks.

## Running it

- `cratarr-privacy <base>..<tip>`: what is private in every commit of the range: its identities, its message's names and
  the lines it adds; and for the commits after `scripts/privacy-baseline`'s commit, the attribution trailers.
- `cratarr-privacy --commits [--ours] <base>..<tip>`: the commit rules, for the commits after the baseline: the subject (at
  most 72 characters, then a blank line), Red-Test (a Red followed on its line by a commit naming one of its tests, or by
  one that names it by its commit in a `Red: <at least 12 characters of its id> ("<its subject>")` trailer, the kernel's
  `Fixes:` form; no test named by a commit that changes no file). The bug register's rules for the commits after
  `scripts/notes-baseline`'s commit, and for none where that file is missing: each `Fixes:` value is `#` and an issue's
  number; a fix (a commit with `Fixes:`, neither a Red nor a merge) names its Red in `Red:` and carries exactly that Red's
  issues, a Red with issues being named so by a later commit. Asked of the project's own commits alone, on a machine that
  holds the list or by `--ours`: the release note (a commit changing what a person sees writes a `docs/changes/<id>.md`
  fragment, names one in `Note: <id>`, or says why not in `No-Note:`; a fix writes its fragment or names one, `No-Note:`
  excusing none). A commit whose parent is not held, a release's one commit in a public clone, is read by its form
  alone; a baseline not held leaves every commit after it.

A finding of the form, the attribution or these rules on a commit that landed before its rule is kept by
`scripts/privacy-known`, one a line: the commit's full id, the rule's id and why. A name's or an identity's never is, and a line in
another form makes no check.

The calls the hooks make, both parts in one, with no list what needs none:

- `cratarr-privacy --message <file>`: one message before its commit is made, for the commit-msg hook.
- `cratarr-privacy --file <file>`: one file's text before it goes out, every line through the name list, a `#`
  heading too (`--message` strips those as comments): an issue's report before it is posted.
- `cratarr-privacy --staged`: the staged change's added lines before its commit, for the pre-commit hook.

The hooks refuse the commit when a check that should be made can't be (2026-12-11: a hook that let an unchecked commit through, the
binary not yet built, passed names that only the gate found hours later). Install the binary first
(`cargo install --path server/crates/privacy`); `--no-verify` remains the way past them, the gate the enforcement.

Exit 0: no finding. 1: findings, printed one a line. 2: no check made (a list read wrong, or named without its mailmap; git
failing). Every caller reads 2 as not passed. 3: a range on a machine that names no list: not its to answer, and no
green. The hooks' calls answer 0 there once what needs no list passed, and say that names were not checked.

## Setting it up on a machine

Point git at the two files, kept outside every repository and every image, and name the emails a commit made by hand
is authored by (one value each, the key repeated):

```sh
git config cratarr.privacyList /path/outside/the/repository/names.txt
git config cratarr.privacyMailmap /path/outside/the/repository/mailmap.txt
git config --add cratarr.privacyByHand you@example.org
git config --add cratarr.privacyOutside someone@example.net   # an author taken in from outside
git config core.hooksPath scripts/hooks
```

The list is git filter-repo's `--replace-text` format: a pattern per line (plain or `literal:` for the text exactly,
`regex:` for a regex), `==>` and a replacement after it if wanted, `#` comments. `glob:` is refused, and so is a list
with no pattern. The mailmap is git's: its left-hand identities are the ones allowed to author and commit. An author from outside is taken in
once: a line in the mailmap, and their email under `cratarr.privacyOutside`, so their commits are asked for no attribution.

The hooks (`scripts/hooks`):

- `commit-msg`: the message's own check, feedback for the writer. Findings, or a check that should be made and can't
  be, refuse the commit. `--no-verify` skips it, so it is never the
  enforcement.
- `pre-push`: the new commits of each pushed ref, a new branch's from the baseline, by both parts; the public line's
  by names alone. Findings, or no check made, refuse the push. With no list it is held to the commit rules.

Both run `cratarr-privacy` where it is installed, otherwise `cargo run` from this repository.

## In the gate

Three steps of every tier (`scripts/gate.sh`), each over the range from the baseline (or `GATE_PRIVACY_BASE`) to the commit, a
peer's bundle included before it is merged; in a clone that does not hold the baseline, from `GATE_BASE` or the commit's
parent, or a release's one commit alone. The history comes in as the `repo` build context, the repository's git directory
bind-mounted.

- `secrets` (the Dockerfile's secrets stage, `scripts/secrets-gate.sh`): gitleaks over the changes and over the messages,
  redacted.
- `commits` (its commits stage): `--commits`.
- `privacy` (its privacy stage, `scripts/privacy-gate.sh`): the private part. The list, the mailmap and the emails come in
  as BuildKit secrets, taken from the machine's git config, never a file of a layer. Where neither file is named, the
  gate writes `privacy not here` on the note: a check goes on without it, a landing and a release are not proven. A list
  that is named and can't be read fails the step.
