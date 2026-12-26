// The device's Back (BACK's second part; the owner, 2026-11-20: "sometimes using the phone back feature, it closes the app instead of
// following the back button that is clearly present"). The app asks the page (`{type: 'back'}`), and the page runs exactly its own
// Back, the one it shows: an open sheet first, as Esc closes it; then what covers the page (the player over everything, the
// visuals), a step of the history; then the panel's steps, the page unchanged (APP-6); then the page's own steps and its history;
// then Home. Each Back changes one place. Only where the page
// shows no Back (Home at the visit's first step) does it say so, and the app goes to the background. Pure, so the tests take it.

/** What the page's Back does now. */
export type BackDoes = 'sheet' | 'panel' | 'history' | 'home' | 'none';

/** Where the page stands: a sheet open; the step shown one that covers the page (the player, the visuals); the panel with a step
 *  to take (lib/core/panel `panelHasStep`); the step shown one of the page's own (`ownStep`); the visit's step (`navAt`, 0 for the
 *  one it opened with); Show all of a search open; the page. */
export type BackFacts = { sheet: boolean; over: boolean; panel?: boolean; own?: boolean; navAt: number; searchAll: boolean; page: string };

export function backDoes(f: BackFacts): BackDoes {
  if (f.sheet) return 'sheet';
  if (f.over) return 'history';
  if (f.panel) return 'panel';
  if (f.own || f.navAt > 0 || f.searchAll) return 'history';
  return f.page === 'home' ? 'none' : 'home';
}

/** The step shown is one that covers the page, which Back takes first: the player over everything, the visuals. */
export const overThePage = (state: unknown) => {
  const st = (state ?? {}) as Record<string, unknown>;
  return !!(st.player || st.visuals);
};

/** The step shown is one of the page's own (lib/core/panel `pageStep`): a filter's pick, the globe, Show all. */
export const ownStep = (state: unknown) => Number(((state ?? {}) as Record<string, unknown>).own ?? 0) > 0;
