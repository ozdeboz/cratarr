// The playlists' part of the preferences (lib/core/prefs prefsPart): the Playlists page's own order, and turned round (the
// owner, 2026-12-16, by question: "Each page's own part"), each key checked against the one table (lib/lists/lists).
import { prefsPart } from '../core/prefs.svelte';
import { placeKeysOf } from '../lists/lists';
import type { PlaylistOrderKey } from '../generated/PlaylistOrderKey';

/** The Playlists page's orders (lib/lists/playlistOrder); `playing` (those holding the item first) is a menu's only. A key
 *  the table does not hold is never kept. */
const PLAYLIST_ORDERS = placeKeysOf<PlaylistOrderKey>('playlists');

export const playlistPrefs = prefsPart(
  'playlists',
  () => ({
    /** The Playlists page's own order (its header), and turned round. */
    playlistOrder: 'name' as PlaylistOrderKey,
    playlistDown: false,
  }),
  (saved, p) => {
    if (PLAYLIST_ORDERS.includes(saved.playlistOrder)) p.playlistOrder = saved.playlistOrder;
    if (typeof saved.playlistDown === 'boolean') p.playlistDown = saved.playlistDown;
  },
);
