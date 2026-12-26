// The crates' part of the preferences read back (lib/crates/cratePrefs): each crate's view and each crate being made kept only
// where it is understood, the rest of the saved map dropped; the records' order and the Crates page's own order as saved where
// they are known ones. Nobody signed in here: the device's copy, and nobody's own (`cratarr-prefs-`) for the personal fields.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import '../harness/pageGlobals.ts';
import '../harness/pageWindow.ts';

const { placeKeysOf } = await import('../../src/lib/lists/lists.ts');
/** A Crates page order of the one table's other than the default. */
const ORDER = placeKeysOf('crates').find((k) => k !== 'own');
const DRAFT = { name: 'Begun', conditions: [], off: [] };
localStorage.setItem('cratarr-prefs', JSON.stringify({ crateRecordSort: { key: 'year', down: true }, crateOrder: ORDER, crateDown: true }));
localStorage.setItem(
  'cratarr-prefs-',
  JSON.stringify({
    crateViews: { a: 'records', b: 'tracks', c: 'grid', d: null },
    crateDrafts: { new: DRAFT, x: null, y: 'text', z: { conditions: 'none' } },
  }),
);
const { cratePrefs } = await import('../../src/lib/crates/cratePrefs.ts');

test("each crate's view kept where it is records or tracks; the rest of the map dropped", () => {
  assert.deepEqual({ ...cratePrefs.crateViews }, { a: 'records', b: 'tracks' });
});

test('each crate being made kept where it has its conditions; the rest dropped', () => {
  assert.deepEqual(JSON.parse(JSON.stringify(cratePrefs.crateDrafts)), { new: DRAFT });
});

test("the records' order and the page's own order as saved, being known ones", () => {
  assert.ok(ORDER, 'the table holds an order of the Crates page besides its own');
  assert.deepEqual({ ...cratePrefs.crateRecordSort }, { key: 'year', down: true });
  assert.equal(cratePrefs.crateOrder, ORDER);
  assert.equal(cratePrefs.crateDown, true);
});
