// A part's own search (the owner, 2026-10-25: the search on every panel, Settings' too): over the page on a phone, the
// Settings panel's search leaves out the rows (lib/ui/Item) whose name lacks what is searched, and a group with
// none left; a group whose title has it keeps all its rows. Beside the page, the page's search is the one (decision
// 0072), and the panel shows all. The panel (lib/settings/SettingsPanel) says it all through these contexts, which its rows and
// groups, drawn by ui, read: whether it narrows, how its search matches (lib/lists/pageView), what Basic leaves out
// (lib/settings/tiers).
import { getContext, setContext } from 'svelte';

const NARROW = Symbol('settings-narrow');
const SEARCH = Symbol('settings-search');
const GROUP_HIT = Symbol('settings-group-hit');

type Matches = (...texts: (string | null | undefined)[]) => boolean;

/** The panel's: whether its rows are narrowed by the search now, and whether its search lets these texts through (the pill's
 *  search, as every search matches). */
export function narrowSettings(on: () => boolean, matches: Matches) {
  setContext(NARROW, on);
  setContext(SEARCH, matches);
}
/** A row's or a group's: whether the part is narrowed now. */
export function settingsNarrowed(): () => boolean {
  const on = getContext<(() => boolean) | undefined>(NARROW);
  return () => on?.() ?? false;
}
/** A row's or a group's: the panel's search. Outside the panel nothing is narrowed, and nothing searched for. */
export function settingsSearch(): Matches {
  return getContext<Matches | undefined>(SEARCH) ?? (() => false);
}
/** A group's: whether its title holds what is searched (its rows all stay). */
export const groupHit = (hit: () => boolean) => setContext(GROUP_HIT, hit);
export function inGroupHit(): () => boolean {
  const hit = getContext<(() => boolean) | undefined>(GROUP_HIT);
  return () => hit?.() ?? false;
}

// Basic (CU23): what Basic leaves out of the part shown now, from the panel (lib/settings/SettingsPanel, by lib/settings/tiers):
// null where it shows whole (Advanced, a thing's page, a part opened by its address, a part Basic does not touch). A row
// hides through it as it does for the search (lib/ui/Item, its `left`), and a group with every row hidden, or one whose title is
// Advanced, goes too.
const BASIC = Symbol('settings-basic');
/** What Basic leaves out of a part: a row by its name, a group by its title. */
type BasicLeaves = { row: (name: string) => boolean; group: (title: string | null) => boolean };

/** The panel's: what Basic leaves out now, or null. */
export const basicSettings = (now: () => BasicLeaves | null) => setContext(BASIC, now);
/** A row's: whether Basic leaves a row of this name out now. */
export function basicLeaves(): (name: string) => boolean {
  const now = getContext<(() => BasicLeaves | null) | undefined>(BASIC);
  return (name) => now?.()?.row(name) ?? false;
}
/** A group's: whether Basic applies now, and whether it leaves out a group of this title whole. */
export function basicGroups(): { on: () => boolean; out: (title: string | null) => boolean } {
  const now = getContext<(() => BasicLeaves | null) | undefined>(BASIC);
  return {
    on: () => (now?.() ?? null) !== null,
    out: (title) => now?.()?.group(title) ?? false,
  };
}
