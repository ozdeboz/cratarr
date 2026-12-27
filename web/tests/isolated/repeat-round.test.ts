// Repeat on the page's own stream (MORE-8, decision 0033 amended 2026-12-21): its next round waits marked, one ahead, and the round
// played makes way once the next one plays, under a stream that goes on: nothing is asked for again, nothing is heard twice or
// skipped, and what the page says plays is what is heard. The real player on tests/harness/fakeStream, by rules.wasm's
// repeat_round. Red first: a queue that grows by a round each time, unmarked.
import { beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import { audio, fromRest, player, runFor, server, settle, track } from '../harness/fakeStream.ts';
import { album, playing } from '../harness/queueView.ts';

const { clearUpcoming, enqueue, local, move, next, playNow, playOnCommand, playQueue, previous, remove, setAutoplay, setRepeat, shuffleUpcoming, tapQueue } = player;
beforeEach(async () => {
  await fromRest();
  setRepeat('off');
});

/** The queue in short: `a1` its own, `a1*` in the round ahead, `+x` added by hand; the playing one in brackets. */
const queue = () =>
  local.queue
    .map((t, i) => {
      const w = `${t.lane === 'next' || t.lane === 'last' ? '+' : ''}${t.id}${t.lane === 'repeat' ? '*' : ''}`;
      return i === local.index ? `[${w}]` : w;
    })
    .join(' ');
const heard = () => audio.heard()?.track;

test('the round ahead waits marked from where Autoplay would ask, and is made once', async () => {
  playQueue(album('a', 5), 0, 'A');
  setRepeat('all');
  await settle();
  assert.equal(queue(), '[a1] a2 a3 a4 a5', 'four to come: not yet');
  next();
  next();
  await settle();
  assert.equal(queue(), 'a1 a2 [a3] a4 a5 a1* a2* a3* a4* a5*');
  next();
  await settle();
  assert.equal(queue(), 'a1 a2 a3 [a4] a5 a1* a2* a3* a4* a5*');
});

test('gone into by itself, the round played makes way: the same stream, every track heard once and in turn', async () => {
  playQueue([track('a', 40), track('b', 40), track('c', 40)], 0, 'A');
  setRepeat('all');
  await settle();
  const order: (string | undefined)[] = [];
  for (let s = 0; s < 40 * 7; s += 5) {
    await runFor(5);
    if (order.at(-1) !== playing()) order.push(playing());
    assert.equal(heard(), playing(), `what is heard is what the page says plays, at ${s} s: ${queue()}`);
    assert.ok(local.queue.length <= 6, `never more than a round and the next: ${queue()}`);
  }
  assert.deepEqual(order.slice(0, 7), ['a', 'b', 'c', 'a', 'b', 'c', 'a']);
  assert.ok(server.asked.every((a) => a.from === 0), 'never from a moment: the stream goes on under it');
  assert.ok(server.asked.length <= order.length + 1, `each track asked for once a round: ${server.asked.length} for ${order.length} played`);
  assert.equal(local.index < 3, true, `1 to 3 of 3: ${queue()}`);
});

test('a play, a clear and a shuffle know the round ahead; off takes it out', async () => {
  playQueue(album('a', 3), 0, 'A');
  setRepeat('all');
  await settle();
  assert.equal(queue(), '[a1] a2 a3 a1* a2* a3*');
  enqueue([track('x', 100)], 'last');
  await settle();
  assert.equal(queue(), '[a1] a2 a3 +x a1* a2* a3*', 'added before it');
  remove(2);
  await settle();
  assert.equal(queue(), '[a1] a2 +x a1* a2*', 'one of its own taken out is not in the next round');
  shuffleUpcoming();
  await settle();
  assert.deepEqual([local.queue.length, local.queue.slice(3).every((t) => t.lane === 'repeat')], [5, true], 'mixed by itself, last');
  setRepeat('off');
  await settle();
  assert.equal(queue(), '[a1] a2 +x');
  setRepeat('all');
  setAutoplay('similar');
  assert.deepEqual([local.repeat, local.queue.some((t) => t.lane === 'repeat')], ['off', false], "another of Autoplay's choices");
});

test('its own track moved, one tapped in the round ahead, and one played now', async () => {
  playQueue(album('a', 3), 0, 'A');
  setRepeat('all');
  await settle();
  move(2, 1);
  await settle();
  assert.equal(queue(), '[a1] a3 a2 a1* a3* a2*', 'the round ahead is the queue as it stands');
  tapQueue(5);
  await settle();
  assert.equal(queue(), 'a1 [a2*] a3 a2 a1* a3* a2*', 'moved up; this round is not over, and the next is whole');
  playNow([track('x', 100)]);
  await settle();
  assert.equal(queue(), 'a1 a2* [x] a3 a2 a1* x* a3* a2*', "played now, the queue's own");
});

test('Previous on the first track goes to the last; Next past the last begins the round', async () => {
  playQueue(album('a', 3), 0, 'A');
  setRepeat('all');
  await settle();
  previous();
  await settle();
  assert.equal(playing(), 'a3');
  next();
  await settle();
  assert.deepEqual([playing(), local.index, heard()], ['a1', 0, 'a1']);
});

test("Cratarr's words: repeat one, from before, is off; a clear leaves the round to be made again", async () => {
  playOnCommand({ command: 'play', tracks: album('a', 2), index: 0 });
  playOnCommand({ command: 'repeat', mode: 'one' });
  assert.equal(local.repeat, 'off');
  playOnCommand({ command: 'repeat', mode: 'all' });
  await settle();
  clearUpcoming();
  await settle();
  assert.equal(queue(), '[a1] a1*');
});
