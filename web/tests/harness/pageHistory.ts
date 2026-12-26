// A browser's history that keeps its entries, for the isolated tests on the real lib/panel: `location` follows the entry
// shown, `history` pushes, replaces and goes back as a browser does, and the page's popstate and hashchange listeners are
// caught as they register, so Back and a link followed reach them. It starts on Home. Import it after pageGlobals, before
// any of the page's modules.
const g = globalThis as Record<string, unknown>;
type Entry = { state: unknown; url: string };
const entries: Entry[] = [{ state: null, url: 'http://cratarr.test/#/home' }];
let at = 0;
const heard: Record<string, (() => void)[]> = {};
const fire = (type: string) => (heard[type] ?? []).forEach((f) => f());
const go = (url?: string) => {
  const href = url ? new URL(url, entries[at].url).href : entries[at].url;
  g.location = new URL(href);
  return href;
};
go();
g.history = {
  get state() {
    return entries[at].state;
  },
  replaceState(state: unknown, _title: string, url?: string) {
    entries[at] = { state: structuredClone(state), url: go(url) };
  },
  pushState(state: unknown, _title: string, url?: string) {
    entries.splice(at + 1);
    entries.push({ state: structuredClone(state), url: go(url) });
    at += 1;
  },
  back() {
    at -= 1;
    go();
    fire('popstate');
  },
};
g.addEventListener = (type: string, f: () => void) => void (heard[type] ??= []).push(f);

/** The browser's Back, and the state of the entry shown. */
export const history = g.history as { back(): void; readonly state: unknown };

/** A link followed to another page: a step of the page's history of its own, no panel's word in it. */
export function visit(hash: string) {
  entries.splice(at + 1);
  entries.push({ state: null, url: new URL(hash, entries[at].url).href });
  at += 1;
  go();
  fire('hashchange');
}
