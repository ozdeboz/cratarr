#!/bin/sh
# A build or a check made by hand, timed (0.20, docs/versions/0.20.md "The gate's rest"): the command run as it is, its output and
# its status its own, and a line for it in this machine's one file, which `scripts/gate/history.mjs times` reads with the gate's
# own times. The gate's steps write theirs in its notes.
#
#   scripts/timed.sh <name> <phase> <command...>
#
# The line's fields, between tabs: when it began (UTC), the machine, the name, the phase, the seconds, the exit status.
#   TIMES   the file; ~/.cratarr/times.tsv unless set
[ $# -ge 3 ] || { echo "usage: scripts/timed.sh <name> <phase> <command...>" >&2; exit 2; }
name=$1 phase=$2
shift 2
times=${TIMES:-$HOME/.cratarr/times.tsv}
when=$(date -u +%Y-%m-%dT%H:%M:%SZ)
start=$(date +%s)
"$@"
status=$?
took=$(($(date +%s) - start))
# A time that cannot be kept says so, and the work's own answer stands.
if ! { mkdir -p "$(dirname "$times")" && printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$when" "$(hostname)" "$name" "$phase" "$took" "$status" >>"$times"; } 2>/dev/null; then
  echo "timed: $name $phase took ${took}s; its time is not kept ($times cannot be written)" >&2
fi
exit "$status"
