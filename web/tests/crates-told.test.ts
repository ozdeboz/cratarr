// A crate just made shows as it is without going away and back (0.19.9 fix 10; the owner's report: "the crate page doesn't fill
// after creating a crate without renavigating"). Its covers and counts come with the crate list, worked out only where what the
// crate needs is known: one that leaves favourites out needs the favourites, and right after a start they aren't read yet (the
// list says null). The server tells that account's pages `changed` {area: "crates"} once the favourites come back other than
// kept; the crate list is read again on it, as every list is on its own area (lib/dataChanges), never on a timer.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { liveChannel } from './harness/liveChannel.ts';

const { changesOn } = await import('../src/lib/core/dataChanges.ts');
const { on, emit } = liveChannel();
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

test('the server\'s "crates" area reads the crates again, and only them', async () => {
  const whenChanged = changesOn(on);
  let crates = 0;
  let lists = 0;
  const offCrates = whenChanged(['crates' as never], () => crates++);
  const offLists = whenChanged(['playlists'], () => lists++);
  emit('changed', { area: 'crates' });
  await sleep(400);
  assert.deepEqual([crates, lists], [1, 0]);
  offCrates();
  offLists();
});
