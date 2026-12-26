// A counted play as one rule (decision 0022, amended; the audit of 2026-12-10, I20 and M2): the page counts by rules::plays in
// rules.wasm, checked here against shared/rules.json's `plays` rows, the same rows the server's and the app's tests read. A seek
// past 90% counted and scrobbled a play; now half the track or four minutes actually listened count, a seek never listening.
// rules.wasm is rebuilt at batch assembly (the batching rules): until then the table's tests are red.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const at = (f: string) => readFileSync(new URL(f, import.meta.url));
const { plays } = JSON.parse(at('../../shared/rules.json').toString('utf8'));
const { countsWith, listenedWith, listening } = await import('../src/lib/wasm/plays.ts');
const wasm = (await (await import('../src/lib/wasm/brakeRules.ts')).instantiateRules(at('../src/lib/wasm/rules.wasm'))) as never;
const read = (f: string) => at(`../src/${f}`).toString('utf8').replace(/\r\n/g, '\n');

test('rules.wasm carries the rule', () => {
  for (const f of ['play_heard_ms', 'play_counts']) assert.equal(typeof (wasm as Record<string, unknown>)[f], 'function', `${f}: rebuild rules.wasm`);
});

test('S1–S4: a hearing, sample by sample, listens and counts as the table says', () => {
  for (const c of plays.listen) {
    let l = listening();
    for (const [at, wall] of c.samples) l = listenedWith(wasm, l, at, wall);
    assert.equal(l.listenedMs, c.listened_ms, `${c.row}: listened`);
    assert.equal(countsWith(wasm, l.listenedMs, c.length_ms), c.counts, `${c.row}: counts`);
  }
});

test('C1–C8: half the track or four minutes, a length not known four minutes', () => {
  for (const c of plays.counts) assert.equal(countsWith(wasm, c.listened_ms, c.length_ms), c.counts, c.row);
});

test("the page's player keeps no copy of the rule, and counts what was listened", () => {
  const p = read('lib/playing/output.svelte.ts');
  assert.doesNotMatch(p, /PLAYED_AT/, 'no 90% of its own');
  assert.match(p, /countsWith\(/, 'it counts by the rule');
  assert.match(p, /listenedWith\(/, 'from what was listened, not how far the position got');
});
