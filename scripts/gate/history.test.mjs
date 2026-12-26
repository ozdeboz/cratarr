// Each browser test's history (history.mjs), from made-up gate notes. Run by the gate's plan step.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { byHand, historyOf, runsOf, seriesOf } from './history.mjs';
import { timesOf } from './timing.mjs';

const ENV = '  env os=Linux docker=29 node=24 vite=8 chromium=156';
const notes = [
  {
    tree: 't1',
    text: [
      'landing 2026-12-10T20:00:00Z aaaaaaa',
      'page 0 40s 0 crates compiled',
      'browser 1 300s 0 crates compiled',
      ENV,
      '  tests 40: 38 passed, 2 failed',
      '  failed crates.e2e.mjs › a crate is made',
      '  failed queue.e2e.mjs › the queue › a track',
      'landing 2026-12-10T21:00:00Z bbbbbbb',
      'browser 0 290s 0 crates compiled',
      ENV,
      '  tests 40: 40 passed, 0 failed',
    ].join('\n'),
  },
  {
    tree: 't2',
    text: [
      'landing 2026-12-11T09:00:00Z ccccccc',
      'browser 1 120s 0 crates compiled',
      ENV,
      '  tests 40: 39 passed, 1 failed',
      '  failed crates.e2e.mjs › a crate is made',
      '  known page-proxy-refused environment: check the port',
      'landing 2026-12-11T10:00:00Z ddddddd',
      'browser 1 20s 0 crates compiled',
      ENV,
      '  setup failed: the server\'s start',
      'contract 1 30s 0 crates compiled',
      '  tests 5: 4 passed, 1 failed',
      '  failed contract.check.mjs › a route answers',
    ].join('\n'),
  },
];

test("a step's runs from the notes, oldest first, each with what failed and why", () => {
  assert.deepEqual(runsOf(notes, 'browser'), [
    { at: '2026-12-10T20:00:00Z', sha: 'aaaaaaa', tree: 't1', ran: true, failed: ['crates.e2e.mjs › a crate is made', 'queue.e2e.mjs › the queue › a track'], cause: null },
    { at: '2026-12-10T21:00:00Z', sha: 'bbbbbbb', tree: 't1', ran: true, failed: [], cause: null },
    { at: '2026-12-11T09:00:00Z', sha: 'ccccccc', tree: 't2', ran: true, failed: ['crates.e2e.mjs › a crate is made'], cause: 'environment' },
    { at: '2026-12-11T10:00:00Z', sha: 'ddddddd', tree: 't2', ran: false, failed: [], cause: 'environment' },
  ]);
  assert.deepEqual(runsOf(notes, 'contract').map((r) => r.failed), [['contract.check.mjs › a route answers']]);
});

test('each test that failed: of the runs its tests ran, its failures by cause; one failed and passed on one tree is flaky', () => {
  assert.deepEqual(historyOf(runsOf(notes, 'browser')), [
    { test: 'crates.e2e.mjs › a crate is made', runs: 3, failures: 2, causes: { environment: 1, unknown: 1 }, flaky: true, last: '2026-12-11T09:00:00Z' },
    { test: 'queue.e2e.mjs › the queue › a track', runs: 3, failures: 1, causes: { unknown: 1 }, flaky: true, last: '2026-12-10T20:00:00Z' },
  ]);
});

test('no runs, no history', () => {
  assert.deepEqual(historyOf(runsOf([], 'browser')), []);
});

/** A run of the page's step on a machine, this long, on this day of December. */
const page = (day, s, machine) => `landing 2026-12-${day}T10:00:00Z abcdef0\npage 0 ${s}s 0 crates compiled, on ${machine}, most ${s * 10} MB`;

test("each step's runs by machine: how many, the median, the latest and when, the slow ones marked", () => {
  const text = [page(10, 40, 'one'), page(12, 44, 'one'), page(11, 42, 'one'), page(13, 90, 'one'), page(12, 90, 'two'), 'versions 0 1s 0 crates compiled'].join('\n');
  assert.deepEqual(seriesOf(timesOf(text)), [
    { name: 'page', machine: 'one', runs: 4, median: 43, latest: 90, at: '2026-12-13T10:00:00Z', crates: 0, most: 900, slow: true },
    { name: 'page', machine: 'two', runs: 1, median: 90, latest: 90, at: '2026-12-12T10:00:00Z', crates: 0, most: 900, slow: false },
    { name: 'versions', machine: 'two', runs: 1, median: 1, latest: 1, at: '2026-12-12T10:00:00Z', crates: 0, most: null, slow: false },
  ]);
});

test('the work done by hand is read from its file: a heading, a failed run and a line of another shape passed over', () => {
  const text = [
    'when\tmachine\tname\tphase\tseconds\texit',
    '2026-12-25T20:00:00Z\tone\tdev-instance\timage\t116\t0',
    '2026-12-25T21:00:00Z\tone\tdev-instance\timage\t24.4\t0\r',
    '2026-12-25T21:30:00Z\tone\tdev-instance\timage\t3\t1',
    '2026-12-25T22:00:00Z\tone\tclippy\t\t300\t0',
    'a note',
    '',
  ].join('\n');
  const time = (name, seconds, at) => ({ name, seconds, machine: 'one', at, crates: null, most: null });
  const at = (h) => `2026-12-25T${h}:00:00Z`;
  assert.deepEqual(byHand(text), [time('dev-instance image', 116, at(20)), time('dev-instance image', 24.4, at(21)), time('clippy', 300, at(22))]);
});
