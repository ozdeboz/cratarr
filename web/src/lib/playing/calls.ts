import { route, withQuery, type Route } from '../core/route';
import { accountKey } from '../core/account';
import { quietly, type PlayerCommand, request, type PlayOnPlayer, type FollowLeader, type Follower, type Following, json, type QueueRequest, type QueueTrack, type QueueRequestAnswer, post, follow, type PlayHow, type Picked, type Collection, type State, read, trackPath, type TrackStateView, knownState, stateOf, later, type HeardEvent } from '../core/api';
import { devicePick } from '../core/deviceAnswers.svelte';
import { heartsWaiting, heartKey } from '../core/outbox';
import { later as outbox } from '../core/later.svelte';
import type { CommandAnswer } from '../generated/CommandAnswer';
import type { FromQueue } from '../generated/FromQueue';
import type { GainView } from '../generated/GainView';
import type { NextAnswer } from '../generated/NextAnswer';
import type { PlayerCommandAnswer } from '../generated/PlayerCommandAnswer';
import type { PlayersAnswer } from '../generated/PlayersAnswer';
import type { PlaylistTracksAnswer } from '../generated/PlaylistTracksAnswer';
import type { TrackInfoAnswer } from '../generated/TrackInfoAnswer';
import type { Within } from '../generated/Within';
import { cue } from './queueCue.svelte';
import type { Applied } from '../generated/Applied';
import type { PreviewBandcampAnswer } from '../generated/PreviewBandcampAnswer';
import type { PreviewBandcampArtistAnswer } from '../generated/PreviewBandcampArtistAnswer';
import type { PlaysAnswer } from '../generated/PlaysAnswer';
import type { WindPlan } from '../generated/WindPlan';
import type { ArtistFavoriteAnswer } from '../generated/ArtistFavoriteAnswer';
import { artistAsk } from '../core/artistIds';


export const getPlayers = () => quietly<PlayersAnswer>(route('/api/players'));
export const getPlayer = (name: string) => quietly<PlayOnPlayer>(route('/api/players/{name}', name));
export const getTrackGain = (source: string, id: string) => quietly<GainView>(route('/api/track/{source}/{id}/gain', source, id));
/** A command for one of Cratarr's players (the server's PlayerCommand): nothing back (204), or for a shuffle or a clear that
 *  changed what was to come, its Undo, a command to send back as it is (SCENARIOS-RO PC1). */
export const playerCommand = (name: string, command: PlayerCommand) =>
  request<CommandAnswer | undefined>(route('/api/players/{name}/command', name), {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(command),
  });
export const getLeaders = () => quietly<FollowLeader[]>(route('/api/follow/leaders'));
export const getFollowers = () => quietly<Follower[]>(route('/api/follow/followers'));
export const followOn = (mine: string, user: string, player: string) => request<Following>(route('/api/players/{name}/follow', mine), json('PUT', { user, player }));
export const stopFollowing = (mine: string) => request<void>(route('/api/players/{name}/follow', mine), json('DELETE'));
export const getQueueRequests = (player?: string) => quietly<QueueRequest[]>(withQuery(route('/api/queue-requests'), player ? `?${new URLSearchParams({ player })}` : ''));
export const askForTrack = (to: { user: string; player: string }, track: QueueTrack, how: 'next' | 'last') =>
  request<QueueRequestAnswer>(route('/api/queue-requests'), json('POST', { to, track, how }));
export const acceptRequest = (id: string) => request<QueueRequestAnswer>(route('/api/queue-requests/{id}/accept', id), json('POST'));
export const declineRequest = (id: string) => request<QueueRequestAnswer>(route('/api/queue-requests/{id}/decline', id), json('POST'));
/** Several tracks, in order (a crate's Play next / Add to queue, decision 0024). */
export const queueTracks = (ids: string[], mode: 'next' | 'last', source?: string) =>
  post<PlayerCommandAnswer>(withQuery(route('/api/queue/add'), follow(source)), { ids, mode }).then((r) => (cue(mode), r));
/** The server picks what plays of `what`; with `on` it also queues them: on the server's player (`server`), or on one
 *  of Cratarr's players by name. `from`: the track (its id) to play first. */
export const pickCollection = (what: Collection, how: PlayHow, opts: { from?: string; on?: 'server' | { player: string }; source?: string } = {}) =>
  post<Picked>(withQuery(route('/api/play'), follow(opts.source)), { what, how, ...(opts.from ? { from: opts.from } : {}), ...(opts.on ? { on: opts.on } : {}) }).then((r) => {
    // Queued by the server (picked only, this browser queues them itself: lib/localPlayer's enqueue tells it).
    if (opts.on && (how === 'next' || how === 'last')) cue(how);
    return r;
  });
/** `ids`: the queue to make it from (the local player's); without, the server's player's queue. `repeats`: a track
 *  the queue plays twice is in it twice (the page asked), else once (decision 0025, amended 2026-10-16). */
export const playlistFromQueue = (name: string, source?: string, ids?: string[], repeats = false) =>
  post<FromQueue>(withQuery(route('/api/queue/playlist'), follow(source)), ids ? { name, ids, repeats } : { name, repeats });
/** Mark the playing track a favourite or not. Says the state wanted, so a retried request changes nothing more. */
export const setFavorite = (on: boolean, source?: string) => {
  const q = new URLSearchParams({ on: String(on) });
  if (source) q.set('source', source);
  return quietly<State>(withQuery(route('/api/favorite'), `?${q}`), { method: 'POST' }); // shown at once (optimistic)
};
/** The radio's next tracks (decision 0036), already in the radio's lane: like `seed` (the radio's seed, or the queue's
 *  own album or playlist), none of `exclude` (the queue), after `last` (the playing track). */


export const radioNext = (ask: {
  mode: string;
  seed: string[];
  exclude: string[];
  last: string | null;
  count: number;
  /** What it stays inside, only its tracks (decision 0094; null: beyond it). */
  within?: Within | null;
  albums?: boolean;
  /** Radio's inserts: what they are like (the track, its artist, its era). */
  by?: string;
  /** Leave the owner's favourites out. */
  skip_favourites?: boolean;
}) =>
  read<NextAnswer>(
    () => post<NextAnswer>(route('/api/radio/next'), ask),
    () => devicePick(ask),
  ).then(({ tracks, why }) => ({
    // Bandcamp's (Discover's suggestions, 0.9.5): previews, never in a playlist (decision 0071).
    tracks: tracks.map((t) => (t.source === 'bandcamp' ? { ...t, addable: false } : t)),
    // Why nothing was found (SCENARIOS-RD1: rules::radio::nothing_why's word), where nothing was.
    why,
  }));
// The local player (decision 0022): a playlist's track ids, a track's details, and handing a queue to the server's
// player (from a track and a position).

export const playlistTrackIds = (id: string, source?: string) =>
  request<PlaylistTracksAnswer>(withQuery(route('/api/playlists/{id}/tracks', id), follow(source)));
export const trackDetails = (source: string, id: string) =>
  quietly<TrackInfoAnswer>(trackPath(source, id));
export const trackState = (source: string, id: string) =>
  quietly<TrackStateView>(route('/api/track/{source}/{id}/playlists', source, id)).then((s) => {
    const waiting = heartsWaiting(outbox.list, accountKey()).get(heartKey(route('/api/track/{source}/{id}/favorite', source, id)));
    return knownState(source, id, waiting === undefined ? s : { ...s, favorite: waiting });
  });
/** Put the track in the playlist or take it out (the state wanted, as `setMember`). */

export const setTrackMember = (source: string, id: string, playlistId: string, member: boolean) =>
  later<TrackStateView>(withQuery(route('/api/track/{source}/{id}/playlists/{playlist}', source, id, playlistId), `?member=${member}`), { method: 'POST' }, () => {
    const s = stateOf(source, id);
    return { ...s, playlists: s.playlists.map((p) => (p.id === playlistId ? { ...p, member } : p)) };
  }).then((s) => knownState(source, id, s));
export const setTrackFavorite = (source: string, id: string, on: boolean) =>
  later<Applied<TrackStateView>>(withQuery(route('/api/track/{source}/{id}/favorite', source, id), `?on=${on}`), { method: 'POST' }, () => ({ ...stateOf(source, id), favorite: on })).then((s) =>
    knownState(source, id, s),
  );
export const previewBandcamp = (url: string) =>
  request<PreviewBandcampAnswer>(withQuery(route('/api/preview/bandcamp'), `?url=${encodeURIComponent(url)}`));
/** Everything an artist has on Bandcamp to hear as previews (New to you's Listen; the owner, 2026-10-27): their own
 *  page's releases, newest first; none where nothing was found. */
export const previewBandcampArtist = (name: string, page?: string | null) =>
  request<PreviewBandcampArtistAnswer>(
    withQuery(route('/api/preview/bandcamp/artist'), `?${new URLSearchParams({ name, ...(page ? { page } : {}) })}`),
  );
/** Tells the server tracks heard; answers with the ids it has (now or before). */
export const reportPlays = (events: HeardEvent[]) => post<PlaysAnswer>(route('/api/plays'), { events });
/** A wind's plan, without its sound (map=1): where in the track(s) each moment of its stream is. */
export const windMap = (url: Route) =>
  quietly<WindPlan>(withQuery(url, '?map=1'));
/** Whether an artist is a favourite (the heart on an album's artist chip); null where the server keeps none. */
export const artistFavorite = (source: string, nameOrId: string) =>
  quietly<ArtistFavoriteAnswer>(withQuery(route('/api/artists/{source}/favorite', source), `?${new URLSearchParams(artistAsk(nameOrId))}`));
/** Which of these tracks (ids on `source`) are favourites, in one request: the hearts on a list's rows (decision 0023).
 *  Tracks the server cannot tell about are left out. */
export const getFavorites = (source: string, ids: string[]) =>
  quietly<Record<string, boolean>>(route('/api/favorites/{source}', source), {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ ids }),
  }).then((found) => {
    const waiting = heartsWaiting(outbox.list, accountKey());
    for (const id of ids) {
      const on = waiting.get(heartKey(route('/api/track/{source}/{id}/favorite', source, id)));
      if (on !== undefined) found[id] = on;
    }
    return found;
  });
