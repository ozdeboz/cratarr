#!/bin/sh
# Whether a commit may land on a protected branch (docs/plans.md, "The gate after the week of 2026-12-15": nothing lands
# untested): its tree's gate note proves the landing tier, or a parent's tree's does and the diff from it is prose its
# readers have read (scripts/gate/tiers.mjs landable). Only notes and diffs are read, no step run, so the hooks ask it
# on every update of a protected branch. Its files are kept in the repository's own folder, written over each time.
#
#   sh scripts/gate/landable.sh <commit>    exit 0 when it may land, saying on what; else 1 and the steps not green
set -u
c=${1:?landable.sh <commit>}
tiers=$(dirname "$0")/tiers.mjs
dir=$(git rev-parse --git-path landable) && mkdir -p "$dir" || exit 2
tree=$(git rev-parse --verify --quiet "$c^{tree}") || { echo "$c: no such commit" >&2 && exit 2; }
git notes --ref=gate show "$tree" >"$dir/note" 2>/dev/null || : >"$dir/note"
# A commit with no parent reaches every step (a path no place holds), as the gate's diff does.
echo '(no base)' >"$dir/paths"
set --
n=0
for p in $(git rev-parse "$c^@"); do
  n=$((n + 1))
  git notes --ref=gate show "$p^{tree}" >"$dir/note-$n" 2>/dev/null || : >"$dir/note-$n"
  git diff --name-status -M "$p" "$c" >"$dir/paths-$n" || exit 2
  if [ "$n" = 1 ]; then cp "$dir/paths-1" "$dir/paths"; fi
  set -- "$@" "$dir/note-$n" "$dir/paths-$n"
done
node "$tiers" landable "$dir/note" "$dir/paths" "$@"
