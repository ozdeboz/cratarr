// The gate's times held as a series (0.20's tiers and gaps, its speed held and the gate's rest; the owner chose a series over a
// ratchet that fails): each time of this run against the median of its earlier runs on the same machine, from the gate notes. A
// time is a step's green line (`server-tests 0 232s 3 crates compiled, context 3.6s, on <machine>, most 5120 MB`), or a one-line
// edit's (`  <edit> <seconds>s exit 0[ series=<settings>]`, scripts/gate/edits.sh; each series its own), which hold the clean
// build and each crate's edit. A time over its median by more than a quarter is a finding, not a failure: the run reports it and
// its note keeps it. A time with fewer than three earlier runs is not judged; a failed run, or a step carried from the tree
// before, is no time.
//
//   node scripts/gate/timing.mjs <earlier notes file> <this run's lines file>   the findings, one a line; exit 1 if any
//   node scripts/gate/timing.mjs extras <a step's log> [<the most memory's file>]
//                                what its line adds: `, context <seconds>s` where it built an image, `, on <machine>`, and
//                                `, most <MB> MB` in use on the machine meanwhile (scripts/gate/most.sh) where that was read

import { existsSync, readFileSync } from 'node:fs';
import { hostname } from 'node:os';
import { pathToFileURL } from 'node:url';

/** The steps whose work is the commits or the runs they are given: their times are kept, and hold no median. */
const BY_RANGE = ['red', 'mutants', 'memory'];
/** Over its median by less than this is no finding (s): a step of two seconds taking four says nothing. */
const LEAST_OVER_S = 10;

/** A run's first line: its mode, its time and its commit. */
const HEAD = /^\S+ (\d{4}-\d\d-\d\dT[\d:]+Z) [0-9a-f]{3,40}$/;

/** Each time in a text of notes, in order: `{ name, seconds, machine, at, crates, most }`, the last two null where its line does
 *  not say. One run is one machine's, so an edit's line takes it from the run's steps; `here` names those of a run that says none
 *  (a note made before the machine was written), and `at` is null before a run's first line. */
export function timesOf(text, here = null) {
  const times = [];
  let at = null;
  let run = [];
  const end = () => {
    const machine = run.find((t) => t.machine)?.machine ?? here;
    times.push(...run.map((t) => ({ ...t, machine })));
    run = [];
  };
  for (const line of text.replaceAll('\r\n', '\n').split('\n')) {
    const head = line.match(HEAD);
    if (head) {
      end();
      at = head[1];
      continue;
    }
    const step = line.match(/^(\S+) 0 (\d+)s (?!carried)(.*)$/);
    if (step) {
      const said = (pattern) => step[3].match(pattern)?.[1] ?? null;
      const number = (n) => (n === null ? null : Number(n));
      const [crates, most] = [number(said(/^(\d+) crates compiled/)), number(said(/, most (\d+) MB/))];
      run.push({ name: step[1], seconds: Number(step[2]), machine: said(/, on ([^,\s]+)/), at, crates, most });
      continue;
    }
    const edit = line.match(/^\s+(\S+) (\d+)s exit 0(?: series=(\S+))?$/);
    // A line naming its settings is a series of its own: times under other settings never meet in one median.
    if (edit) run.push({ name: edit[3] ? `${edit[1]} (${edit[3]})` : edit[1], seconds: Number(edit[2]), machine: null, at, crates: null, most: null });
  }
  end();
  return times;
}

/** The seconds the image builds in a step's log took to send their context, together (`transferring context: 45.15MB 0.5s
 * done`, as BuildKit says it plain), or null where it built none: kept in the step's line, apart from what the build did. */
export function contextOf(log) {
  const sent = [...log.matchAll(/ transferring context: \S+(?: ([\d.]+)s)? done$/gm)];
  return sent.length ? Math.round(sent.reduce((all, m) => all + Number(m[1] ?? 0), 0) * 10) / 10 : null;
}

/** What a step's line says beside its answer, its seconds and its crates: from its log, the machine's name and the most memory's
 *  file as read (empty where the system does not say). */
export function extrasOf({ log, machine, most }) {
  const sent = contextOf(log);
  const mb = most.trim();
  return `${sent === null ? '' : `, context ${sent}s`}, on ${machine}${mb ? `, most ${mb} MB` : ''}`;
}

/** The middle of `xs`, the mean of the two middle ones for an even count. */
export function median(xs) {
  const sorted = [...xs].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
}

/** The earlier runs of a time on its own machine. */
const before = (past, t) => past.filter((p) => p.name === t.name && p.machine === t.machine);

/** This run's times over the median of their own machine's earlier runs by more than `factor`, each `<name>: <s>s, its median
 *  <m>s`, and where it compiled more than twice its median of crates and ten more, `; <n> crates compiled, its median <m>`. */
export function slower(past, now, factor = 1.25, least = 3) {
  const found = [];
  for (const t of new Map(now.map((t) => [t.name, t])).values()) {
    const earlier = before(past, t);
    if (earlier.length < least || BY_RANGE.includes(t.name)) continue;
    const middle = median(earlier.map((p) => p.seconds));
    if (t.seconds <= middle * factor || t.seconds - middle <= LEAST_OVER_S) continue;
    const crates = median(earlier.map((p) => p.crates ?? 0));
    const more = t.crates > crates * 2 && t.crates - crates > 10 ? `; ${t.crates} crates compiled, its median ${crates}` : '';
    found.push(`${t.name}: ${t.seconds}s, its median ${middle}s${more}`);
  }
  return found;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const read = (file) => readFileSync(file, 'utf8');
  if (process.argv[2] === 'extras') {
    const [log, most] = process.argv.slice(3);
    process.stdout.write(extrasOf({ log: read(log), machine: hostname(), most: most && existsSync(most) ? read(most) : '' }));
    process.exit(0);
  }
  // The notes a gate reads are its own machine's (another's are fetched under a name of their own).
  const found = slower(timesOf(read(process.argv[2]), hostname()), timesOf(read(process.argv[3]), hostname()));
  for (const f of found) console.log(f);
  process.exitCode = found.length ? 1 : 0;
}
