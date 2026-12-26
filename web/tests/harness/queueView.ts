// The queue as the player tests read it, on fakeStream's real player: its ids, the playing one, a track's lane, an album
// to play, the queue with tracks added by hand, and the queue as it stands, kept to compare after an Undo. Import it after
// fakeStream.
import assert from 'node:assert/strict';
import { player, settle, track } from './fakeStream.ts';

const { enqueue, keptHere, local, playQueue } = player;
const { toast } = await import('../../src/lib/core/toast.svelte.ts');

/** The queue's track ids, in order. */
export const ids = () => local.queue.map((t) => t.id);

/** The playing track's id. */
export const playing = () => local.queue[local.index]?.id;

/** The lane of track `id` in the queue. */
export const lane = (id: string) => local.queue.find((t) => t.id === id)?.lane;

/** An album `name` of `n` tracks: name1, name2, ... */
export const album = (name: string, n: number) => Array.from({ length: n }, (_, i) => track(`${name}${i + 1}`, 100));

/** Album A playing from a1, p added by Play next (right after a1) and q by Add to queue (after a4). */
export async function playingWithAdded() {
  playQueue(album('a', 4), 0, 'A');
  enqueue([track('p', 100)], 'next');
  enqueue([track('q', 100)], 'last');
  await settle();
}

/** The queue as it stands: which it is, its tracks, the one playing and what it was played from. */
export const queueNow = () => ({ id: keptHere.id, ids: ids(), index: local.index, from: local.from });

/** The toast says a new queue was made, with its Undo; the Undo taken, the queue is `before` again, as it stood. */
export async function undoneToQueueLeft(before: ReturnType<typeof queueNow>, message?: string) {
  assert.equal(toast.current?.text, 'New queue');
  assert.equal(toast.current?.act?.label, 'Undo');
  toast.current!.act!.run();
  await settle();
  assert.deepEqual(queueNow(), before, message);
}
