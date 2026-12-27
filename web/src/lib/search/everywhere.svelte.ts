// What the global search finds in the browser itself (the owner, 2026-10-25: "Global search should also surface
// settings, and anything else from any other pages. It's a global search."): the pages, Settings' parts (by their
// names and their rows', lib/settingsSearch), Insights' views, the lists of Requests and Downloads. Each result's
// subject is the address that shows it, so a tap goes there (the panel opened on its part); the words searched stay,
// so the page or the panel narrows to them as its own search does (decision 0072).
import { DOWNLOADS_LISTS } from './downloadsLists.svelte';
import { INSIGHTS_VIEWS } from '../listening/insightsViews';
import { DOWNLOADS, INSIGHTS, REQUESTS } from '../core/panel.svelte';
import { hrefOf, viewOn, type PageId } from '../core/addresses';
import { REQUESTS_LISTS, requests } from '../requests/requests.svelte';
import { matchedOn, matches, provide, type SearchResult } from '../core/search';

/** A page as the app lists it: its name and its address. */
export type PageLink = { label: string; href: string };

const result = (kind: string, subject: string, title: string, sub: string, query: string[]): SearchResult => ({
  kind,
  subject,
  title,
  sub,
  score: 1,
  matched: matchedOn(query, [{ on: 'name', text: title }]),
});

/** A control page's parts, found under its name while the page is shown. */
export type PageParts = { page: PageId; label: string; parts: () => { view: string; label: string; sub?: string }[] };

/** Registers a control page's parts as a finder, for as long as the app runs: found while `pages()` shows the page. */
export function providePageParts(p: PageParts, pages: () => PageLink[]) {
  provide({
    kind: `page:${p.page}`,
    label: p.label,
    find: (query) => {
      if (!pages().some((x) => x.href === hrefOf(p.page))) return [];
      return p.parts().map((x) => result(`page:${p.page}`, viewOn(p.page, x.view), x.label, x.sub ?? '', query)).filter((r) => matches(query, r.title));
    },
  });
}

/** Registers the control pages' finders, for as long as the app runs; `pages()` gives the pages shown now (the mode's, the
 *  user's). Settings and Health register their own (lib/settings/settingsFinder, lib/health/healthFinder): App.svelte puts
 *  Settings' before these and Health's after, the order the results keep for equals. */
export function provideEverywhere(pages: () => PageLink[]) {
  // The control pages' parts, each page's under its name (the owner, 2026-10-25): Requests, Downloads and Insights here,
  // Health and Settings by their own. Home, Library and Discover only gather, so nothing of theirs; crates and playlists
  // are sets, found as the albums and artists are (the server's); a page itself is never a result.
  const PARTS: PageParts[] = [
    { page: 'requests', label: 'Requests', parts: () => REQUESTS_LISTS.filter((l) => l.id !== 'waiting' || requests.view?.totals.waiting).map((l) => ({ view: REQUESTS + l.id, label: l.label })) },
    { page: 'downloads', label: 'Downloads', parts: () => DOWNLOADS_LISTS.map((l) => ({ view: DOWNLOADS + l.id, label: l.label })) },
    { page: 'insights', label: 'Insights', parts: () => INSIGHTS_VIEWS.map((v) => ({ view: INSIGHTS + v.id, label: v.label, sub: v.group })) },
  ];
  for (const p of PARTS) providePageParts(p, pages);
}
