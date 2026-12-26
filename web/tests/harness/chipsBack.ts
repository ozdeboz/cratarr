// A quick crate's conditions read back as chips (lib/lists/quickCrate's chipsOf), as the quick crate tests check them:
// nothing left unread, and each chip as its reading's kind and value and whether it is a "not".
import assert from 'node:assert/strict';

const { chipsOf } = await import('../../src/lib/lists/quickCrate.ts');

/** `rows` read back: nothing left over, the chips as `expected` ([kind, value, not] each). Gives the chips. */
export function readBack(rows: Parameters<typeof chipsOf>[0], expected: [string, string, boolean][]) {
  const back = chipsOf(rows);
  assert.deepEqual(back.rest, []);
  assert.deepEqual(
    back.chips.map((c) => [c.reading.kind, c.reading.value, !!c.not]),
    expected,
  );
  return back.chips;
}
