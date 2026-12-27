// The memory step's course (scripts/gate/memory-step.mjs) with invented runs: no Docker, no server.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { orderOf, session } from './memory-step.mjs';

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), 'utf8');
const LOADS = [
  { name: 'start', runs: 5, along: true },
  { name: 'quiet', runs: 5, trigger: true },
  { name: 'busy', runs: 9, trigger: true },
  { name: 'upgrade', runs: 3, trigger: true, alone: true },
];
const OURS = { name: 'this image', tree: 'a' };
const LAST = { name: '0.19.10', tree: 'b' };
const FIGURES = [{ name: 'most', unit: 'MB', least: 10 }];
const whole = { rest: 250, gap: 0.05, rested: true, triggered: true, ended: true, asked: 0, refused: [], killed: false, restarts: 0, exit: 0, errors: [], warned: {} };

/** A session over a machine whose runs hold `most(image, load, n)` MB, the n-th of that image's and load's; its verdict, the runs
 *  asked for and the records kept. */
function played(most, over = {}, past = []) {
  const [asked, kept, times, hows] = [[], [], new Map(), []];
  const measure = (image, load, how) => {
    hows.push({ key: `${image.tree} ${load}`, ...how });
    const key = `${image.tree} ${load}`;
    const n = times.get(key) ?? 0;
    times.set(key, n + 1);
    asked.push(key);
    const own = { ...whole, load, most: 300 + (n % 3), ...most(image, load, n) };
    return load === 'upgrade' ? [own] : [{ ...whole, load: 'start', most: 200 + (n % 3) }, own];
  };
  let at = 0;
  const verdict = session({
    loads: LOADS, figures: FIGURES, warnings: [], series: { loads: 1, data: 'd', limit: 768 }, here: { machine: 'one', kernel: 'k', docker: 'd' },
    ours: OURS, references: [LAST], past, measure, keep: (r) => kept.push(r), id: 's1', now: () => new Date(1e12 + 1000 * at++).toISOString(), ...over,
  });
  const count = (key) => asked.filter((a) => a === key).length;
  return { verdict, asked, kept, count, hows };
}

test('the loads are mixed, each spread over the whole, and two images take turns at going first', () => {
  const one = orderOf(LOADS, [OURS]).map((r) => r.load);
  assert.equal(one.length, 17);
  assert.deepEqual(['quiet', 'busy', 'upgrade'].map((l) => one.filter((x) => x === l).length), [5, 9, 3]);
  assert.ok(!one.includes('start'));
  // No load is over before another has begun, nor bunched at an end.
  for (const load of ['quiet', 'busy', 'upgrade']) assert.ok(one.indexOf(load) < 6 && one.lastIndexOf(load) > 10, `${load}: ${one}`);
  const two = orderOf([LOADS[1]], [OURS, LAST]).map((r) => r.image.tree);
  assert.deepEqual(two, ['a', 'b', 'b', 'a', 'a', 'b', 'b', 'a', 'a', 'b']);
});

test('the same image against itself: the last release is measured once here, and nothing is said', () => {
  const { verdict, count } = played(() => ({}));
  assert.equal(verdict.state, 'green');
  assert.deepEqual(verdict.findings, []);
  // The last release had no runs on this machine: its own first, of the loads that are compared.
  assert.deepEqual([count('a quiet'), count('a busy'), count('a upgrade')], [5, 9, 3]);
  assert.deepEqual([count('b quiet'), count('b busy'), count('b upgrade')], [5, 9, 0]);
});

test('an image that holds 100 MB more is found, after the two were measured in turn', () => {
  const { verdict, count, kept } = played((image) => (image.tree === 'a' ? { most: 400 } : { most: 300 }));
  assert.equal(verdict.state, 'finding');
  assert.deepEqual(verdict.findings, [
    'quiet most 400 MB, 100 MB above the 300 of 0.19.10 (300 to 300), measured twice',
    'busy most 400 MB, 100 MB above the 300 of 0.19.10 (300 to 300), measured twice',
  ]);
  assert.deepEqual([count('a quiet'), count('b quiet'), count('a busy'), count('b busy')], [10, 10, 18, 18]);
  assert.deepEqual([...new Set(kept.map((r) => r.round))], [1, 2]);
});

test('earlier runs of the last release on this machine are not measured again', () => {
  const past = played(() => ({})).kept.filter((r) => r.tree === 'b').map((r) => ({ ...r, session: 's0', at: '2001-01-01T00:00:00.000Z' }));
  const { verdict, asked } = played(() => ({}), {}, past);
  assert.equal(verdict.state, 'green');
  assert.ok(asked.every((a) => a.startsWith('a ')));
});

test('a void run is made again, twice a load at most; then the step was not measured', () => {
  const twice = played((image, load, n) => (load === 'quiet' && n < 2 ? { refused: ['changes 503'] } : {}));
  assert.equal(twice.verdict.state, 'green');
  assert.equal(twice.count('a quiet'), 7);
  // Each run is on the record, the void ones too.
  assert.equal(twice.kept.filter((r) => r.tree === 'a' && r.refused.length).length, 2);
  const always = played((image, load) => (load === 'quiet' ? { rested: false } : {}));
  assert.equal(always.verdict.state, 'not measured');
  assert.deepEqual(always.verdict.why, ['quiet: 0 of 5 runs, 7 void (never at rest)']);
  assert.equal(always.count('b quiet'), 0);
});

test("the first run that waits for memory runs out, the image's later ones of that load are ended at the wait", () => {
  const { hows, verdict } = played((image, load, n) => (image.tree === 'a' && load === 'busy' && n >= 1 ? { waits: [{ job: 'crate:facts', need: 134, used: 430, seconds: null }] } : {}));
  const cuts = (key) => hows.filter((h) => h.key === key).map((h) => h.cut);
  assert.deepEqual(cuts('a busy'), [false, false, true, true, true, true, true, true, true]);
  assert.ok(!cuts('a quiet').some(Boolean) && !cuts('b busy').some(Boolean));
  assert.equal(verdict.state, 'finding');
});

test('each run is given its ceiling, and one ended at it is not made again', () => {
  const { hows, count, verdict } = played((image, load, n) => ({ lasted: 200, ...(load === 'quiet' && image.tree === 'a' && n === 1 ? { cut: 'at the ceiling', rested: false, triggered: false, lasted: 600 } : {}) }));
  const quiet = hows.filter((h) => h.key === 'a quiet').map((h) => h.ceiling);
  assert.deepEqual(quiet, [900, 600, 600, 600, 600]);
  assert.equal(count('a quiet'), 5);
  assert.equal(verdict.state, 'not measured');
  assert.match(verdict.findings.join(), /^quiet: a run was still at it after 600 s and was ended$/);
});

test('a kill ends the step at once', () => {
  const { verdict, asked } = played((image, load) => (load === 'busy' ? { killed: true, ended: false } : {}));
  assert.equal(verdict.state, 'failed');
  assert.deepEqual(verdict.why, ['busy: killed at the limit']);
  assert.equal(asked.at(-1), 'a busy');
  assert.ok(asked.length < 4);
});

test('a last release that cannot be measured here ends as not measured, never in circles', () => {
  const { verdict, count } = played((image) => (image.tree === 'b' ? { refused: ['filter 503'] } : {}));
  assert.equal(verdict.state, 'not measured');
  assert.equal(count('b quiet'), 7);
});

test('a record holds whose run it was, where and when', () => {
  const { kept } = played(() => ({}));
  const { format, tree, session: id, round, at, machine, kernel, docker, limit, loads, data } = kept[0];
  assert.deepEqual({ format, tree, id, round, machine, kernel, docker, limit, loads, data }, { format: 1, tree: 'a', id: 's1', round: 1, machine: 'one', kernel: 'k', docker: 'd', limit: 768, loads: 1, data: 'd' });
  assert.match(at, /^\d{4}-\d\d-\d\dT/);
});

test('the lines the loads wait for are the ones the server logs', () => {
  const wanted = [...read('tools/image-memory/figures.py').matchAll(/^(FACTS|COMPARED|BEGINS|ENDS|ROOM|AGAIN|GOES|TOLD) = '([^']+)'$/gm)].map((m) => [m[1], m[2]]);
  assert.deepEqual(wanted.map(([name]) => name), ['FACTS', 'COMPARED', 'BEGINS', 'ENDS', 'ROOM', 'AGAIN', 'GOES', 'TOLD']);
  const passes = 'server/crates/catalogue/src/catalogue_ext/folders.rs';
  const waits = 'server/crates/core/src/memwatch.rs';
  const said = {
    FACTS: 'server/crates/app/src/app/app_catalogue/mod.rs', COMPARED: 'server/crates/discography/src/serve/served_library.rs', BEGINS: passes, ENDS: passes,
    ROOM: waits, AGAIN: waits, GOES: waits, TOLD: waits,
  };
  // Written there, or handed to the one that writes a wait's lines (`Waiting::say`).
  for (const [name, text] of wanted) assert.match(read(said[name]), new RegExp(`(?:tracing::info!\\(target: "[a-z]+"|self\\.say\\(m), .*"${text}`), `${name}: ${text}`);
});

test("the step's own list: the loads it asks of the measuring tool, the anchor with its date", () => {
  const list = JSON.parse(read('scripts/gate/memory.json'));
  assert.deepEqual(list.loads.map((l) => [l.name, l.runs]), [['start', 5], ['quiet', 5], ['busy', 9], ['upgrade', 3]]);
  assert.deepEqual(list.figures.map((f) => f.name), ['most', 'burst', 'rest', 'took']);
  for (const kept of [list.anchor, list.last]) assert.match(`${kept.version} ${kept.commit} ${kept.since}`, /^\d+\.\d+\.\d+ [0-9a-f]{40} \d{4}-\d\d-\d\d$/);
});
