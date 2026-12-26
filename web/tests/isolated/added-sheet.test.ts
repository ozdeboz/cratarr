// A Play over tracks added by hand asks first (decision 0033, amended 2026-12-14; SCENARIOS-PB PB.2, PB.3, PB.8, PB.9): a
// sheet with Keep, Clear and "Always do this", nothing played until it is answered; none waiting, no sheet. The choice
// "always" is the account's (Settings' Player part, on the server with its other preferences). Then a short "New queue"
// notice whose Undo takes the queue left behind up again as it stood. A list of one is a Play like any other. The real
// player on tests/harness/fakeStream, played through the page's port and its Play.
import { beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fromRest, player, settle, track } from '../harness/fakeStream.ts';
import { album, ids, playingWithAdded, queueNow, undoneToQueueLeft } from '../harness/queueView.ts';

const { enqueue, local, playQueue } = player;
const { port } = await import('../../src/lib/playing/player/port.svelte.ts');
const { prefs } = await import('../../src/lib/core/prefs.svelte.ts');
const { toast } = await import('../../src/lib/core/toast.svelte.ts');
const { playCollection } = await import('../../src/lib/playing/play.svelte.ts');
const { addedAsk } = await import('../../src/lib/playing/addedAsk.svelte.ts');

/** The server's pick for a Play: `picked`'s tracks. */
let picked: ReturnType<typeof track>[] = [];
const streamed = globalThis.fetch;
globalThis.fetch = (async (input: string, init?: RequestInit) => {
  const url = new URL(String(input), 'http://cratarr.test');
  if (init?.method === 'POST' && url.pathname === '/api/play')
    return new Response(JSON.stringify({ source: 'cratarr', index: 0, tracks: picked }), { headers: { 'content-type': 'application/json' } });
  return streamed(input, init);
}) as typeof fetch;

const read = (f: string) => readFileSync(new URL(`../../src/${f}`, import.meta.url), 'utf8').replace(/\r\n/g, '\n');

beforeEach(async () => {
  await fromRest();
  addedAsk.value = null;
  prefs.addedOnPlay = 'ask';
  toast.dismiss();
});

const playB = async () => {
  await port().playTracks(album('b', 3), 'play', 'B', 'cratarr');
  await settle();
};

test('PB.8: tracks added by hand waiting: the sheet asks how many, and nothing plays until it is answered', async () => {
  await playingWithAdded();
  await playB();
  assert.equal(addedAsk.value?.count, 2);
  assert.deepEqual(ids(), ['a1', 'p', 'a2', 'a3', 'a4', 'q'], 'A as it was');
  addedAsk.value!.choose(true, false);
  await settle();
  assert.equal(addedAsk.value, null, 'the sheet closes');
  assert.deepEqual(ids(), ['b1', 'p', 'b2', 'b3', 'q']);
  assert.equal(prefs.addedOnPlay, 'ask', 'not remembered');
});

test("PB.8: the sheet's Clear: the album alone", async () => {
  await playingWithAdded();
  await playB();
  addedAsk.value!.choose(false, false);
  await settle();
  assert.deepEqual(ids(), ['b1', 'b2', 'b3']);
});

test('PB.8: closed without a choice, nothing plays and the queue stays', async () => {
  await playingWithAdded();
  await playB();
  addedAsk.value = null;
  await settle();
  assert.deepEqual(ids(), ['a1', 'p', 'a2', 'a3', 'a4', 'q']);
});

test('PB.8: none waiting, no sheet: played at once', async () => {
  playQueue(album('a', 3), 0, 'A');
  await settle();
  await playB();
  assert.equal(addedAsk.value, null);
  assert.deepEqual(ids(), ['b1', 'b2', 'b3']);
});

test('PB.9: "Always do this" remembers the choice, and the next Play asks no more', async () => {
  await playingWithAdded();
  await playB();
  addedAsk.value!.choose(false, true);
  await settle();
  assert.equal(prefs.addedOnPlay, 'clear');
  enqueue([track('r', 100)], 'next');
  await settle();
  await port().playTracks(album('d', 2), 'play', 'D', 'cratarr');
  await settle();
  assert.equal(addedAsk.value, null, 'no sheet');
  assert.deepEqual(ids(), ['d1', 'd2'], 'cleared at once');
});

test('PB.9: a remembered Keep keeps at once', async () => {
  prefs.addedOnPlay = 'keep';
  await playingWithAdded();
  await playB();
  assert.equal(addedAsk.value, null);
  assert.deepEqual(ids(), ['b1', 'p', 'b2', 'b3', 'q']);
});

test('PB.3: the Undo takes the queue left behind up again, as it stood', async () => {
  await playingWithAdded();
  const before = queueNow();
  await playB();
  addedAsk.value!.choose(true, false);
  await settle();
  await undoneToQueueLeft(before);
});

test('PB.3: nothing playing, no Undo', async () => {
  await playB();
  assert.notEqual(toast.current?.text, 'New queue');
});

test('PB.2: a list of one is a Play like any other: a new queue of it, with the Undo', async () => {
  playQueue(album('a', 3), 0, 'A');
  await settle();
  picked = [track('s1', 100)];
  await playCollection({ kind: 'album', source: 'cratarr', id: 'al-9' }, 'play', 'Single');
  await settle();
  assert.deepEqual(ids(), ['s1']);
  assert.equal(local.from, 'Single');
  assert.equal(toast.current?.text, 'New queue');
});

test("PB.9: the choice is the account's, in Settings' Player part", () => {
  assert.match(read('lib/core/accountPrefs.svelte.ts'), /added_on_play: 'addedOnPlay'/, 'on the account with its other preferences');
  const part = read('lib/settings/PlayerPart.svelte');
  assert.match(part, /playerPrefs\.addedOnPlay/, "the Player part shows and changes it");
  assert.match(part, /'ask'[^]*'keep'[^]*'clear'/, 'Ask, Keep and Clear');
});
