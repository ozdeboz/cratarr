// A sign-out leaves the page one way (lib/core/signOut, lib/core/reach, the real ones): what the page still asks as its session ends is
// answered 401, and that answer sent it to the sign-in page a second time, naming the place it was on. The second load cut off the
// first, and whoever signed in next came out at the one before's page.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import '../harness/pageGlobals.ts';
import '../harness/pageWindow.ts';

const g = globalThis as Record<string, unknown>;
const left: string[] = [];
Object.assign(g.location as object, { pathname: '/', search: '', hash: '#/playlist/pl-1', reload() {}, assign: (to: string) => void left.push(to) });

let session = true;
/** Lets go of the answer to what was asked before the sign-out. */
let answer = () => {};
globalThis.fetch = (async (input: string) => {
  if (String(input) === '/signout') {
    session = false;
    return { ok: false, status: 0, type: 'opaqueredirect' };
  }
  await new Promise<void>((go) => (answer = go));
  return session
    ? new Response('{}', { headers: { 'content-type': 'application/json' } })
    : new Response(JSON.stringify({ error: 'Sign in to Cratarr.' }), { status: 401, headers: { 'content-type': 'application/json', 'WWW-Authenticate': 'Cookie realm="Cratarr"' } });
}) as typeof fetch;

const { accountLearnt } = await import('../../src/lib/core/account.ts');
const { getCrates } = await import('../../src/lib/crates/calls.ts');
const { signOut } = await import('../../src/lib/core/signOut.svelte.ts');

test('signed out while a request is on its way: its refusal sends the page nowhere else', async () => {
  accountLearnt('ann');
  const asked = getCrates().catch(() => {});
  await signOut(false);
  assert.deepEqual(left, ['/signin']);
  answer();
  await asked;
  assert.deepEqual(left, ['/signin'], 'one way out, with no place of hers to come back to');
});
