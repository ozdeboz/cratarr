// When the measuring page's sound began (web/e2e/first-sound.mjs), by readings of the place as the page makes them.
import { test } from 'node:test';
import assert from 'node:assert/strict';

const { hear, SILENT } = await import('../e2e/first-sound.mjs');

/** The reading the sound began at, of a place read every `every` ms; none where it did not in `ms`. */
function begunAt(place: (at: number) => number | undefined, every = 10, ms = 2000) {
  let state = SILENT;
  for (let at = 0; at <= ms; at += every) {
    state = hear(state, at, place(at));
    if (state.begun) return state.begun;
  }
  return null;
}

/** A place that keeps up with the clock from `from` on, told a block of `block` ms at a time. */
const steady = (from: number, block: number) => (at: number) => (at < from ? 0 : Math.floor((at - from) / block) * block + block);

test('sound that keeps up began at its first movement, not when that was known', () => {
  assert.deepEqual(begunAt(steady(300, 10)), { at: 310, heard: 20 });
});

test('an output just woken that says two blocks and stands has not begun: the sound after it has', () => {
  // Two blocks at 100 and 110 ms, half a second of nothing, then sound.
  const place = (at: number) => (at < 100 ? 0 : at < 110 ? 3 : at < 610 ? 6 : 6 + (at - 600));
  assert.deepEqual(begunAt(place), { at: 610, heard: 16 });
});

test('a place told in large steps keeps up all the same', () => {
  const begun = begunAt(steady(300, 46));
  assert.ok(begun && begun.at < 400, `began at ${begun?.at} ms`);
});

test('a page read once a second, as a hidden one is, still knows when it began', () => {
  assert.deepEqual(begunAt(steady(0, 10), 1000, 4000), { at: 1000, heard: 1010 });
});

test('no place at all, or one that goes away, is no sound', () => {
  assert.equal(begunAt(() => undefined), null);
  assert.equal(begunAt((at) => (at < 200 ? at : undefined)), null);
});
