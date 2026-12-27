// Undo of several things at once says how many were undone where one can't be any more, and why (the audit of 2026-12-24, item 9;
// lib/ui/undo): it said "Undone." for all of them, or that it failed with half of it undone. Red first: "Undone.".
import { beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import '../harness/pageGlobals.ts';

let answer: unknown = {};
globalThis.fetch = (async (path: string) =>
  new Response(JSON.stringify(String(path).includes('/api/undo') ? answer : {}), { headers: { 'content-type': 'application/json' } })) as typeof fetch;
const { withUndo } = await import('../../src/lib/ui/undo.svelte.ts');
const { toast } = await import('../../src/lib/core/toast.svelte.ts');

const undone = async (tokens: string[]) => {
  withUndo('Added to 3 playlists.', tokens);
  await toast.current?.act?.run();
  for (let i = 0; i < 20; i++) await new Promise((go) => setImmediate(go));
  return { text: toast.current?.text, act: toast.current?.act?.label, tone: toast.current?.tone };
};
beforeEach(() => toast.dismiss());
const refused = (token: string) => ({ token, status: 409, error: 'That was undone already.' });

test('all of them undone', async () => {
  answer = { redo: ['c4', 'c5'], restored: [] };
  assert.deepEqual(await undone(['c1', 'c2']), { text: 'Undone.', act: 'Redo', tone: undefined });
});

test('one that could not be: how many were, why it was not, and Redo for the others', async () => {
  answer = { redo: ['c4', 'c5'], restored: [], refused: [refused('c2')] };
  assert.deepEqual(await undone(['c1', 'c2', 'c3']), { text: '2 of 3 undone. That was undone already.', act: 'Redo', tone: 'warn' });
});

test('none of them: said as a failure', async () => {
  answer = { redo: [], restored: [], refused: [refused('c1'), refused('c2')] };
  const said = await undone(['c1', 'c2']);
  assert.deepEqual([said.text, said.act, said.tone], ['That was undone already.', undefined, 'error']);
});
