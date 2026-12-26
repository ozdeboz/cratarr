// Start and stop as kept (the tape's settings, Settings › This device › Tape; the owner, 2026-10-28: each motion on its own,
// one setting each, its bottom Off): the settings' shape, their ranges and starts, and a kept one read back. The preferences
// keep it and the app tells it (lib/core/prefs, lib/core/app); the players' winds and brake are lib/playing/startStop's. Pure.

/** The tape's mechanics, every motion's alike: spin-up, the one brake (a Vinyl pause's too), the wind volume. */
type TapeMech = { attackMs: number; brakeMs: number; gainDb: number };
/** The winds to a point: Previous's back to the start, Next's on to the end, a seek back or forward. */
export type PointMotion = 'toStart' | 'seekBack' | 'toEnd' | 'seekFwd';
type HoldMotion = 'holdBack' | 'holdFwd';
export type Motion = PointMotion | HoldMotion;

/** Each setting's range, step and starting value (the owner, 2026-10-31: "better defaults": spin-up and brake 0.8 s,
 *  the wind at -6 dB). */
export const TAPE = {
  attackMs: { min: 100, max: 1500, step: 50, start: 800 },
  brakeMs: { min: 100, max: 1500, step: 50, start: 800 },
  gainDb: { min: -24, max: 0, step: 1, start: -6 },
} as const;
const POINT = { min: 0, max: 2, step: 0.05, start: 1 } as const;
const HOLD = { min: 0, max: 12, step: 0.5, start: 4.5 } as const;
/** Each motion's one setting, 0: off (the plain way: a jump, a seek, no hold). A wind to a point's duration (s per
 *  minute wound); a hold's time to its top speed (s, its spin-up in it). */
export const MOTION = { toStart: POINT, seekBack: POINT, holdBack: HOLD, toEnd: POINT, seekFwd: POINT, holdFwd: HOLD } as const;

/** `mode`, `ms`, `stopMs`: Start and stop's effect, its start (the wind-up) and its stop (the wind-down; its own, the
 *  tape's Brake being the tape's only: the owner, 2026-10-27); `skips`: it for next and previous too; `rewind`: the tape
 *  winds at all; `motions`: each motion's setting (0: off); `edges`: holding past a track's edge stops, or winds on
 *  through the queue. No older settings carried over (the owner: everyone from the defaults). */
export type StartStop = {
  mode: 'off' | 'vinyl' | 'fade';
  ms: number;
  stopMs: number;
  skips: boolean;
  rewind: boolean;
  tape: TapeMech;
  motions: Record<Motion, number>;
  edges: 'stop' | 'queue';
};
export const RAMP_MS = { min: 200, max: 3000 };
type Range = { min: number; max: number; start: number };
const within = (v: unknown, r: Range) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(r.max, Math.max(r.min, v)) : r.start);
/** Each of `ranges` as kept in `x`: what is missing or out of range at its start. */
function kept<R extends Record<string, Range>>(x: unknown, ranges: R): { [K in keyof R]: number } {
  const o = (x && typeof x === 'object' ? x : {}) as Record<string, unknown>;
  return Object.fromEntries(Object.entries(ranges).map(([k, r]) => [k, within(o[k], r)])) as { [K in keyof R]: number };
}
/** The starting values of `ranges` (a reset). */
export const startsOf = <R extends Record<string, Range>>(ranges: R) => kept(undefined, ranges);
/** A Start and stop as kept (here, or told by the app). */
export function startStopOf(x: Partial<StartStop>): StartStop {
  return {
    mode: x.mode === 'vinyl' || x.mode === 'fade' ? x.mode : 'off',
    ms: typeof x.ms === 'number' ? Math.min(RAMP_MS.max, Math.max(RAMP_MS.min, x.ms)) : 800,
    stopMs: typeof x.stopMs === 'number' ? Math.min(RAMP_MS.max, Math.max(RAMP_MS.min, x.stopMs)) : 800,
    skips: x.skips === true,
    rewind: x.rewind === true,
    tape: kept(x.tape, TAPE),
    motions: kept(x.motions, MOTION),
    edges: x.edges === 'queue' ? 'queue' : 'stop',
  };
}
