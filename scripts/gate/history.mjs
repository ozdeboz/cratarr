// Each browser test's history with its cause (0.20's flakes tracked, the browser half; GitLab's quarantine types, Gradle's
// per-test history): read from the gate's notes, where each run of the browser steps keeps its tests' count, each failed
// test and the known failures its log matched (scripts/gate/browser.mjs, known.mjs).
//
//   node scripts/gate/history.mjs [step, browser]     each test that ever failed: its failures by cause, of the step's runs

import { execFileSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';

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
  const step = process.argv[2] ?? 'browser';
  const runs = runsOf(notesHere(), step);
  const history = historyOf(runs);
  console.log(`${step}: ${runs.length} runs, ${runs.filter((r) => r.ran).length} with their tests run, ${history.length} tests ever failed`);
  for (const h of history) {
    const causes = Object.entries(h.causes).map(([c, n]) => `${c} ${n}`).join(', ');
    console.log(`  ${h.test}: ${h.failures} of ${h.runs} (${causes})${h.flaky ? ', flaky' : ''}, last ${h.last}`);
  }
}
