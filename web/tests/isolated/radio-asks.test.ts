import { beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import { fromRest, player, settle } from '../harness/fakeStream.ts';
import { after, albumAtoD as album, letGo, radio, radioAfresh, radioOnAlbum } from '../harness/radioHeld.ts';

// Radio on a played-on player (the owner, 2026-11-26: "it does not append at any moment, not after pressing next,
// not after re-queuing"). Each of the queue's own tracks gets its radio tracks right after it, however late the
// answer comes and however often the same album is played again.
const { playOnCommand } = player;

beforeEach(async () => {
  await fromRest();
  radioAfresh(false);
});

test('an answer that came after Next is asked for again when its track plays again', async () => {
  playOnCommand({ command: 'play', tracks: album(), index: 0 });
  await settle();
  radio.holding = true;
  playOnCommand({ command: 'radio', on: true, by: 'track', count: 1 });
  await settle();
  playOnCommand({ command: 'next' });
  await settle();
  await letGo();
  playOnCommand({ command: 'previous' });
  await settle();
  await letGo();
  assert.equal(after('a'), 'radio');
});

test('the same album played again gets radio tracks from its first track on', async () => {
  await radioOnAlbum();
  playOnCommand({ command: 'next' });
  await settle();
  playOnCommand({ command: 'play', tracks: album(), index: 0 });
  await settle();
  assert.equal(after('a'), 'radio');
  // Next plays a's radio track, the next one b.
  playOnCommand({ command: 'next' });
  await settle();
  playOnCommand({ command: 'next' });
  await settle();
  assert.equal(after('b'), 'radio');
});
