// A part of the preferences loaded after the account's sync (lib/core/prefs prefsPart, lib/core/accountPrefs, the real ones;
// the owner, 2026-12-16: its arrival is seen): what it brings is no change of this device's. Nothing of it is sent at the
// start, and a device with no crates being made takes the account's, rather than sending its none as the later change.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { setTimeout as wait } from 'node:timers/promises';
import { effects } from '../harness/pageGlobals.ts';
import '../harness/fakeIdb.ts';
// A page's window, as in a browser: the account kept here is known at the first line, before the sync loads.
import '../harness/pageWindow.ts';
import '../harness/mediaSource.ts';
import { preferencesAnswer, type Held } from '../harness/preferencesServer.ts';

// Opened as ann, on a device with none of her crates being made; the account holds one, begun on the tablet.
localStorage.setItem('cratarr-who', '"ann"');
const DRAFT = { name: 'From the tablet', conditions: [], off: [] };
const held: Held = { crate_drafts: { value: { new: DRAFT }, changed: 5 } };
/** Each preference sent to the account, by its key. */
const sent: string[] = [];
globalThis.fetch = (async (input: string, init?: RequestInit) =>
  preferencesAnswer(String(input), init, held, (key) => void sent.push(key)) ?? Response.json({})) as typeof fetch;

const { accountLearnt } = await import('../../src/lib/core/account.ts');
const mine = effects.length;
await import('../../src/lib/core/accountPrefs.svelte.ts');
const theirs = effects.length;
// The crates' part comes after, with the crates' store (lib/crates/cratePrefs).
const { keepDraft, keptDraft } = await import('../../src/lib/crates/crates.svelte.ts');

/** What the sync's reactions would do now: this device's changes noted, and sent once their wait is over. */
async function changesGo() {
  for (const run of effects.slice(mine, theirs)) run();
  await wait(650);
}

test("a part loaded after the account's sync brings no change of this device's: nothing of it is sent", async () => {
  await changesGo();
  assert.deepEqual(sent, []);
});

test('the crates being made that the account holds are taken at the open, not beaten by none here', async () => {
  accountLearnt('ann');
  await wait(50);
  assert.deepEqual(keptDraft(null), DRAFT);
  assert.deepEqual(sent, []);
});

test('one begun here afterwards goes to the account as before', async () => {
  keepDraft(null, { name: 'Begun here', conditions: [], off: [] });
  await changesGo();
  assert.deepEqual(sent, ['crate_drafts']);
});
