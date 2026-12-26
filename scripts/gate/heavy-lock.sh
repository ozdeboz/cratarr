# One machine, one heavy job (the dev cycle's audit, theme 9): a gate, a proof run, an image build. Sourced by
# scripts/gate.sh and by any script that runs one. The lock is a file at a lasting path (not a temporary folder, which the
# system empties); it names its holder's process, and a holder that is gone loses it (a stopped run's lock once held every
# other job back for about 6 h).
#
#   HEAVY_LOCK   the lock's file; ~/.cratarr/heavy.lock unless set
#   HEAVY_POLL   seconds between looks while waiting; 10 unless set

heavy_path() { echo "${HEAVY_LOCK:-$HOME/.cratarr/heavy.lock}"; }

# heavy_holder: the lock's holder as its file says it ("pid=<pid> <what>"), empty when free.
heavy_holder() { cat "$(heavy_path)" 2>/dev/null; }

# heavy_alive <pid>: whether that process still runs. A shell's own pid (Git Bash's included, where they are not
# Windows' numbers) answers kill -0.
heavy_alive() { [ -n "$1" ] && kill -0 "$1" 2>/dev/null; }

# heavy_take <what> [wait]: the lock for this shell, named <what>; waiting up to <wait> seconds (7,200 unless named) for a
# holder that runs. A holder that is gone is taken over, saying so. 0 when taken; 1, with who holds it, when not.
heavy_take() {
  heavy_what=$1
  heavy_wait=${2:-7200}
  heavy_file=$(heavy_path)
  mkdir -p "$(dirname "$heavy_file")" || return 1
  heavy_waited=0
  while :; do
    if (set -C && echo "pid=$$ $heavy_what" >"$heavy_file") 2>/dev/null; then
      return 0
    fi
    heavy_by=$(heavy_holder)
    # Freed between the two looks: try again at once.
    if [ -z "$heavy_by" ] && [ ! -e "$heavy_file" ]; then continue; fi
    heavy_pid=$(echo "$heavy_by" | sed -n 's/^pid=\([0-9][0-9]*\).*/\1/p')
    # A holder that names no process (an older script's line) cannot be judged, so it is waited for.
    if [ -n "$heavy_by" ] && [ -n "$heavy_pid" ] && ! heavy_alive "$heavy_pid"; then
      echo "heavy lock: its holder is gone (${heavy_by#pid=* }, pid $heavy_pid): taken over" >&2
      # Removed only while it still names the gone holder, so two that find it gone do not both take it.
      if [ "$(heavy_holder)" = "$heavy_by" ]; then rm -f "$heavy_file"; fi
      continue
    fi
    if [ "$heavy_waited" -ge "$heavy_wait" ]; then
      echo "heavy lock: held by ${heavy_by#pid=* } (pid $heavy_pid) after ${heavy_waited}s" >&2
      return 1
    fi
    sleep "${HEAVY_POLL:-10}"
    heavy_waited=$((heavy_waited + ${HEAVY_POLL:-10}))
  done
}

# heavy_free: the lock, only while this shell holds it.
heavy_free() {
  case $(heavy_holder) in
    "pid=$$ "*) rm -f "$(heavy_path)" ;;
  esac
  return 0
}
