# Contributing

Cratarr is a Rust server, a Svelte web app built into it, an Android app that plays natively around that page, and a
desktop app (Electron) around the same page. This is how to build it, check a change, and propose one.

## Building and running

- **Web app** (`web/`): Node 24 and pnpm. `pnpm install`, then `pnpm build` (the server and the Android app serve
  `web/dist`, so build it before them), or `pnpm dev` for Vite's dev server on port 5173, which sends `/api` to a running server
  (`CRATARR_URL`, by default `http://127.0.0.1:8080`).
- **Server** (`server/`): stable Rust. `cargo run` serves on port 8080. Set `CRATARR_DATA_DIR` to keep settings and
  databases between starts; the other variables are in the [configuration](docs/reference/configuration.md#environment).
  It reads the page from `web/dist` (`CRATARR_WEB_DIR`) on every request, so a new `pnpm build` shows without rebuilding
  the server.
- **The image**: `docker build -t cratarr:local .` at the top of the repository builds both: the static binary and the
  page beside it in an otherwise empty image.
- **Android app** (`android/`): see [android/README.md](android/README.md#building) (Android Studio's JDK, the Android SDK
  and Docker, then `./gradlew assembleDebug`).
- **Desktop app** (`desktop/`): see [desktop/README.md](desktop/README.md) (Node 24, `npm ci`, then `npm run dist`).

## Before a change goes in

- **The gate** ([0114](docs/decisions/0114-proof-as-code.md)): `scripts/gate.sh check` from the repository's root, on a
  clean checkout of the commit (the quick checks and the test steps its diff reaches; GitHub's checks run the quick ones),
  and `scripts/gate.sh landing` on the project's own machine before a landing; `scripts/gate.sh steps <step,...>` runs any
  steps alone, each result kept for the commit's tree, and the script says what each tier runs. A green commit names its
  test in a `Red-Test:` trailer, and the red step runs it on the commit before (it must fail) and on the commit (it must
  pass). The page's types and the rules bridge are written by `scripts/generated.sh`. A function too complex by its
  codebase's own tool fails it unless the tool holds it ([0117](docs/decisions/0117-complexity-by-the-tools-own-rules.md)):
  the server's by Clippy (its `complexity` group and `too_many_lines`), held by an `#[expect]` on the function, taken off
  once Clippy no longer needs it; the page's and Android's over 15 in cognitive complexity, held in ESLint's bulk
  suppressions (`web/eslint-suppressions.json`) and detekt's baseline (`android/detekt-baseline.xml`), which only shrink and
  are never written by hand.
- **The hooks**: `git config core.hooksPath scripts/hooks` once, in a clone, turns on the tracked hooks (never set for
  you): before a commit its message's form and ESLint on the page's staged files (lint-staged, after `pnpm install` in
  `web/`), before a push what it publishes. `--no-verify` skips them; the gate still decides.
- **Server**: `cargo check` and `cargo nextest run` in `server/` ([cargo-nextest](https://nexte.st), its config in
  `server/.config/nextest.toml`), then `cargo test --doc` for the doctests nextest does not run: the whole suite, not
  only the part changed, and no new warnings. Both, because a test build can compile what a real build cannot (a method kept for tests only, used in
  the server). A change to the rules crate (`server/rules/`) also passes `cargo check-wasm`, after `rustup target add
  wasm32-unknown-unknown`: the page runs that crate as WebAssembly, and the 64-bit server's build cannot say it still
  compiles there. A change to how files are written also passes the end-to-end suite on the fixture library:
  `docker build --target e2e .` ([0093](docs/decisions/0093-test-and-development-data.md)).
- **Web**: `pnpm check` in `web/` (svelte-check, no errors or warnings) and `pnpm test`, and the change looked at in a
  browser, at a phone's width too where it shows there (`pnpm check:phone` checks that no page scrolls sideways at
  390 px).
- **Android**: `./gradlew testDebugUnitTest assembleDebug` passes and builds.
- **Desktop**: `npm run check` in `desktop/` (no address of one house in the build).
- **Decisions**: choices that shape the product or its data are written down first in
  [docs/decisions](docs/decisions) (`NNNN-slug.md`: status, date, context, decision, consequences), and a later change
  to one is a dated amendment to it. Bigger ideas that are not decided yet go in [docs/plans.md](docs/plans.md).
- **Pages** follow [docs/ui-conventions.md](docs/ui-conventions.md).

### What is checked

Each step runs alone: `scripts/gate.sh steps <step,...> [commit]`, on a clean checkout of a commit, so files not committed are
never in it. *Always* is every change; *reached*, a change in what the step tests (`scripts/gate/reach.mjs` says which);
*landing*, a merge to trunk; *release*, a version. GitHub runs the steps [its workflow](.github/workflows/ci.yml) names on every
push and pull request: the same steps, so its answer is the one you get.

| Step | What it holds | When it is red | Runs |
|---|---|---|---|
| `versions` | Every copy of the version says the same. | Set it with `scripts/version.sh X.Y.Z`, never by hand. | always |
| `secrets` | No password, key or token, no address of a home network, no path into someone's own folder: in a commit's changes and in its message. | Take it out of the commit that brought it, not in a later one; a real key is replaced as well. An example has [its own address](.gitleaks.toml). | always |
| `commits` | A message in its form, and the test that comes with a change. | See [the test first](#the-test-first). | always |
| `privacy` | The project's own check of what a commit publishes. | It answers on the project's own machines; elsewhere the gate says so and goes on. | always |
| `plan` | The gate's own tests; the docs' rules and plans in step; the page's imports pointing down; a release note's shape. | Do what it names. A rule you built loses its "Planned". | always |
| `complexity` | No function too complex by its own tool: Clippy, ESLint, detekt. | Split the function. The tools hold the old ones, never you. | always |
| `warnings` | No new warning in the server, code that only tests call among them. | Mend it, or delete the code. | always |
| `knip` | No unused file, export or package in the page. | Use it or delete it. | always |
| `clones` | No code copied from another file. | Share it: look for the helper that is there. | always |
| `callers` | Every route of the server has a caller. | Wire it in, or delete the route. | always |
| `asserts` | Every test asserts something itself. | Add the assertion; a test made by a wrapper needs its own. | always |
| `deny` | The server's packages: advisories, licences, sources, duplicates. | Another package or version; ask before an exception. | reached |
| `generated` | The page's types and the rules' bridge are what the build makes. | Run `scripts/generated.sh` and commit what it writes. | reached |
| `page` | The page's unit tests and its types. | `pnpm test` and `pnpm check` in `web/`. | reached |
| `desktop` | The desktop app's tests and check. | `npm test` and `npm run check` in `desktop/`. | reached |
| `android` | Android's unit tests. | `./gradlew testDebugUnitTest` in `android/`. | reached |
| `pure` | The rules' and the domain's tests, built without the rest. | These two crates read no disk, clock or network. | reached |
| `server-tests` | Every test of the server. | `cargo nextest run` in `server/`. | reached |
| `image` | The image builds. | `docker build .` | reached |
| `browser` | The page in a real browser, on that image. | `pnpm run e2e:standin e2e/<file>` in `web/` runs one file with no server. | reached |
| `edits` | How long a build takes after one changed line. | A crate has come to depend on too much. | reached |
| `mutants` | A test notices each small change made on purpose to the lines you changed in the rules and the domain. | Add the test it asks for. | reached |
| `routes` | Every route got a good answer in some test. | Test the route. | landing |
| `red` | Each `Red-Test` fails on the commit before its change, and passes with it. | See [the test first](#the-test-first). | landing |
| `candidate` | The image says its version and starts on an empty folder. | Read the image's log. | release |
| `rehearsal` | The last version's data opens in this one, and no row is lost. | Read which table lost rows. | release |
| `memory` | The image's memory and speed under a fixed load, beside the last version's. | Explain the rise; it is a finding, never a red step. | release |
| `contract` | The stand-in server of the browser tests answers as the real one does. | Mend the stand-in. | weekly |
| `coverage` | Which code no test reaches: a map, no percentage. | Nothing to mend: read it. | weekly |

The lists at the repository's root (`warnings.txt`, `knip.txt`, `clones.txt` and the others) hold what was there before a check
was. They only shrink, and a tool writes them, as the step's own answer says. A new line in one is never the way past a red step.

## Proposing a change

- A fix, or a small change that stands on its own, can come as a pull request directly. A bigger feature, or a change
  to a written decision (docs/decisions, docs/ui-conventions.md), starts with an issue, so the decision behind it can
  be talked through before the work.
- A bug is reported as an issue in product terms: what you did, what you saw, what you expected. Take out names, addresses and
  keys first, in a log or a picture too: an issue is public at once.
- Your commits show the name and the address git has for you, for good. GitHub gives you
  [an address that is not your own](https://docs.github.com/en/account-and-profile/how-tos/email-preferences/setting-your-commit-email-address)
  to use there.
- Send a pull request against `main`, one task each, with the checks above run. `main` is the last release, so a
  change made on it fits the release it names.
- **Commits**: one subject line of at most 72 characters that says what changed for the person using Cratarr, then why, and
  anything a reader of the code later needs: what was measured, what was tried and dropped, which decision it follows.
- **The test first**: a fix or a feature comes as two commits, in [the form below](#the-test-first). A pull request without
  it is closed, with what it lacks said on it.
- **One rule, one place**: before adding a helper or a check, look for one that does it already and use that; where it does
  not fit, say why in the pull request.
- **Licences**: what you contribute is under the AGPL-3.0-or-later ([LICENSE](LICENSE)), and under the GPL-2.0 in
  `android/` ([android/LICENSE.md](android/LICENSE.md)). Code copied or translated from another project keeps a notice
  naming its origin, copyright holder and licence, and says what was changed
  ([decision 0030](docs/decisions/0030-cratarr-serves-opensubsonic.md)).

### The test first

First the test alone. It fails by an assertion, not by a name or a file that isn't there yet: where the change adds a function,
this commit has it too, answering wrongly.

```
Red: a shuffled queue plays its last track again

The queue is drawn again when it ends, and the track that just played
can come first in it.
```

Then the change that makes it pass:

```
A shuffled queue never plays a track twice in a row

Drawn again, the queue keeps the track that just played from its first
place. Tried first: leaving it out of the draw, which lost it for that
round.

Red-Test: web/tests/shuffle.test.ts
```

- **The subject**: at most 72 characters, what changes for the person using Cratarr. **Below it**: why, what was measured, what
  was tried and dropped. These messages stay in the project's history, with their author.
- **`Red-Test:`** names the test the first commit added or changed: a test file of the page (a browser test too,
  `web/e2e/…`), the desktop app, Android or the gate by its path, a test of the server by its function's name. More than
  one: a line each. They are the message's last lines, after one blank line and with none between them.
- **`No-Red:`** in its place, with the reason, where no test can show the change (a text, a comment, a build file).
- A test you forgot goes into the first commit, not into a third one.
- The other lines in the project's history (`Red:` with a commit, `No-Note:`, `Co-Authored-By:`) are added when a proposal is
  taken in; you needn't.
- What is asked is that a test shows the change, not a share of code covered.

### A test that holds

- It tests what the code does, never what its source text says.
- It shows its precondition first; else it can fail for another reason than the one it names.
- It says what it expects: a wait that gives up by an error is no assertion.
- It runs on Windows too: a file's path by `fileURLToPath`, compared with forward slashes.
- A browser test that answers for the server with `route` opens its page with `serviceWorkers: 'block'`; the page's own worker
  asks past it otherwise. Look first at what the stand-in server answers (`web/e2e/standin.mjs`): it lists no records.
- An answer or a command changed between the server and its clients changes the fixtures both read (`shared/`) in the same commit.
- The page runs the rules crate as WebAssembly that is kept in the repository: a new function there needs
  `scripts/rules-wasm.sh` before the page can call it.
- Code moved to another file: search every suite for the old path, the browser's and Android's too.

## How the repository is kept

- `main` is what was released, and moves only at a release. GitHub's `main` gets one commit per release, its tree the
  release's, made with `git commit-tree`; no development branch is published, and no tag on one: everything a tag
  reaches goes with it, and a pushed history cannot be taken back.
- `trunk` is the development branch: the next feature release (0.11 while 0.10 is out). It holds all of Cratarr: the
  server, the web app, the Android and desktop apps and the docs.
- `release/X.Y` holds a released version and its fixes only (`release/0.10`: 0.10.0, 0.10.1, …). It is cut from `trunk`
  at the very commit released as X.Y.0, and nothing of `trunk` ever comes into it.
- Work happens on branches named for it:
  - a feature from `trunk`, and back into `trunk`;
  - a fix from the oldest `release/X.Y` it belongs in, back into that, released from there as X.Y.Z+1; then that
    release branch is merged forward into `trunk`, so the next version has every fix.

  A branch comes back with a merge, never as a copy of its files (no cherry-picks either), so the history tells what is
  where. There the pieces are checked together and run on a real install before they are released. A working branch
  takes its own base (`trunk` or its release branch) back in whenever it needs what landed there.
- A pull request: GitHub's `main` shares no history with `trunk` (it is one commit per release), so its change is taken
  onto `trunk` (a feature) or the release branch (a fix) as a commit of its own, its author kept, and comes back to
  `main` with the next release.
- What makes a fix and what a new version is not which part it touches, but whether stepping back undoes it:
  - a fix (X.Y.Z+1), in any part (the server, the web app, the apps), mends what is there: no change to the data
    kept on disk (no migration), nothing an app or page of the same X.Y would misread in what the API sends or expects,
    no new feature. The release before it can always be gone back to without losing anything;
  - a new version (X.Y+1.0) is everything else: new features, changed behaviour, migrations, changes between the
    server and its apps. A fix that would need a migration goes there, or is made without one.
- A release is its branch checked as a whole, with the version raised in one commit (`scripts/version.sh`: plain
  `X.Y.Z`, the server, the web app, the Android and desktop apps), and put on `main` as one commit, which is tagged
  `vX.Y.Z`.
  - A new version (X.Y.0) is made on `trunk`, and `release/X.Y` is cut there.
  - A fix (X.Y.Z) is made on `release/X.Y`.
  - Only that commit and its tag are pushed, the tag by its name, never with `git push --tags`: by one command,
    `node scripts/gate/publish.mjs vX.Y.Z`, which refuses a tree not proven for the gate's release tier, a version not
    above the last published, or anything but a fast-forward of GitHub's `main`. The pre-push hook checks what a push
    publishes, only what no ref of GitHub's reaches; on `main` and the version tags by names only.
  - The tag builds the image for amd64 and arm64 and makes the GitHub release
    ([.github/workflows/release.yml](.github/workflows/release.yml)), so what runs can always be found again.
  - Once X.Y+1.0 is out, `release/X.Y` gets no more fixes.
  - Builds before 0.8 were tagged `preview-N`.
