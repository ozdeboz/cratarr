#!/bin/sh
# The memory step proven on real servers (0.20, the owner 2026-12-25), when the step, its loads or its measuring changed:
#   scripts/gate/memory-proof.sh <commit>      about five hours, nothing else on the machine; Linux
# 1. The commit against itself: an image of the same server (one line of a text differs) finds nothing.
# 2. An image that holds 100 MB more (tools/image-memory/more-100mb.patch) is found, on the quiet and the busy load, and so is
#    that its new album's facts then wait for memory; the runs after the first such one are ended a minute into the wait.
# 3. A run cut off in the middle, in the first of the two, is void and made again.
# Its runs go to no note: they are in .gate/memory-proof of this checkout.
set -eu
REPO=$(cd "$(dirname "$0")/../.." && pwd)
base=$(git -C "$REPO" rev-parse --verify "$1^{commit}")
OUT=$REPO/.gate/memory-proof
rm -rf "$OUT" && mkdir -p "$OUT"
. "$REPO/scripts/gate/heavy-lock.sh"
heavy_take "memory step, its proof" "${GATE_LOCK_WAIT:-7200}" || exit 1
trap heavy_free EXIT

# made <name> <command>: a commit on the base with what the command changes in its files; no branch names it.
made() {
  git -C "$REPO" worktree add --quiet --detach "$OUT/$1" "$base"
  (cd "$OUT/$1" && eval "$2" && git add -A && git -c user.name=gate -c user.email=gate@example.org commit -qm "proof: $1" && git rev-parse HEAD)
  git -C "$REPO" worktree remove --force "$OUT/$1"
}
same=$(made same "echo >> README.md")
more=$(made more "git apply '$REPO/tools/image-memory/more-100mb.patch'")
export GATE_MEMORY_LAST="$base" GATE_MEMORY_ANCHOR="$base" GATE_MEMORY_KEPT="$OUT/kept" GATE_MEMORY_BASE="$OUT/base"

# The first quiet run, a minute in, ended from outside.
(
  until cut=$(pgrep -f 'measure.py run .* quiet '); do sleep 1; done
  sleep 60 && kill $cut && echo "cut off: the first quiet run"
) &
: >"$OUT/none"
node "$REPO/scripts/gate/memory-step.mjs" "$REPO" "$same" "$OUT/work" "$OUT/none" "$OUT/same-lines" || true
# The base's runs are on record now: the second is measured beside them.
node "$REPO/scripts/gate/memory-step.mjs" "$REPO" "$more" "$OUT/work" "$OUT/same-lines" "$OUT/more-lines" || true

failed=0
holds() { if [ "$2" -"$3" "$4" ]; then echo "proven: $1"; else echo "NOT PROVEN: $1 ($2)" && failed=1; fi; }
holds "the same server is green" "$(grep -c '^  memory: green$' "$OUT/same-lines")" eq 1
holds "and nothing is found on it" "$(grep -c '^  memory: FINDING' "$OUT/same-lines")" eq 0
holds "the run cut off is on record as not ended" "$(grep -c '^  memory-run .*"ended":false' "$OUT/same-lines")" eq 1
for load in quiet busy; do
  holds "100 MB more is found on the $load load" "$(grep -c "^  memory: FINDING $load most " "$OUT/more-lines")" ge 1
done
holds "and that the new album's facts waited for room" "$(grep -c '^  memory: FINDING busy: .* waited for room in ' "$OUT/more-lines")" eq 1
holds "the later such runs are ended at the wait" "$(grep -c '^  memory-run .*"cut":"at the wait"' "$OUT/more-lines")" ge 8
exit $failed
