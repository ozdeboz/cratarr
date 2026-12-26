// rules.wasm, Cratarr's own rules as the page runs them (lib/wasm/brakeRules), instantiated for a test: each call a module
// of its own, so the tests that share a process share no instance.
import { readFileSync } from 'node:fs';

const { instantiateRules } = await import('../../src/lib/wasm/brakeRules.ts');

/** A new instance of the page's rules.wasm. */
export const rulesWasm = () => instantiateRules(readFileSync(new URL('../../src/lib/wasm/rules.wasm', import.meta.url)));
