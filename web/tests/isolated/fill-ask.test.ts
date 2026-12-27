// Before the queue fills itself again, a sheet asks (MORE-9, decision 0033 amended 2026-12-21; lib/playing/fillAsk): at every clear,
// and where a removal leaves nothing to come, with repeat or Autoplay on. "Stop after this track" turns off what would fill it, "Keep
// going" lets it; closed, a clear clears nothing. The real player on tests/harness/fakeStream.
import { beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import { fromRest, player, settle } from '../harness/fakeStream.ts';
import { album, ids } from '../harness/queueView.ts';

const { local, playQueue, setAutoplay, setRepeat } = player;
const { clearQueue, fillAsk, takeOut } = await import('../../src/lib/playing/fillAsk.svelte.ts');
const { toast } = await import('../../src/lib/core/toast.svelte.ts');
beforeEach(async () => {
  await fromRest();
  setRepeat('off');
  fillAsk.value = null;
  toast.dismiss();
});

test('nothing would fill it: cleared at once, its Undo there', async () => {
  playQueue(album('a', 3), 0, 'A');
  clearQueue();
  await settle();
  assert.deepEqual([fillAsk.value, ids()], [null, ['a1']]);
  toast.current?.act?.run();
  assert.deepEqual(ids(), ['a1', 'a2', 'a3']);
});

test('with repeat on, a clear asks: closed, nothing goes; Keep going, it goes round; Stop, the playing track is the last', async () => {
  playQueue(album('a', 3), 0, 'A');
  setRepeat('all');
  clearQueue();
  assert.equal(fillAsk.value?.what, 'Repeat');
  fillAsk.value?.closed();
  assert.deepEqual([fillAsk.value, ids().length], [null, 6], 'as it was');
  clearQueue();
  fillAsk.value?.choose(false);
  await settle();
  assert.deepEqual([ids(), local.repeat], [['a1', 'a1'], 'all'], 'round again, with what the queue holds');
  clearQueue();
  fillAsk.value?.choose(true);
  await settle();
  assert.deepEqual([ids(), local.repeat], [['a1'], 'off']);
  toast.current?.act?.run();
  assert.equal(local.repeat, 'all', 'its Undo brings repeat back too');
});

test('a removal asks only where nothing is left to come', async () => {
  playQueue(album('a', 5), 0, 'A');
  setAutoplay('similar');
  await settle();
  takeOut(3);
  assert.deepEqual([fillAsk.value, ids()], [null, ['a1', 'a2', 'a3', 'a4']], 'tracks to come: not asked');
  setAutoplay('stop');
  playQueue(album('b', 2), 0, 'B');
  setAutoplay('similar');
  await settle();
  takeOut(0);
  assert.equal(fillAsk.value?.what, 'Autoplay');
  assert.deepEqual(ids(), ['b1', 'b2'], 'until it is answered');
  fillAsk.value?.choose(true);
  await settle();
  assert.deepEqual([ids(), local.autoplay], [['b1'], null]);
});
