// The reading of every machine's memory records (scripts/gate/memory-series.mjs) with invented notes.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { lineOf } from './memory.mjs';
import { seriesOf } from './memory-series.mjs';

const LOADS = [{ name: 'start', runs: 5 }, { name: 'busy', runs: 9, trigger: true }];
const whole = { format: 1, rest: 250, gap: 0.05, rested: true, triggered: true, ended: true, asked: 0, refused: [], restarts: 0, exit: 0, errors: [], warned: {} };
const run = (machine, version, tree, at, most, over) =>
  lineOf({ ...whole, machine, version, tree: tree.repeat(40), at, loads: 1, data: 'd', limit: 768, session: at.slice(0, 10), load: 'busy', most, ...over });

test('a row a machine, a load list, a version and a load: the runs that count, the median and the range', () => {
  const text = [
    'memory 0 4000s 0 crates compiled',
    run('two', '0.20.0', 'b', '2027-01-02T10:00:00Z', 460),
    run('one', '0.20.0', 'b', '2027-01-02T10:00:00Z', 440, { took: 2.5 }),
    run('one', '0.20.0', 'b', '2027-01-02T11:00:00Z', 470, { took: 3 }),
    run('one', '0.20.0', 'b', '2027-01-02T12:00:00Z', 450, { took: 2.1 }),
    run('one', '0.20.0', 'b', '2027-01-02T13:00:00Z', 900, { refused: ['filter 503'] }),
    run('one', '0.19.10', 'a', '2026-12-25T10:00:00Z', 520),
    run('one', '0.19.10', 'a', '2026-12-25T10:00:00Z', 300, { load: 'start' }),
    '  memory: green',
  ].join('\n');
  const rows = seriesOf(text, LOADS);
  // By machine, then as the versions came, the loads in the list's order.
  assert.deepEqual(rows.map((r) => [r.machine, r.version, r.load, r.runs, r.void]), [
    ['one', '0.19.10', 'start', 1, 0], ['one', '0.19.10', 'busy', 1, 0], ['one', '0.20.0', 'busy', 3, 1], ['two', '0.20.0', 'busy', 1, 0],
  ]);
  assert.deepEqual(rows[2].most, { median: 450, least: 440, top: 470 });
  assert.deepEqual(rows[2].took, { median: 2.5, least: 2.1, top: 3 });
  assert.equal(rows[1].took, undefined);
});

test('runs of another load list or other data stand apart, those from before the step named', () => {
  const text = [
    run('one', '0.20.0', 'b', '2027-01-02T10:00:00Z', 440),
    run('one', '0.20.0', 'b', '2027-01-02T10:00:00Z', 610, { loads: 0, data: 'before the step', load: 'busy' }),
    run('one', '0.20.0', 'b', '2027-01-02T10:00:00Z', 500, { data: 'e' }),
  ].join('\n');
  assert.deepEqual(seriesOf(text, LOADS).map((r) => [r.series, r.runs, r.most.median]).sort(), [
    ['0 before the step', 1, 610], ['1 d', 1, 440], ['1 e', 1, 500],
  ]);
});

test('the same run in two notes is counted once', () => {
  const once = run('one', '0.20.0', 'b', '2027-01-02T10:00:00Z', 440);
  assert.deepEqual(seriesOf(`${once}\n${once}`, LOADS).map((r) => r.runs), [1]);
});
