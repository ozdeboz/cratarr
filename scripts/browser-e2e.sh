#!/bin/sh
# The browser end-to-end tests (decision 0093's end-to-end suite, its page side; 2026-11-03): the page under
# development, in a real browser, against a real server that is thrown away after the run. Not a gate for previews.
#
#   scripts/browser-e2e.sh [image]        (from web/: npm run e2e:browser)
#
# In a temporary folder: the fixture library (`--make-fixtures`) and a fresh data folder; the image (cratarr:dev unless
# named) started on them in docker on a free port; two invented accounts made through /api/users, their passwords kept
# in that folder and never printed; the page served by Vite against it; the tests in web/e2e run; then the server, the
# page and the folder go.
#
# CHROMIUM: a Chromium (or Playwright's headless shell) already on the machine; playwright-core downloads none.
# HEAVY_LOCK: a lock file to hold while it runs (the server and a browser are heavy on a small machine); waits for it.
# E2E_ROUTES_HEARD: a file the server's routes heard in the run are copied to (route coverage, 0.20's gate: a line a
#   request, its method and route), passed or failed.
set -eu
IMAGE=${1:-cratarr:dev}
REPO=$(cd "$(dirname "$0")/.." && pwd)
export MSYS_NO_PATHCONV=1
NAME=cratarr-browser-e2e-$$

# A folder as the docker daemon sees it: from Git Bash on Windows the daemon is Docker CE inside WSL, where C:/x is
# /mnt/c/x; elsewhere the folder itself.
host() {
  case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*)
      w=$(cd "$1" && pwd -W)
      d=$(printf %s "$w" | cut -c1 | tr 'A-Z' 'a-z')
      echo "/mnt/$d/$(printf %s "$w" | cut -c4-)"
      ;;
    *) (cd "$1" && pwd) ;;
  esac
}
# A folder as Node sees it: from Git Bash on Windows, C:/x rather than /c/x.
native() {
  case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*) (cd "$1" && pwd -W) ;;
    *) (cd "$1" && pwd) ;;
  esac
}
free_port() { node -e "const s=require('net').createServer().listen(0,'127.0.0.1',()=>{console.log(s.address().port);s.close()})"; }

if [ -n "${HEAVY_LOCK:-}" ]; then
  while [ -e "$HEAVY_LOCK" ]; do echo "waiting for $HEAVY_LOCK: $(cat "$HEAVY_LOCK" 2>/dev/null)"; sleep 30; done
  echo "browser e2e ($IMAGE), $(date -u +%FT%TZ)" > "$HEAVY_LOCK"
fi
TMP=$(mktemp -d "${TMPDIR:-/tmp}/cratarr-browser-e2e.XXXXXX")
VITE=
# A failed run keeps the page's log and the server's in E2E_KEEP (the gate's own folder by default), as the run's temporary
# folder goes: a failure's cause is read there, never guessed (the owner, 2026-12-11).
KEEP=${E2E_KEEP:-$REPO/.gate/browser-kept}
# The run's report for the gate's note (scripts/gate/browser.mjs, the owner, 2026-12-11): its environment, a setup failure
# apart from a test's (SETUP: what was being set up, empty once the tests start), and the tests' JUnit report.
mkdir -p "$REPO/.gate"
REPORT=$(native "$REPO/.gate")/${GATE_STEP:-browser}-report
rm -rf "$REPORT" && mkdir -p "$REPORT"
node "$(native "$REPO")/scripts/gate/browser.mjs" env "$(native "$REPO/web")" > "$REPORT/env.txt" 2> /dev/null || true
SETUP="the fixture library"
cleanup() {
  rc=$?
  [ "$rc" != 0 ] && [ -n "$SETUP" ] && echo "$SETUP" > "$REPORT/setup"
  if [ "$rc" != 0 ] && [ -e "$TMP" ]; then
    mkdir -p "$KEEP"
    cp "$TMP/vite.log" "$KEEP/page.log" 2> /dev/null || true
    docker logs "$NAME" > "$KEEP/server.log" 2>&1 || true
    echo "the page's and the server's logs kept in $KEEP"
  fi
  [ -n "${E2E_ROUTES_HEARD:-}" ] && cp "$TMP/data/routes-heard.txt" "$E2E_ROUTES_HEARD" 2> /dev/null || true
  [ -n "$VITE" ] && kill "$VITE" 2> /dev/null || true
  [ -n "${HOLD:-}" ] && kill "$HOLD" 2> /dev/null || true
  docker rm -f "$NAME" > /dev/null 2>&1 || true
  rm -rf "$TMP"
  [ -n "${HEAVY_LOCK:-}" ] && rm -f "$HEAVY_LOCK" || true
}
trap cleanup EXIT INT TERM

mkdir -p "$TMP/data" "$TMP/fixtures"
H=$(host "$TMP")
# On a Windows folder (WSL's drvfs) only root may set a file's permissions: there the server runs as root.
case "$H" in /mnt/*) AS="--user 0:0" ;; *) AS="" ;; esac
docker run --rm $AS -v "$H/fixtures:/fixtures" --entrypoint /cratarr-server "$IMAGE" --make-fixtures /fixtures/library > /dev/null
SETUP="the server's start"
# The docker daemon held for the run: where docker runs inside WSL (this script's Windows machines), WSL ends its distro,
# dockerd and every container with it, ~15 s after the last client leaves, and between two docker calls (the accounts, the
# page's start) none is open; the server stopped that way three times on 2026-12-11. A reader of its events, ended in the
# cleanup, is a client for as long as the run lasts; elsewhere it costs nothing.
docker events > /dev/null 2>&1 &
HOLD=$!
SERVER_PORT=$(free_port)
HEARD=
[ -n "${E2E_ROUTES_HEARD:-}" ] && HEARD="-e CRATARR_ROUTES_HEARD=/data/routes-heard.txt"
# shellcheck disable=SC2086
docker run -d --name "$NAME" --memory 768m $AS $HEARD -p "127.0.0.1:$SERVER_PORT:8080" -v "$H/data:/data" -v "$H/fixtures:/fixtures" "$IMAGE" > /dev/null
SERVER=http://127.0.0.1:$SERVER_PORT
i=0
until curl -fsS -m 3 "$SERVER/api/albums" > /dev/null 2>&1; do
  i=$((i + 1))
  [ "$i" -gt 90 ] && { echo "the server did not answer"; docker logs --tail 30 "$NAME"; exit 1; }
  sleep 1
done
SETUP="the server's crate facts"
# Its crate facts built (SCENARIOS-S3.1): until then the crates and Radio answer "being prepared", which a test would read as nothing.
i=0
until curl -fsS -m 3 "$SERVER/api/health" 2>/dev/null | grep -q '"facts":true'; do
  i=$((i + 1))
  [ "$i" -gt 120 ] && { echo "the crate facts were not built"; docker logs --tail 30 "$NAME"; exit 1; }
  sleep 1
done

# Three invented accounts: the first an administrator (with none yet, every caller is one), the others made by it. From
# the first, sign-in is asked of everyone. Then the fixture library, added through Settings' own route as a person adds it:
# the server starts on an empty data folder and writes its own (scripts/gate/no-hand-data.test.mjs). It returns once the
# library is seen and its crate facts built (accounts.mjs's `seen`), and fails naming it in a minute.
ACCOUNTS=$(native "$TMP")/accounts
SETUP="the accounts and the fixture library through Settings"
(umask 077 && cd "$REPO/web" && node e2e/accounts.mjs "$SERVER" "$ACCOUNTS" /fixtures/library)

PAGE_PORT=$(free_port)
SETUP="the page's start"
(cd "$REPO/web" && CRATARR_URL=$SERVER exec node node_modules/vite/bin/vite.js --host 127.0.0.1 --port "$PAGE_PORT" --strictPort > "$TMP/vite.log" 2>&1) &
VITE=$!
i=0
until curl -fsS -m 3 "http://127.0.0.1:$PAGE_PORT/" > /dev/null 2>&1; do
  i=$((i + 1))
  [ "$i" -gt 60 ] && { echo "the page did not answer"; cat "$TMP/vite.log"; exit 1; }
  sleep 1
done
# Cratarr reached through the page's proxy, as the tests will meet it (0.19.4): its sign-in asked for at the page's own address
# within a minute, else one line saying what came instead, and the run ends here rather than in a timeout per test.
(cd "$REPO/web" && node e2e/proxy-ready.mjs "http://127.0.0.1:$PAGE_PORT" 60) || exit 1

cd "$REPO/web"
# Ready: one account signs in through the page and its proxy, as every test's first step does; else the run stops here with both
# logs' ends, in seconds. In the suite, a sign-in failed once fails every later one at once (e2e/signinGuard.mjs).
export E2E_BROKEN="$TMP/signin-broken"
SETUP="the first sign-in through the page"
if ! E2E_PAGE=http://127.0.0.1:$PAGE_PORT E2E_ACCOUNTS=$ACCOUNTS E2E_BROKEN= node e2e/ready.mjs "$(head -1 "$ACCOUNTS" | cut -d' ' -f1)"; then
  echo "-- the page's log, its end:" && tail -n 30 "$TMP/vite.log"
  echo "-- the server's log, its end:" && docker logs --tail 30 "$NAME" 2>&1
  exit 1
fi
# The real server's files: every one but those that drive the stand-in through its own address (e2e/standinFiles.mjs).
# E2E_FILES: those alone (a file looked into by itself).
FILES=${E2E_FILES:-$(node -e "import('./e2e/standinFiles.mjs').then((m) => console.log(m.realServerFiles().join(' ')))")}
# shellcheck disable=SC2086
# E2E_SERVER: the real server itself, for a file that asks it directly (e2e/contract.check.mjs).
SETUP=
E2E_PAGE=http://127.0.0.1:$PAGE_PORT E2E_SERVER=$SERVER E2E_ACCOUNTS=$ACCOUNTS node --import ./tests/ts-resolve.mjs --test --test-concurrency=1 \
  --test-reporter=spec --test-reporter-destination=stdout --test-reporter=junit --test-reporter-destination="$REPORT/junit.xml" $FILES
