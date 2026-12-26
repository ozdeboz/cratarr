// The edits timed as a series (timing.mjs), by hand vectors. Run by the gate's plan step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { contextOf, extrasOf, median, slower, timesOf } from './timing.mjs';

const NOTES = [
  'landing 2026-12-01T10:00:00Z abc',
  'edits 0 300s 0 crates compiled',
  '  base-build 200s exit 0',
  '  edit-store-build 40s exit 0',
  'landing 2026-12-02T10:00:00Z def',
  '  edit-store-build 44s exit 0',
  '  edit-api-build 90s exit 101',
  'landing 2026-12-03T10:00:00Z fed',
  '  edit-store-build 36s exit 0',
  '',
].join('\n');

/** Each time's seconds by its name, in order. */
const seconds = (times) => {
  const by = {};
  for (const t of times) by[t.name] = [...(by[t.name] ?? []), t.seconds];
  return by;
};

test("a note's steps and its edits' lines are read, failed runs left out", () => {
  assert.deepEqual(seconds(timesOf(NOTES)), { edits: [300], 'base-build': [200], 'edit-store-build': [40, 44, 36] });
  assert.deepEqual(timesOf(''), []);
});

test('the median of a series', () => {
  assert.equal(median([40, 44, 36]), 40);
  assert.equal(median([1, 2, 3, 4]), 2.5);
});

/** A run of one time on one machine. */
const ran = (name, s, machine = 'here', crates = null) => ({ name, seconds: s, machine, crates });

test('over its median by more than a quarter is a finding', () => {
  const past = timesOf(NOTES, 'here');
  assert.deepEqual(slower(past, [ran('edit-store-build', 51)]), ['edit-store-build: 51s, its median 40s']);
  assert.deepEqual(slower(past, [ran('edit-store-build', 50)]), [], 'a quarter over is not more than a quarter');
});

test('a time with fewer than three earlier runs is not judged', () => {
  assert.deepEqual(slower(timesOf(NOTES, 'here'), [ran('base-build', 900)]), []);
});

test('a short step a few seconds over is no finding', () => {
  const past = [ran('versions', 2), ran('versions', 2), ran('versions', 2)];
  assert.deepEqual(slower(past, [ran('versions', 9)]), []);
  assert.deepEqual(slower(past, [ran('versions', 13)]), ['versions: 13s, its median 2s']);
});

test("a time is held to its own machine's runs alone", () => {
  const past = [ran('page', 40), ran('page', 40), ran('page', 40), ran('page', 90, 'there'), ran('page', 90, 'there')];
  assert.deepEqual(slower(past, [ran('page', 90, 'there')]), [], 'two runs there: not judged, whatever it takes here');
  assert.deepEqual(slower(past, [ran('page', 90)]), ['page: 90s, its median 40s']);
});

test('a step over its median that compiled far more than its own says so', () => {
  const past = [ran('image', 100, 'here', 3), ran('image', 100, 'here', 3), ran('image', 100, 'here', 5)];
  assert.deepEqual(slower(past, [ran('image', 900, 'here', 412)]), ['image: 900s, its median 100s; 412 crates compiled, its median 3']);
  assert.deepEqual(slower(past, [ran('image', 900, 'here', 6)]), ['image: 900s, its median 100s']);
});

test('a step whose work is the range it is given is a time, and never judged', () => {
  const past = ['red', 'mutants', 'memory'].flatMap((s) => [ran(s, 100), ran(s, 100), ran(s, 100)]);
  assert.deepEqual(slower(past, [ran('red', 4800), ran('mutants', 900), ran('memory', 9000)]), []);
});

test('an edit is its own series under other settings: a line naming its series is kept apart', () => {
  const text = ['  edit-store-build 90s exit 0', '  edit-store-build 40s exit 0 series=jobs-8-debug-0'].join('\n');
  assert.deepEqual(seconds(timesOf(text)), { 'edit-store-build': [90], 'edit-store-build (jobs-8-debug-0)': [40] });
});

test("a step's line gives its machine, its memory and its crates, and its edits' lines before it the same machine", () => {
  const text = [
    'landing 2026-12-04T10:00:00Z abc',
    'server-tests 0 232s 3 crates compiled, context 3.6s, on a-machine, most 5120 MB',
    '  edit-store-build 40s exit 0',
    'edits 0 300s 9 crates compiled, on a-machine, most 900 MB',
    'steps 2026-12-05T10:00:00Z abc',
    'page 0 40s 0 crates compiled',
  ].join('\n');
  const at = '2026-12-04T10:00:00Z';
  assert.deepEqual(timesOf(text, 'here'), [
    { name: 'server-tests', seconds: 232, machine: 'a-machine', at, crates: 3, most: 5120 },
    { name: 'edit-store-build', seconds: 40, machine: 'a-machine', at, crates: null, most: null },
    { name: 'edits', seconds: 300, machine: 'a-machine', at, crates: 9, most: 900 },
    { name: 'page', seconds: 40, machine: 'here', at: '2026-12-05T10:00:00Z', crates: 0, most: null },
  ]);
});

test('a step carried from the tree before or failed is no time', () => {
  const text = ['server-tests 0 0s carried from tree fed', 'server-tests 101 300s 2 crates compiled'].join('\n');
  assert.deepEqual(timesOf(text), []);
});

test("a step's line says the machine it ran on and the most memory in use meanwhile, where that was read", () => {
  const log = '#8 transferring context: 45.15MB 3.4s done';
  assert.equal(extrasOf({ log, machine: 'a-machine', most: '5120\n' }), ', context 3.4s, on a-machine, most 5120 MB');
  assert.equal(extrasOf({ log: '', machine: 'a-machine', most: '' }), ', on a-machine');
});

test("the time a step's builds took to send their context, all of them together, from its log", () => {
  const log = [
    '#3 transferring context: 673B done',
    '#8 transferring context: 12.10MB 1.2s',
    '#8 transferring context: 45.15MB 3.4s done',
    '#8 DONE 3.6s',
    '#5 transferring dockerfile: 41.02kB 0.1s done',
    '#4 transferring context: 190.16kB 0.2s done',
  ].join('\n');
  // Only what it said once done, the parts on the way left out; one without a time took none worth saying.
  assert.equal(contextOf(log), 3.6);
  assert.equal(contextOf('#3 transferring context: 673B done'), 0);
  assert.equal(contextOf('   Compiling a v0.1.0'), null, 'a step that built no image');
});
