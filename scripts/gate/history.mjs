// Each browser test's history with its cause (0.20's flakes tracked, the browser half; GitLab's quarantine types, Gradle's
// per-test history): read from the gate's notes, where each run of the browser steps keeps its tests' count, each failed
// test and the known failures its log matched (scripts/gate/browser.mjs, known.mjs).
// And each step's times (0.20's gate's rest): a row for each step on each machine, from the same notes, this machine's own
// (refs/notes/gate) and those fetched from another (refs/notes/gate-<name>), and for the work done by hand, from the files
// scripts/timed.sh writes.
//
//   node scripts/gate/history.mjs [step, browser]     each test that ever failed: its failures by cause, of the step's runs
//   node scripts/gate/history.mjs times [<file>...]   each step's runs, median and latest by machine, `slow` where the latest
//                                                     is over its median as the gate judges it (scripts/gate/timing.mjs); with
//                                                     this machine's file of work done by hand, and any named (another's)

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { homedir, hostname } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { median, slower, timesOf } from './timing.mjs';

const HEAD = /^\S+ (\d{4}-\d\d-\d\dT[\d:]+Z) ([0-9a-f]{7,40})$/;
const STEP = /^(\S+) \d+ \d+s\b/;

/** The runs of `step` in a set of notes (each `{ tree, text }`): each `{ at, sha, tree, ran, failed, cause }`, oldest first.
 *  `ran`: its tests ran; `failed`: the tests that failed; `cause`: the known failure's, or the setup's environment, else null. */
export function runsOf(notes, step) {
  const runs = [];
  for (const { tree, text } of notes) {
    let head = null;
    let run = null;
    for (const line of text.replaceAll('\r\n', '\n').split('\n')) {
      const h = line.match(HEAD);
      const s = line.match(STEP);
      if (h) head = { at: h[1], sha: h[2] };
      if (h || s) run = null;
      if (s && s[1] === step && head) runs.push((run = { ...head, tree, ran: false, failed: [], cause: null }));
      if (!run || !line.startsWith('  ')) continue;
      const l = line.trim();
      if (l.startsWith('tests ')) run.ran = true;
      else if (l.startsWith('failed ')) run.failed.push(l.slice('failed '.length));
      else if (l.startsWith('setup failed')) run.cause = 'environment';
      else if (l.startsWith('known ')) run.cause = l.split(' ')[2].replace(/:$/, '');
    }
  }
  return runs.sort((a, b) => (a.at < b.at ? -1 : a.at > b.at ? 1 : 0));
}

/** Each test that failed in `runs`: `{ test, runs, failures, causes, flaky, last }`, the most failed first. A failure's cause
 *  is its run's (a known failure's), else unknown; a test failed and passed on one tree is flaky. */
export function historyOf(runs) {
  const ran = runs.filter((r) => r.ran);
  const tests = [...new Set(ran.flatMap((r) => r.failed))];
  return tests
    .map((test) => {
      const failedIn = ran.filter((r) => r.failed.includes(test));
      const causes = {};
      for (const r of failedIn) causes[r.cause ?? 'unknown'] = (causes[r.cause ?? 'unknown'] ?? 0) + 1;
      const flaky = failedIn.some((f) => ran.some((r) => r.tree === f.tree && !r.failed.includes(test)));
      return { test, runs: ran.length, failures: failedIn.length, causes, flaky, last: failedIn[failedIn.length - 1].at };
    })
    .sort((a, b) => b.failures - a.failures || (a.test < b.test ? -1 : 1));
}

/** The times of the work done by hand, from the text of a file scripts/timed.sh writes: a line each, its fields between tabs
 *  (when, machine, name, phase, seconds, exit). A failed run is no time; a line of another shape is passed over. */
export function byHand(text) {
  const times = [];
  for (const line of text.split('\n')) {
    const [at, machine, name, phase, seconds, exit] = line.trimEnd().split('\t');
    if (exit !== '0' || !(Number(seconds) >= 0)) continue;
    times.push({ name: `${name} ${phase}`.trim(), seconds: Number(seconds), machine, at, crates: null, most: null });
  }
  return times;
}

/** Each series of `times`, a step or a piece of work on one machine, by name and then machine: its runs, their median, the
 *  latest with when, its crates and its most memory, and whether that one is over the median of those before it (`slow`). */
export function seriesOf(times) {
  const series = new Map();
  for (const t of times) {
    const key = `${t.name}\t${t.machine}`;
    series.set(key, [...(series.get(key) ?? []), t]);
  }
  const by = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
  return [...series.values()]
    .map((all) => {
      const sorted = all.sort((a, b) => by(a.at ?? '', b.at ?? ''));
      const { name, machine, seconds: latest, at, crates, most } = sorted.at(-1);
      const slow = slower(sorted.slice(0, -1), sorted.slice(-1)).length > 0;
      return { name, machine, runs: sorted.length, median: median(sorted.map((t) => t.seconds)), latest, at, crates, most, slow };
    })
    .sort((a, b) => by(a.name, b.name) || by(a.machine ?? '', b.machine ?? ''));
}

/** Every time kept: the notes' of every machine here, and the work done by hand's of `files`. */
function timesHere(files) {
  const git = (...args) => execFileSync('git', args, { encoding: 'utf8', maxBuffer: 1 << 28 });
  const refs = git('for-each-ref', '--format=%(refname)', 'refs/notes/gate', 'refs/notes/gate-*').split('\n').filter(Boolean);
  const notes = refs.flatMap((ref) => {
    // A run made before the machine was written is this machine's in its own notes, the other's in those named for it.
    const machine = ref === 'refs/notes/gate' ? hostname() : ref.slice('refs/notes/gate-'.length);
    const blobs = git('notes', `--ref=${ref}`, 'list').split('\n').filter(Boolean).map((l) => l.split(' ')[0]);
    return blobs.flatMap((blob) => timesOf(git('cat-file', '-p', blob), machine));
  });
  return [...notes, ...files.flatMap((file) => byHand(readFileSync(file, 'utf8')))];
}

/** The series as a table, its columns as wide as their widest cell. */
function table(series) {
  const rows = series.map((s) => [s.name, s.machine ?? '', s.runs, `${s.median}s`, `${s.latest}s`, s.at ?? '', s.crates ?? '', s.most ?? '', s.slow ? 'slow' : ''].map(String));
  const all = [['step', 'machine', 'runs', 'median', 'latest', 'when', 'crates', 'most MB', ''], ...rows];
  const widths = all[0].map((_, i) => Math.max(...all.map((row) => row[i].length)));
  return all.map((row) => row.map((cell, i) => cell.padEnd(widths[i])).join('  ').trimEnd());
}

/** The gate's notes in this repository: each tree's text. */
function notesHere() {
  const git = (...args) => execFileSync('git', args, { encoding: 'utf8', maxBuffer: 1 << 28 });
  return git('notes', '--ref=gate', 'list')
    .split('\n')
    .filter(Boolean)
    .map((l) => l.split(' ')[1])
    .map((tree) => ({ tree, text: git('notes', '--ref=gate', 'show', tree) }));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  if (process.argv[2] === 'times') {
    const own = process.env.TIMES || join(homedir(), '.cratarr', 'times.tsv');
    const files = [...new Set([...(existsSync(own) ? [own] : []), ...process.argv.slice(3)])];
    for (const line of table(seriesOf(timesHere(files)))) console.log(line);
    process.exit(0);
  }
  const step = process.argv[2] ?? 'browser';
  const runs = runsOf(notesHere(), step);
  const history = historyOf(runs);
  console.log(`${step}: ${runs.length} runs, ${runs.filter((r) => r.ran).length} with their tests run, ${history.length} tests ever failed`);
  for (const h of history) {
    const causes = Object.entries(h.causes).map(([c, n]) => `${c} ${n}`).join(', ');
    console.log(`  ${h.test}: ${h.failures} of ${h.runs} (${causes})${h.flaky ? ', flaky' : ''}, last ${h.last}`);
  }
}
