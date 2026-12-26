import { beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import { fromRest, player, settle } from '../harness/fakeStream.ts';
import { after, letGo, radio, radioAfresh, radioOnAlbum } from '../harness/radioHeld.ts';

// Radio's answer for the playing track stays its answer when the track's details came first (the repository audit of
// 2026-12-10, item 13): lib/output's lazy fill writes the playing entry anew with its name, its artist and its album, the
// same entry, so the answer is judged by the entry (by its place and id where it has none), as its mark is, never by the
// object it was asked for. Judged by the object, the answer was dropped, and nothing asked again until the track changed.
const { local, playOnCommand } = player;

beforeEach(async () => {
  await fromRest();
  radioAfresh(true);
});

test("the playing track's details read before Radio answers: its radio tracks still come right after it", async () => {
  await radioOnAlbum();
  assert.equal(radio.asks, 1, 'Radio asked for the playing track');
  // lib/output's fill as the details come: the same entry, written anew with them.
  const i = local.index;
  local.queue[i] = { ...local.queue[i], name: 'A song', artist: 'An artist', album: 'An album' };
  await settle();
  await letGo();
  assert.equal(after('a'), 'radio', 'the answer kept: its radio track right after the track');
  assert.equal(radio.asks, 1, 'asked once');
});
