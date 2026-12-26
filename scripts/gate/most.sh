# The most memory in use while something runs (0.20, docs/versions/0.20.md "The gate's rest"). Sourced by scripts/gate.sh.
# The gate holds the machine's one heavy job, so what is in use meanwhile is the step's and what the machine had anyway: an
# image build's, which the docker daemon runs, is seen by no count of the shell's own children.

# most_watch <file>: the most memory in use on the machine (MB) since it began, kept in <file>, read every MOST_POLL seconds
# (5 unless set) until it is stopped or the shell that began it is gone. A system without /proc/meminfo leaves no file.
most_watch() {
  most_info=${MOST_INFO:-/proc/meminfo}
  most_top=0
  while [ -r "$most_info" ] && kill -0 "$$" 2>/dev/null; do
    # What is free as Linux counts it, its caches free too; Git Bash says the free alone.
    most_now=$(awk '/^MemTotal:/ { t = $2 } /^MemFree:/ { f = $2 } /^MemAvailable:/ { a = $2 } END { print int((t - (a ? a : f)) / 1024) }' "$most_info")
    if [ "${most_now:-0}" -gt "$most_top" ]; then
      most_top=$most_now
      echo "$most_top" >"$1"
    fi
    sleep "${MOST_POLL:-5}"
  done
}
