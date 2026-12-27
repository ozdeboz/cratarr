// What this page tells Cratarr of its player (lib/playing/playOnTarget, the real one, on tests/harness/fakeStream): its reports, one on
// its way at a time, over a server that answers, or does not. The harness has no `window`, which is what starts a page being a player:
// that one module is given it as it loads, and the effect that connects is run by hand.
import { beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { setTimeout as passes } from 'node:timers/promises';
import type { PlayerReport } from '../../src/lib/generated/PlayerReport.ts';

registerHooks({
  load(url, context, next) {
    const r = next(url, context);
    return url.endsWith('/playing/playOnTarget.svelte.ts') ? { ...r, source: `const window = globalThis;${new TextDecoder().decode(r.source as Uint8Array)}` } : r;
  },
});
const { effects } = await import('../harness/pageGlobals.ts');
const { fromRest, player, settle, track } = await import('../harness/fakeStream.ts');
const { keptHere, local, playQueue } = player;
/** A report follows a change within this long (playOnTarget's reportSoon waits 250 ms). */
const SOON_MS = 350;

/** The reports sent, as they left the page; `silent`: the next one is taken and never answered. */
const server = { reports: [] as PlayerReport[], silent: false };
/** The time limits the page's requests were given, each run out by hand. */
const limits: { ms: number; out: () => void }[] = [];
const streams = globalThis.fetch;
globalThis.fetch = (async (input: string, init?: RequestInit) => {
  if (!/^\/api\/players\/[^/]+\/state$/.test(String(input))) return streams(input, init);
  server.reports.push(JSON.parse(String(init?.body)) as PlayerReport);
  if (!server.silent) return new Response('{}');
  server.silent = false;
  return new Promise((_, gone) => init?.signal?.addEventListener('abort', () => gone(init.signal?.reason)));
}) as typeof fetch;
AbortSignal.timeout = (ms: number) => {
  const ctl = new AbortController();
  limits.push({ ms, out: () => ctl.abort(new DOMException('The operation timed out.', 'TimeoutError')) });
  return ctl.signal;
};

/** The command stream, as Cratarr's: opened, then told what to do. */
class Stream extends EventTarget {
  static now: Stream;
  static CLOSED = 2;
  readyState = 1;
  onopen: () => void = () => {};
  onerror: () => void = () => {};
  constructor() {
    super();
    Stream.now = this;
  }
  close() {}
}
Object.assign(globalThis, { EventSource: Stream });
const { target } = await import('../../src/lib/playing/playOnTarget.svelte.ts');
const { logLines } = await import('../../src/lib/core/deviceLog.ts');
const connects = effects.find((run) => String(run).includes('nameToUse'));

const told = (m: Record<string, unknown>) => Stream.now.dispatchEvent(Object.assign(new Event('command'), { data: JSON.stringify(m) }));
/** Time enough for a report that is due, and what it sets going done. */
async function soon() {
  await passes(SOON_MS);
  await settle();
}

beforeEach(async () => {
  await fromRest();
  playQueue([{ ...track('a', 200), entry: 'e-a' }, { ...track('b', 200), entry: 'e-b' }]);
  await settle();
  if (!target.connected) connects?.();
  Stream.now.onopen();
  await soon();
  Object.assign(server, { reports: [], silent: false });
  limits.length = 0;
});

test('an edit that names an entry not held here is answered with the whole queue, once', async () => {
  told({ command: 'remove', index: 1, entry: 'e-gone', version: 7 });
  await soon();
  assert.deepEqual(server.reports.map((r) => [r.version, r.queue?.map((t) => t.entry)]), [[7, ['e-a', 'e-b']]]);
  assert.equal(local.queue.length, 2);
  told({ command: 'pause', version: 7 });
  await soon();
  assert.equal(server.reports.at(-1)?.queue, undefined, 'the queue is the same: not again');
});

test('a report that is never answered is given up, and the next one goes', async () => {
  server.silent = true;
  told({ command: 'pause' });
  await soon();
  assert.equal(server.reports.length, 1, 'taken, not answered');
  told({ command: 'resume' });
  await soon();
  assert.equal(server.reports.length, 1, 'one on its way at a time');
  limits.forEach((l) => l.out());
  await settle();
  assert.equal(server.reports.length, 2, 'the one that waited goes');
  assert.equal(server.reports[1].playing, true, 'with what plays by then');
  assert.ok(limits[0].ms <= 15_000, `long before Cratarr takes the player for gone (75 s): ${limits[0].ms} ms`);
  assert.ok(logLines.some((l) => l.what === 'reports failing'), "written in the device's log");
});

test('a kept stop is answered with the queue whole, paused where it was', async () => {
  told({ command: 'stop', kept: true, version: 9 });
  await soon();
  assert.deepEqual(server.reports.map((r) => [r.version, r.index, r.playing, r.queue?.map((t) => t.entry)]), [[9, 0, false, ['e-a', 'e-b']]]);
});

test('a kept stop that names where the music went leaves the queue in the list, as the screen goes there', async () => {
  told({ command: 'stop', kept: true, moved_to: 'Kitchen', version: 9 });
  await soon();
  assert.deepEqual(keptHere.list[0]?.tracks.map((t) => t.entry), ['e-a', 'e-b']);
  assert.deepEqual([server.reports.at(-1)?.index, server.reports.at(-1)?.queue], [-1, []], 'none of it plays here');
});
