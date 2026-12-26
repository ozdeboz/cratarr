// A change's first try and its resend judge one answer by one rule (lib/core/outbox's `outcomeOf`; the audit of 2026-12-10,
// M26). The first try let go of anything but "not reached": a heart set while a step ran (409, Retry-After) was dropped with
// an error, though had it waited in the outbox it was sent a moment later.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import '../harness/pageGlobals.ts';

// A page online: its window, its timers let go at the end, no media query matching.
const every = setInterval;
Object.assign(globalThis, {
  window: globalThis,
  matchMedia: () => ({ matches: false, addEventListener() {} }),
  setInterval: (...args: Parameters<typeof setInterval>) => every(...args).unref(),
});
Object.defineProperty(globalThis, 'navigator', { value: { onLine: true, serviceWorker: { addEventListener() {} } }, configurable: true });

/** What Cratarr answers each change, in turn; then 200. */
let answers: Response[] = [];
const asked: string[] = [];
globalThis.fetch = (async (input: string, init?: RequestInit) => {
  if ((init?.method ?? 'GET') === 'GET') return new Response('{}', { headers: { 'content-type': 'application/json' } });
  asked.push(String(input));
  return answers.shift() ?? new Response('{"done":true}', { headers: { 'content-type': 'application/json' } });
}) as typeof fetch;
const said = (status: number, error: string, headers: Record<string, string> = {}) =>
  new Response(JSON.stringify({ error }), { status, headers: { 'content-type': 'application/json', ...headers } });

const { accountLearnt } = await import('../../src/lib/core/account.ts');
const { laterJson } = await import('../../src/lib/core/api.ts');
const { later } = await import('../../src/lib/core/later.svelte.ts');
accountLearnt('ann');

/** Waits until the outbox is empty, or a few seconds have gone. */
async function drained() {
  for (let n = 0; n < 60 && later.list.length; n++) await new Promise((ok) => setTimeout(ok, 50));
}
/** A heart set, with the first answers given: what the call gave, or the error it threw. */
async function heart(...first: Response[]) {
  later.list = [];
  asked.length = 0;
  answers = first;
  try {
    return { value: await laterJson('/api/x/heart', { on: true }, () => ({ standIn: true })) };
  } catch (e) {
    return { thrown: e instanceof Error ? e.message : String(e) };
  }
}

test('turned down in Cratarr\'s words, a first try is let go and said, as a resend is', async () => {
  assert.deepEqual(await heart(said(422, 'No such playlist.')), { thrown: 'No such playlist.' });
  assert.deepEqual(later.list, []);
  assert.deepEqual(await heart(said(403, 'Only its owner changes it.')), { thrown: 'Only its owner changes it.' });
  assert.deepEqual(later.list, []);
});

test('a first try answered "a step is at work, again in a moment" waits and is sent then', async () => {
  const r = await heart(said(409, 'A step is running.', { 'Retry-After': '1' }));
  assert.deepEqual(r, { value: { standIn: true } }, 'not dropped, not an error');
  await drained();
  assert.deepEqual(later.list, [], 'sent a moment later');
  assert.deepEqual(asked, ['/api/x/heart', '/api/x/heart']);
});

test('a first try answered by a Cratarr not well (500) waits in the outbox, as a resend does', async () => {
  const r = await heart(said(500, 'The store is busy.'), said(500, 'The store is busy.'));
  assert.deepEqual(r, { value: { standIn: true } }, 'not dropped, not an error');
  assert.deepEqual(later.list.map((c) => c.path), ['/api/x/heart']);
});
