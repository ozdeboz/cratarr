// Steps by reach (reach.mjs), by hand vectors: the owner's three (docs alone reach nothing; the page alone reaches page and
// browser; rules reach page, android and the server), then each folder's. Run by the gate's plan step
// (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { ALWAYS, REACHED, TRIGGERED, changesOf, reach } from './reach.mjs';

// A server change reaches the browser suite (on the image built from it) and the desktop's health pin (shared/answers),
// the audit of 2026-12-10 (I5; the owner, by question: "Accept the 20 min").
const SERVER = ['generated', 'desktop', 'pure', 'server-tests', 'browser'];
const RULES = ['generated', 'page', 'desktop', 'android', 'pure', 'server-tests', 'browser'];

const VECTORS = [
  { what: 'docs alone reach nothing', paths: ['docs/plans.md', 'README.md', 'server/crates/privacy/README.md'], steps: [] },
  { what: "the page's owner map and import list, checked in the plan step", paths: ['page-owners.txt', 'page-imports.txt'], steps: [] },
  // Their tests (land.test.mjs) run in the plan step, which every tier runs.
  { what: 'the hooks, tested in the plan step', paths: ['scripts/hooks/pre-push', 'scripts/hooks/reference-transaction'], steps: [] },
  // The server's tests read the page's sources (AL02.6: a setting gone from the server is read nowhere on the page).
  { what: 'the page alone reaches page, browser and the server tests', paths: ['web/src/lib/Player.svelte'], steps: ['page', 'server-tests', 'browser'] },
  {
    what: 'rules reach page, android and the server',
    paths: ['server/rules/src/player.rs'],
    steps: [...RULES, 'mutants'],
  },
  { what: "the domain's code reaches its mutants", paths: ['server/crates/domain/src/arrival.rs'], steps: [...SERVER, 'mutants'] },
  { what: "the domain's tests alone do not", paths: ['server/crates/domain/tests/hold.rs'], steps: SERVER },
  { what: 'the rules crate compiles shared/ in', paths: ['shared/genres.json'], steps: RULES },
  { what: "the desktop's health pin reads shared/answers", paths: ['shared/answers/health.json'], steps: RULES },
  { what: 'the page tests alone', paths: ['web/tests/shows.test.ts'], steps: ['page', 'browser'] },
  { what: 'the shared examples the server tests read too', paths: ['web/tests/fixtures/conditions.json'], steps: ['page', 'server-tests', 'browser'] },
  // The audit of 2026-12-10 (I6): what the generated step refuses is a hand edit of what it makes.
  { what: "the page's generated types", paths: ['web/src/lib/generated/KodiConfig.ts'], steps: ['generated', 'page', 'server-tests', 'browser'] },
  {
    what: "the Android app's generated bridge",
    paths: ['android/app/src/main/java/app/cratarr/rules/cratarr_rules_ffi.kt'],
    steps: ['generated', 'android', 'server-tests'],
  },
  { what: "the Android app's sources, scanned for copies of the player's rules", paths: ['android/app/src/main/java/App.kt'], steps: ['android', 'server-tests'] },
  { what: "the Android app's tests alone", paths: ['android/app/src/test/java/AppTest.kt'], steps: ['android'] },
  { what: "what's new is compiled into the server", paths: ['docs/whats-new-0.19.md'], steps: SERVER },
  {
    what: 'docs the server tests read: the contributing guide and the spec of its tiers (OWN-1)',
    paths: ['CONTRIBUTING.md', 'docs/reference/spec/server.md'],
    steps: ['server-tests'],
  },
  { what: 'the desktop app', paths: ['desktop/main.js'], steps: ['desktop'] },
  { what: "the house rule, the desktop check's and the page build's", paths: ['web/scripts/house.cjs'], steps: ['page', 'desktop', 'browser'] },
  {
    what: "the page build's house check, the desktop check's walk of the page it ships",
    paths: ['web/scripts/check-no-house.mjs'],
    steps: ['page', 'desktop', 'browser'],
  },
  { what: "the server's crates", paths: ['server/crates/api/src/api/playing.rs'], steps: SERVER },
  { what: "the server's own tests", paths: ['server/tests/e2e.rs'], steps: SERVER },
  { what: 'the image reaches every test step', paths: ['Dockerfile'], steps: REACHED },
  { what: 'the toolchain too', paths: ['rust-toolchain.toml'], steps: REACHED },
  // The gate's own files are read by the server's gate tests (gate.rs), complexity.txt among them.
  { what: "the gate's own checks run in its plan step, and the server tests read them", paths: ['scripts/gate/plan.mjs', 'scripts/gate/reach.test.mjs'], steps: ['server-tests'] },
  { what: "the always-run checks' lists", paths: ['plan-known.txt', 'warnings.txt', 'knip.txt', 'clones.txt'], steps: [] },
  { what: 'the complexity list, read by the server tests', paths: ['complexity.txt'], steps: ['server-tests'] },
  {
    what: "the code-shape tool's tests run in the plan step, always",
    paths: ['tools/code-shape/judge.py', 'tools/code-shape/rules/moves.tsv'],
    steps: [],
  },
  { what: 'the ignore list reaches nothing', paths: ['.gitignore'], steps: [] },
  { what: 'a path the map does not know reaches every test step', paths: ['tools/new-thing/x.txt'], steps: REACHED },
  { what: 'a mixed diff, each in the gate order', paths: ['desktop/main.js', 'web/tests/x.test.ts', 'docs/x.md'], steps: ['page', 'desktop', 'browser'] },
  { what: 'no change, no step', paths: [], steps: [] },
  { what: 'the lock reaches the dependencies and the server', paths: ['server/Cargo.lock'], steps: ['deny', ...SERVER] },
  { what: "the dependencies' rules too", paths: ['server/deny.toml'], steps: ['deny', ...SERVER] },
  { what: "a crate's manifest reaches the edits timed", paths: ['server/crates/store/Cargo.toml'], steps: [...SERVER, 'edits'] },
  {
    what: 'a file moved between crates reaches the edits timed',
    paths: [{ from: 'server/crates/store/src/serve/ids.rs', to: 'server/crates/library/src/ids.rs' }],
    steps: [...SERVER, 'edits'],
  },
  {
    what: 'out of the rules crate too',
    paths: [{ from: 'server/rules/src/ids.rs', to: 'server/crates/domain/src/ids.rs' }],
    steps: [...RULES, 'edits', 'mutants'],
  },
  {
    what: 'a file moved within its crate does not',
    paths: [{ from: 'server/crates/store/src/a.rs', to: 'server/crates/store/src/serve/a.rs' }],
    steps: SERVER,
  },
];

test('a diff reaches the test steps its paths can reach', () => {
  for (const v of VECTORS) {
    assert.deepEqual(reach(v.paths), v.steps, v.what);
  }
});

test("a diff's lines, a move as its two paths", () => {
  assert.deepEqual(changesOf(['M\tweb/src/x.ts', 'R087\tserver/a.rs\tserver/b.rs', 'D\tdocs/x.md', '(no base)', '']), [
    'web/src/x.ts',
    { from: 'server/a.rs', to: 'server/b.rs' },
    'docs/x.md',
    '(no base)',
  ]);
});

test('the triggered steps are the map\'s, never the quick checks\'', () => {
  for (const step of TRIGGERED) {
    assert.ok(REACHED.includes(step) && !ALWAYS.includes(step), step);
  }
});

test('the quick checks are never the map\'s', () => {
  for (const step of ALWAYS) {
    assert.ok(!REACHED.includes(step), step);
  }
});

test("the three shrinking lists are quick checks, run whatever changed (0.20's three more gate lines)", () => {
  for (const step of ['knip', 'clones', 'warnings']) assert.ok(ALWAYS.includes(step), step);
});

// The audit of 2026-12-10 (I6): the files the server tests read are the proof stage's copies (the Dockerfile), and what the
// server compiles in is the source stage's. Each, changed, reaches the server's tests: none is carried over them.
const DOCKERFILE = readFileSync(new URL('../../Dockerfile', import.meta.url), 'utf8').replaceAll('\r\n', '\n');

/** The paths a stage's own COPY lines take from the repository (not from another stage), a glob's star as a name. */
function copiedBy(stage) {
  const body = DOCKERFILE.split(/^FROM /m).find((s) => new RegExp(`^\\S+ AS ${stage}$`, 'm').test(s.split('\n')[0]));
  assert.ok(body, stage);
  return body
    .split('\n')
    .filter((l) => l.startsWith('COPY ') && !l.startsWith('COPY --from'))
    .flatMap((l) => l.slice(5).trim().split(/\s+/).slice(0, -1))
    .map((p) => p.replace(/\/$/, '').replace('*', 'x'));
}

test('every file the proof stage copies, changed, reaches the server tests', () => {
  const copied = copiedBy('proof');
  assert.ok(copied.length > 10, copied.join(' '));
  for (const path of copied) assert.ok(reach([`${path}/x`]).includes('server-tests') || reach([path]).includes('server-tests'), path);
});

test('everything the source stage copies, changed, reaches the server tests and the browser suite', () => {
  for (const path of copiedBy('source')) {
    const steps = reach([path.includes('.') ? path : `${path}/x`]);
    assert.ok(steps.includes('server-tests') && steps.includes('browser'), `${path}: ${steps.join(', ')}`);
  }
});

// The privacy check knows the test a Red changed by the function git heads its hunk with (commit::tests_named), and git heads a
// Rust hunk so by .gitattributes' `*.rs diff=rust` alone, read in its work tree: the stage's /app. Without the file there an
// indented test is headed `mod tests {`, and its Red reads as never followed, on one machine and not on another.
test("the privacy stage heads a Rust hunk by its function, as a checkout does: it copies .gitattributes", () => {
  assert.ok(copiedBy('privacy').includes('.gitattributes'), copiedBy('privacy').join(' '));
  assert.match(readFileSync(new URL('../../.gitattributes', import.meta.url), 'utf8'), /^\*\.rs diff=rust\r?$/m);
});
