// What changed while the page was away is read as Cratarr answers again (decision 0087: "on every reconnect"; the
// repository audit of 2026-12-10, item 6), never after every answer: lib/reach's whenReached runs at each one, and a page
// opening a panel makes about ten reads, each of which read the change log again, doubling the requests on a slow server's
// busiest minute. The log is read at the page's first answers until read once, and at the first answer after Cratarr was
// out of reach. lib/changes, the real one, in a stand-in for a browser.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import '../harness/pageGlobals.ts';
import '../harness/fakeIdb.ts';
import '../harness/pageWindow.ts';
import { nothingNew } from '../harness/pageCratarr.ts';

localStorage.setItem('cratarr-who', '"ann"');

/** How many times the change log was read. */
let reads = 0;
globalThis.fetch = (async (input: string) => {
  const url = String(input);
  if (url.startsWith('/api/changes')) reads++;
  return nothingNew(url);
}) as typeof fetch;

const { reached, unreached } = await import('../../src/lib/core/reach.svelte.ts');
const { loadCapabilities } = await import('../../src/lib/core/capabilities.svelte.ts');
await import('../../src/lib/core/changes.svelte.ts');
/** Turns enough for what began to end: the fake store answers on the next one. */
const settle = async () => {
  for (let i = 0; i < 20; i++) await new Promise((go) => setImmediate(go));
};

test('the change log is read at the first answers until read once, and again only as Cratarr answers after being away', async () => {
  await loadCapabilities();
  await settle();
  reached();
  await settle();
  const once = reads;
  assert.ok(once >= 1, 'read as the page first reaches Cratarr');
  for (let i = 0; i < 10; i++) {
    reached();
    await settle();
  }
  assert.equal(reads, once, 'ten answers more: the log not read again');
  unreached();
  reached();
  await settle();
  assert.equal(reads, once + 1, 'Cratarr answering after being out of reach: the log read');
});
