// The playlists' orders, pure so the tests take them as they are: the Playlists page's (its header, View, its table's
// column names) and a menu's Add to playlist's. Length and Last played (the owner, 2026-10-31) come from the playlists'
// facts (GET /api/playlists/stats), read after the list: one without the fact goes last whichever way round, its order
// among the others by name. Playing first left the page (the owner, 2026-10-31: it said nothing there); a menu keeps it
// as Ticked first, those holding the item first.
import type { PlaylistOrderKey } from '../generated/PlaylistOrderKey';
import { arranged } from '../wasm/order';
import { orderKeysReading, ordersOf, placeOrdersOf, type OrderField } from './lists';

/** The Playlists page's orders: the playlist kind's in the one table (lib/lists/lists), Tracks most first. */
export const PLAYLIST_ORDERS: OrderField<PlaylistOrderKey>[] = ordersOf<PlaylistOrderKey>('playlist');

/** A menu's Add to playlist (lib/records/PlaylistToggles): what the table's place offers, by name, by size (most first), or those it
 *  holds first; it has no facts to order by. */
export const LIST_ORDERS: OrderField<PlaylistOrderKey>[] = placeOrdersOf<PlaylistOrderKey>('add_to_playlist');

/** The orders that go by a playlist's facts, read after the list. */
export const BY_FACTS = orderKeysReading<PlaylistOrderKey>('playlist', 'facts');

/** What the facts say of a playlist (its stats), as far as an order needs them. */
export type PlaylistFacts = { seconds: number; last_played: number | null };

/** `list` in the playlists' order (lib/wasm/order), either way round (`down`): by name, by size, by missing entries, those holding the
 *  item first (`holds`), or by a fact (`factsOf`), one without it last both ways; equals by name, turned round with the rest. */
export function orderPlaylists<T extends { id: string; name: string; count: number; dead?: number }>(
  list: readonly T[],
  order: PlaylistOrderKey,
  down: boolean,
  holds: (p: T) => boolean = () => false,
  factsOf: (p: T) => PlaylistFacts | undefined = () => undefined,
): T[] {
  const value: Partial<Record<PlaylistOrderKey, (p: T) => number | null>> = {
    tracks: (p) => p.count,
    missing: (p) => p.dead ?? 0,
    playing: (p) => (holds(p) ? 0 : 1),
    length: (p) => factsOf(p)?.seconds || null,
    lastPlayed: (p) => factsOf(p)?.last_played ?? null,
  };
  const of = value[order];
  return arranged(list, of ? 'value' : 'title', down, (p) => ({ value: of?.(p), title: p.name, id: p.id }));
}
