// A counted play as one rule (decision 0022, amended; the owner, 2026-12-12: the scrobble services' standard, half the track
// or four minutes actually listened, a seek never listening): rules::plays from rules.wasm, the same function the app calls
// through rules-ffi. The page keeps no copy of it (the duplicates ratchet).
import { onRulesReady } from './rulesReady';

/** rules.wasm's counted-play exports: times in ms, a length not known NaN, a boolean 0 or 1. */
export type PlayExports = {
  play_heard_ms: (fromMs: number, toMs: number, wallMs: number) => number;
  play_counts: (listenedMs: number, lengthMs: number) => number;
};

/** What a hearing has listened to so far, and where its last sample stood (position and clock, ms; null: none yet, or a wind
 *  since, which is no listening). */
export type Listening = { listenedMs: number; last: { at: number; wall: number } | null };

export const listening = (): Listening => ({ listenedMs: 0, last: null });

/** The hearing after a sample: the track at `atMs` at the clock's `wallMs`. */
export function listenedWith(x: PlayExports, l: Listening, atMs: number, wallMs: number): Listening {
  const heard = l.last ? x.play_heard_ms(l.last.at, atMs, wallMs - l.last.wall) : 0;
  return { listenedMs: l.listenedMs + heard, last: { at: atMs, wall: wallMs } };
}

/** Whether what was listened counts a play of a track `lengthMs` long (null: not known). */
export const countsWith = (x: PlayExports, listenedMs: number, lengthMs: number | null) =>
  x.play_counts(listenedMs, lengthMs ?? NaN) === 1;

let rules: PlayExports | null = null;
/** The rule, once rules.wasm is ready (as the page starts, before any sound); null until then. */
export const playRules = () => rules;

onRulesReady<PlayExports>((x) => (rules = x), '[plays] rules.wasm did not start: no play counts until it does');
