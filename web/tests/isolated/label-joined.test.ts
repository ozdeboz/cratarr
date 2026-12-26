// LVA.3's label row (SCENARIOS-DC3 LVA.3, MATCH.8 (e); TP12): a label joined into another, told by the live channel (`changed {
// store: "catalogue", rev, ids: [{ id: la-306, op: "merged", into: la-301 }] }`, app/events.rs `labels_told`), re-keys every level of
// the panel's history and its address to the one it went into, as an artist's join does.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import '../harness/pageGlobals.ts';
import { visit } from '../harness/pageHistory.ts';

// A history that keeps its address, as a browser's, on the Library.
visit('#/library');

test("LVA.3's label row: the stream's label join re-keys the panel, its history and its address", async () => {
  const panelMod = (await import('../../src/lib/core/panel.svelte.ts')) as Record<string, any>;
  const { panel, viewPlaylist, viewOver, backOne } = panelMod;
  const { emit } = await import('../../src/lib/core/events.svelte.ts');
  viewPlaylist('label:la-306');
  viewOver('label:la-313');
  viewOver('label:la-306');
  assert.equal(typeof panelMod.labelJoined, 'function', 'panel.labelJoined: every level of the history re-keyed');
  await import('../../src/lib/core/cache.svelte.ts');
  emit('changed', { store: 'catalogue', rev: 160, ids: [{ id: 'la-306', op: 'merged', into: 'la-301' }] });
  assert.equal(panel.viewed, 'label:la-301', 'the open level');
  assert.ok(location.href.includes(encodeURIComponent('label:la-301')), `the address: ${location.href}`);
  assert.ok(!location.href.includes('la-306'));
  backOne();
  assert.equal(panel.viewed, 'label:la-313');
  backOne();
  assert.equal(panel.viewed, 'label:la-301', 'the history');
});
