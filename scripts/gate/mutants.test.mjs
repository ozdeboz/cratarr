// The pure core's missed mutants against their list (mutants.mjs), by hand vectors. Run by the gate's plan step
// (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { compare, keyOf, rewritten, shardsOf } from './mutants.mjs';

test("a miss is keyed by its file and what was changed, not its place", () => {
  assert.equal(keyOf('rules/src/radio.rs:454:9: replace < with <= in pick'), 'rules/src/radio.rs: replace < with <= in pick');
  assert.equal(keyOf('crates/domain/src/facts.rs:12:5: replace facts -> bool with true'), 'crates/domain/src/facts.rs: replace facts -> bool with true');
});

test('a miss moved by an edit above it is the same miss', () => {
  assert.deepEqual(compare(['rules/src/a.rs:90:1: replace f -> u8 with 0'], ['rules/src/a.rs: replace f -> u8 with 0']), { found: [], gone: [] });
});

test('a new miss is found, a caught one is gone', () => {
  assert.deepEqual(compare(['rules/src/a.rs:1:1: replace f -> u8 with 1'], ['rules/src/a.rs: replace f -> u8 with 0']), {
    found: ['rules/src/a.rs: replace f -> u8 with 1'],
    gone: ['rules/src/a.rs: replace f -> u8 with 0'],
  });
});

test('a key standing twice counts twice', () => {
  const missed = ['rules/src/a.rs:1:1: delete !', 'rules/src/a.rs:9:1: delete !'];
  assert.deepEqual(compare(missed, ['rules/src/a.rs: delete !']), { found: ['rules/src/a.rs: delete !'], gone: [] });
  assert.deepEqual(compare(missed.slice(0, 1), ['rules/src/a.rs: delete !', 'rules/src/a.rs: delete !']), { found: [], gone: ['rules/src/a.rs: delete !'] });
});

// A landing tests the mutants in its own diff (cargo-mutants' --in-diff, the gate's mutants step): a known miss outside it
// was not tested, so it is neither gone nor dropped; the list is rewritten only where the run tested.
test("a known miss outside the run's slice is not gone", () => {
  const known = ['rules/src/a.rs: replace f -> u8 with 0', 'rules/src/b.rs: replace g -> bool with true'];
  const tested = ['rules/src/a.rs:3:1: replace f -> u8 with 0'];
  assert.deepEqual(compare([], known, tested), { found: [], gone: ['rules/src/a.rs: replace f -> u8 with 0'] });
});

test("the list is rewritten only where the run tested", () => {
  const known = ['rules/src/a.rs: replace f -> u8 with 0', 'rules/src/b.rs: replace g -> bool with true'];
  const tested = ['rules/src/a.rs:3:1: replace f -> u8 with 0', 'rules/src/a.rs:9:1: replace h -> u8 with 1'];
  assert.deepEqual(rewritten(known, ['rules/src/a.rs:9:1: replace h -> u8 with 1'], tested), [
    'rules/src/a.rs: replace h -> u8 with 1',
    'rules/src/b.rs: replace g -> bool with true',
  ]);
});

test('a slice runs as shards side by side', () => {
  assert.deepEqual(shardsOf('1/4', 3), ['3/12', '4/12', '5/12']);
});
