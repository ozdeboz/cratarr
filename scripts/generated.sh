#!/bin/sh
# The generated files (0.20, docs/plans.md "The gate by steps"), the one step that writes them: the page's types
# (web/src/lib/generated, ts-rs's export_bindings) and the rules bridge's Kotlin
# (android/app/src/main/java/app/cratarr/rules/cratarr_rules_ffi.kt, UniFFI's library mode). Both are made by the
# Dockerfile's generated-report stage from the checkout's sources and taken out of the build, so no folder of the machine is
# mounted and it runs the same from any shell (Git Bash's docker passes /c/... paths WSL cannot mount, which left a mounted
# /src empty). Beside the types, the page's route paths (web/src/lib/generated/routes.ts, the route table's, by
# scripts/gate/route-paths.mjs from the lookup lists). The committed files then become exactly what was made, a type gone
# taking its file with it. A test run alone writes a scratch folder under the build's (server/.cargo/config.toml), never
# this one (TY2).
#   scripts/generated.sh          write them, naming each file written or deleted
#   scripts/generated.sh --check  exit 1, with their diff, where the committed files are not what the build makes
set -eu
cd "$(dirname "$0")/.."
export MSYS_NO_PATHCONV=1
# A folder as docker on Windows reads it (C:/x); elsewhere the folder itself.
native() {
  case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*) (cd "$1" && pwd -W) ;;
    *) (cd "$1" && pwd) ;;
  esac
}
TYPES=web/src/lib/generated
BRIDGE=android/app/src/main/java/app/cratarr/rules/cratarr_rules_ffi.kt

# The fresh folder: the one mktemp made, checked before anything is written to it or deleted with it.
fresh=$(mktemp -d)
made() {
  [ -n "$fresh" ] && [ -d "$fresh" ] && case "$fresh" in */tmp.*) true ;; *) false ;; esac
}
made || { echo "mktemp -d made no folder to build into: '$fresh'" >&2; exit 1; }
trap 'made && rm -rf -- "$fresh"' EXIT

mkdir "$fresh/made" "$fresh/kept" "$fresh/kept/types" "$fresh/kept/bridge"
# Made by hand it is timed; checked, it is the gate's step, whose time its note keeps.
if [ "${1:-}" = --check ]; then timed=; else timed="sh scripts/timed.sh generated build"; fi
if ! $timed docker build --progress=plain --target generated-report --build-arg "CARGO_BUILD_JOBS=${GATE_JOBS:-8}" -o "type=local,dest=$(native "$fresh/made")" \
  -f "$(native .)/Dockerfile" "$(native .)" >"$fresh/build.log" 2>&1; then
  tail -n 40 "$fresh/build.log" >&2
  exit 1
fi
# The page's route paths, beside the types the build made: kept and checked with them below. Node takes its file's path as
# the shell's, converted (Git Bash converts it where MSYS_NO_PATHCONV is unset, as scripts/gate.sh's js does).
env -u MSYS_NO_PATHCONV node scripts/gate/route-paths.mjs "$fresh/made/types/routes.ts"

# The committed files as the build writes them: line ends as git's checkout left them are not a difference.
for path in "$TYPES"/*.ts; do
  if [ -e "$path" ]; then tr -d '\r' <"$path" >"$fresh/kept/types/${path##*/}"; fi
done
if [ -e "$BRIDGE" ]; then tr -d '\r' <"$BRIDGE" >"$fresh/kept/bridge/${BRIDGE##*/}"; fi

if [ "${1:-}" = "--check" ]; then
  if ! (cd "$fresh" && diff -r -u kept made) >"$fresh/diff"; then
    echo "Not what scripts/generated.sh writes (kept: the commit's; made: the build's):" >&2
    cat "$fresh/diff" >&2
    exit 1
  fi
  exit 0
fi

# Each type file by its name alone, under the one fixed folder.
for path in "$fresh/made/types"/*.ts "$fresh/kept/types"/*.ts; do
  if [ -e "$path" ]; then echo "${path##*/}"; fi
done | sort -u >"$fresh/names"
while read -r name; do
  case "$name" in
    */* | .* | '') echo "not a generated file's name: '$name'" >&2; exit 1 ;;
    *.ts) ;;
    *) echo "not a generated file's name: '$name'" >&2; exit 1 ;;
  esac
  if [ ! -e "$fresh/made/types/$name" ]; then
    rm -- "$TYPES/$name"
    echo "deleted $TYPES/$name"
  elif ! cmp -s "$fresh/kept/types/$name" "$fresh/made/types/$name" 2>/dev/null; then
    cp -- "$fresh/made/types/$name" "$TYPES/$name"
    echo "written $TYPES/$name"
  fi
done <"$fresh/names"
if ! cmp -s "$fresh/kept/bridge/${BRIDGE##*/}" "$fresh/made/bridge/${BRIDGE##*/}" 2>/dev/null; then
  cp -- "$fresh/made/bridge/${BRIDGE##*/}" "$BRIDGE"
  echo "written $BRIDGE"
fi
