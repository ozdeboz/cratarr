// The library's part of the preferences (lib/core/prefs prefsPart; B1, the owner 2026-12-15: a field whose type is placed
// above core is its owner's): the Library's cards as placed by hand, this device's; and its lists' orders (the owner,
// 2026-12-16, by question: "Each page's own part"), each key checked against the one table (lib/lists/lists).
import { prefsPart } from '../core/prefs.svelte';
import type { CardLayout } from './cardLayout';
import { placeKeysOf } from '../lists/lists';
import type { ArtistOrderKey } from '../generated/ArtistOrderKey';
import type { RecordOrderKey } from '../generated/RecordOrderKey';

// The orders the Library's lists take, their kinds' in the one table: a key the table does not hold is never kept.
const COLLECTION_ORDERS = placeKeysOf<RecordOrderKey>('library');
const COMPOSER_ORDERS = placeKeysOf<ArtistOrderKey>('composers');

export const libraryPrefs = prefsPart(
  'library',
  () => ({
    /** The Library's row and tile as placed by hand (APP-2, the View sheet's card editor at Advanced), each as kept: read through
     *  lib/library/cardLayout's cardOf, so one kept by an older page is made sound; none, the default. This device's, as the layout is. */
    albumCards: {} as Partial<Record<CardLayout, unknown>>,
    /** The Library's order (decision 0034), and turned round (descending). */
    libraryOrder: 'added' as RecordOrderKey,
    libraryDown: true,
    /** Classical's composers' order (lib/library/ComposerList), and turned round. */
    composerOrder: 'name' as ArtistOrderKey,
    composerDown: false,
  }),
  (saved, p) => {
    if (saved.albumCards && typeof saved.albumCards === 'object')
      for (const k of ['rows', 'grid'] as const) if (saved.albumCards[k] !== undefined) p.albumCards[k] = saved.albumCards[k];
    if (COLLECTION_ORDERS.includes(saved.libraryOrder)) p.libraryOrder = saved.libraryOrder;
    if (COMPOSER_ORDERS.includes(saved.composerOrder)) p.composerOrder = saved.composerOrder;
    for (const k of ['libraryDown', 'composerDown'] as const) if (typeof saved[k] === 'boolean') p[k] = saved[k];
  },
);
