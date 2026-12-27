// The red run's plan (red.mjs), by hand vectors: each kind of Red-Test value, then a range's lines. Run by the gate's plan
// step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as red from './red.mjs';

const { kindOf, planOf, packageOf, selectionOf, buildsOf, casesOf, verdictOf } = red;

test('each kind of test by its own runner', () => {
  assert.deepEqual(kindOf('scripts/gate/reach.test.mjs'), { kind: 'gate', args: '' });
  assert.deepEqual(kindOf('web/tests/shows.test.ts'), { kind: 'page', args: '' });
  // A browser test, in a real browser (web/e2e): a fix of the page that shows nowhere else is proven red too.
  assert.deepEqual(kindOf('web/e2e/search-label.e2e.mjs'), { kind: 'browser', args: '' });
  assert.deepEqual(kindOf('desktop/page.test.js'), { kind: 'desktop', args: '' });
  assert.deepEqual(kindOf('tools/code-shape/test_judge.py'), { kind: 'python', args: '' });
  // The mover's tests, which older commits name, in its own workspace: by their test binary.
  assert.deepEqual(kindOf('tools/code-shape/mover/tests/whole_file.rs'), { kind: 'mover', args: 'whole_file' });
  // Its unit tests, in a source file's own tests module: that module's tests in the mover's library, where its modules are
  // (src/lib.rs; the binary's main.rs holds none), by their path's start.
  assert.deepEqual(kindOf('tools/code-shape/mover/src/cut.rs'), { kind: 'mover-unit', args: '--lib cut::' });
  assert.deepEqual(kindOf('tools/code-shape/mover/src/steps/lift.rs'), { kind: 'mover-unit', args: '--lib steps::lift::' });
  assert.deepEqual(kindOf('android/app/src/test/java/app/cratarr/DeckTest.kt'), { kind: 'android', args: 'app.cratarr.DeckTest' });
  assert.deepEqual(kindOf('server/crates/domain/tests/gate.rs'), { kind: 'cargo', args: '-p cratarr-domain --test gate' });
  assert.deepEqual(kindOf('server/tests/e2e.rs'), { kind: 'cargo', args: '-p cratarr-server --test e2e' });
  assert.deepEqual(kindOf('a_range_is_checked_commit_by_commit'), { kind: 'cargo', args: '--workspace a_range_is_checked_commit_by_commit' });
  assert.deepEqual(kindOf('words::one_splitter'), { kind: 'cargo', args: '--workspace words::one_splitter' });
});

test('every kind a file is taken for has its runner in the gate', () => {
  const gate = readFileSync(fileURLToPath(new URL('../gate.sh', import.meta.url)), 'utf8').replace(/\r\n/g, '\n');
  const runners = gate.slice(gate.indexOf('\nred_run() {'), gate.indexOf('no runner for'));
  const files = ['scripts/gate/reach.test.mjs', 'web/tests/shows.test.ts', 'web/e2e/search-label.e2e.mjs', 'desktop/page.test.js', 'tools/code-shape/test_judge.py', 'android/app/src/test/java/app/cratarr/DeckTest.kt'];
  for (const file of files) assert.match(runners, new RegExp(`^    ${kindOf(file)?.kind}\\)`, 'm'), file);
});

test('a value no runner takes has no kind', () => {
  for (const test of ['server/crates/domain/src/lib.rs', 'web/src/lib/x.ts', 'web/e2e/browser.mjs', 'web/e2e/contract.check.mjs', 'desktop/main.js', 'android/app/src/main/java/A.kt', 'tools/code-shape/mover/src/main.rs', 'tools/code-shape/mover/src/lib.rs', 'tools/code-shape/mover/src/a b.rs', 'lib.rs', 'a b', '']) {
    assert.equal(kindOf(test), null, test);
  }
});

test("a range's commits, each test of each, in order; a commit naming none has no line", () => {
  const text = ['c1 scripts/gate/red.test.mjs desktop/page.test.js', 'c2', 'c3 server/tests/e2e.rs', ''].join('\n');
  assert.deepEqual(planOf(text), {
    plan: [
      { commit: 'c1', kind: 'gate', test: 'scripts/gate/red.test.mjs', args: '' },
      { commit: 'c1', kind: 'desktop', test: 'desktop/page.test.js', args: '' },
      { commit: 'c3', kind: 'cargo', test: 'server/tests/e2e.rs', args: '-p cratarr-server --test e2e' },
    ],
    unknown: [],
  });
});

test("a test named in quotes after its file is that file's: the file runs whole", () => {
  // 81293659c named two of plan.test.mjs's tests so (0.20's first landing gate, 2026-12-10: read as five values of no kind).
  const text = 'c1 scripts/gate/plan.test.mjs "a plan mark no version file holds is a finding; a theme not yet numbered is not judged" scripts/gate/plan.test.mjs "a mark, a point release by its own number"\n';
  assert.deepEqual(planOf(text), {
    plan: [{ commit: 'c1', kind: 'gate', test: 'scripts/gate/plan.test.mjs', args: '' }],
    unknown: [],
  });
  assert.deepEqual(planOf('c2 "a name with no file"\n'), { plan: [], unknown: ['c2 "a name with no file"'] }, 'a name alone is of no kind');
});

test('a value of no kind is named with its commit', () => {
  assert.deepEqual(planOf('c1 web/src/lib/x.ts gate_thing\n'), {
    plan: [{ commit: 'c1', kind: 'cargo', test: 'gate_thing', args: '--workspace gate_thing' }],
    unknown: ['c1 web/src/lib/x.ts'],
  });
});

test('the grouping by tree has its functions', () => {
  for (const f of ['packageOf', 'selectionOf', 'buildsOf', 'casesOf', 'verdictOf']) assert.equal(typeof red[f], 'function', f);
});

// One build per tree (the dev cycle's audit, theme 2: 0.20's landing named about 124 cargo values at two whole-workspace
// builds each, 12 to 16 hours).

test("a commit's value named twice is planned once", () => {
  const text = 'c1 scripts/gate/plan.test.mjs "one" scripts/gate/plan.test.mjs "two" a_name a_name\n';
  assert.deepEqual(planOf(text).plan.map((p) => p.test), ['scripts/gate/plan.test.mjs', 'a_name']);
});

test('the rules packages\' test files are cargo values', () => {
  assert.deepEqual(kindOf('server/rules/tests/assign.rs'), { kind: 'cargo', args: '-p cratarr-rules --test assign' });
  assert.deepEqual(kindOf('server/rules/assign/tests/a.rs'), { kind: 'cargo', args: '-p cratarr-assign --test a' });
});

test("a source's package by its path; a name found in more than one, or outside every package, has none", () => {
  assert.equal(packageOf(['server/crates/records/src/lib.rs']), 'cratarr-records');
  assert.equal(packageOf(['server/crates/records/src/a.rs', 'server/crates/records/tests/b.rs']), 'cratarr-records');
  assert.equal(packageOf(['server/src/main.rs']), 'cratarr-server');
  assert.equal(packageOf(['server/tests/e2e.rs']), 'cratarr-server');
  assert.equal(packageOf(['server/rules/src/lib.rs']), 'cratarr-rules');
  assert.equal(packageOf(['server/rules/assign/src/lib.rs']), 'cratarr-assign');
  assert.equal(packageOf(['server/crates/records/src/a.rs', 'server/crates/store/src/b.rs']), null);
  assert.equal(packageOf(['server/rules-ffi/src/lib.rs']), null);
  assert.equal(packageOf([]), null);
  // A name found in several packages, narrowed by its modules' files.
  const three = ['server/crates/incoming/src/app/track_intake.rs', 'server/crates/outside/src/app/turn.rs', 'server/crates/requests/src/app/soulseek.rs'];
  assert.equal(packageOf(three, 'track_intake::tests::a_restart'), 'cratarr-incoming');
  assert.equal(packageOf(three, 'a_restart'), null);
  assert.equal(packageOf(three, 'nowhere::tests::a_restart'), null);
});

test("a value's selection: a file by its test binary, a name by its package when known", () => {
  assert.deepEqual(selectionOf('server/crates/domain/tests/gate.rs'), { pkg: 'cratarr-domain', binary: 'cratarr-domain::gate', name: null });
  assert.deepEqual(selectionOf('server/tests/e2e.rs'), { pkg: 'cratarr-server', binary: 'cratarr-server::e2e', name: null });
  assert.deepEqual(selectionOf('words::one_splitter', 'cratarr-domain'), { pkg: 'cratarr-domain', binary: null, name: 'words::one_splitter' });
  assert.deepEqual(selectionOf('one_splitter', null), { pkg: null, binary: null, name: 'one_splitter' });
});

test("one build a tree, with every package and filter that tree's values need, before or after", () => {
  const v = (commit, bt, at, sel) => ({ commit, before: { rev: `${commit}^`, tree: bt }, after: { rev: commit, tree: at }, sel });
  const builds = buildsOf([
    v('c1', 't0', 't1', { pkg: 'cratarr-domain', binary: 'cratarr-domain::gate', name: null }),
    v('c2', 't1', 't2', { pkg: 'cratarr-records', binary: null, name: 'a_name' }),
    v('c2', 't1', 't2', { pkg: 'cratarr-records', binary: null, name: 'b_name' }),
  ]);
  assert.deepEqual(builds, [
    { rev: 'c1^', tree: 't0', args: '-p cratarr-domain -E binary_id(=cratarr-domain::gate)' },
    {
      rev: 'c1',
      tree: 't1',
      args: '-p cratarr-domain -p cratarr-records -E binary_id(=cratarr-domain::gate) -E package(=cratarr-records)&test(~a_name) -E package(=cratarr-records)&test(~b_name)',
    },
    { rev: 'c2', tree: 't2', args: '-p cratarr-records -E package(=cratarr-records)&test(~a_name) -E package(=cratarr-records)&test(~b_name)' },
  ]);
  const wide = buildsOf([v('c1', 't0', 't1', { pkg: null, binary: null, name: 'x' })]);
  assert.equal(wide[0].args, '--workspace -E test(~x)', 'a name of no known package: the whole workspace');
});

const JUNIT = `<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run" tests="4">
  <testsuite name="cratarr-domain::gate" tests="2">
    <testcase name="a_gate_test" classname="cratarr-domain::gate" time="0.1">
      <failure message="thread 'a_gate_test' panicked at crates/domain/tests/gate.rs:9:5" type="test failure">thread 'a_gate_test' panicked at x</failure>
      <system-err>thread 'a_gate_test' panicked at crates/domain/tests/gate.rs:9:5:
assertion failed: left == right</system-err>
    </testcase>
    <testcase name="another" classname="cratarr-domain::gate" time="0.1"/>
  </testsuite>
  <testsuite name="cratarr-records" tests="2">
    <testcase name="names::a_name_is_kept" classname="cratarr-records" time="0.1"/>
    <testcase name="names::timed_out" classname="cratarr-records" time="600">
      <failure message="test timed out" type="test timeout"/>
    </testcase>
  </testsuite>
</testsuites>`;

test("a report's tests, each with its binary and whether it failed, and by a panic", () => {
  assert.deepEqual(casesOf(JUNIT), [
    { binary: 'cratarr-domain::gate', name: 'a_gate_test', failed: true, panicked: true },
    { binary: 'cratarr-domain::gate', name: 'another', failed: false, panicked: false },
    { binary: 'cratarr-records', name: 'names::a_name_is_kept', failed: false, panicked: false },
    { binary: 'cratarr-records', name: 'names::timed_out', failed: true, panicked: false },
  ]);
});

test('a red: before, one of its tests fails by a panic; after, every one of them passes', () => {
  const cases = casesOf(JUNIT);
  const pass = cases.map((c) => ({ ...c, failed: false, panicked: false }));
  const file = { pkg: 'cratarr-domain', binary: 'cratarr-domain::gate', name: null };
  const name = (n) => ({ pkg: 'cratarr-records', binary: null, name: n });
  assert.deepEqual(verdictOf(file, cases, pass), { ok: true, why: 'red before, green after' });
  assert.deepEqual(verdictOf(file, pass, pass), { ok: false, why: 'not a red: it passes without the change' });
  assert.deepEqual(verdictOf(name('timed_out'), cases, pass), { ok: false, why: 'not a red: it failed, but by no panic' });
  assert.deepEqual(verdictOf(name('no_such'), cases, pass), { ok: false, why: 'not a red: no test by that name without the change' });
  assert.deepEqual(verdictOf(file, null, pass), { ok: false, why: 'not a red: it does not build without the change' });
  assert.deepEqual(verdictOf(file, cases, cases), { ok: false, why: 'not green: it fails with the change' });
  assert.deepEqual(verdictOf(file, cases, null), { ok: false, why: 'not green: it does not build with the change' });
  assert.deepEqual(verdictOf(file, cases, []), { ok: false, why: 'not green: no test by that name with the change' });
  // A name of no known package matches in any binary; one of a package only in that package's.
  assert.equal(verdictOf({ pkg: null, binary: null, name: 'a_gate' }, cases, pass).ok, true);
  assert.equal(verdictOf({ pkg: 'cratarr-records', binary: null, name: 'a_gate' }, cases, pass).ok, false);
});

test("a commit naming the red it turns (Red: its id, the kernel's Fixes: form) is judged against that red, else its parent", () => {
  const green = '8e2b1c0d4f5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c';
  assert.equal(red.beforeOf(green, ['559ec86986d7 ("Red: a stop lets its music go")']), '559ec86986d7', 'the red named');
  assert.equal(red.beforeOf(green, ['559ec86986d7207a0937807f623cd2784d79cd45']), '559ec86986d7207a0937807f623cd2784d79cd45', 'its whole id');
  assert.equal(red.beforeOf(green, []), `${green}^`, 'none named: its parent');
  assert.equal(red.beforeOf(green, ['559ec8698 ("too short")']), `${green}^`, 'fewer than 12 characters name none');
  assert.equal(red.beforeOf(green, ['a stop ("not an id")']), `${green}^`, 'no id');
});

// The owner, 2026-12-13: a commit a release tag holds was judged, or not, as it landed, and its release shipped; the red run
// takes it no more. 0.19.3's to 0.19.5's commits, brought forward to 0.20, named their tests by source file, which no runner takes.
test("a range's commits a release tag holds are left out of the red run; another tag holds none out", () => {
  const repo = mkdtempSync(join(tmpdir(), 'red-'));
  try {
    const git = (...args) => execFileSync('git', ['-C', repo, ...args], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
    const commit = (subject, test) => {
      const trailer = test ? ['-m', `Red-Test: ${test}`] : [];
      git('-c', 'user.name=gate', '-c', 'user.email=gate@example.invalid', 'commit', '--quiet', '--allow-empty', '-m', subject, ...trailer);
      return git('rev-parse', 'HEAD');
    };
    git('init', '--quiet');
    const base = commit('the base');
    commit('released', 'server/crates/served/src/serve/access.rs');
    git('tag', 'v0.1.1');
    const marked = commit('marked by another tag', 'web/tests/shows.test.ts');
    git('tag', 'archive/marked');
    const landing = commit('landing', 'scripts/gate/red.test.mjs');
    assert.equal(red.listed(repo, base, landing), `${marked} web/tests/shows.test.ts\n${landing} scripts/gate/red.test.mjs\n`);
  } finally {
    rmSync(repo, { recursive: true, force: true });
  }
});

test("a file kind's work names the commit checked out before it: the red a commit names, else its parent", () => {
  // Landing proof 6 (2026-12-14): a commit naming 0.19.5's red was run against its own parent, where the fix already was.
  const repo = mkdtempSync(join(tmpdir(), 'red-'));
  try {
    const git = (...args) => execFileSync('git', ['-C', repo, ...args], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
    const commit = (...message) => {
      git('-c', 'user.name=gate', '-c', 'user.email=gate@example.invalid', 'commit', '--quiet', '--allow-empty', ...message.flatMap((m) => ['-m', m]));
      return git('rev-parse', 'HEAD');
    };
    const tree = (rev) => git('rev-parse', `${rev}^{tree}`);
    git('init', '--quiet');
    const base = commit('the base');
    const r = commit('Red: a stop lets its music go', 'Red-Test: web/tests/stop.test.ts');
    commit('a stop lets its music go');
    const named = commit('the red named', `Red: ${r.slice(0, 12)} ("Red: a stop lets its music go")\nRed-Test: web/tests/stop.test.ts`);
    const plan = join(repo, 'plan');
    writeFileSync(plan, `${r} web/tests/stop.test.ts\n${named} web/tests/stop.test.ts\n`);
    const work = execFileSync('node', [fileURLToPath(new URL('./red.mjs', import.meta.url)), 'work', plan, repo, 'key'], { encoding: 'utf8' });
    assert.deepEqual(work.split('\n').filter(Boolean), [
      `file ${r} ${base} ${tree(base)} ${tree(r)} page web/tests/stop.test.ts`,
      `file ${named} ${r} ${tree(r)} ${tree(named)} page web/tests/stop.test.ts`,
    ]);
  } finally {
    rmSync(repo, { recursive: true, force: true });
  }
});

test('a pair known not proven red: its commit and test, its why; comments and blank lines aside', () => {
  const sha = 'a'.repeat(40);
  const text = ["# Not proven red: the plan tool's Python reds, judged 2026-12-21.", '', `${sha} tools/code-shape/test_steps.py the red fails by an ImportError`, ''].join('\n');
  assert.deepEqual([...red.knownOf(text)], [[`${sha} tools/code-shape/test_steps.py`, 'the red fails by an ImportError']]);
  assert.deepEqual([...red.knownOf('')], []);
});

// 2026-12-25: a blank line between `Red-Test:` and the attribution, and git read no trailer: the red step had nothing to check
// for three commits and was green in 0 seconds.
test('a line meant as a trailer that git does not read as one is named with its commit', () => {
  const repo = mkdtempSync(join(tmpdir(), 'red-'));
  try {
    const git = (...args) => execFileSync('git', ['-C', repo, ...args], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
    const commit = (message) => {
      git('-c', 'user.name=gate', '-c', 'user.email=gate@example.invalid', 'commit', '--quiet', '--allow-empty', '-m', message);
      return git('rev-parse', 'HEAD');
    };
    const by = 'Co-Authored-By: Someone <someone@example.invalid>';
    git('init', '--quiet');
    const base = commit('the base');
    commit(`read as it is meant\n\nWhy.\n\nNo-Note: tooling\nRed: ${base.slice(0, 12)} ("the base")\nRed-Test: a.test.mjs\n${by}`);
    commit(`Red: a subject is no trailer\n\nRed: a moving test, said in the text\n\n${by}`);
    const cut = commit(`a blank line\n\nNo-Note: tooling\nRed: ${base.slice(0, 12)} ("the base")\nRed-Test: a.test.mjs\n\n${by}`);
    const other = commit(`the others\n\nNo-Red: moved only\n\n${by}`);
    const at = (c) => c.slice(0, 12);
    assert.deepEqual(red.unread(repo, base, 'HEAD'), [
      `${at(cut)} No-Note: tooling`,
      `${at(cut)} Red: ${base.slice(0, 12)} ("the base")`,
      `${at(cut)} Red-Test: a.test.mjs`,
      `${at(other)} No-Red: moved only`,
    ]);
    const run = spawnSync('node', [fileURLToPath(new URL('./red.mjs', import.meta.url)), 'list', repo, base, 'HEAD'], { encoding: 'utf8' });
    assert.equal(run.status, 1);
    assert.match(run.stderr, new RegExp(`git reads no trailer in ${at(cut)}: Red-Test: a.test.mjs`));
  } finally {
    rmSync(repo, { recursive: true, force: true });
  }
});

// 2026-12-25: 0.20's whole line, 2,790 commits, holds 2.3 MB of messages. Node stops a command's output at 1 MB unless told
// otherwise, so the red step died before its first pair.
test('a range whose messages pass a megabyte is listed whole', () => {
  const repo = mkdtempSync(join(tmpdir(), 'red-'));
  try {
    const git = (input, ...args) => execFileSync('git', ['-C', repo, ...args], { encoding: 'utf8', input }).trim();
    const commit = (message) => {
      git(message, '-c', 'user.name=gate', '-c', 'user.email=gate@example.invalid', 'commit', '--quiet', '--allow-empty', '-F', '-');
      return git('', 'rev-parse', 'HEAD');
    };
    git('', 'init', '--quiet');
    const base = commit('the base');
    const long = commit(`a long message\n\n${'Why it is so, a line of it.\n'.repeat(40_000)}\nRed-Test: a.test.mjs\n`);
    const run = spawnSync('node', [fileURLToPath(new URL('./red.mjs', import.meta.url)), 'list', repo, base, 'HEAD'], { encoding: 'utf8' });
    assert.equal(run.status, 0, run.stderr.match(/^.*Error: .*$/m)?.[0]);
    assert.equal(run.stdout, `${long} a.test.mjs\n`);
  } finally {
    rmSync(repo, { recursive: true, force: true });
  }
});

test('the red step says how many pairs it checked, and that it checked none', () => {
  const work = 'kept c1 a.test.mjs\nkept c2 a.test.mjs\nfile c3 b t1 t2 gate b.test.mjs\nknown c4 x::y a wall clock\ncargo c5 t1 t2 x::z -\nbuild c5 t2 --workspace x::z\n';
  assert.equal(red.countOf(work), '5 pairs: 2 checked now, 2 judged green before, 1 known not proven red');
  assert.equal(red.countOf('file c3 b t1 t2 gate b.test.mjs\n'), '1 pair: 1 checked now');
  assert.equal(red.countOf(''), 'NO pair checked: no commit of the range names a test');
});

test('a tree older than a file the Dockerfile copies is lent it, and keeps its own of every other', () => {
  // 0.20's landing (2026-12-25): the tip's Dockerfile copied five files 28 of the range's 40 trees did not have yet.
  const dir = mkdtempSync(join(tmpdir(), 'red-'));
  try {
    const at = (...parts) => join(dir, ...parts);
    for (const folder of ['tip/web/e2e', 'tip/shared', 'old/web']) mkdirSync(at(folder), { recursive: true });
    writeFileSync(
      at('tip/Dockerfile'),
      ['FROM a AS proof', 'COPY web/lint.js web/known.json /app/web/', 'COPY --chown=1:1 web/e2e/check.mjs \\', '  /app/web/e2e/', 'COPY shared/ shared/', 'COPY notes-*.md /app/', 'COPY --from=proof /report /'].join('\n'),
    );
    for (const file of ['web/lint.js', 'web/known.json', 'web/e2e/check.mjs', 'shared/a.json', 'notes-1.md']) writeFileSync(at('tip', file), 'tip');
    writeFileSync(at('old/web/lint.js'), 'old');
    assert.equal(typeof red.lend, 'function', 'nothing lends an older tree what it lacks');
    assert.deepEqual(red.lend(at('tip'), at('old')), ['web/known.json', 'web/e2e/check.mjs', 'shared/']);
    assert.equal(readFileSync(at('old/web/lint.js'), 'utf8'), 'old');
    assert.equal(readFileSync(at('old/shared/a.json'), 'utf8'), 'tip');
    assert.ok(!existsSync(at('old/notes-1.md')), 'a wildcard may match nothing');
    assert.deepEqual(red.lend(at('tip'), at('old')), [], 'once lent, nothing lacks');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
