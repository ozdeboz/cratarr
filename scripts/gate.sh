#!/bin/sh
# The gate (0.19, decision 0114: proof as code): one command the repository holds, run from a clean checkout of a commit, so
# the answer is the commit's and no file of the machine's working tree is in it. Made of steps that each run alone (0.20,
# docs/plans.md "The gate by steps"): each step's result is kept on the gate note of the commit's tree, and a commit is
# proven for a tier when every step the tier requires is green for that tree, however the results were reached.
#
#   scripts/gate.sh check|landing|release [commit]  the tier's steps not yet green for the tree (GATE_AGAIN=1: all of them)
#   scripts/gate.sh steps <step,...> [commit]       those steps alone, then what the check tier proposes left unproven
#   scripts/gate.sh proven <tier> [commit]          exit 0 when the tier is proven for the tree, else its steps not green
#   scripts/gate.sh scheduled [commit]              the weekly set, never blocking: each failure a finding, not a failure
#   (on the project's own machines, nothing pushed for them: the owner, 2026-12-07)
#
# The tiers by purpose (scripts/gate/tiers.mjs): check, a peer's work handed back unrun: the quick checks of the whole
#   repository and the test steps its diff reaches (scripts/gate/reach.mjs; the diff from GATE_BASE, the commit's first
#   parent unless named), which GATE_WIDEN=<step,...> widens and nothing narrows; landing, everything a merge to trunk
#   needs, the dependencies' check and the edits timed only where the diff reaches them (the lock, a crate's manifest, a
#   file moved between crates); release, landing with the release candidate (the image saying the version, its notes,
#   started on empty data) and the upgrade rehearsal on a copy of production's data (GATE_REHEARSAL_COPY, made by
#   scripts/gate/scrub.mjs: started twice, no row lost, nothing changed by the second), and the image's memory and speed
#   under fixed loads beside the last release's (memory: scripts/gate/memory-step.mjs; Linux alone). The weekly set (scheduled) is no tier: deny and the edits and the contract check.
#
# The steps: the version numbers; the server's dependencies (cargo-deny against server/deny.toml: advisories, licences, duplicate
#   versions, sources; the Dockerfile's deny stage, which compiles nothing); the page's unit tests, its check and its complexity report; the desktop app's tests and check;
#   Android's unit tests; the pure core's tests (the Dockerfile's pure stage); what the commits since the
#   shape baseline bring, read three ways: secrets, their form and tests (commits), and names and identities (privacy), which a
#   machine without the project's list says is "not here", no green and no failure (server/crates/privacy/README.md);
#   the complexity of each codebase by its tool's own rules (decision 0117: Clippy's, which type-checks the server's every
#   target, detekt's, both the Dockerfile's complexity-report stage, and ESLint's); the server's warnings, knip on the
#   page and duplicated code over the codebases, lists that only shrink (scripts/gate/lists.mjs against warnings.txt, knip.txt
#   and clones.txt); the plan check (scripts/gate/plan.mjs, its vectors, the page's imports by owner and its placements'
#   meaning against page-imports.txt and page-meaning.txt,
#   and the docs against plan-known.txt); every route called by a client or declared as reached from outside (callers:
#   scripts/gate/routes.mjs, routes-outside.txt, routes-uncalled.txt); every test asserts, in each language (asserts:
#   scripts/gate/asserts.mjs, the helpers test-asserts.txt names).
# the generated files (scripts/generated.sh --check: the page's types and the rules bridge, their diff shown); every server test (scripts/server-tests.sh all, the Dockerfile's test-report stage: nextest's ci
#   profile, its JUnit reports, each flaky test named: scripts/gate/flaky.mjs), the image, the browser suite on it (scripts/browser-e2e.sh), the
#   one-line edits timed (scripts/gate/edits.sh, the Dockerfile's edits stage: a line each, kept in the note), every route's
#   coverage from the requests the server tests and the browser suite sent (routes: routes-untested.txt), and the
#   red run over every commit of the range (the check tier's): each test a commit's `Red-Test:` trailers name (a test file
#   of the server, the page, its browser tests too, the desktop app, Android or the gate, or a cargo filter; scripts/gate/red.mjs) must fail on
#   the commit before it, a test having run and failed (not a build, a load or a name that matches nothing), and pass on
#   the commit.
#
# commit: HEAD unless named. Each step runs whatever the one before answered, its output in .gate/<step>.log of the checkout;
# a failed step's last lines are shown. The answer, one line a step (its name, its status, its seconds, the crates it
# compiled, the seconds its image builds took to send their context), is appended to the git note of the commit's tree (refs/notes/gate: `git notes --ref=gate show <commit>^{tree}`),
# kept on this machine and never pushed. The checkout goes after the run; GATE_KEEP=1 keeps it and says where.
#
# Needs git, docker with buildx, Node 24 with corepack, a JDK 21 and the Android SDK; the full tier the browser suite's
# Chromium (CHROMIUM, see scripts/browser-e2e.sh). GATE_CACHE=gha: each docker build cached in GitHub's cache, a scope a
# target (CI); gha-read reads it and writes nothing (CI off main).
set -eu
# The repository's own path as its tools read it: on Git for Windows the drive form (C:/…), for MSYS_NO_PATHCONV below leaves
# a /c/… path untranslated and Windows' git cannot open it (the gate's first run on a Windows machine, 2026-12-07).
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*) REPO=$(cd "$(dirname "$0")/.." && pwd -W) ;;
  *) REPO=$(cd "$(dirname "$0")/.." && pwd) ;;
esac
export MSYS_NO_PATHCONV=1
# Node's tools as installed on Windows (fnm's and npm's shell launchers) find themselves through MSYS's path conversion: with
# it off they hand node a /c/… path it cannot open. They run with it back on.
js() { env -u MSYS_NO_PATHCONV "$@"; }
# The Python that runs here: python3 where it does; else python, as Windows names it (its python3 can be the store's stub,
# which only prints where to install one).
py() { if python3 -c '' 2>/dev/null; then python3 "$@"; else python "$@"; fi; }

mode=${1:-}
case "$mode" in
check | landing | release)
  tier=$mode
  commit=${2:-HEAD}
  ;;
steps)
  asked=${2:-}
  if [ -z "$asked" ]; then echo "steps <step,...> [commit]" >&2 && exit 2; fi
  commit=${3:-HEAD}
  ;;
proven)
  tier=${2:-}
  case "$tier" in check | landing | release) ;; *) echo "proven check|landing|release [commit]" >&2 && exit 2 ;; esac
  commit=${3:-HEAD}
  ;;
scheduled)
  commit=${2:-HEAD}
  ;;
*)
  echo "check|landing|release [commit], steps <step,...> [commit], proven <tier> [commit], or scheduled [commit]" >&2
  exit 2
  ;;
esac
sha=$(git -C "$REPO" rev-parse --verify "$commit^{commit}")
# The results are the tree's: the same files give the same answer, whichever commit holds them.
tree=$(git -C "$REPO" rev-parse --verify "$sha^{tree}")

# A folder as Node and docker on Windows read it (C:/x); elsewhere the folder itself.
native() {
  case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*) (cd "$1" && pwd -W) ;;
    *) (cd "$1" && pwd) ;;
  esac
}

# One heavy job a machine (scripts/gate/heavy-lock.sh): a gate waits for a proof run or another gate, and they for it,
# up to GATE_LOCK_WAIT seconds (2 h unless set); a holder that is gone loses the lock.
. "$REPO/scripts/gate/heavy-lock.sh"
heavy_take "gate $(echo "$sha" | cut -c1-9)" "${GATE_LOCK_WAIT:-7200}" || exit 1
WORK=$(native "$(mktemp -d)")  # drive form on Git for Windows: git and docker are handed the same place
TREE=$WORK/tree
RED=$WORK/red
AFTER=$WORK/after
OUT=$TREE/.gate
git -C "$REPO" worktree add --quiet --detach "$TREE" "$sha"
mkdir -p "$OUT/complexity"
finish() {
  heavy_free
  if [ "${GATE_KEEP:-}" = 1 ]; then
    echo "the checkout, kept: $TREE"
    return
  fi
  for t in "$RED" "$AFTER" "$TREE"; do
    if [ -d "$t" ]; then git -c core.longpaths=true -C "$REPO" worktree remove --force "$t"; fi
  done
  rmdir "$WORK"
}
trap finish EXIT

failed=0
: >"$OUT/summary"

. "$REPO/scripts/gate/limit.sh"
. "$REPO/scripts/gate/most.sh"
# limit_of <step>: its time limit in seconds, about twice its longest green run in the gate notes up to 2026-12-10
# (server-tests 4,158 s, edits 2,054, image 1,751, browser 830, the rest under 500); the red step's until its build is
# grouped (the dev cycle's audit, theme 2). GATE_LIMIT=<seconds> sets one for every step of a run, for an unusual one.
limit_of() {
  if [ -n "${GATE_LIMIT:-}" ]; then echo "$GATE_LIMIT" && return; fi
  case $1 in
    server-tests) echo 9000 ;;
    edits) echo 4500 ;;
    image) echo 3600 ;;
    browser) echo 2400 ;;
    red) echo 21600 ;;
    candidate | rehearsal | mutants) echo 7200 ;;
    memory) echo 18000 ;;
    *) echo 1800 ;;
  esac
}

# step <name> <command...>: the command in the checkout, its output in .gate/<name>.log, its line in the summary. Over
# its time limit (limit_of) it is stopped, with what it started, and answers 124.
step() {
  name=$1
  shift
  start=$(date +%s)
  rm -rf "$OUT/$name-report" "$OUT/$name-lines" "$OUT/$name.most"
  most_watch "$OUT/$name.most" >/dev/null 2>&1 &
  watch=$!
  if (cd "$TREE" && export GATE_STEP="$name" && run_limited "$(limit_of "$name")" "$@") >"$OUT/$name.log" 2>&1; then s=0; else s=$?; fi
  took=$(($(date +%s) - start))
  kill "$watch" 2>/dev/null || true
  crates=$(grep -c ' Compiling ' "$OUT/$name.log" || true)
  extras=$(cd "$TREE" && js node scripts/gate/timing.mjs extras "$OUT/$name.log" "$OUT/$name.most" || true)
  line="$name $s ${took}s $crates crates compiled$extras"
  echo "$line" | tee -a "$OUT/summary"
  # A browser run's report (scripts/browser-e2e.sh): its environment and tests, or what failed in its setup, under its line.
  if [ -d "$OUT/$name-report" ]; then (cd "$TREE" && js node scripts/gate/browser.mjs lines "$OUT/$name-report") | tee -a "$OUT/summary"; fi
  # What a step has for the note beside its answer (the memory's runs and findings): under its line, however it ended.
  if [ -s "$OUT/$name-lines" ]; then tee -a "$OUT/summary" <"$OUT/$name-lines" | grep -v '^  memory-run ' || true; fi
  if [ "$s" -ne 0 ]; then
    failed=1
    tail -n 40 "$OUT/$name.log"
    # A failure met before (scripts/gate/known-failures.json): named under its line, so the note keeps it.
    (cd "$TREE" && js node scripts/gate/known.mjs "$name" "$OUT/$name.log") | tee -a "$OUT/summary"
  fi
}

# build <target> [args...]: one of the Dockerfile's stages, from the checkout (or the folder RED_FROM names).
build() {
  target=$1
  shift
  set -- --progress=plain --target "$target" --build-arg "CARGO_BUILD_JOBS=${GATE_JOBS:-8}" "$@"
  case "${GATE_CACHE:-}" in
  gha) set -- "$@" --cache-from "type=gha,scope=gate-$target" --cache-to "type=gha,mode=max,scope=gate-$target,ignore-error=true" ;;
  gha-read) set -- "$@" --cache-from "type=gha,scope=gate-$target" ;;
  esac
  docker build "$@" -f "$(native "$TREE")/Dockerfile" "$(native "${RED_FROM:-$TREE}")"
}

# take <target> <folder> [<build args>...]: a report stage's files, into .gate/<folder>.
take() {
  target=$1 folder=$2
  shift 2
  mkdir -p "$OUT/$folder"
  build "$target" -o "type=local,dest=$(native "$OUT/$folder")" "$@"
}

versions() { sh scripts/version.sh --check; }
deny() { build deny; }
# Each step's commands chained: a step runs in an `if`, where `set -e` stops nothing.
# The page's packages, as the lock says: the page step's, and each browser run's own (a step run alone has no other's).
page_packages() { (cd web && js corepack pnpm install --frozen-lockfile); }
page() { page_packages && cd web && js corepack pnpm test && js corepack pnpm check; }
desktop() { cd desktop && js npm ci && js npm test && js npm run check; }
# The Gradle daemons it started stopped after (twice on 2026-12-12 they held 1.5 GB into the browser step, short of memory).
android() { cd android && { ./gradlew --console=plain testDebugUnitTest; s=$?; ./gradlew --stop >/dev/null; return $s; }; }
pure() { build pure; }
# The commits the history's steps read: since scripts/privacy-baseline (or GATE_PRIVACY_BASE); where that commit is not held, in a
# public clone, since GATE_BASE or the commit's first parent; where it has none, a release's one commit, that commit.
brought() {
  if [ -n "${GATE_PRIVACY_BASE:-}" ]; then echo "$GATE_PRIVACY_BASE..$sha" && return; fi
  for base in "$(grep -v '^#' scripts/privacy-baseline | grep -m1 .)" "${GATE_BASE:-}" "$sha^"; do
    if [ -n "$base" ] && git -C "$REPO" rev-parse --verify --quiet "$base^{commit}" >/dev/null; then echo "$base..$sha" && return; fi
  done
  echo "$sha"
}
# read_history <stage> [args...]: a stage that reads those commits, the history as its repo context.
read_history() {
  stage=$1
  shift
  range=$(brought)
  echo "the commits read: $range"
  build "$stage" --build-context "repo=$(native "$(git -C "$REPO" rev-parse --path-format=absolute --git-common-dir)")" --build-arg "HISTORY_RANGE=$range" --build-arg "HISTORY_NONCE=$(date +%s)" "$@"
}
secrets() { read_history secrets; }
commits() { if names_here; then read_history commits --build-arg COMMITS_OURS=--ours; else read_history commits; fi; }
# Whether the project's list of names is this machine's to read: one of its two files named. One named and not read is the check's to
# refuse, never passed over.
names_here() { git -C "$REPO" config --get cratarr.privacyList >/dev/null || git -C "$REPO" config --get cratarr.privacyMailmap >/dev/null; }
# The privacy stage: the list, the mailmap, the emails of commits by hand and of authors taken in as secrets, from git config. The
# emails' files live outside the checkout (the build's context) and go after the build.
privacy() {
  set --
  list=$(git -C "$REPO" config --get cratarr.privacyList || true)
  mailmap=$(git -C "$REPO" config --get cratarr.privacyMailmap || true)
  if [ -n "$list" ]; then set -- "$@" --secret "id=privacy-list,src=$list"; fi
  if [ -n "$mailmap" ]; then set -- "$@" --secret "id=privacy-mailmap,src=$mailmap"; fi
  git -C "$REPO" config --get-all cratarr.privacyByHand >"$WORK/by-hand" || true
  git -C "$REPO" config --get-all cratarr.privacyOutside >"$WORK/outside" || true
  read_history privacy "$@" --secret "id=privacy-by-hand,src=$WORK/by-hand" --secret "id=privacy-outside,src=$WORK/outside"
  s=$?
  rm -f "$WORK/by-hand" "$WORK/outside"
  return "$s"
}
# not_here <step> <why>: a step another machine answers. Its line is no result (tiers.mjs reads `<step> <status> <seconds>s`), so no
# proof rests on it; asked for by its name alone, it is a question left without an answer.
away=
not_here() {
  echo "$1 not here: $2" | tee -a "$OUT/summary"
  away="$away $1"
  if [ "$mode" != steps ]; then return; fi
  failed=1
}
# The tools' own answers (decision 0117): the server's and Android's from the image (first: their export fills the folder), the
# page's after.
complexity() {
  take complexity-report complexity && js node scripts/gate/held.mjs .gate/complexity &&
    cd web && js corepack pnpm install --frozen-lockfile && js corepack pnpm complexity
}
# The server's warnings against warnings.txt (scripts/gate/lists.mjs), from the complexity step's two builds: the compiler's
# own warnings over every target, an `#[expect]` no longer needed among them, and over production's build, the tests' feature
# off, where code only tests call warns as dead (the owner, 2026-12-16). The reports are taken again when this run has none
# (that step proven before).
warnings() {
  if [ -z "$(ls .gate/complexity 2>/dev/null)" ]; then take complexity-report complexity || return 1; fi
  js node scripts/gate/lists.mjs check warnings .gate/complexity/server.json .gate/complexity/server-production.json warnings.txt
}
# knip on the page against knip.txt (its entries in web/knip.jsonc), and jscpd's duplicated code over the codebases against
# clones.txt (web/.jscpd.json): each tool's JSON report, read by scripts/gate/lists.mjs.
knip() {
  rm -f .gate/knip.json && (cd web && js corepack pnpm install --frozen-lockfile && js corepack pnpm -s knip) &&
    js node scripts/gate/lists.mjs check knip .gate/knip.json knip.txt
}
clones() {
  rm -rf .gate/clones && (cd web && js corepack pnpm install --frozen-lockfile && js corepack pnpm -s clones) &&
    js node scripts/gate/lists.mjs check clones .gate/clones/jscpd-report.json clones.txt
}
# The generated files against what the build makes, their diff shown.
generated() { sh scripts/generated.sh --check; }
# The plan and the spec in step: the gate's own tests (every scripts/gate/*.test.mjs, so a new one is never left out), then
# the docs against the findings known, then the release notes' fragments and the changelog in shape (scripts/gate/notes.mjs).
# The page's packages first: the gate's own tests read the page's TypeScript (split.test.mjs), and on a fresh checkout the plan
# step runs before the page step installs them (2026-12-11, b1-0a8's gate).
plan() {
  (cd web && js corepack pnpm install --frozen-lockfile) && js node --test scripts/gate/*.test.mjs && js node scripts/gate/plan.mjs check . plan-known.txt &&
    js node scripts/gate/notes.mjs check docs/changes docs/CHANGELOG.md &&
    py -I tools/image-memory/test_library.py && py -I tools/image-memory/test_figures.py &&
    js node scripts/gate/imports.mjs check . && js node scripts/gate/meaning.mjs check . && js node scripts/gate/reads.mjs check web/tests web/e2e
}

# Every server test: the stage passes so its report can be taken out; the answer is the list's status.
server_tests() {
  take test-report server-tests && heard_kept server-tests .gate/server-tests/routes-heard.txt && cat .gate/server-tests/steps &&
    js node scripts/gate/flaky.mjs .gate/server-tests >.gate/server-tests/flaky && tee -a .gate/summary <.gate/server-tests/flaky &&
    test "$(cat .gate/server-tests/status)" = 0
}
# The image: the Dockerfile's last stage, which has no name.
image() { docker build --progress=plain -t "cratarr:gate-$sha" -f "$(native "$TREE")/Dockerfile" "$(native "$TREE")"; }
# The browser suite, both runs (0.20's tiers and gaps; each file names its run on its first line): the real server's on the
# image, built first when this machine has none of the commit (the image step proven before), then the stand-in's. Both on the
# Chromium playwright-core pins, checked first: missing, the step is red with its install line, never a skip; CHROMIUM, a
# browser of the machine's own, is unset for them (the browser and the routes in every proof, the owner 2026-12-19).
browser() {
  page_packages || return 1
  (cd web && js node ../scripts/gate/browser.mjs pinned .) || return 1
  docker image inspect "cratarr:gate-$sha" >/dev/null 2>&1 || image || return 1
  (unset CHROMIUM && E2E_ROUTES_HEARD="$OUT/browser-heard.txt" sh scripts/browser-e2e.sh "cratarr:gate-$sha") &&
    heard_kept browser "$OUT/browser-heard.txt" &&
    echo "the stand-in's run (web/e2e/standin-run.mjs: every file but the real server's alone)" &&
    (cd web && unset CHROMIUM && js node e2e/standin-run.mjs)
}
# The route checks (0.20's gate item, the owner 2026-12-12; scripts/gate/routes.mjs). The requests a step's test run sent, kept
# by tree on this machine (GATE_HEARD, as the notes are kept): a later run's routes step reads them, and a step carried from
# an earlier tree has that tree's.
HEARD=${GATE_HEARD:-$HOME/.cratarr/gate-heard}
heard_kept() {
  [ -s "$2" ] || { echo "$1: no request heard ($2): the run named no CRATARR_ROUTES_HEARD file" && return 1; }
  mkdir -p "$HEARD/$tree" && cp "$2" "$HEARD/$tree/$1.txt"
}
# heard_of <step>: the file of the requests the step's latest green result heard: this tree's, else the tree it was carried
# from (its note's "carried from tree"), as far back as the carries go.
heard_of() {
  t=$tree
  for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
    if [ -s "$HEARD/$t/$1.txt" ]; then echo "$HEARD/$t/$1.txt" && return 0; fi
    # The tree's note, and for this run's own tree its summary too: its carries reach the note only at the run's end.
    t=$({ git -C "$REPO" notes --ref=gate show "$t" 2>/dev/null; [ "$t" != "$tree" ] || cat "$OUT/summary"; } | sed -n "s/^$1 0 .* carried from tree \([0-9a-f]*\).*/\1/p" | tail -1)
    [ -n "$t" ] || break
  done
  echo "routes: no requests kept for $1 on tree $tree or a tree it was carried from: run the step" && return 1
}
# Every route called by a client or declared as reached from outside (routes-outside.txt); the rest in routes-uncalled.txt.
callers() {
  js node scripts/gate/routes.mjs callers "$(native "$TREE")" >.gate/callers.json &&
    js node scripts/gate/lists.mjs check uncalled .gate/callers.json routes-uncalled.txt
}
# Every test asserts, in each language: its body names an assertion, the language's own or a helper test-asserts.txt names
# (scripts/gate/asserts.mjs; the owner, 2026-12-13). The code read alone, no test run.
asserts() { js node scripts/gate/asserts.mjs "$(native "$TREE")"; }
# Every route's coverage, from the server tests' and the browser suite's requests; the untested in routes-untested.txt.
routes() {
  s=$(heard_of server-tests) || { echo "$s" && return 1; }
  b=$(heard_of browser) || { echo "$b" && return 1; }
  js node scripts/gate/routes.mjs report "$(native "$TREE")" "$(native "$(dirname "$s")")/$(basename "$s")" "$(native "$(dirname "$b")")/$(basename "$b")" >.gate/routes.json &&
    js node scripts/gate/lists.mjs check untested .gate/routes.json routes-untested.txt
}
# The release tier's own steps, not built yet: they fail, so no release is proven without them.
# The release tier's own steps (RELEASING.md). A folder as the docker daemon mounts it: from Git Bash on Windows the daemon is
# Docker CE inside WSL, where C:/x is /mnt/c/x (as scripts/browser-e2e.sh's host()); elsewhere the folder itself.
host() {
  case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*)
      w=$(native "$1")
      echo "/mnt/$(printf %s "$w" | cut -c1 | tr 'A-Z' 'a-z')/$(printf %s "$w" | cut -c4-)"
      ;;
    *) native "$1" ;;
  esac
}
# The image started on a data folder with no network (nothing outside is asked, whatever the data says), as root (a Windows
# folder through WSL lets only root set a file's permissions), until healthy (its stores' steps done before it answers,
# SRV-12), then stopped as docker stops it. GATE_START_WAIT: the seconds it may take, 1800 unless named. start_on <data>
# [<image, the candidate's unless named> <seconds kept up once healthy>].
start_on() {
  name=cratarr-gate-start-$$
  docker rm -f "$name" >/dev/null 2>&1 || true
  docker run -d --name "$name" --network none --memory 768m --user 0:0 --health-interval 5s -v "$(host "$1"):/data" \
    ${music_mount:+-v "$music_mount"} \
    "${2:-cratarr:gate-$sha}" >/dev/null || return 1
  waited=0
  while :; do
    state=$(docker inspect -f '{{.State.Status}} {{.State.Health.Status}}' "$name")
    case "$state" in
      "running healthy") break ;;
      running*) ;;
      *) echo "it stopped before it was healthy ($state)" && docker logs --tail 40 "$name" && docker rm -f "$name" >/dev/null && return 1 ;;
    esac
    waited=$((waited + 5))
    if [ "$waited" -gt "${GATE_START_WAIT:-1800}" ]; then
      echo "not healthy in ${GATE_START_WAIT:-1800}s" && docker logs --tail 40 "$name" && docker rm -f "$name" >/dev/null && return 1
    fi
    sleep 5
  done
  echo "healthy after about ${waited}s"
  sleep "${3:-0}"
  docker stop -t 120 "$name" >/dev/null
  code=$(docker inspect -f '{{.State.ExitCode}}' "$name")
  docker rm "$name" >/dev/null
  case "$code" in
    0 | 143) ;;
    *) echo "it ended with $code when stopped" && return 1 ;;
  esac
}
# The release candidate: the version every copy agrees on (the versions step) with its notes for people
# (docs/whats-new-X.Y.md), the image saying that version, started on empty data until healthy, then tagged
# cratarr:<version>-candidate.
candidate() {
  v=$(cat VERSION)
  test -f "docs/whats-new-${v%.*}.md" || { echo "no docs/whats-new-${v%.*}.md: what changed, for people (RELEASING.md)" && return 1; }
  docker image inspect "cratarr:gate-$sha" >/dev/null 2>&1 || image || return 1
  said=$(docker run --rm "cratarr:gate-$sha" --version)
  test "$said" = "cratarr-server $v" || { echo "the image says '$said', not cratarr-server $v" && return 1; }
  rm -rf .gate/candidate-data && mkdir -p .gate/candidate-data && start_on .gate/candidate-data &&
    docker tag "cratarr:gate-$sha" "cratarr:$v-candidate" && echo "cratarr:$v-candidate"
}
# The weekly set's own steps (0.20's tiers and gaps), never blocking: the scheduled mode reports a failure as a finding.
# cargo mutants on the pure core (the Dockerfile's mutants stages), a landing's own: the mutants in its diff of the rules'
# and the domain's sources (cargo-mutants' --in-diff, from GATE_BASE as the reach map's; the owner, 2026-12-12: no weekly
# pass of all 7,715), as GATE_MUTANTS_PARALLEL shards side by side within the gate's job limit. Its misses held to
# mutants-known.txt, a list that only shrinks (scripts/gate/mutants.mjs), answered and rewritten only for the mutants the run
# tested: a new miss in code it touched fails it. GATE_MUTANTS=start|shrink writes the list into the repository's working
# tree.
mutants() {
  mkdir -p .gate/mutants-in
  git -C "$REPO" diff --relative=server "${GATE_BASE:-$sha^}" "$sha" -- server/rules/src server/crates/domain/src >.gate/mutants-in/changes.diff
  if [ ! -s .gate/mutants-in/changes.diff ]; then echo "mutants: the pure core's sources unchanged" && return 0; fi
  shards=$(js node scripts/gate/mutants.mjs shards 0/1 "${GATE_MUTANTS_PARALLEL:-4}")
  echo "mutants: the diff's, shards $shards"
  take mutants-report mutants --build-arg "MUTANTS_SHARDS=$shards" --build-arg "MUTANTS_ARGS=--in-diff /diff/changes.diff" \
    --build-context "mutantsdiff=$(native "$PWD/.gate/mutants-in")" || return 1
  s=$(cat .gate/mutants/status)
  case "$s" in
    0 | 2 | 3) ;;
    *) echo "cargo mutants ended with $s (4: the tests fail unmutated)" && tail -n 60 .gate/mutants/mutants.log && return 1 ;;
  esac
  echo "mutants tested: $(wc -l <.gate/mutants/tested.txt), missed: $(wc -l <.gate/mutants/missed.txt)"
  js node scripts/gate/mutants.mjs "${GATE_MUTANTS:-check}" .gate/mutants/missed.txt "$(native "$REPO")/mutants-known.txt" .gate/mutants/tested.txt
}
# The stand-in held to the real server's answers (web/e2e/contract.mjs): the contract run on the browser suite's real server.
contract() {
  docker image inspect "cratarr:gate-$sha" >/dev/null 2>&1 || image || return 1
  page_packages || return 1
  E2E_FILES=e2e/contract.check.mjs sh scripts/browser-e2e.sh "cratarr:gate-$sha"
}
# The coverage map (0.20, plans: "Coverage as a map, not a gate"), in the weekly set: the files no test reaches by the
# three tools (the Dockerfile's coverage stages: cargo llvm-cov over nextest; here, as the page and android steps run their
# tests, which read the repository beyond their folders: node's own coverage of the page's, `pnpm coverage`, with its
# sources' list, as node names only the files a test loads; Kover over Android's unit tests), read by
# scripts/gate/coverage.mjs into the repository's .gate/coverage/map.txt (kept after the checkout goes, as no tracked file;
# the step's log says where). No percentage, and nothing it finds fails; only a report not made does.
coverage() {
  take coverage-report coverage || return 1
  page_packages || return 1
  (cd web && js corepack pnpm coverage >"$OUT/coverage/page.log" 2>&1; echo $? >"$OUT/coverage/page-status")
  cat web/coverage/*.lcov >"$OUT/coverage/page.lcov" || return 1
  (cd web && find src -type f \( -name '*.ts' -o -name '*.svelte' \)) | sed 's|^|web/|' | sort \
    >"$OUT/coverage/page-files.txt"
  (cd android && { ./gradlew --console=plain koverXmlReportDebug; s=$?; ./gradlew --stop >/dev/null; exit $s; }) || return 1
  cp android/app/build/reports/kover/reportDebug.xml "$OUT/coverage/android.xml" || return 1
  kept=$(native "$REPO")/.gate/coverage
  mkdir -p "$kept"
  js node scripts/gate/coverage.mjs "$OUT/coverage" >"$kept/map.txt"
  s=$?
  cat "$kept/map.txt"
  echo "coverage: the map kept in $kept/map.txt"
  return $s
}
# The upgrade rehearsed (SRV-12): the candidate started twice on a fresh copy of GATE_REHEARSAL_COPY, production's data with
# its personal data replaced (scripts/gate/scrub.mjs makes it, kept outside any repository); rows.mjs holds the counts:
# no row lost at the first start, nothing changed by the second. GATE_REHEARSAL_MUSIC=<folder here>:<its path in the
# container> mounts the music too, read only (a full copy's own: a scrubbed copy's paths are not real): only then is every
# lost link judged, and the last line says which it was. GATE_REHEARSAL_OUTGOING=<image>: the version production runs opens the
# copy once before the count, for the two minutes in which a start clears what is past its time, so what production would have
# cleared anyway is not called lost; what it took is printed by table. The candidate's first start follows at once.
rehearsal() {
  copy=${GATE_REHEARSAL_COPY:-}
  [ -n "$copy" ] && [ -d "$copy" ] || {
    echo "GATE_REHEARSAL_COPY names no folder: a copy of production's data made by scripts/gate/scrub.mjs" && return 1
  }
  docker image inspect "cratarr:gate-$sha" >/dev/null 2>&1 || image || return 1
  rm -rf .gate/rehearsal && mkdir -p .gate/rehearsal && cp -R "$copy" .gate/rehearsal/data || return 1
  r=$(native .gate/rehearsal)
  fields=scripts/gate/scrub-fields.txt with='' music_mount=''
  if [ -n "${GATE_REHEARSAL_MUSIC:-}" ]; then
    [ -d "${GATE_REHEARSAL_MUSIC%:*}" ] || { echo "GATE_REHEARSAL_MUSIC names no folder here: <folder>:<its path in the container>" && return 1; }
    with=music music_mount="$(host "${GATE_REHEARSAL_MUSIC%:*}"):${GATE_REHEARSAL_MUSIC##*:}:ro"
  fi
  if [ -n "${GATE_REHEARSAL_OUTGOING:-}" ]; then
    outgoing=$(docker image inspect -f '{{.Id}}' "$GATE_REHEARSAL_OUTGOING") || return 1
    # Never the candidate itself: what its first start loses would be gone before the count.
    [ "$outgoing" != "$(docker image inspect -f '{{.Id}}' "cratarr:gate-$sha")" ] || { echo "GATE_REHEARSAL_OUTGOING is the candidate itself" && return 1; }
    js node scripts/gate/rows.mjs count "$r/data" "$r/copied.json" "$fields" && echo "the outgoing version's start ($GATE_REHEARSAL_OUTGOING)" &&
      start_on .gate/rehearsal/data "$GATE_REHEARSAL_OUTGOING" 120 || return 1
  fi
  js node scripts/gate/rows.mjs count "$r/data" "$r/before.json" "$fields" &&
    { [ -z "${GATE_REHEARSAL_OUTGOING:-}" ] || js node scripts/gate/rows.mjs cleared "$r/copied.json" "$r/before.json"; } &&
    echo "the first start" && start_on .gate/rehearsal/data && js node scripts/gate/rows.mjs count "$r/data" "$r/first.json" "$fields" &&
    echo "the second start" && start_on .gate/rehearsal/data && js node scripts/gate/rows.mjs count "$r/data" "$r/second.json" "$fields" &&
    js node scripts/gate/rows.mjs check "$r/before.json" "$r/first.json" "$r/second.json" "$fields" "$with"
}
# The one-line edits, timed (timing as a series): each edit's line into the summary, so the commit's note keeps it.
edits() { take edits-report edits && sed 's/^/  /' .gate/edits/times | tee -a .gate/summary && test "$(cat .gate/edits/status)" = 0; }

# red_run <kind> <file> [class]: one test by its kind's runner, from a checkout's root (in a shell of its own: it moves).
red_run() {
  case "$1" in
    # A gate test may run the page's tools (the clone check's runs jscpd), so the page's install comes first, as in the plan step.
    gate) (cd web && js corepack pnpm install --frozen-lockfile) && js node --test "$2" ;;
    page) cd web && js corepack pnpm install --frozen-lockfile && js node --experimental-strip-types --import ./tests/ts-resolve.mjs --test "${2#web/}" ;;
    # A browser test, where its first line says: on the stand-in's server, or, the real server's alone, on the tip's image. A red
    # there is the page's: what the server mends passes before it too, and is named as no red.
    browser)
      (cd web && js corepack pnpm install --frozen-lockfile && js node ../scripts/gate/browser.mjs pinned .) || return 1
      if head -n 1 "$2" | grep -q '^// e2e: real server'; then
        docker image inspect "cratarr:gate-$sha" >/dev/null 2>&1 || image || return 1
        (unset CHROMIUM && E2E_FILES="${2#web/}" sh scripts/browser-e2e.sh "cratarr:gate-$sha")
      else
        (cd web && unset CHROMIUM && js node e2e/standin-run.mjs "${2#web/}")
      fi
      ;;
    desktop) cd desktop && js npm ci && js node --test "${2#desktop/}" ;;
    python) py -I "$2" ;;
    android) cd android && ./gradlew --console=plain testDebugUnitTest --tests "$3" ;;
    # The mover's tests, in the commits before it went: no tree since holds one, and once a release tag holds those commits the
    # red step takes none of them. They index their fixtures with rust-analyzer (rustup's component of the pinned toolchain).
    mover) cargo test --locked --manifest-path tools/code-shape/mover/Cargo.toml --test "$3" ;;
    # Its unit tests, in a source file's own module: those whose path starts with the module's (cut::), in its binary.
    # $3 is the target and the module's path (red.mjs: `--lib cut::`), two words.
    mover-unit) cargo test --locked --manifest-path tools/code-shape/mover/Cargo.toml $3 ;;
    *) echo "no runner for $1" && return 1 ;;
  esac
}

# red_file <kind> <file> [class]: a test file's red run: on the commit before ($RED) it fails by an assertion (Node's
# AssertionError; JUnit's and Kotlin's, as Gradle names them; Rust's assert macros' "assertion ... failed"), on the
# commit ($AFTER) it passes.
red_file() {
  if [ ! -f "$RED/$2" ]; then echo "not a red: $2 is not in the commit before" && return 1; fi
  if (cd "$RED" && red_run "$@") >"$OUT/red-before.log" 2>&1; then
    echo "not a red: $2 passes without the change" && return 1
  fi
  grep -q -E 'AssertionError|AssertionFailedError|ComparisonFailure|assertion( .*)? failed' "$OUT/red-before.log" ||
    { echo "not a red: $2 failed, but on no assertion" && tail -n 30 "$OUT/red-before.log" && return 1; }
  (cd "$AFTER" && red_run "$@") >"$OUT/red-after.log" 2>&1 ||
    { echo "not green: $2 fails with the change" && tail -n 30 "$OUT/red-after.log" && return 1; }
}

# red_build <rev> <tree> <nextest's arguments...>: one tree's red run in the Dockerfile's red stage (the tip's Dockerfile, the
# tree's files the context), its report (status, log, JUnit) in .gate/red/<tree>. A build that compiled nothing leaves no
# JUnit: its values are judged as not building.
red_build() {
  rev=$1
  rt=$2
  shift 2
  dir=$WORK/red-$rt
  git -C "$REPO" worktree add --quiet --detach "$dir" "$rev" || return 1
  # The tip's Dockerfile copies files this tree may not have yet: lent, so its build begins.
  lent=$(cd "$TREE" && js node scripts/gate/red.mjs lend . "$(native "$dir")") || return 1
  if [ -n "$lent" ]; then echo "red build $rt: lent from the tip: $lent"; fi
  mkdir -p "$OUT/red/$rt"
  RED_FROM=$dir build red-report --build-arg "RED_ARGS=$*" -o "type=local,dest=$(native "$OUT/red/$rt")"
  s=$?
  git -c core.longpaths=true -C "$REPO" worktree remove --force "$dir"
  echo "red build $rt: nextest's status $(cat "$OUT/red/$rt/status" 2>/dev/null || echo none)"
  return "$s"
}

# red <commit> <before> <kind> <test> [arguments...]: one test of one commit by its kind's runner, the commit before it at
# $RED (its parent, or the red it names: red.mjs's work) and the commit at $AFTER, both gone after.
red() {
  c=$1
  before=$2
  kind=$3
  test=$4
  shift 4
  git -C "$REPO" worktree add --quiet --detach "$RED" "$before" || return 1
  git -C "$REPO" worktree add --quiet --detach "$AFTER" "$c" || return 1
  red_file "$kind" "$test" "$@"
  s=$?
  git -c core.longpaths=true -C "$REPO" worktree remove --force "$RED"
  git -c core.longpaths=true -C "$REPO" worktree remove --force "$AFTER"
  return "$s"
}

# The image's memory and speed (0.20, the owner 2026-12-25: a fixed test at every release, on record): measured beside the last
# release's and the first of the series, on this machine alone; each run a line of the note, a finding never a failure.
memory() {
  docker image inspect "cratarr:gate-$sha" >/dev/null 2>&1 || image || return 1
  git -C "$REPO" notes --ref=gate list | while read -r blob _; do git -C "$REPO" cat-file -p "$blob"; done >"$OUT/memory-past"
  js node scripts/gate/memory-step.mjs "$REPO" "$sha" "$(native "$OUT")/memory-work" "$(native "$OUT")/memory-past" "$(native "$OUT")/memory-lines"
}

# The red step (0.20, plans.md): every commit of the range that names a test, not the tip alone, merges aside, and what a
# release tag holds (the range: GATE_BASE, the commit's first parent unless named, so a merge's range is the work it brings;
# a released commit was judged, or not, as it landed: the owner, 2026-12-13; red.mjs list). The work from
# scripts/gate/red.mjs, which fails on a value no runner takes: a pair of trees judged green before is not judged again;
# the Node, page and Android values first, one by one (quick, and a failure ends the step before any build); then one build
# a tree for every cargo value (the dev cycle's audit, theme 2), each value judged from its trees' reports. A range naming
# none has nothing to prove red: whether a commit should have named one is the privacy check's shape rule.
red_all() {
  base=${GATE_BASE:-$sha^}
  (cd "$TREE" && js node scripts/gate/red.mjs list "$REPO" "$base" "$sha") >"$OUT/red-tests" || return 1
  key=$(git -C "$REPO" rev-parse "$sha:Dockerfile") || return 1
  (cd "$TREE" && js node scripts/gate/red.mjs work "$OUT/red-tests" "$REPO" "$key") >"$OUT/red-work" || return 1
  # On the note too: a green that checked nothing is seen there.
  (cd "$TREE" && js node scripts/gate/red.mjs count "$OUT/red-work") | sed 's/^/  red: /' | tee -a "$OUT/summary"
  if [ ! -s "$OUT/red-work" ]; then echo "no Red-Test trailer in $base..$sha: nothing to prove red" && return 0; fi
  sed -n 's/^kept /red: judged before, kept: /p' "$OUT/red-work"
  sed -n 's/^known /red: known, not proven red: /p' "$OUT/red-work"
  # Each loop its own shell's input: a runner reading stdin would eat the work's lines.
  while read -r what c before bt at kind test args; do
    [ "$what" = file ] || continue
    echo "red: $c $test"
    (red "$c" "$before" "$kind" "$test" $args) </dev/null || return 1
    (cd "$TREE" && js node scripts/gate/red.mjs keep "$REPO" "$bt" "$at" "$test") </dev/null || return 1
  done <"$OUT/red-work"
  grep -q '^build ' "$OUT/red-work" || return 0
  echo "red: $(grep -c '^cargo ' "$OUT/red-work") cargo values, $(grep -c '^build ' "$OUT/red-work") builds"
  while read -r what rev rt args; do
    [ "$what" = build ] || continue
    (red_build "$rev" "$rt" $args) </dev/null || return 1
  done <"$OUT/red-work"
  (cd "$TREE" && js node scripts/gate/red.mjs judge "$OUT/red-work" "$OUT/red" "$REPO" "$key")
}

# run <step>: one step by its name.
run() {
  if [ "$1" = privacy ] && ! names_here; then not_here privacy "this machine holds no list of names" && return; fi
  case "$1" in
    versions) step versions versions ;;
    deny) step deny deny ;;
    secrets) step secrets secrets ;;
    commits) step commits commits ;;
    privacy) step privacy privacy ;;
    plan) step plan plan ;;
    complexity) step complexity complexity ;;
    warnings) step warnings warnings ;;
    knip) step knip knip ;;
    clones) step clones clones ;;
    callers) step callers callers ;;
    asserts) step asserts asserts ;;
    generated) step generated generated ;;
    page) step page page ;;
    desktop) step desktop desktop ;;
    android) step android android ;;
    pure) step pure pure ;;
    server-tests) step server-tests server_tests ;;
    image) step image image ;;
    browser) step browser browser ;;
    edits) step edits edits ;;
    routes) step routes routes ;;
    red) step red red_all ;;
    candidate) step candidate candidate ;;
    rehearsal) step rehearsal rehearsal ;;
    memory) step memory memory ;;
    mutants) step mutants mutants ;;
    contract) step contract contract ;;
    coverage) step coverage coverage ;;
    *) echo "no step $1" && failed=1 ;;
  esac
}

echo "gate $mode ${asked:-} $sha (tree $tree)"

# The tree's results so far, and the diff the check tier reaches from.
git -C "$REPO" notes --ref=gate show "$tree" >"$OUT/note" 2>/dev/null || : >"$OUT/note"
# The diff with its moves (a file moved between crates reaches the edits timed). No base to diff from (a shallow clone, a
# first commit): a path no place holds, which reaches every test step.
if ! git -C "$REPO" diff --name-status -M "${GATE_BASE:-$sha^}" "$sha" >"$OUT/paths" 2>/dev/null; then
  echo "no base to diff from: the check tier reaches every test step"
  echo "(no base)" >"$OUT/paths"
fi
# Every step the gate knows, in its order: the release tier's for this diff, then the weekly set's.
known=$( (cd "$TREE" && js node scripts/gate/tiers.mjs required release "$OUT/paths" && js node scripts/gate/tiers.mjs scheduled) | awk '!seen[$0]++')

case "$mode" in
proven)
  if left=$(cd "$TREE" && js node scripts/gate/tiers.mjs unproven "$tier" "$OUT/note" "$OUT/paths"); then
    echo "$tier: proven for tree $tree"
    exit 0
  fi
  echo "$tier: not proven for tree $tree; not green:" && echo "$left"
  exit 1
  ;;
steps)
  wanted=$(echo "$asked" | tr ',' ' ')
  ;;
scheduled)
  wanted=$(cd "$TREE" && js node scripts/gate/tiers.mjs scheduled)
  ;;
*)
  # A fix carries from the tree before it the green steps its diff cannot reach (tiers.mjs carried), kept on this tree's
  # note saying whence; GATE_AGAIN=1 carries none.
  base_tree=$(git -C "$REPO" rev-parse --verify --quiet "${GATE_BASE:-$sha^}^{tree}" || true)
  if [ "${GATE_AGAIN:-}" != 1 ] && [ -n "$base_tree" ] && [ "$base_tree" != "$tree" ] &&
    git -C "$REPO" notes --ref=gate show "$base_tree" >"$OUT/base-note" 2>/dev/null; then
    for c in $(cd "$TREE" && js node scripts/gate/tiers.mjs carried "$tier" "$OUT/base-note" "$OUT/paths"); do
      echo "$c 0 0s carried from tree $base_tree" | tee -a "$OUT/summary" >>"$OUT/note"
    done
  fi
  if [ "${GATE_AGAIN:-}" = 1 ]; then
    wanted=$(cd "$TREE" && js node scripts/gate/tiers.mjs required "$tier" "$OUT/paths")
  else
    wanted=$(cd "$TREE" && js node scripts/gate/tiers.mjs unproven "$tier" "$OUT/note" "$OUT/paths" || true)
  fi
  # A proof runs the browser and the routes itself, green before or not (the owner, 2026-12-19): no proof leaves them to
  # another machine, an earlier run or the tree before; proven asks for them in its own run (tiers.mjs ranInLastProof).
  case "$tier" in landing | release) wanted="$wanted browser routes" ;; esac
  if [ "$tier" = check ]; then wanted="$wanted $(echo "${GATE_WIDEN:-}" | tr ',' ' ')"; fi
  ;;
esac
# Each step asked for is one the gate knows; they run in the gate's order.
for w in $wanted; do
  if ! echo "$known" | grep -qx -- "$w"; then echo "no step $w; the steps:" $known >&2 && exit 2; fi
done
for k in $known; do
  case " $(echo $wanted) " in *" $k "*) run "$k" ;; esac
done

# Each run holds its times (the steps, the edits) to their median over this machine's earlier notes (scripts/gate/timing.mjs),
# read before this run's goes on: a time over it by a quarter is one more finding, kept on the note, never the run's failure.
if [ -s "$OUT/summary" ]; then
  git -C "$REPO" notes --ref=gate list | while read -r blob _; do git -C "$REPO" cat-file -p "$blob"; done >"$OUT/past"
  if ! (cd "$TREE" && js node scripts/gate/timing.mjs "$OUT/past" "$OUT/summary") >"$OUT/slower"; then
    cat "$OUT/slower"
    echo "timing 1 0s over its median by a quarter: $(tr '\n' ';' <"$OUT/slower")" >>"$OUT/summary"
  fi
fi

{
  echo "$mode $(date -u +%Y-%m-%dT%H:%M:%SZ) $sha"
  cat "$OUT/summary"
} | git -C "$REPO" notes --ref=gate append -F - "$tree"

# The weekly set's answer: its failures are findings, never the run's failure.
if [ "$mode" = scheduled ]; then
  found=$(grep -E '^[^ ]+ [1-9][0-9]* [0-9]+s' "$OUT/summary" | cut -d' ' -f1 | tr '\n' ' ')
  if [ -n "$found" ]; then echo "scheduled: findings in $found(a finding, not a failure)"; else echo "scheduled: no findings"; fi
  exit 0
fi

# The answer: for a tier, whether it is proven for the tree now; after steps alone, what the check tier still wants.
git -C "$REPO" notes --ref=gate show "$tree" >"$OUT/note"
proof=${tier:-check}
if left=$(cd "$TREE" && js node scripts/gate/tiers.mjs unproven "$proof" "$OUT/note" "$OUT/paths" $away); then
  if [ -z "$away" ]; then echo "$proof: proven for tree $tree"; else echo "$proof: green for tree $tree; not asked here:$away"; fi
else
  echo "$proof: not proven for tree $tree; not green:" $left
  if [ "$mode" != steps ]; then failed=1; fi
fi
exit "$failed"
