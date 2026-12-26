// The gate's times held as a series (0.20's tiers and gaps and its speed held; the owner chose a series over a ratchet that
// fails): each time this run against the median of its earlier runs, from the gate notes. The one-line edits' lines
// (`  <edit> <seconds>s exit <status>[ series=<settings>]`, scripts/gate/edits.sh; each series its own) hold the clean build
// and each crate's edit; the server suite's step line (`server-tests <status> <seconds>s ...`) holds the suite. A time over
// its median by more than a quarter is a finding, not a failure: the run reports it and its note keeps it. A time with fewer
// than three earlier runs is not judged; a failed run, or a step carried from the tree before, is no time.
//
//   node scripts/gate/timing.mjs <earlier notes file> <this run's lines file>   the findings, one a line; exit 1 if any
//   node scripts/gate/timing.mjs context <a step's log>    what its line adds: `, context <seconds>s`, nothing without a build

import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

/** The steps whose own line is a time of the series. */
export const TIMED_STEPS = ['server-tests'];

/** Each time's seconds in a text of notes, in order: the edits lines that exited 0, and the timed steps' green lines run
 * here (a carried line says whence, not how long). */
export function timesOf(text) {
  const times = new Map();
  for (const line of text.split('\n')) {
    const step = line.match(/^(\S+) 0 (\d+)s (.*)$/);
    if (step && TIMED_STEPS.includes(step[1]) && !step[3].startsWith('carried')) {
      times.set(step[1], [...(times.get(step[1]) ?? []), Number(step[2])]);
      continue;
    }
    const m = line.match(/^\s+(\S+) (\d+)s exit (\d+)(?: series=(\S+))?$/);
    if (!m || m[3] !== '0') continue;
    // A line naming its settings is a series of its own: times under other settings never meet in one median.
    const key = m[4] ? `${m[1]} (${m[4]})` : m[1];
    times.set(key, [...(times.get(key) ?? []), Number(m[2])]);
  }
  return times;
}

/** The seconds the image builds in a step's log took to send their context, together (`transferring context: 45.15MB 0.5s
 * done`, as BuildKit says it plain), or null where it built none: kept in the step's line, apart from what the build did. */
export function contextOf(log) {
  const sent = [...log.matchAll(/ transferring context: \S+(?: ([\d.]+)s)? done$/gm)];
  return sent.length ? Math.round(sent.reduce((all, m) => all + Number(m[1] ?? 0), 0) * 10) / 10 : null;
}

/** The middle of `xs`, the mean of the two middle ones for an even count. */
export function median(xs) {
  const sorted = [...xs].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
}

/** This run's times over their median of earlier runs by more than `factor`, each `<name>: <s>s, its median <m>s`. */
export function slower(past, now, factor = 1.25, least = 3) {
  const found = [];
  for (const [edit, seconds] of now) {
    const earlier = past.get(edit) ?? [];
    if (earlier.length < least) continue;
    const middle = median(earlier);
    const latest = seconds[seconds.length - 1];
    if (latest > middle * factor) found.push(`${edit}: ${latest}s, its median ${middle}s`);
  }
  return found;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  if (process.argv[2] === 'context') {
    const sent = contextOf(readFileSync(process.argv[3], 'utf8'));
    process.stdout.write(sent === null ? '' : `, context ${sent}s`);
    process.exit(0);
  }
  const found = slower(timesOf(readFileSync(process.argv[2], 'utf8')), timesOf(readFileSync(process.argv[3], 'utf8')));
  for (const f of found) console.log(f);
  process.exitCode = found.length ? 1 : 0;
}
