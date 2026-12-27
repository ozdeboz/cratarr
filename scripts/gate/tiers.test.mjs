// The gate's tiers and its proof (tiers.mjs), by hand vectors. Run by the gate's plan step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { ALWAYS, REACHED, TRIGGERED } from './reach.mjs';
import { SCHEDULED, STEPS, TIERS, carried, ranInLastProof, required, results, unproven, READS_PROSE, waitsFor } from './tiers.mjs';

test('check is the quick checks and what the diff reaches', () => {
  assert.deepEqual(required('check', ['docs/plans.md']), ALWAYS);
  assert.deepEqual(required('check', ['web/src/lib/Player.svelte']), [...ALWAYS, 'page', 'server-tests', 'browser']);
});

const LANDING = [...ALWAYS, ...REACHED.filter((step) => !TRIGGERED.includes(step)), 'routes', 'red'];

test('landing is every step a merge needs, the triggered ones where reached', () => {
  assert.deepEqual(required('landing', ['docs/plans.md']), LANDING);
  assert.deepEqual(required('landing', []), LANDING);
  const withDeny = required('landing', ['server/Cargo.lock']);
  assert.ok(withDeny.includes('deny') && !withDeny.includes('edits'), 'the lock reaches deny');
  const withEdits = required('landing', [{ from: 'server/crates/store/src/a.rs', to: 'server/crates/library/src/a.rs' }]);
  assert.ok(withEdits.includes('edits') && !withEdits.includes('deny'), 'a move between crates reaches the edits');
});

test('release is landing with the candidate, the rehearsal and the memory step', () => {
  assert.deepEqual(required('release', ['docs/plans.md']), [...LANDING, 'candidate', 'rehearsal', 'memory']);
});

test('the weekly set is no tier: it proves nothing and blocks nothing', () => {
  assert.deepEqual(SCHEDULED, ['deny', 'edits', 'contract', 'coverage']);
  for (const step of SCHEDULED) assert.ok(STEPS.includes(step), step);
  assert.throws(() => required('scheduled', []), /scheduled/);
});

test('an unknown tier requires nothing it could pass by', () => {
  assert.throws(() => required('fast', []), /fast/);
  assert.deepEqual(TIERS, ['check', 'landing', 'release']);
});

const NOTE = [
  'check 2026-12-08T17:00:00Z',
  'versions 0 1s 0 crates compiled',
  'page 1 40s 0 crates compiled',
  'check: failed',
  'steps 2026-12-08T17:10:00Z',
  'page 0 38s 0 crates compiled',
  'red: no Red-Test trailer, no red run',
  'browser 0 120s 0 crates compiled',
  '',
].join('\n');

test("a note's latest result of each step counts", () => {
  assert.deepEqual(
    results(NOTE),
    new Map([
      ['versions', 0],
      ['page', 0],
      ['browser', 0],
    ]),
  );
  assert.deepEqual(results(''), new Map());
});

test('a step is proven by its latest result alone', () => {
  const latest = results(NOTE);
  assert.deepEqual(unproven(['versions', 'page', 'browser'], latest), []);
  assert.deepEqual(unproven(['versions', 'page', 'deny'], latest), ['deny']);
  assert.deepEqual(unproven(['page'], new Map([['page', 1]])), ['page']);
});

const BASE = ['landing 2026-12-08T20:00:00Z abc', 'page 0 40s 0 crates compiled', 'browser 1 200s 0 crates compiled',
  'android 0 300s 0 crates compiled', 'pure 0 60s 0 crates compiled', 'server-tests 0 900s 0 crates compiled',
  'image 0 400s 0 crates compiled', 'versions 0 1s 0 crates compiled', 'red 0 100s 0 crates compiled', ''].join('\n');

test('a fix carries the green steps it cannot reach, and only those', () => {
  // A page fix: the page, the browser and the server tests (they read its sources) are reached; Android and the pure core
  // are carried where they were green.
  assert.deepEqual(carried('landing', ['web/src/lib/Player.svelte'], BASE), ['android', 'pure']);
  // A server fix reaches the server's steps and the browser suite; the page's green carries (the audit of 2026-12-10, I5).
  assert.deepEqual(carried('landing', ['server/crates/api/src/lib.rs'], BASE), ['page', 'android']);
  const green = BASE.replace('browser 1 ', 'browser 0 ');
  assert.deepEqual(carried('landing', ['server/crates/api/src/lib.rs'], green), ['page', 'android']);
});

test('the quick checks, the red run and what is built of the whole tree are never carried', () => {
  const steps = carried('release', ['docs/plans.md'], `${BASE}\nrehearsal 0 900s\nmemory 0 5000s`);
  for (const never of ['versions', 'red', 'image', 'candidate', 'rehearsal', 'memory']) assert.ok(!steps.includes(never), never);
  assert.deepEqual(carried('landing', ['web/src/x.ts'], ''), [], 'nothing green before, nothing carried');
});

test("the route checks (0.20's gate, the owner 2026-12-12): the callers in every tier, the coverage in landing, never carried", () => {
  assert.ok(ALWAYS.includes('callers'), 'the callers read the code alone: a quick check');
  assert.ok(!required('check', ['web/src/lib/Player.svelte']).includes('routes'), 'the coverage needs the whole test runs');
  assert.ok(required('landing', ['docs/plans.md']).includes('routes'));
  const base = ['routes 0 3s', 'callers 0 1s', 'server-tests 0 900s', 'browser 0 1200s'].join('\n');
  const kept = carried('landing', ['docs/plans.md'], base);
  assert.ok(!kept.includes('routes') && !kept.includes('callers'), 'each tree its own');
});

test("every step the tiers know has its branch in the gate's run, so none is required that nothing runs", () => {
  const gate = readFileSync(new URL('../gate.sh', import.meta.url), 'utf8');
  const branches = new Set([...gate.matchAll(/^ {4}([a-z-]+)\) step /gm)].map((m) => m[1]));
  for (const step of STEPS) assert.ok(branches.has(step), step);
});

// The browser and the routes in every proof (0.20's gate after the week of 2026-12-15, the owner 2026-12-19): each proving
// machine runs them itself, and no proof leaves them to another machine, an earlier run or the tree before.
test('the browser suite is never carried from the tree before: each proof runs it', () => {
  const green = BASE.replace('browser 1 ', 'browser 0 ');
  assert.ok(!carried('landing', ['docs/plans.md'], green).includes('browser'), 'prose alone');
  const android = carried('release', ['android/app/build.gradle.kts'], green);
  assert.ok(!android.includes('browser'), 'a diff the suite does not read');
});

test("a landing's browser and routes count only where they passed in its own run, never carried nor run apart", () => {
  const proof = (mode, lines) => [`${mode} 2026-12-20T01:00:00Z abc`, ...lines].join('\n');
  const both = ['browser 0 900s 0 crates compiled', 'routes 0 3s'];
  assert.deepEqual(ranInLastProof(proof('landing', both), ['browser', 'routes']), []);
  assert.deepEqual(ranInLastProof(proof('release', both), ['browser', 'routes']), []);
  // Green only in a run of the steps alone (here or on another machine, its note fetched): not this proof's.
  const apart = [proof('landing', ['browser 1 900s 0 crates compiled', 'routes 1 3s']), proof('steps', both)].join('\n');
  assert.deepEqual(ranInLastProof(apart, ['browser', 'routes']), ['browser', 'routes']);
  // Carried into the proof from the tree before: not run in it.
  const carriedIn = proof('landing', ['browser 0 0s carried from tree 1234abc', 'routes 0 3s']);
  assert.deepEqual(ranInLastProof(carriedIn, ['browser', 'routes']), ['browser']);
  // An earlier proof's green, then a later proof without them: the later one counts.
  const later = [proof('landing', both), proof('landing', ['page 0 40s'])].join('\n');
  assert.deepEqual(ranInLastProof(later, ['browser', 'routes']), ['browser', 'routes']);
  assert.deepEqual(ranInLastProof('', ['browser', 'routes']), ['browser', 'routes'], 'no proof at all');
});

test("gate.sh: a proof runs the browser and routes even when green, and proven asks for them in its run", () => {
  const gate = readFileSync(new URL('../gate.sh', import.meta.url), 'utf8');
  assert.match(gate, /landing \| release\) wanted="\$wanted browser routes"/, 'a proof runs both whatever the note holds');
  const tiers = readFileSync(new URL('./tiers.mjs', import.meta.url), 'utf8');
  assert.match(tiers, /ranInLastProof\(note, \['browser', 'routes'\]\)/, "unproven's answer for landing and release");
});

// Secrets, the commits' form and what is private, a step each (the owner, 2026-12-26): the first two answer on any machine, the third
// where the list of names is. A step that isn't this machine's says so and is no result.
test('secrets, the commit rules and privacy are three quick checks, each reading prose too', () => {
  for (const step of ['secrets', 'commits', 'privacy']) {
    assert.ok(ALWAYS.includes(step), step);
    assert.ok(READS_PROSE.includes(step), step);
  }
});

test("a step that isn't this machine's is no green: a check goes on without it, a landing and a release never", () => {
  const latest = results('secrets 0 9s\ncommits 0 4s\nprivacy not here: this machine holds no list of names\nplan 0 40s');
  assert.deepEqual([...latest.keys()], ['secrets', 'commits', 'plan']);
  const left = unproven(['secrets', 'commits', 'privacy', 'plan'], latest);
  assert.deepEqual(left, ['privacy']);
  assert.deepEqual(waitsFor('check', left, ['privacy']), []);
  assert.deepEqual(waitsFor('check', ['privacy', 'page'], ['privacy']), ['page']);
  for (const tier of ['landing', 'release']) assert.deepEqual(waitsFor(tier, left, ['privacy']), ['privacy'], tier);
});
