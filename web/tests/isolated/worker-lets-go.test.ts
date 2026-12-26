// An ask the page lets go of ends in the worker too (APP-7): the real worker (public/sw.js) on stand-ins, asked by the page's real
// lib/core/api. A browser tells no worker of the page's abort: its fetch went on, holding one of the few connections there are.
// In a real browser: e2e/search-first.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import '../harness/pageGlobals.ts';
import { worker } from '../harness/serviceWorker.ts';

const api = (await import('../../src/lib/core/api.ts')) as Record<string, any>;
const g = globalThis as Record<string, unknown>;
const later = (ms: number) => new Promise((go) => setTimeout(go, ms));

/** A worker with ann signed in, whose network never answers; what went out to it, and `page()`: a page it carries. */
async function carried() {
  const w = worker();
  await w.tell({ type: 'account', name: 'ann' });
  const out: { path: string; signal?: AbortSignal }[] = [];
  w.net.answer = (path, signal) =>
    new Promise((_, no) => {
      out.push({ path, signal });
      signal?.addEventListener('abort', () => no(signal.reason));
    });
  Object.defineProperty(globalThis, 'navigator', { value: { onLine: true, serviceWorker: { controller: { postMessage: (data: unknown) => void w.tell(data) } } }, configurable: true });
  g.fetch = (path: string, init: RequestInit) =>
    Promise.race([
      w.ask(path, { headers: new Headers(init.headers) }),
      new Promise((_, no) => init.signal!.addEventListener('abort', () => no(init.signal!.reason))),
    ]);
  return { w, out };
}
const going = (out: { signal?: AbortSignal }[]) => out.map((o) => !o.signal?.aborted);

test('an ask let go of ends in the worker; another of the same address goes on', async () => {
  const { out } = await carried();
  const [a, b] = [new AbortController(), new AbortController()];
  const said: string[] = [];
  for (const c of [a, b]) api.playlistRows('p1', undefined, c.signal).catch((e: Error) => said.push(e.name));
  await later(20);
  assert.deepEqual(going(out), [true, true], 'both on their way');
  a.abort();
  await later(20);
  assert.deepEqual(going(out), [false, true], "the one let go of ended, its connection free; the other's not");
  assert.deepEqual(said, ['AbortError'], 'to who asked, an abort: no failure');
});

test('let go of says nothing about whether Cratarr is there', async () => {
  const { w, out } = await carried();
  const never = w.net.answer;
  w.net.answer = async () => new Response('{"rows":[]}');
  await w.ask('/api/playlists/p2/rows');
  w.net.answer = never;
  const c = new AbortController();
  api.playlistRows('p1', undefined, c.signal).catch(() => {});
  await later(20);
  c.abort();
  await later(20);
  assert.deepEqual(going(out), [false]);
  // Taken for away, the worker would answer the next read from its last copy after 400 ms.
  const next = w.ask('/api/playlists/p2/rows').then(() => 'its last copy');
  assert.equal(await Promise.race([next, later(1200).then(() => 'still asked')]), 'still asked');
});

test("a picture's ask is let go of by its address, by its own page alone", async () => {
  const { w, out } = await carried();
  const cover = '/api/albums/cratarr/al-9/cover?size=300';
  void w.ask(cover).catch(() => {});
  await later(20);
  await Promise.race([w.tell({ type: 'let-go', asks: [cover] }, 'another page'), later(50)]);
  assert.deepEqual(going(out), [true], "another page's word ends nothing here");
  await w.tell({ type: 'let-go', asks: [cover] });
  assert.deepEqual(going(out), [false]);
});

test('a page from before, whose asks have no name, is carried as it was', async () => {
  const { w } = await carried();
  w.net.answer = async () => new Response('{"rows":[1]}');
  assert.deepEqual(await (await w.ask('/api/playlists/p3/rows'))!.json(), { rows: [1] });
});
