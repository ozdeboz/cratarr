// A shown playlist's views ask Cratarr only for what changed (SCENARIOS-0181): its rows, its profile and its suggestions follow the
// playlist's values, not the object a pushed state brings (0181.8); reads moving to the device and back change none of them (0181.9);
// and each view has one ask in flight, a new one aborting the one before (0181.6, 0181.10). On 0.17 a slow Cratarr, its reach
// flapping and every pushed state restarted all three, none cancelled: 184 asks in flight on 2026-11-27.
import type { Playlist } from '../core/api';
/** One ask in flight, an aborted one no failure, and the device's playlists keeping what Cratarr said: said in core
 *  (lib/core/viewAsks), where the live view and the player read them too. */
export { keepSaid, OneAsk, wasAborted } from '../core/viewAsks';

/** What of a shown playlist its views read, each value its own: a pushed state bringing the same id, count and dead (a new object
 *  of the same playlist) changes none of them, so nothing that reads them asks again. Svelte reruns what reads a member of a
 *  replaced object, an equal one too (svelte 5.57); a derived primitive it does not. */
export function shownValues(of: () => Playlist | null) {
  const id = $derived(of()?.id ?? null);
  const count = $derived(of()?.count ?? null);
  const dead = $derived(of()?.dead ?? null);
  return {
    get id() {
      return id;
    },
    get count() {
      return count;
    },
    get dead() {
      return dead;
    },
  };
}
