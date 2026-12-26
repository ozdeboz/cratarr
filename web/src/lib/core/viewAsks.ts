// A shown playlist's views' asks, their pure half (SCENARIOS-0181): one ask in flight for each view, a new one aborting the one
// before (0181.6, 0181.10), an aborted one no failure; and the device's playlists keeping what Cratarr last said of them, so
// reads moving to the device and back change none of a view's values (0181.9). Core's live view and the player read them
// too; the views' own values are lib/playlists/viewAsks.
import type { Playlist } from './api';

/** A view's ask: one in flight at a time. A new one aborts the one before; the view gone, its ask in flight is aborted too. */
export class OneAsk {
  #now: AbortController | null = null;

  /** The signal for the next ask, the one before aborted first. */
  next(): AbortSignal {
    this.#now?.abort();
    this.#now = new AbortController();
    return this.#now.signal;
  }

  /** The view goes: its ask in flight is aborted. */
  stop() {
    this.#now?.abort();
    this.#now = null;
  }
}

/** Whether an error is an aborted ask's: no failure, so nothing shows it and nothing logs it. */
export const wasAborted = (e: unknown): boolean => (e as { name?: string } | null)?.name === 'AbortError';

/** The device's playlists (lib/deviceAnswers: `count` the tracks it holds, `dead` none) with what it cannot say kept as Cratarr
 *  last said it (`said`): the whole count and the dead. A playlist Cratarr never said is the device's as it comes. */
export function keepSaid(device: Playlist[], said: Playlist[] | null | undefined): Playlist[] {
  const known = new Map((said ?? []).map((p) => [p.id, p]));
  return device.map((p) => {
    const s = known.get(p.id);
    return s ? { ...p, count: s.count, dead: s.dead } : p;
  });
}
