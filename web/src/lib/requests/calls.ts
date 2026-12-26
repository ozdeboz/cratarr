import { route, withQuery } from '../core/route';
import { post, type RequestsView, request, type Watching, quietly, type RequestStory, type AlbumRequest } from '../core/api';
import type { AcceptAnswer } from '../generated/AcceptAnswer';
import type { DiscoverMarkAnswer } from '../generated/DiscoverMarkAnswer';
import type { WantAlbumAnswer } from '../generated/WantAlbumAnswer';


/** Want: a request, handed to Lidarr at once where the account may (decision 0070). */
export const wantDiscover = (key: string) => post<WantAlbumAnswer>(route('/api/discover/want'), { key });
export const getRequests = () => request<RequestsView>(route('/api/requests'));
/** A list's requests older than one shown (0.19.8): the next page under it, newest first; none at its end. */
export const olderRequests = (list: 'mine' | 'waiting', before: number) =>
  request<AlbumRequest[]>(withQuery(route('/api/requests/more'), `?${new URLSearchParams({ list, before: String(before) })}`));
/** What Lidarr is looking for and fetching now; null without Lidarr. */
export const getWatching = () => quietly<Watching | null>(route('/api/requests/watching'));
export const cancelRequest = (id: number) => post<void>(route('/api/requests/{id}/cancel', id), {});
/** Lidarr asked again to take a Want it didn't (0.19.9 fix 15; offered where the request says `ask_lidarr_again`): the request as it
 *  now is. */
export const askLidarrAgain = (id: number) => post<AlbumRequest>(route('/api/requests/{id}/ask-lidarr', id), {});
/** A request that arrived short accepted as delivered (K7; offered where the request says `accept`): its undo, for the
 *  toast. */
export const acceptShort = (id: number) => post<AcceptAnswer>(route('/api/requests/{id}/accept', id), {});
/** Read while its sheet shows, so quietly (no progress bar). */
export const getRequestStory = (id: number) => quietly<RequestStory>(route('/api/requests/{id}', id));
/** Not interested: never again, its artist held against it (twice, and they are left out). Its undo token. */
export const notDiscover = (key: string) => post<DiscoverMarkAnswer>(route('/api/discover/no'), { key });
/** Want for any album (a missing one): the same request and rights as Discover's Want. */
export const wantAlbum = (a: import('../requests/wantPath').WantBody) =>
  post<WantAlbumAnswer>(route('/api/requests/want'), a);
/** Soulseek in Cratarr (decision 0099): the records Lidarr wants as Cratarr searches and fetches them; found ones
 *  fetched on a tick (`folder`: one picked, else the best), one searched now, one out of the list; those placed stay, as
 *  history (LI3). Administrators'. A tick from a request's story names its source too (`user`, `folder_name`: RQ01.8 (b)), so
 *  one no longer at that place is refused. */
export const getSoulseek = () => request<import('../requests/soulseekRules').SoulseekView>(route('/api/soulseek'));
export const approveSoulseek = (items: { id: string; folder?: number; user?: string; folder_name?: string }[]) =>
  post<import('../requests/soulseekRules').SoulseekView>(route('/api/soulseek/approve'), { items });
export const soulseekNow = (id: string) => post<import('../requests/soulseekRules').SoulseekView>(route('/api/soulseek/{id}/now', id), {});
/** An administrator's word on a refused track (SKR3.3, SKR3.7): take its kept copy, or let it go and look for another. */
export const soulseekTrack = (id: string, disc: number, position: number, word: 'take' | 'letgo') =>
  post<import('../requests/soulseekRules').SoulseekView>(route('/api/soulseek/{id}/track', id), { disc, position, word });
export const dropSoulseekItem = (id: string) => request<import('../requests/soulseekRules').SoulseekView>(route('/api/soulseek/{id}', id), { method: 'DELETE' });
