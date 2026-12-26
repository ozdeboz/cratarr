import { route, withQuery } from '../core/route';
import { crateQuery, quietly, request, serverCoverUrl, type DiscoverView, type Insights, type Listening, type PlaylistEntity, type TasteProfile } from '../core/api';
import { coverKey, coverRounds, localCovers } from '../core/localCovers.svelte';
import { coverStamps } from '../core/coverStamps.svelte';
import { isServerSource, serverAlbumCoverUrl } from '../core/serverMode.svelte';
import type { ActivityAnswer } from '../generated/ActivityAnswer';
import type { DiscoverMissingAnswer } from '../generated/DiscoverMissingAnswer';
import type { DiscoverExclusions } from '../generated/DiscoverExclusions';
import type { ScrobblesAnswer } from '../generated/ScrobblesAnswer';
import type { ProximityLink } from '../generated/ProximityLink';


/** A track's cover. The device's own music (local mode, decision 0052) has its album's, which the app serves on the
 *  page's own address; so has a server's (decision 0098), through the app. */
export const coverUrl = (np: { source: string; id: string; album_id?: string | null }) =>
  np.source === 'device'
    ? `/__device/cover/${encodeURIComponent(np.album_id ?? '')}`
    : isServerSource(np.source)
      ? serverAlbumCoverUrl(np.source, np.album_id ?? np.id)
      : route('/api/cover/{source}/{id}', np.source, np.id);
export const playlistEntity = (id: string) => quietly<PlaylistEntity>(route('/api/playlists/{id}', id));
/** The album's cover as this device shows it: a picture chosen here, else the server's, its address carrying the
 *  cover's stamp (lib/coverStamps: a new cover, a new address, everywhere) and, just after a change made here, a round
 *  of its own (until the stamp has come). Cratarr's own library has no covers of a device's own (the owner,
 *  2026-10-25: its administrators upload one for everyone instead), so one chosen here before is passed over. */
export const albumCoverUrl = (source: string, album: string) => {
  // A server's mode (decision 0098): its covers through the app, with the sign-in it keeps.
  if (isServerSource(source)) return serverAlbumCoverUrl(source, album);
  const key = coverKey(source, album);
  const v = [coverStamps[key], coverRounds[key]].filter(Boolean).join('-');
  return (source === 'cratarr' ? undefined : localCovers[key]) ?? `${serverCoverUrl(source, album)}${v ? `?v=${v}` : ''}`;
};
/** Health › Activity (RN; administrators'): every job that runs or waits (lib/listening/activityRows). */
export const getActivity = () => quietly<ActivityAnswer>(route('/api/activity'));
export const getDiscover = () => request<DiscoverView>(route('/api/discover'));
/** Every album missing from the library's artists read so far (`artists`: how many), newest first. */
export const getDiscoverMissing = () => quietly<DiscoverMissingAnswer>(route('/api/discover/missing'));
export const getDiscoverExcluded = () => quietly<DiscoverExclusions>(route('/api/discover/excluded'));
/** Takes an exclusion back, any time (as Undo): an album's answer, or an artist's every "no". */
export const takeBackExcluded = (what: { key: string } | { artist: string }) =>
  request<void>(withQuery(route('/api/discover/excluded'), `?${new URLSearchParams(what)}`), { method: 'DELETE' });
export const getScrobbles = () => quietly<ScrobblesAnswer>(route('/api/scrobble'));
/** Of the libraries switched on (`without`, of the server followed: Insights' switches). */
export const getListening = (period: Listening['period'], source?: string, without?: string[]) => {
  const q = new URLSearchParams({ period, tz: String(-new Date().getTimezoneOffset() * 60) });
  return request<Listening>(withQuery(route('/api/history/listening'), crateQuery(q, source, { without })));
};
/** `without` comma-separated, as like-curve takes it; the period narrows plays and skips; `off`: the sources left out. */
/** The taste, from the sources the account has on (its settings' `taste_off`, lib/mySettings). */
export const getTasteProfile = (source?: string, without?: string[], period: Listening['period'] = 'all') => {
  const q = new URLSearchParams({ period });
  if (source) q.set('source', source);
  if (without?.length) q.set('without', without.join(','));
  return request<TasteProfile>(withQuery(route('/api/history/profile'), `?${q}`));
};
export type Signal = keyof Pick<ProximityLink, 'tracks' | 'genre' | 'artists' | 'sound'>;
/** Collection's figures from the libraries switched on (`without`) of the server followed (decision 0065). */

export const getInsights = (source?: string, without?: string[], period: Listening['period'] = 'all') =>
  request<Insights>(withQuery(route('/api/insights'), crateQuery(new URLSearchParams({ period }), source, { without })));
