// The player's part of the preferences (lib/core/prefs prefsPart; the owner, 2026-12-16: the player row's choice is the
// player's): the facts the full player's row shows beside its info button, and what a Play does with tracks added by hand.
import { prefsPart } from '../core/prefs.svelte';
import { FACTS, type FactId } from '../core/facts';

/** What a Play over tracks added by hand still to come does with them (SCENARIOS-PB PB.8, PB.9): asks (a sheet), keeps them
 *  or clears them. */
export type AddedOnPlay = 'ask' | 'keep' | 'clear';

/** Its fields as they come (a Reset's "as it came", lib/playing/playerResets). */
export const playerDefaults = () => ({
  /** The facts the full player's row shows beside its info button, in the user's order (the owner, 2026-10-19; worked out
   *  by lib/library/trackFacts; none at first). */
  playerFacts: [] as FactId[],
  /** What a Play does with tracks added by hand. The account's (lib/core/accountPrefs), as its sheet's "Always do this" or
   *  Settings' Player part left it. */
  addedOnPlay: 'ask' as AddedOnPlay,
});

/** What a Play does with tracks added by hand, as kept: one of its three, else `or`. */
const addedOnPlayOf = (v: unknown, or: AddedOnPlay): AddedOnPlay => (['ask', 'keep', 'clear'] as const).find((x) => x === v) ?? or;

export const playerPrefs = prefsPart('player', playerDefaults, (saved, p) => {
  if (Array.isArray(saved.playerFacts)) p.playerFacts = saved.playerFacts.filter((x: unknown): x is FactId => FACTS.some((f) => f.id === x));
  p.addedOnPlay = addedOnPlayOf(saved.addedOnPlay, p.addedOnPlay);
});
