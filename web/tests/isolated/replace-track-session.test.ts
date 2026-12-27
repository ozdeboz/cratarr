// A session that ends while Replace track is open leads to the sign-in page, as everywhere else (the audit of 2026-12-24, item 15): its
// sheet asked Cratarr by a way of its own and said "Cratarr said 401." Cratarr out of reach is said in the page's one line too. Red
// first: the status in words of its own, and no sign-in.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import '../harness/pageGlobals.ts';

const left: string[] = [];
Object.assign(globalThis.location as object, { assign: (to: string) => void left.push(to), replace: (to: string) => void left.push(to) });
let answer = () => new Response('', { status: 200 });
globalThis.fetch = (async () => answer()) as typeof fetch;

const { getSearch, searchTrack } = await import('../../src/lib/health/replaceTrack.ts');
const { UNREACHED } = await import('../../src/lib/core/api.ts');

test("Cratarr's own words for a refusal are said, its status with them", async () => {
  answer = () => new Response(JSON.stringify({ error: 'That search is gone.' }), { status: 404, headers: { 'content-type': 'application/json' } });
  await assert.rejects(getSearch('s1'), (e: Error & { status?: number }) => e.message === 'That search is gone.' && e.status === 404);
});

test("out of reach (a proxy's empty 502) is the page's one line", async () => {
  answer = () => new Response('', { status: 502 });
  await assert.rejects(searchTrack({ source: 'cratarr', id: 'al-1' }, 'r1'), (e: Error) => e.message === UNREACHED);
});

test('a session that ended goes to the sign-in page', async () => {
  answer = () => new Response('', { status: 401, headers: { 'WWW-Authenticate': 'Cookie realm="Cratarr", form-action="/signin", cookie-name="cratarr"' } });
  await assert.rejects(searchTrack({ source: 'cratarr', id: 'al-1' }, 'r1'));
  assert.equal(left.length, 1, 'once');
  assert.match(left[0], /^\/signin/);
});
