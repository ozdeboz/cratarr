// The edits timed as a series (timing.mjs), by hand vectors. Run by the gate's plan step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { contextOf, median, slower, timesOf } from './timing.mjs';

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

test("a note's edits lines are read, failed runs left out", () => {
  assert.deepEqual(
    timesOf(NOTES),
    new Map([
      ['base-build', [200]],
      ['edit-store-build', [40, 44, 36]],
    ]),
  );
  assert.deepEqual(timesOf('edits 0 300s 0 crates compiled\n'), new Map());
});

test('the median of a series', () => {
  assert.equal(median([40, 44, 36]), 40);
  assert.equal(median([1, 2, 3, 4]), 2.5);
});

test('over its median by more than a quarter is a finding', () => {
  const past = timesOf(NOTES);
  assert.deepEqual(slower(past, new Map([['edit-store-build', [51]]])), ['edit-store-build: 51s, its median 40s']);
  assert.deepEqual(slower(past, new Map([['edit-store-build', [50]]])), [], 'a quarter over is not more than a quarter');
});

test('an edit with fewer than three earlier runs is not judged', () => {
  assert.deepEqual(slower(timesOf(NOTES), new Map([['base-build', [900]]])), []);
});

test('an edit is its own series under other settings: a line naming its series is kept apart', () => {
  const text = ['  edit-store-build 90s exit 0', '  edit-store-build 40s exit 0 series=jobs-8-debug-0'].join(String.fromCharCode(10));
  assert.deepEqual(
    timesOf(text),
    new Map([
      ['edit-store-build', [90]],
      ['edit-store-build (jobs-8-debug-0)', [40]],
    ]),
  );
});

test("the server suite's step is a time of the series, as an edit is", () => {
  const text = ['landing 2026-12-04T10:00:00Z abc', 'server-tests 0 232s 3 crates compiled', 'page 0 40s 0 crates compiled'].join('\n');
  assert.deepEqual(timesOf(text), new Map([['server-tests', [232]]]));
});

test('a step carried from the tree before or failed is no time', () => {
  const text = ['server-tests 0 0s carried from tree fed', 'server-tests 101 300s 2 crates compiled'].join('\n');
  assert.deepEqual(timesOf(text), new Map());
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

test('a step line that says its context is read as before', () => {
  assert.deepEqual(timesOf('server-tests 0 232s 3 crates compiled, context 3.6s'), new Map([['server-tests', [232]]]));
});
