#!/bin/sh
# The mover's dry run (docs/versions/0.20.md, "One landing": dry runs on a copy until the build and every suite pass), as
# one command: the base commit's tree archived into a folder of its own, moved there by the mover with the plan's
# tables, the gate's lists followed by the mover's own steps (its `gate` lines: moves keep every list), and the lists'
# checks run on the moved tree, so a list the move broke fails the dry run. Retires with the mover after 0.20.
#
#   tools/code-shape/dry-run.sh --mover <binary> --base <commit> --index <index.scip> --tables <folder> --out <folder>
#                               [--b1a] [--check '<command> {root}'] [--no-scores] [--clones '<command>']
#                               [--complexity <server.json>] [-- <mover args>]
#
# --tables: the code-shape tool's tables, each of them there (one with nothing to say holds its header alone; one missing is
# refused by its name before anything runs): target-units.tsv, renames.tsv, places.tsv, new-crates.tsv, lifts.tsv,
# lifts-calls.tsv, traits.tsv, trait-uses.tsv and test-moves.tsv, as shape.py's run writes them for B1a and in b0/; the
# spec is the base's docs/reference/spec/server.md. With --b1a the folder's handles.tsv too (the plan tool's, shape.py's
# run's), which B1a's hold reads: a folder without it is refused before anything runs. Arguments after `--` go to the
# mover as given (another table).
# --out: a folder not there yet, made to hold the tree, the mover's report (mover.txt) and each step's log. --b1a and
# --check go to the mover. --clones: the command writing jscpd's report into the tree's .gate/clones, run from the tree's
# root (the gate's clones step's, the default). --complexity: Clippy's cognitive_complexity report of the base (the
# gate's .gate/complexity/server.json there), by which the mover places a cut file's listed closure by its line.
# --no-scores: the ratchet's check left to the gate's steps, as it needs Clippy's read of the moved tree; without it the
# moved tree is committed in a repository of its own and the gate's ratchet step runs there.
#
# One line per step, its name and its exit status; the dry run answers the first status that is not 0. A step the mover's
# failure leaves unrun is not said.
set -u

usage() {
  echo "dry-run.sh --mover <binary> --base <commit> --index <index.scip> --tables <folder> --out <folder> [--b1a]" >&2
  echo "           [--check '<command> {root}'] [--no-scores] [--clones '<command>'] [--complexity <server.json>]" >&2
  echo "           [-- <mover args>]" >&2
  exit 2
}
mover= base= index= tables= out= check= b1a= scores=1 complexity=
clones='cd web && corepack pnpm install --frozen-lockfile && corepack pnpm -s clones'
while [ $# -gt 0 ]; do
  case "$1" in
  --mover | --base | --index | --tables | --out | --check | --clones | --complexity)
    [ $# -ge 2 ] || usage
    case "$1" in
    --mover) mover=$2 ;;
    --base) base=$2 ;;
    --index) index=$2 ;;
    --tables) tables=$2 ;;
    --out) out=$2 ;;
    --check) check=$2 ;;
    --clones) clones=$2 ;;
    --complexity) complexity=$2 ;;
    esac
    shift 2
    ;;
  --b1a) b1a=1 && shift ;;
  --no-scores) scores= && shift ;;
  --) shift && break ;;
  *) usage ;;
  esac
done
[ -n "$mover" ] && [ -n "$base" ] && [ -n "$index" ] && [ -n "$tables" ] && [ -n "$out" ] || usage
if [ -e "$out" ]; then echo "$out: there already; the dry run makes its own" >&2 && exit 2; fi
# The plan's tables, each by its flag and its file's name: a table left out would change the move without a word.
plan_tables='renames:renames places:places crates:new-crates lifts:lifts lifts-calls:lifts-calls traits:traits
trait-uses:trait-uses test-moves:test-moves'
lacking=
for pair in plan:target-units $plan_tables; do
  if [ ! -f "$tables/${pair#*:}.tsv" ]; then echo "$tables/${pair#*:}.tsv: not there; the mover reads the plan by it (shape.py's run writes it)" >&2 && lacking=1; fi
done
[ -z "$lacking" ] || exit 2
# B1a holds each handle-bound method back by the handles table; without it every one would move.
if [ -n "$b1a" ] && [ ! -f "$tables/handles.tsv" ]; then
  echo "$tables/handles.tsv: not there; B1a holds the handle-bound methods by it (shape.py's run writes it)" >&2 && exit 2
fi

# A folder as the tools read it: on Git for Windows the drive form (C:/…), as scripts/gate.sh reads its repository.
here() { case "$(uname -s)" in MINGW* | MSYS* | CYGWIN*) pwd -W ;; *) pwd ;; esac; }
REPO=$(cd "$(dirname "$0")/../.." && here)
mkdir -p "$out/tree" && out=$(cd "$out" && here) || exit 2
tree=$out/tree
TAB=$(printf '\t')
status=0
said() {
  printf '%s\t%s\n' "$1" "$2"
  if [ "$status" = 0 ] && [ "$2" != 0 ] && [ "$2" != skipped ]; then status=$2; fi
}

# (1) The base, as committed: nothing of a working tree in it. Extracted from inside the tree, as GNU tar reads `C:` in a
# path as a host.
git -C "$REPO" archive -o "$out/base.tar" "$base" && (cd "$tree" && tar -xf ../base.tar)
said archive $?
[ "$status" = 0 ] || exit "$status"

# (2) The mover, with the plan's tables; its report kept for the steps after.
report=$tree/.gate/clones/jscpd-report.json
plan=$tables/target-units.tsv
set -- --root "$tree/server" --index "$index" --plan "$plan" --spec "$tree/docs/reference/spec/server.md" "$@"
for pair in $plan_tables; do
  set -- "$@" "--${pair%%:*}" "$tables/${pair#*:}.tsv"
done
if [ -n "$b1a" ]; then set -- "$@" --b1a --handles "$tables/handles.tsv"; fi
if [ -n "$check" ]; then set -- "$@" --check "$check"; fi
if [ -n "$complexity" ]; then set -- "$@" --complexity-report "$complexity"; fi
"$mover" "$@" --prefix server --clones-report "$report" >"$out/mover.txt" 2>"$out/mover.log"
said mover $?
[ "$status" = 0 ] || exit "$status"

# (3) jscpd's report of the moved tree, which a split's pairs are measured by and the clone check reads.
(cd "$tree" && sh -c "$clones") >"$out/jscpd.log" 2>&1
said jscpd $?

# (4) The mover's gate lines, each a list step's arguments after node, run from the tree's root.
grep "^gate$TAB" "$out/mover.txt" | cut -f2- >"$out/gate-steps.tsv"
n=0
while IFS= read -r line; do
  n=$((n + 1))
  was=$IFS && IFS=$TAB && set -f && set -- $line && set +f && IFS=$was
  (cd "$tree" && node "$@") >"$out/step-$n.log" 2>&1 </dev/null
  said "list: ${1##*/} $2 $3" $?
done <"$out/gate-steps.tsv"

# (5) The lists' own checks on the moved tree.
(cd "$tree" && node scripts/gate/lists.mjs check clones .gate/clones/jscpd-report.json clones.txt) >"$out/clones-check.log" 2>&1
said "check: clones" $?
if [ -n "$scores" ]; then
  (cd "$tree" && git init -q && git add -A && git -c user.name=dry-run -c user.email=dry-run@invalid commit -q -m 'The dry run' &&
    sh scripts/gate.sh steps ratchet) >"$out/ratchet.log" 2>&1
  said "check: ratchet" $?
else
  said "check: ratchet" skipped
fi
exit "$status"
