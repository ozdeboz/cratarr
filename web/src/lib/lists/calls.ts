import { route, withQuery } from '../core/route';
import { ApiError, type Axis, quietly, crateQuery, follow, type FilterList, filtering, type Filtered, type Condition, type StatusView, type LibrarySetting, type LibrariesView, type SearchKind, type SearchAnswer, read, missingCall } from '../core/api';
import { asksWithin, curveBody, curveQuery, type CurveAsk } from './likeCurveAsk';
import { shared } from '../core/asksShared';
import { serverMode, serverSearch, serverSource } from '../core/serverMode.svelte';
import { deviceSearch } from '../core/deviceIndex.svelte';


/** A newer ask from the same place took its place (FB4): no failure; the newer one answers. */
export const superseded = (e: unknown) => e instanceof ApiError && e.superseded;
/** The builder's axes, counted over the crate's own rows being edited (`off`, SCENARIOS-DC1b CU20.1), then the switch (`without`);
 *  each over what its `conditions` other than its own hold (disjunctive facets, the owner 2026-12-08). */
export const getCrateAxes = (source?: string, without?: string[], off: readonly string[] = [], conditions: readonly Condition[] = []) => {
  const q = new URLSearchParams();
  for (const k of off) q.append('off', k);
  if (conditions.length) q.set('filter', JSON.stringify(conditions));
  return quietly<Axis[]>(withQuery(route('/api/crates/axes'), crateQuery(q, source, { without })));
};
/** A filter on the list in view: its conditions and its own switches that are on (lib/pageView SWITCHES: the server
 *  holds what each means, the owner, 2026-10-29: one filter, one engine); `without`, the libraries switched off (the
 *  Library's albums and artists, and a crate's tracks). */
/** `signal`: a view's one ask (lib/viewAsks): aborted by its next one. The same ask with no signal, while one is on its way, gets
 *  that one's answer (S4.16: the Library's Type axis and the filter sheet's axes ask the same, and each waited its turn). `place`:
 *  where it asks from (`askPlace`): the server stops its older ask from there, which answers superseded (FB1, FB4). */
export const filterList = (list: FilterList, conditions: Condition[], source?: string, without?: string[], switches?: string[], explain = false, signal?: AbortSignal, place?: string) => {
  const path = withQuery(route('/api/filter'), follow(source));
  const body = JSON.stringify({ list, conditions, ...(switches?.length ? { switches } : {}), ...(without?.length ? { without } : {}), ...(explain ? { explain: true } : {}), ...(place ? { place } : {}) });
  const ask = () => quietly<Filtered>(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body, signal });
  return signal ? ask() : shared(filtering, `${path}\n${body}`, ask);
};
export const getStatus = () => quietly<StatusView>(route('/api/status'));
/** A server library as it is used: its kind in the list, someone's own music, or not used. */
export type LibraryUse = LibrarySetting['kind'] | 'own' | 'unused';
/** Each server's own name and libraries, and what each library is used as, for everyone (the filter): the part of the
 *  server's settings that is not its administrators' alone. */
export const getLibraries = () => quietly<LibrariesView>(route('/api/libraries'));
/** Searches the server: `kinds` only (all where none), `limit` a kind (20; 100 at most), from `offset` on (a Show all's
 *  next page, decision 0076; a server before 0.9.13 answers from the start again). */
/** `without`: the libraries switched off (the owner, 2026-11-02: "Only what's switched on", its counts too). */
export const search = (q: string, kinds: SearchKind[] = [], limit = 20, offset = 0, without?: string[]) => {
  // A server's mode (decision 0098): that server's search.
  const server = serverMode();
  if (server) return serverSearch(serverSource(server.id), q, kinds, limit);
  const u = new URLSearchParams({ q, ...(kinds.length ? { kinds: kinds.join(',') } : {}), limit: String(limit), ...(offset ? { offset: String(offset) } : {}) });
  for (const w of without ?? []) u.append('without', w);
  return read(
    () => quietly<SearchAnswer>(withQuery(route('/api/search'), `?${u}`)),
    () => deviceSearch(q, kinds, limit, offset, without),
  );
};

/** How alike the tracks that sound most like these seeds are, closest first, 0 to 100 (lib/lists/LikeCurve), and the profile
 *  of the closest `count` at every step its handle can stop at (the profile follows a drag). */
import type { LikeCurveData } from '../generated/LikeCurveData';
export type { LikeCurveData };
/** Within a crate's other conditions (lib/lists/likeCurveAsk, 0.11), POSTed; a server before 0.11 has only the GET, and
 *  is asked that once it said so (the curve then counts the whole library, as before). */
let curveWithin = true;
export const likeCurve = (ask: CurveAsk, source?: string): Promise<LikeCurveData> => {
  const get = () => quietly<LikeCurveData>(withQuery(route('/api/like-curve'), `?${curveQuery(ask, source)}`));
  if (!curveWithin || !asksWithin(ask)) return get();
  return quietly<LikeCurveData>(withQuery(route('/api/like-curve'), source ? `?${new URLSearchParams({ source })}` : ''), {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(curveBody(ask)),
  }).catch((e) => {
    if (!missingCall(e)) throw e;
    curveWithin = false;
    return get();
  });
};
