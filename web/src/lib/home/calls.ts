import { route, withQuery } from '../core/route';
import { quietly, type Moment } from '../core/api';
import type { HomeArtists } from '../generated/HomeArtists';


export const getHomeArtists = (source?: string, without?: string[], signal?: AbortSignal) =>
  quietly<HomeArtists>(withQuery(route('/api/home/artists'), `?${new URLSearchParams({ ...(source ? { source } : {}), ...(without?.length ? { without: without.join(',') } : {}) })}`), { signal });
export const getMoment = (source?: string, without?: string[], signal?: AbortSignal) =>
  quietly<Moment>(
    withQuery(route('/api/home/moment'), `?${new URLSearchParams({ ...(source ? { source } : {}), ...(without?.length ? { without: without.join(',') } : {}), tz: String(-new Date().getTimezoneOffset() * 60) })}`),
    { signal },
  );
