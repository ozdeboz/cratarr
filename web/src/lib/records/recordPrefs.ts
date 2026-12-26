// Records' part of the preferences (lib/core/prefs prefsPart): Add to playlist's menu (lib/records/PlaylistToggles), its
// playlists' order either way round (the owner, 2026-12-16, by question: "Each page's own part"), each key checked against
// the one table (lib/lists/lists); and its size, with its widths (the owner, the same day: "Each with its page").
import { prefsPart } from '../core/prefs.svelte';
import { placeKeysOf } from '../lists/lists';
import type { PlaylistOrderKey } from '../generated/PlaylistOrderKey';

/** The orders Add to playlist's menu takes, its place's in the one table: a key the table does not hold is never kept. */
const LIST_ORDERS = placeKeysOf<PlaylistOrderKey>('add_to_playlist');
/** A menu's playlists' least width per size step (Add to playlist, lib/records/PlaylistToggles): on a phone one column or two,
 *  never three (the owner: a toggle card narrower than that cannot show its name); three on a wider sheet. */
export const LIST_WIDTHS: readonly number[] = [160, 220, 340];

export const recordPrefs = prefsPart(
  'records',
  () => ({
    /** Index into a menu's playlists' widths (LIST_WIDTHS): one column by default. */
    listZoom: LIST_WIDTHS.length - 1,
    /** A menu's playlists' order (its header, LIST_ORDERS), either way round. */
    listOrder: 'playing' as PlaylistOrderKey,
    listDown: false,
  }),
  (saved, p) => {
    if (Number.isInteger(saved.listZoom) && saved.listZoom >= 0 && saved.listZoom < LIST_WIDTHS.length) p.listZoom = saved.listZoom;
    if (LIST_ORDERS.includes(saved.listOrder)) p.listOrder = saved.listOrder;
    if (typeof saved.listDown === 'boolean') p.listDown = saved.listDown;
  },
);
