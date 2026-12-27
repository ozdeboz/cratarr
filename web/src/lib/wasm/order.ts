// The one order of every list (LK5, T-DC1b-16), asked of the rules crate (lists::order_items): case and accents aside, numbers in
// number order, a leading "The" aside; what is not known last, whichever way round; ties by artist, then title, then id, turned round
// with the rest. The page keeps no collation of its own (tests/one-order.test.ts).
import { createSubscriber } from 'svelte/reactivity';
import { onRulesReady } from './rulesReady';

/** What a list goes by: the artist, the title (a name), or a value of its own (`Ordered.value`). */
export type OrderBy = 'artist' | 'title' | 'value';
/** What the order reads of an item, each where it has it. Left out, equals stay as they came. */
export type Ordered = { value?: string | number | null; artist?: string | null; title?: string | null; year?: number | null; id?: string | null };

type OrderExports = {
  memory: WebAssembly.Memory;
  queue_alloc: (len: number) => number;
  queue_free: (ptr: number, len: number) => void;
  order_items: (ptr: number, len: number, by: number, down: number) => number;
};
let rules: OrderExports | null = null;
// Lists drawn before the rules are ready (a few ms into the page) stand as they came, and are drawn again once they are.
const waiting = new Set<() => void>();
const whenReady = createSubscriber((again) => {
  waiting.add(again);
  return () => waiting.delete(again);
});
/** The rules' exports, once ready. */
export function giveOrderRules(x: OrderExports) {
  rules = x;
  for (const again of waiting) again();
}
onRulesReady<OrderExports>(giveOrderRules, '[lists] rules.wasm did not start: lists stay in the order they come in');

const BY = { artist: 0, title: 1, value: 2 } as const;
const encoder = new TextEncoder();

/** `items` in the one order, `down` turned round; a new list. */
export function arranged<T>(items: readonly T[], by: OrderBy, down: boolean, read: (item: T) => Ordered): T[] {
  if (!rules) whenReady();
  const x = rules;
  if (!x || items.length < 2) return [...items];
  const facts = items.map(read);
  // Room for the most its texts can take in UTF-8 (three bytes a unit).
  const text = (s: string | null | undefined) => (s == null ? 1 : 5 + 3 * s.length);
  const most = facts.reduce((n, f) => n + (typeof f.value === 'string' ? text(f.value) : 9) + text(f.artist) + 9 + text(f.title) + text(f.id), 0);
  const ptr = x.queue_alloc(most);
  try {
    const len = written(new Uint8Array(x.memory.buffer, ptr, most), facts);
    const answer = x.order_items(ptr, len, BY[by], down ? 1 : 0);
    if (!answer) return [...items];
    const places = new DataView(x.memory.buffer, answer, 4 * items.length);
    const out = items.map((_, i) => items[places.getUint32(4 * i, true)]);
    x.queue_free(answer, 4 * items.length);
    return out;
  } finally {
    x.queue_free(ptr, most);
  }
}

/** The items as `order_items` reads them, into `room`; how many bytes they took. */
function written(room: Uint8Array, facts: readonly Ordered[]): number {
  const view = new DataView(room.buffer, room.byteOffset, room.length);
  let at = 0;
  const byte = (b: number) => void (room[at++] = b);
  const number = (n: number) => {
    view.setFloat64(at, n, true);
    at += 8;
  };
  const text = (s: string) => {
    const n = encoder.encodeInto(s, room.subarray(at + 4)).written;
    view.setUint32(at, n, true);
    at += 4 + n;
  };
  const maybe = <V>(v: V | null | undefined, write: (v: V) => void) => (v == null ? byte(0) : (byte(1), write(v)));
  for (const f of facts) {
    if (typeof f.value === 'string') (byte(2), text(f.value));
    else maybe(f.value, number);
    maybe(f.artist, text);
    maybe(f.year, number);
    maybe(f.title, text);
    maybe(f.id, text);
  }
  return at;
}
