// Global search's scope (decision 0072; 0.19.1): a page's or a panel's own content for the words, or everywhere's results. The
// globe chooses it, as a step of the history. A tapped result keeps the search for Back, and its words go once what it opened
// shows; Home's button leaves the search. Below search (lib/search/globalSearch asks and holds the results), so the pages and
// panels that set their own content aside read it without reaching up to search.
import { leaveOnArrival, navPlace, onArrival } from '../core/navStep.svelte';
import { forgetSearch, pageStep, panelSearch } from '../core/panel.svelte';
import { pageView } from './pageView.svelte';
import { backTo, type KeptSearch } from './searchStep';

export const searchScope = $state({
  /** What the page or the panel shows while searching: its own results, or everywhere's. */
  scope: 'page' as 'page' | 'everywhere',
});

/** The globe tapped (0.19.4, the owner 2026-12-11, from the phone): with words, everywhere is a step of the history over the
 *  page's own, as Show all is, marked as the globe's (`globe`): back right after it closes everywhere's results onto the
 *  page's, and back from a result it opened comes to them again (lib/lists/searchStep's backTo). Off on its own step, back, not a
 *  second step; with no words, the scope alone. */
export function chooseScope(scope: 'page' | 'everywhere') {
  const q = pageView.query.trim();
  if (q && scope === 'page' && history.state?.globe === true) return history.back();
  // Switched on with a panel open, its step may lie under the panel's (lib/core/panel pageStep): off is then a step of its own.
  if (q && scope === 'page' && searchScope.scope === 'everywhere' && history.state?.panelGuard) pageStep({ search: { q, scope }, globe: false });
  if (q && scope === 'everywhere' && searchScope.scope !== 'everywhere') {
    history.replaceState({ ...(history.state ?? {}), search: { q, scope: 'page' } }, '');
    pageStep({ search: { q, scope: 'everywhere' }, globe: true });
  }
  searchScope.scope = scope;
}

/** Everywhere chosen while searching: a page's or a panel's own content set aside for everywhere's. */
export const everywhere = () => searchScope.scope === 'everywhere' && pageView.query.trim() !== '';

/** The page asked for is searched: words are there, and not only the page before's, which go once this one shows. */
export const pageSearched = () => pageView.query.trim() !== '' && !(navPlace.wordsGo && navPlace.page !== navPlace.shownPage);

// The panel's Back (lib/core/panel, APP-6): the search a result was opened from comes back as the panel closes, not over words
// typed since.
panelSearch({
  here: () => {
    const q = pageView.query.trim();
    return q ? { q, scope: searchScope.scope } : null;
  },
  back: (s) => {
    if (pageView.query.trim()) return;
    pageView.query = s.q;
    searchScope.scope = s.scope;
  },
});

/** Before a tapped result goes there: the search kept with this step of the history, so back shows it again (the
 *  owner, 2026-10-25: "after clicking on a search result, clicking back should reopen those results"). */
export function rememberSearch() {
  const q = pageView.query.trim();
  if (q) history.replaceState({ ...(history.state ?? {}), search: { q, scope: searchScope.scope } }, '');
  page = history.state?.pk ?? null;
}
/** Home's button undoes a search (0.19.4; the owner, 2026-12-11: "the home button undoes the search"): the words kept with
 *  this step for Back, then gone, so Home opens as Home, not as everywhere's results for words carried there. */
export function homeLeavesSearch() {
  forgetSearch();
  if (!pageView.query.trim()) return;
  rememberSearch();
  pageView.query = '';
}
/** The page this one is (lib/panel's key for its step in the history), as last seen here. */
let page: string | null = null;
/** A found one opened (a result, a page's own list): kept for back, then the words gone (the owner, 2026-10-25: "When
 *  clicking on a search result, the search input field should always go back to zero"), one found deep too: it opens
 *  whole, its matches marked (lib/panel's viewFound; plans.md 0.19, never narrowed to the words). Gone once what it opened
 *  shows (lib/core/navStep; the owner, 2026-10-30: the results vanished and the page flashed before the panel came). `goes`: the
 *  panel the result opens, where it says: one open already lets the search go at once (lib/core/navStep). */
export function leaveSearch(goes?: string) {
  rememberSearch();
  leaveOnArrival({ search: 'clear' }, false, undefined, goes);
}
onArrival((l) => {
  if (l.restore) {
    pageView.query = l.restore.q;
    searchScope.scope = l.restore.scope;
  } else if (l.search === 'clear') pageView.query = '';
  else if (l.search === 'page') searchScope.scope = 'page';
});
if (typeof window !== 'undefined') {
  // Back to a search: its words and scope as they were, over the page's own emptying (App), once where back went
  // shows; the server's answer for them kept, so they are there at once. What it brings is lib/lists/searchStep's backTo.
  addEventListener('popstate', () => {
    const kept = history.state?.search as KeptSearch | undefined;
    const here = (history.state?.pk as string | undefined) ?? null;
    const same = here !== null && here === page;
    page = here;
    const brings = backTo(kept, same, history.state?.globe === true, pageView.query.trim());
    if (brings === 'all' && kept && !same) leaveOnArrival({ restore: kept }, true);
    // On the same page nothing arrives: the words and scope at once (the panel over it closes meanwhile).
    else if (brings === 'all' && kept) (pageView.query = kept.q), (searchScope.scope = kept.scope);
    else if (brings === 'scope' && kept) searchScope.scope = kept.scope;
  });
  addEventListener('hashchange', () => (page = (history.state?.pk as string | undefined) ?? null));
}
