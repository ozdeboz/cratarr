// Radio's server on fakeStream's, for the tests of when Radio's answers come: each ask of /api/radio/next is counted and
// answered with one radio track of its own (r1, r2, ...), and while answers are held, each waits until let go. An album
// of four own tracks to play, and what follows an own track in the queue. Import it after fakeStream.
import { player, server, settle, track } from './fakeStream.ts';

/** Radio's asks so far, and whether an answer waits until let go. */
export const radio = { asks: 0, holding: false };
const held: (() => void)[] = [];
const realFetch = globalThis.fetch;
globalThis.fetch = (async (input: string, init?: RequestInit) => {
  if (String(input).includes('/api/radio/next')) {
    radio.asks++;
    server.picks = [{ ...track(`r${radio.asks}`, 100), lane: 'radio' }];
    if (radio.holding) {
      const answer = realFetch(input, init);
      await new Promise<void>((go) => held.push(go));
      return answer;
    }
  }
  return realFetch(input, init);
}) as typeof fetch;

/** Every held answer let go, and the page settled on them. */
export const letGo = async () => {
  held.splice(0).forEach((go) => go());
  await settle();
};

/** No asks yet, none held; `holding` as a test wants it. */
export const radioAfresh = (holding: boolean) => {
  radio.asks = 0;
  radio.holding = holding;
  held.length = 0;
};

/** Four own tracks, a to d. */
export const albumAtoD = () => ['a', 'b', 'c', 'd'].map((id) => track(id, 100));

/** The lane of what follows own track `id` in the queue: 'radio' when its radio track came right after it. */
export const after = (id: string) => player.local.queue[player.local.queue.findIndex((t) => t.id === id && !t.lane) + 1]?.lane;

/** Album a to d played from a, and Radio turned on by track, one track each. */
export async function radioOnAlbum() {
  player.playOnCommand({ command: 'play', tracks: albumAtoD(), index: 0 });
  await settle();
  player.playOnCommand({ command: 'radio', on: true, by: 'track', count: 1 });
  await settle();
}
