// A crate's orders as the lists name them: its own order where it has one, and its Best match, which a Sounds like makes
// Most alike (lib/crates/crateRecords orders its records by them). Pure.
import type { Condition } from '../core/api';

/** A crate's own order, named by what it is (decision 0094 #6), where it has one: New for you's as Home showed it. One's own
 *  crate, a genre and Grave digging have none (its newest added first was Added); nor has a Sounds like crate since 0.17: its
 *  closest first is Most alike, its Best match (`ranksAlike`), and two names for nearly one order were one too many. */
export function ownOrderOf(crate: string | null | undefined): string | null {
  if (crate === 'home:new') return 'As on Home';
  return null;
}

/** Whether a crate's conditions have a Sounds like on (not left out): its Best match is Most alike (0.17; the owner, 2026-11-08: "the
 *  user would expect matching here to mean matching the similarity condition"), closest to that sound first and the taste only among
 *  those as alike (the rules crate's `most_alike`). A Sounds like crate (`like:…`) is one by its id. */
export const ranksAlike = (crate: string | null | undefined, conditions: readonly Condition[] = []) =>
  !!crate?.startsWith('like:') || conditions.some((c) => c.enabled !== false && !c.not && c.value.kind === 'like');
/** Best match's name: Most alike where a Sounds like ranks the crate (`ranksAlike`). */
export const bestMatchLabel = (alike: boolean) => (alike ? 'Most alike' : 'Best match');
