// The memory step's verdict (docs/versions/0.20.md, "The image's memory and speed, measured at every release").
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as memory from './memory.mjs';
import { FORMAT, brokenBy, falseAlarm, lineOf, needed, recordsOf, verdictOf, voidBy } from './memory.mjs';

const MOST = { name: 'most', unit: 'MB', least: 10 };
const LOADS = [{ name: 'quiet', runs: 5, trigger: true }];
const HERE = { machine: 'one', kernel: '7.0', docker: '29.1' };
/** One run's record, whole and healthy but for `over`. */
const run = (tree, most, over = {}) => ({
  format: FORMAT, commit: 'c'.repeat(40), tree, image: 'sha256:1', version: '0.20.0', ...HERE, limit: 768, loads: 1, data: 'd1', load: 'quiet', session: 's9', round: 1, at: '2026-12-25T10:00:00Z',
  most, rest: 250, gap: 0.05, rested: true, triggered: true, ended: true, asked: 0, refused: [], killed: false, restarts: 0, exit: 0, errors: [], warned: {}, waits: [], ...over,
});
const runs = (tree, figures, over) => figures.map((most) => run(tree, most, over));
const OURS = 'a';
const LAST = { name: '0.19.10', tree: 'b' };
const FIRST = { name: '0.19.9', tree: 'e' };
const SERIES = { loads: 1, data: 'd1', limit: 768 };
const judge = (records, over = {}) => verdictOf({ records, tree: OURS, session: 's9', series: SERIES, here: HERE, references: [LAST], loads: LOADS, figures: [MOST], warnings: [], ...over });
const BEFORE = { session: 's1', at: '2026-11-01T10:00:00Z' };
const EARLIER = runs('b', [359, 351, 379, 362, 370], BEFORE);

test('a rise within the earlier runs own spread says nothing', () => {
  const said = judge([...EARLIER, ...runs(OURS, [372, 365, 379, 360, 378])]);
  assert.equal(said.state, 'green');
  assert.deepEqual(said.findings, []);
  assert.deepEqual(said.measure, []);
});

test('the same image against itself says nothing', () => {
  assert.equal(judge([...EARLIER, ...runs(OURS, [359, 351, 379, 362, 370])]).state, 'green');
});

test('a clear rise has the reference measured again in turn, and only then is a finding', () => {
  const risen = [...EARLIER, ...runs(OURS, [459, 451, 479, 462, 470])];
  const first = judge(risen);
  assert.equal(first.state, 'measure');
  assert.deepEqual(first.measure, [{ ...LAST, round: 2, loads: ['quiet'], why: 'quiet most 462 MB, 100 MB above the 362 of 0.19.10 (351 to 379)' }]);
  const again = [...runs('b', [360, 352, 380, 361, 371], { round: 2 }), ...runs(OURS, [460, 452, 480, 461, 471], { round: 2 })];
  const second = judge([...risen, ...again]);
  assert.equal(second.state, 'finding');
  assert.deepEqual(second.findings, ['quiet most 461 MB, 100 MB above the 361 of 0.19.10 (352 to 380), measured twice']);
  assert.deepEqual(second.measure, []);
});

test('a rise gone when both are measured again in turn is none: the machine had changed', () => {
  const risen = [...EARLIER, ...runs(OURS, [389, 391, 399, 392, 390])];
  const again = [...runs('b', [388, 392, 401, 390, 391], { round: 2 }), ...runs(OURS, [389, 390, 402, 393, 391], { round: 2 })];
  const said = judge([...risen, ...again]);
  assert.equal(said.state, 'green');
  assert.deepEqual(said.notes, ['quiet most 391 MB, 29 MB above the 362 of 0.19.10 (351 to 379), but not when measured again in turn: 391 MB against 391 (388 to 401)']);
});

test('growth too small for one release is found against the first release of the series', () => {
  const records = [...runs('e', [350, 352, 355, 358, 360], BEFORE), ...runs('b', [366, 369, 372, 378, 381], BEFORE), ...runs(OURS, [370, 374, 376, 379, 380])];
  assert.equal(judge(records).state, 'green');
  const said = judge(records, { references: [LAST, FIRST] });
  assert.deepEqual(said.measure.map((m) => m.name), ['0.19.9']);
});

test('too few runs are never green', () => {
  const said = judge([...EARLIER, ...runs(OURS, [360, 361, 362, 363])]);
  assert.equal(said.state, 'not measured');
  assert.deepEqual(said.why, ['quiet: 4 of 5 runs']);
});

test('a second measurement cut short is not measured, never a green nor an endless loop', () => {
  const risen = [...EARLIER, ...runs(OURS, [459, 451, 479, 462, 470])];
  const short = [...runs('b', [360, 352, 380], { round: 2 }), run('b', 9, { round: 2, gap: 3 }), ...runs(OURS, [460, 452, 480, 461, 471], { round: 2 })];
  const said = judge([...risen, ...short]);
  assert.equal(said.state, 'not measured');
  assert.deepEqual(said.why, ['0.19.10 again: quiet: 3 of 5 runs, 1 void (3 s without a sample)']);
});

test('the second measurement of an earlier session is not this one, and only the last five earlier runs are the spread', () => {
  const old = [...runs('b', [300, 301, 302, 303, 700], { session: 's0', at: '2026-10-01T10:00:00Z' }), ...EARLIER, ...runs('b', [352, 353, 354, 355, 380], { ...BEFORE, session: 's2', at: '2026-11-02T10:00:00Z', round: 2 })];
  const said = judge([...old, ...runs(OURS, [459, 451, 479, 462, 470])]);
  assert.equal(said.state, 'measure');
  assert.equal(said.measure[0].why, 'quiet most 462 MB, 108 MB above the 354 of 0.19.10 (352 to 380)');
});

test('a load with no run at all is not measured', () => {
  const said = judge([...EARLIER, ...runs(OURS, [360, 361, 362, 363, 364])], { loads: [...LOADS, { name: 'busy', runs: 5, trigger: true }] });
  assert.equal(said.state, 'not measured');
  assert.deepEqual(said.why, ['busy: 0 of 5 runs']);
});

test('a voided run does not count, each with its reason', () => {
  const why = (over) => voidBy(run(OURS, 360, over), LOADS[0]);
  assert.deepEqual(why({}), []);
  assert.deepEqual(why({ refused: ['changes 410'] }), ['asks refused or failed: changes 410']);
  assert.deepEqual(why({ rested: false }), ['never at rest']);
  assert.deepEqual(why({ gap: 1.4 }), ['1.4 s without a sample']);
  assert.deepEqual(why({ triggered: false }), ['what it waits for was not seen']);
  assert.deepEqual(why({ ended: false }), ['cut off']);
  assert.deepEqual(why({ most: undefined }), ['no figure for most']);
  // A load that waits for nothing has no trigger to miss.
  assert.deepEqual(voidBy(run(OURS, 360, { triggered: false }), { name: 'start', runs: 5 }), []);
  const said = judge([...EARLIER, ...runs(OURS, [360, 361, 362, 363]), run(OURS, 12, { rested: false })]);
  assert.equal(said.state, 'not measured');
  assert.deepEqual(said.why, ['quiet: 4 of 5 runs, 1 void (never at rest)']);
});

test('an earlier run that was void is no part of the spread', () => {
  const said = judge([...EARLIER, run('b', 700, { refused: ['filter 503'] }), ...runs(OURS, [459, 451, 479, 462, 470])]);
  assert.equal(said.state, 'measure');
});

test('other data, another load list or another limit is another series, never compared', () => {
  for (const other of [{ data: 'd2' }, { loads: 2 }, { limit: 1024 }]) {
    const said = judge([...EARLIER, ...runs(OURS, [900, 900, 900, 900, 900], other)], { series: { ...SERIES, ...other } });
    assert.equal(said.state, 'measure');
    assert.deepEqual(said.measure, [{ ...LAST, round: 1, loads: ['quiet'], why: 'too few runs of it in this series, on this machine as it is' }]);
  }
  // This image's own runs of another series are no runs of this one.
  assert.equal(judge([...EARLIER, ...runs(OURS, [360, 361, 362, 363, 364], { data: 'd2' })]).state, 'not measured');
});

test('another machine, kernel or Docker: the reference is measured again first', () => {
  for (const other of [{ machine: 'two' }, { kernel: '7.1' }, { docker: '30.0' }]) {
    const said = judge([...EARLIER, ...runs(OURS, [360, 361, 362, 363, 364], other)], { here: { ...HERE, ...other } });
    assert.equal(said.state, 'measure');
    assert.equal(said.measure[0].round, 1);
  }
});

test('a kill, a restart, an exit, an error in the log fails, whatever else the run was', () => {
  assert.deepEqual(brokenBy(run(OURS, 768, { killed: true })), ['killed at the limit']);
  assert.deepEqual(brokenBy(run(OURS, 768, { restarts: 1 })), ['restarted 1 times']);
  assert.deepEqual(brokenBy(run(OURS, 768, { exit: 101 })), ['ended by itself, exit 101']);
  assert.deepEqual(brokenBy(run(OURS, 400, { errors: ['server: a panic'] })), ['in the log: server: a panic']);
  const good = runs(OURS, [360, 361, 362, 363, 364]);
  const said = judge([...EARLIER, ...good, run(OURS, 768, { killed: true, ended: false, refused: ['filter closed'] })]);
  assert.equal(said.state, 'failed');
  assert.deepEqual(said.why, ['quiet: killed at the limit']);
  // Before a rise or missing runs: a failure is said first.
  assert.equal(judge([run(OURS, 768, { killed: true })]).state, 'failed');
  // The reference's own kill is not this image's.
  assert.equal(judge([...EARLIER, run('b', 768, { killed: true }), ...good]).state, 'green');
});

test('a kind of warning not on the list is a finding, never a failure', () => {
  const warned = { 'job ended in error': 517, 'a new one': 2 };
  const said = judge([...EARLIER, ...runs(OURS, [360, 361, 362, 363, 364], { warned })], { warnings: ['job ended in error'] });
  assert.equal(said.state, 'finding');
  assert.deepEqual(said.findings, ['a kind of warning not on the list: a new one']);
});

test('each figure and each load is judged, a figure a load has not is passed over', () => {
  const loads = [...LOADS, { name: 'busy', runs: 5, trigger: true }];
  const both = (tree, quiet, busy, took) => [...runs(tree, quiet), ...busy.map((most) => run(tree, most, { load: 'busy', took }))];
  const said = judge([...both('b', [351, 359, 362, 370, 379], [533, 526, 560, 540, 550], 4), ...both(OURS, [360, 361, 362, 363, 364], [530, 531, 532, 533, 534], 9)], { loads, figures: [MOST, { name: 'took', unit: 's', least: 1 }] });
  assert.equal(said.state, 'measure');
  assert.deepEqual(said.measure.map((m) => m.why), ['busy took 9 s, 5 s above the 4 of 0.19.10 (4 to 4)']);
});

test('with no release to compare with it says so, never plain green', () => {
  const said = judge(runs(OURS, [360, 361, 362, 363, 364]), { references: [] });
  assert.equal(said.state, 'green');
  assert.deepEqual(said.notes, ['nothing to compare with: the first of its series']);
});

test('a load alone in its kind must count and must not break, and is compared with nothing', () => {
  // The first start on the last release's data: what a release does once is no measure for the next one's.
  const loads = [...LOADS, { name: 'upgrade', runs: 3, trigger: true, alone: true }];
  const upgrades = (most, over) => most.map((m) => run(OURS, m, { load: 'upgrade', ...over }));
  const ours = [...EARLIER, ...runs(OURS, [360, 361, 362, 363, 364])];
  assert.equal(judge([...ours, ...upgrades([900, 901, 902])], { loads }).state, 'green');
  assert.deepEqual(judge([...ours, ...upgrades([900, 901])], { loads }).why, ['upgrade: 2 of 3 runs']);
  assert.deepEqual(judge([...ours, ...upgrades([700, 701, 768], { killed: true })], { loads }).why, ['upgrade: killed at the limit']);
});

test('a record is one line of a note, read back as written; what it does not know is said', () => {
  const one = run(OURS, 360);
  assert.match(lineOf(one), /^ {2}memory-run \{.*\}$/);
  assert.ok(!lineOf(one).includes('\n'));
  const note = `release 2026-12-25T00:00:00Z abc\nmemory 0 2400s 0 crates compiled\n${lineOf(one)}\n  memory-run {"format":99,"tree":"a"}\n  memory-run {broken\n`;
  assert.deepEqual(recordsOf(note), { records: [one], unread: 2 });
});

test('a rise too small to matter is recorded and not named, however steady', () => {
  const steady = (n) => [n - 1, n, n, n, n + 1];
  const said = (from, to, over) => judge([...runs('b', steady(from), BEFORE), ...runs(OURS, steady(to))], over).state;
  // Under 10 MB nothing, from 10 on a rise; past 500 MB two in a hundred of the older median.
  assert.equal(said(362, 371), 'green');
  assert.equal(said(362, 372), 'measure');
  assert.equal(said(600, 611), 'green');
  assert.equal(said(600, 612), 'measure');
  // The second time the same floor: a rise shrunk under it is none.
  const again = [...runs('b', steady(362), { round: 2 }), ...runs(OURS, steady(368), { round: 2 })];
  assert.equal(judge([...runs('b', steady(362), BEFORE), ...runs(OURS, steady(382)), ...again]).state, 'green');
});

test('rises each under the floor add up to one against the first release of the series', () => {
  const steady = (n) => [n - 1, n, n, n, n + 1];
  const records = [...runs('e', steady(362), BEFORE), ...runs('b', steady(370), BEFORE), ...runs(OURS, steady(378))];
  assert.equal(judge(records).state, 'green');
  assert.deepEqual(judge(records, { references: [LAST, FIRST] }).measure.map((m) => m.why), ['quiet most 378 MB, 16 MB above the 362 of 0.19.9 (361 to 363)']);
});

test('all runs are compared with all, so one high earlier run does not hide a rise', () => {
  // The median, 402, is below the earlier runs' highest, yet four of the five are above four of theirs.
  const earlier = runs('b', [350, 352, 355, 358, 420], BEFORE);
  const said = judge([...earlier, ...runs(OURS, [398, 400, 402, 404, 406])]);
  assert.equal(said.state, 'measure');
  assert.equal(said.measure[0].why, 'quiet most 402 MB, 47 MB above the 355 of 0.19.10 (350 to 420)');
  // Equal runs are half above each other: nothing.
  assert.equal(judge([...runs('b', [360, 360, 360, 360, 360], BEFORE), ...runs(OURS, [360, 360, 360, 360, 360])]).state, 'green');
});

test('a load says how many runs it needs, and more runs find a smaller rise', () => {
  const nine = [{ name: 'quiet', runs: 9, trigger: true }];
  const earlier = runs('b', [520, 530, 540, 550, 560, 570, 580, 590, 600], BEFORE);
  const ours = [545, 555, 565, 575, 585, 595, 605, 615, 625];
  assert.deepEqual(judge([...earlier, ...runs(OURS, ours.slice(0, 8))], { loads: nine }).why, ['quiet: 8 of 9 runs']);
  assert.equal(judge([...earlier, ...runs(OURS, ours)], { loads: nine }).state, 'measure');
  assert.equal(judge([...earlier.slice(0, 5), ...runs(OURS, ours.slice(0, 5).map((n) => n - 15))]).state, 'green');
});

test('the pairs a rise needs are those chance reaches in at most one of twelve', () => {
  assert.deepEqual([5, 7, 9].map(needed), [20, 36, 57]);
});

test('how often it is wrong by chance is worked out, not guessed', () => {
  // Five and five of the same: 19 of 252 orders have 20 pairs or more; both times.
  assert.equal(falseAlarm(5, 1).toFixed(4), '0.0057');
  assert.equal(falseAlarm(9, 1).toFixed(4), '0.0065');
  assert.equal(falseAlarm(5, 10).toFixed(3), '0.055');
});

const wait = (over = {}) => ({ job: 'crate:facts', need: 134, used: 430, seconds: 900, ...over });

test('a job that waited for memory where the last release had none waiting is a finding by itself', () => {
  const ours = runs(OURS, [359, 351, 379, 362, 370]).map((r, i) => (i < 3 ? { ...r, waits: [wait({ used: 430 + i, seconds: i ? null : 900 })] } : r));
  const said = judge([...EARLIER, ...ours]);
  assert.equal(said.state, 'finding');
  assert.deepEqual(said.findings, ['quiet: crate:facts waited for room in 3 of 5 runs, up to 900 s, for 134 MB with up to 432 MB in use; in none of 0.19.10']);
  // No job named in the log, and no wait seen to its end.
  const unnamed = judge([...EARLIER, ...runs(OURS, [359, 351, 379, 362, 370], { waits: [wait({ job: null, seconds: null })] })]);
  assert.deepEqual(unnamed.findings, ['quiet: a job waited for room in 5 of 5 runs, its end not seen, for 134 MB with up to 430 MB in use; in none of 0.19.10']);
});

test('a wait the last release had too is told, and no finding; against the first of the series it still is one', () => {
  const waited = { waits: [wait()] };
  const both = [...runs('b', [359, 351, 379, 362, 370], { ...BEFORE, ...waited }), ...runs(OURS, [359, 351, 379, 362, 370], waited)];
  const said = judge(both);
  assert.equal(said.state, 'green');
  assert.match(said.notes.join(), /^quiet: crate:facts waited for room in 5 of 5 runs, .*; as with 0\.19\.10$/);
  const older = judge([...both, ...runs('e', [359, 351, 379, 362, 370], BEFORE)], { references: [LAST, FIRST] });
  assert.match(older.findings.join(), /; in none of 0\.19\.9$/);
});

test('a wait in a load no other release ran is a finding that says so', () => {
  const alone = { name: 'upgrade', runs: 1, trigger: true, alone: true };
  const said = judge([...EARLIER, ...runs(OURS, [359, 351, 379, 362, 370]), run(OURS, 360, { load: 'upgrade', waits: [wait()] })], { loads: [...LOADS, alone] });
  assert.match(said.findings.join(), /^upgrade: crate:facts waited .*; no other release's runs to hold it to$/);
});

test('a release whose records have no word of waits is said to be not known, never to have waited in none', () => {
  // 0.20.0's records, by its own tool, held none; its logs of 2026-12-25 held three waits, and the step said "in none of 0.20.0".
  const wordless = (tree, over) => runs(tree, [359, 351, 379, 362, 370], { ...BEFORE, waits: undefined, ...over });
  const ours = runs(OURS, [359, 351, 379, 362, 370], { waits: [wait()] });
  const lone = judge([...wordless('b'), ...ours]);
  assert.equal(lone.state, 'finding');
  assert.match(lone.findings.join(), /^quiet: crate:facts waited .*; not known of 0\.19\.10$/);
  const older = [...wordless('b'), ...runs('e', [359, 351, 379, 362, 370], BEFORE), ...ours];
  assert.match(judge(older, { references: [LAST, FIRST] }).findings.join(), /; in none of 0\.19\.9; not known of 0\.19\.10$/);
  const had = [...wordless('b'), ...runs('e', [359, 351, 379, 362, 370], { ...BEFORE, waits: [wait()] }), ...ours];
  const said = judge(had, { references: [LAST, FIRST] });
  assert.deepEqual(said.findings, []);
  assert.match(said.notes.join(), /; as with 0\.19\.9; not known of 0\.19\.10$/);
  // Measured again by a tool that says so, those runs are the word on it.
  const again = runs('b', [359, 351, 379, 362, 370], { round: 2 });
  assert.match(judge([...wordless('b'), ...again, ...ours]).findings.join(), /; in none of 0\.19\.10$/);
});

test('a run ended at the wait counts with what it reached, though never at rest', () => {
  const load = LOADS[0];
  assert.deepEqual(voidBy(run(OURS, 360, { rested: false, cut: 'at the wait' }), load), []);
  assert.deepEqual(voidBy(run(OURS, undefined, { rested: false, cut: 'at the ceiling' }), load), ['no figure for most']);
  assert.deepEqual(voidBy(run(OURS, 360, { rested: false }), load), ['never at rest']);
});

test('a run ended at its ceiling is a finding by itself, and three times the median of the whole runs is the ceiling', () => {
  const ours = runs(OURS, [359, 351, 379, 362, 370]).map((r, i) => (i === 2 ? { ...r, rested: false, cut: 'at the ceiling', lasted: 660 } : r));
  const said = judge([...EARLIER, ...ours]);
  assert.equal(said.state, 'finding');
  assert.deepEqual(said.findings, ['quiet: a run was still at it after 660 s and was ended']);
  assert.equal(typeof memory.ceilingOf, 'function', 'no run has a ceiling');
  const lasted = [200, 210, 190, 220].map((s) => run('b', 360, { lasted: s }));
  assert.equal(memory.ceilingOf([...lasted, run('b', 360, { lasted: 1100, cut: 'at the wait' })], 'quiet'), 630);
  assert.equal(memory.ceilingOf(lasted, 'busy'), 900);
  assert.equal(memory.ceilingOf([run('b', 360)], 'quiet'), 900);
});
