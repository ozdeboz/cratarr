// When the measuring page's sound began (measure-engine.html): the page's place in the track is read again and again, and
// sound is counted against the clock from the reading named here, so a place that moves with no sound behind it would
// count as a gap.

/** What `hear` starts from: nothing read yet. */
export const SILENT = { heard: undefined, from: null, begun: null };

/** For how long the place has to keep up with the clock before it counts as sound (ms). */
const HOLDS_MS = 200;
/** How far it may be behind in that time (ms): an output tells its place a block at a time, up to some 50 ms. */
const BEHIND_MS = 100;

/** The state after a reading at `at` (ms on the page's clock) of the place `heard` (ms of the track, undefined where there is
 *  none). Its `begun` is the reading the sound began at, null until that is known: the first at which the place had moved on
 *  and from which it kept up with the clock. An output just woken can say a block or two and then stand until its device is
 *  ready. */
export function hear({ heard: was, from }, at, heard) {
  const keptUp = from !== null && heard - from.heard >= at - from.at - BEHIND_MS;
  if (keptUp && at - from.at >= HOLDS_MS) return { heard, from, begun: from };
  if (keptUp) return { heard, from, begun: null };
  return { heard, from: was > 0 && heard > was ? { at, heard } : null, begun: null };
}
