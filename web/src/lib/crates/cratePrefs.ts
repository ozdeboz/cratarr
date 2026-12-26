// The crates' part of the preferences (lib/core/prefs prefsPart; B1, the owner 2026-12-15: a field whose type is placed above
// core is its owner's): each crate as records or tracks, each account's own (lib/core/prefs PERSONAL), the records' order, and
// the crates being made, on the account too (lib/core/accountPrefs); and the Crates page's own order (the owner, 2026-12-16,
// by question: "Each page's own part"), each key checked against the one table (lib/lists/lists).
import { prefsPart } from '../core/prefs.svelte';
import { RECORD_ORDER_KEYS, type CrateView, type RecordOrder } from './crateRecords';
import type { CrateDraft } from './crates.svelte';
import { placeKeysOf } from '../lists/lists';
import type { CrateOrderKey } from '../generated/CrateOrderKey';

/** The Crates page's orders, its place's in the one table: a key the table does not hold is never kept. */
const CRATE_ORDERS = placeKeysOf<CrateOrderKey>('crates');

/** A saved map's entries kept into `into` where `known` understands them; a map not saved as one keeps nothing. */
function keepKnown<T>(saved: unknown, into: Record<string, T>, known: (v: unknown) => v is T) {
  if (saved && typeof saved === 'object') for (const [k, v] of Object.entries(saved)) if (known(v)) into[k] = v;
}
const isView = (v: unknown): v is CrateView => v === 'records' || v === 'tracks';
const isDraft = (v: unknown): v is CrateDraft => !!v && Array.isArray((v as CrateDraft).conditions);

export const cratePrefs = prefsPart(
  'crates',
  () => ({
    /** Each crate as records or tracks, as chosen for it (0.10, lib/crates/crateRecords; none: as its kind starts), and the
     *  records' order. */
    crateViews: {} as Record<string, CrateView>,
    crateRecordSort: { key: 'bestMatch', down: false } as { key: RecordOrder; down: boolean },
    /** Crates being made or changed, by crate (a new one: `new`), until Save or Cancel (lib/crates): on the account, so
     *  one begun on a phone goes on on the tablet (decision 0101 point 14). */
    crateDrafts: {} as Record<string, CrateDraft>,
    /** The Crates page's own order (its header), and turned round. */
    crateOrder: 'own' as CrateOrderKey,
    crateDown: false,
  }),
  (saved, p) => {
    keepKnown(saved.crateViews, p.crateViews, isView);
    if (RECORD_ORDER_KEYS.includes(saved.crateRecordSort?.key) && typeof saved.crateRecordSort?.down === 'boolean')
      p.crateRecordSort = { key: saved.crateRecordSort.key, down: saved.crateRecordSort.down };
    keepKnown(saved.crateDrafts, p.crateDrafts, isDraft);
    if (CRATE_ORDERS.includes(saved.crateOrder)) p.crateOrder = saved.crateOrder;
    if (typeof saved.crateDown === 'boolean') p.crateDown = saved.crateDown;
  },
);
