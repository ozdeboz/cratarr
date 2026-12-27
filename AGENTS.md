# For coding agents

The short way in. The rules themselves, with their reasons, are in [CONTRIBUTING.md](CONTRIBUTING.md); nothing here replaces it.

## Before you write

- **Look for the rule.** What Cratarr does is in the [specification](docs/reference/spec/README.md), why in the
  [decisions](docs/decisions/README.md), how pages look and speak in [ui-conventions](docs/ui-conventions.md). A change to one of
  them starts with an issue, not with code.
- **Look for the helper.** Search before you add a function, a check or a component: `clones` and `knip` find the second one.
- **Know what is checked:** [the table of every step](CONTRIBUTING.md#what-is-checked), with what to do when one is red.

## The change

- **Two commits, the test first**, in [this form](CONTRIBUTING.md#the-test-first). See the test fail by an assertion before you
  write the change.
- A decision (what counts, what wins, what is shown) goes into a pure function in `server/rules/` or `server/crates/domain/`,
  tested there; reading a disk, a clock or a network stays outside it.
- What a test has to be to hold: [a test that holds](CONTRIBUTING.md#a-test-that-holds).
- On the project's own branches, a change a person notices brings its release note, `docs/changes/<id>.md` (its form is in the
  head of `scripts/gate/notes.mjs`), or the commit a `No-Note:` line saying why not. A proposal from outside needn't.
- Write only the lines you mean. A formatter over a whole file changes lines that are not yours.

## Before you hand it over

Commit, then from the repository's root:

```sh
export GATE_BASE=<the commit you began from>   # unnamed, only your last commit is looked at
scripts/gate.sh check                          # the steps your change reaches
scripts/gate.sh steps red                      # each Red-Test fails before its change and passes with it
```

`privacy` is the project's own: elsewhere the gate says it was not asked, and goes on. The gate needs git with a name and an email set,
Docker with buildx and Node 24; `android` a JDK 21 and the Android SDK too. While you work, one test is faster:

```sh
cd server && cargo nextest run -p cratarr-<crate> <test>
cd web && node --experimental-strip-types --import ./tests/ts-resolve.mjs --test tests/<file>.test.ts
```

**Say what you ran, on which commit, and what you did not run.** A step not run is not a step that passed, and a log searched
for errors alone does not show what never started.

## Never

- a line written by hand in a list a tool writes (`clones.txt`, `knip.txt`, `warnings.txt`, a baseline, a suppressions file);
- a test weakened, skipped or deleted to make a step green;
- `--no-verify`;
- a new package without saying why, and under which licence;
- names, addresses or data of real people in code, tests, messages or reports.
