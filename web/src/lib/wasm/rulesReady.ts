// rules.wasm made ready once a page runs (its base64 copy, rulesWasm.ts, loaded with the page): each rule kept in it takes the
// module's exports from here. The tests take the file itself (lib/wasm/brakeRules's instantiateRules).
import { instantiateRules } from './brakeRules';
import b64 from './rulesWasm';

/** Gives `take` rules.wasm's exports once they are ready, in a page only; a failure is said with `said`. */
export function onRulesReady<T>(take: (x: T) => void, said: string): void {
  if (typeof window === 'undefined') return;
  instantiateRules(Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))).then(
    (x) => take(x as unknown as T),
    (e) => console.error(said, e),
  );
}
