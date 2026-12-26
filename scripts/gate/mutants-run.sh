#!/bin/sh
# The pure core's mutants, one slice of them (the Dockerfile's mutants-run stage; scripts/gate.sh's mutants step names the
# slice): its cargo-mutants shards side by side, each in place in its own copy of the tree. cargo-mutants runs no jobs in
# place, and its own copy of server/ alone loses the ../vendor, ../shared and ../web files the rules' and the domain's tests
# read (the weekly set's first run, 2026-12-12).
#
# A mutant is built as an edit is (the edits step's settings): incremental, no compile cache, no debug info. The image's
# sccache and no incremental compiling built each mutant's crate from scratch (the timing sample, 2026-12-12: 19 s a build).
# And it is run against its package's behaviour tests alone (server/tests/mutants-tests.txt) and its unit tests, the
# request walk (a scan) left out: the guards read the repository's text, never run a mutant's code, and were 78% of the
# sample's test time.
#
#   MUTANTS_SHARDS="3/12 4/12 5/12" sh scripts/gate/mutants-run.sh /app /report
#
# Into the report: each shard's and package's own output (s<n>/<package>/), and together the misses (missed.txt), every
# mutant the run tested (tested.txt), the log (mutants.log) and one status: a run's that is none of 0, 2, 3 (4: the tests
# fail unmutated), otherwise the highest (0: every mutant caught; 2: some missed; 3: some timed out).
set -u
tree=$1 report=$2
mkdir -p "$report"
export CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=1 RUSTC_WRAPPER=
# The stage's job limit (CARGO_BUILD_JOBS, the gate's GATE_JOBS) shared by the shards: builds and test threads alike.
count=$(echo $MUTANTS_SHARDS | wc -w)
per=$((${CARGO_BUILD_JOBS:-8} / count))
[ "$per" -ge 1 ] || per=1
export CARGO_BUILD_JOBS=$per NEXTEST_TEST_THREADS=$per
# A mutant's run stops at its first failure (server/.config/nextest.toml's mutants profile): one is enough to catch it.
export NEXTEST_PROFILE=mutants

# The cargo-mutants arguments that choose package $1's tests: its unit tests and each behaviour file, for its build and its
# run alike (--cargo-arg: a --cargo-test-arg reaches the run alone, and the build linked every guard, the second sample).
tests_of() {
  set -- "$1" --cargo-arg=--lib
  for name in $(awk -v p="$1" '$1 == p && $3 == "behaviour" { print $2 }' "$tree/server/tests/mutants-tests.txt"); do
    set -- "$@" --cargo-arg=--test "--cargo-arg=$name"
  done
  shift
  echo "$@"
}
# The features package $1's mutants are built with: the rules' WebAssembly exports (wasm-brake, wasm-index), compiled out of the
# server, built in, so the tests that call them as the page does run and catch their mutants, as in the pure step (tier 5's
# landing: 6 missed in two exports no test was built with; the owner, 2026-12-14).
features_of() {
  [ "$1" = rules ] && echo "--features=wasm-brake,wasm-index"
}

n=0
for shard in $MUTANTS_SHARDS; do
  n=$((n + 1))
  copy=/mutants-tree/$n
  mkdir -p /mutants-tree
  cp -a "$tree" "$copy"
  (
    cd "$copy/server" || exit 1
    for package in rules domain; do
      out=$report/s$n/$package
      mkdir -p "$out"
      # shellcheck disable=SC2046 # the test arguments, one word each
      cargo mutants --in-place --package "cratarr-$package" --test-tool nextest --no-shuffle \
        --jobserver-tasks "$per" --shard "$shard" $(tests_of "$package") $(features_of "$package") \
        --cargo-test-arg=-E "--cargo-test-arg=not test(=request::tests::the_request_walk_holds_everywhere)" \
        ${MUTANTS_ARGS:-} --output "$out" >"$out/mutants.log" 2>&1
      echo $? >"$out/status"
    done
  ) &
done
wait
status=0
: >"$report/missed.txt"
: >"$report/tested.txt"
: >"$report/mutants.log"
for out in "$report"/s*/*/; do
  out=${out%/}
  s=$(cat "$out/status" 2>/dev/null || echo 1)
  echo "== $out: status $s" >>"$report/mutants.log"
  tail -n 40 "$out/mutants.log" >>"$report/mutants.log"
  for kind in caught missed timeout unviable; do
    f=$out/mutants.out/$kind.txt
    [ -f "$f" ] || continue
    cat "$f" >>"$report/tested.txt"
    [ "$kind" = missed ] && cat "$f" >>"$report/missed.txt"
  done
  case "$s" in
    0 | 2 | 3) case "$status" in 0 | 2 | 3) [ "$s" -gt "$status" ] && status=$s ;; esac ;;
    *) status=$s ;;
  esac
done
echo "$status" >"$report/status"
