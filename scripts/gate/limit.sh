# A gate step's time limit (the dev cycle's audit, theme 12: the edits step hung 7,012 s until WSL crashed, and no step had
# a limit). Sourced by scripts/gate.sh. A step is a shell function, which `timeout` cannot run, so it runs in the
# background, watched; over its limit it is stopped with everything it started (a docker client among them, which ends its
# build) and answers 124. Not process groups: a shell without a terminal (Git Bash's among them) makes none, so the tree
# is read from `ps`.

# limit_procs: "pid ppid", one a line, whichever `ps` this is (Git Bash's prints no -o, and may lead a line with a letter).
limit_procs() {
  ps -e -o pid= -o ppid= 2>/dev/null ||
    ps -o pid,ppid 2>/dev/null | awk 'NR > 1 { print $1, $2 }' | grep . ||
    ps -e | awk 'NR > 1 { for (i = 1; i < NF; i++) if ($i ~ /^[0-9]+$/) { print $i, $(i + 1); break } }'
}

# limit_tree <pid>: the pid and everything below it, a parent before its children.
limit_tree() {
  limit_all=$(limit_procs)
  limit_walk "$1"
}
limit_walk() {
  echo "$1"
  for limit_c in $(echo "$limit_all" | awk -v p="$1" '$2 == p { print $1 }'); do
    limit_walk "$limit_c"
  done
}

# limit_stop <pid> [grace]: the pid and everything it started. On Windows each one's own tree by taskkill too, for what Windows'
# programs start themselves; then asked to end, and after `grace` seconds (2 unless named) made to.
limit_stop() {
  limit_pids=$(limit_tree "$1")
  if command -v taskkill >/dev/null 2>&1; then
    for limit_p in $limit_pids; do
      if [ -r "/proc/$limit_p/winpid" ]; then taskkill //T //F //PID "$(cat "/proc/$limit_p/winpid")" >/dev/null 2>&1; fi
    done
  fi
  # shellcheck disable=SC2086
  kill -TERM $limit_pids 2>/dev/null
  sleep "${2:-2}"
  # shellcheck disable=SC2086
  kill -KILL $limit_pids 2>/dev/null
  return 0
}

# run_limited <seconds> <command...>: the command's own status, or 124 when it ran past its limit and was stopped.
run_limited() {
  limit_s=$1
  shift
  limit_fired=$(mktemp)
  rm -f "$limit_fired"
  "$@" &
  limit_job=$!
  (
    sleep "$limit_s"
    : >"$limit_fired"
    echo "over its limit of $limit_s s: stopped" >&2
    limit_stop "$limit_job"
  ) &
  limit_dog=$!
  if wait "$limit_job"; then limit_rc=0; else limit_rc=$?; fi
  if [ -e "$limit_fired" ]; then
    wait "$limit_dog" 2>/dev/null
    limit_rc=124
  else
    # Done within its limit: the watch and its sleep go.
    limit_stop "$limit_dog" 0 >/dev/null 2>&1
    wait "$limit_dog" 2>/dev/null
  fi
  rm -f "$limit_fired"
  return "$limit_rc"
}
