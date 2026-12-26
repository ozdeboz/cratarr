// The hearts (Finamp's, decision 0023) as last heard, of every kind: tracks' and albums', artists' by their id, and
// playlists'. A favourite changed anywhere (this page, another device, a Subsonic app, Home Assistant) reaches every open
// page of the account (its live channel's `favourite`, app/events.rs), so every heart shows it at once (the owner,
// 2026-10-25); hearts changed while this page was away are asked for again (decision 0087, lib/changes). Each kind's asks
// are its owner's, which say here how to ask again: tracks lib/playing/hearts, albums lib/library/albumHearts, artists
// lib/records/favourites, playlists lib/playlists/playlistHearts.
import { favouriteOf } from './changeLog';
import { on } from './events.svelte';

/** `source/id` → favourite. */
const favs = $state<Record<string, boolean>>({});
const k = (source: string, id: string) => `${source}/${id}`;
/** A `source/id` key's two parts. */
function partsOf(key: string) {
  const slash = key.indexOf('/');
  return { source: key.slice(0, slash), id: key.slice(slash + 1) };
}

export const isFavorite = (source: string, id: string) => favs[k(source, id)] ?? false;

export function setFavorite(source: string, id: string, on: boolean) {
  favs[k(source, id)] = on;
}

// Albums' hearts: a server's whole list at once (an album's star, the one Subsonic apps give it), in the same map as
// the tracks' (an album's id is not a track's). The last list per server, so an album no longer on it loses its heart.
const albumLists: Record<string, Set<string>> = {};
/** A server's favourite albums as it said them (lib/library/albumHearts asks): those no longer on its list lose their hearts. */
export function albumsSaid(source: string, list: string[]) {
  const now = new Set(list);
  for (const id of albumLists[source] ?? []) if (!now.has(id)) favs[k(source, id)] = false;
  for (const id of now) favs[k(source, id)] = true;
  albumLists[source] = now;
}
/** These albums' hearts as their server's list last said them. */
export function albumsShown(source: string, ids: string[]) {
  for (const id of ids) favs[k(source, id)] = albumLists[source].has(id);
}

// Artists' hearts by their id (SCENARIOS-DC3 LVA.2: "the heart is live"): what the page last heard of each, a read's answer or the
// live channel's `favourite` of kind `artist`, so the artist's page, a record's chip and the player's heart of one artist show one
// heart, changed on another device without a reload. Unheard: undefined, the reader's own read stands.
const artistHearts = $state<Record<string, boolean>>({});
/** The heart of the artist with this id as last heard; undefined while nothing was. */
export const artistHeartOf = (source: string, id: string): boolean | undefined => artistHearts[k(source, id)];
/** A heart read or set (by the artist's id): what every heart of them shows from now. */
export function keepArtistHeart(source: string, id: string | null | undefined, on: boolean | null | undefined) {
  if (id && typeof on === 'boolean') artistHearts[k(source, id)] = on;
}
/** The artists heard of by their id, those the change log names (`artist:<source>/<id>`) or every one heard (all): to be read
 *  again by their owner (lib/records/favourites). */
export function artistHeartsHeard(named: { source: string; id: string }[] | null): { source: string; id: string }[] {
  const keys = named ? named.map((x) => k(x.source, x.id)).filter((key) => key in artistHearts) : Object.keys(artistHearts);
  return keys.map(partsOf);
}

// Playlists' hearts (Finamp's, decision 0023): which playlists are favourites; a change shows at once.
const playlistFavs = $state<Record<string, boolean>>({});

export const isPlaylistFavorite = (name: string) => playlistFavs[name] ?? false;
/** A playlist's heart, as set here. */
export function setPlaylistHeart(name: string, on: boolean) {
  playlistFavs[name] = on;
}
/** The playlists' hearts as Cratarr said them (lib/playlists/playlistHearts asks). */
export function playlistHeartsSaid(said: Record<string, boolean>) {
  Object.assign(playlistFavs, said);
}

/** A renamed playlist keeps its heart (the server's copies follow the new name). */
export function playlistFavoriteRenamed(from: string, to: string) {
  if (!(from in playlistFavs)) return;
  playlistFavs[to] = playlistFavs[from];
  delete playlistFavs[from];
}

/** How each kind's owner asks for its hearts again, said by the owner as its module starts (as lib/core/search's `provide`). */
type AskAgain = {
  /** These tracks' hearts on a server (lib/playing/hearts). */
  tracks: (source: string, ids: string[]) => void;
  /** A server's favourite albums (lib/library/albumHearts). */
  albums: (source: string) => void;
  /** The lists of artists by name, one server's where it was asked for, or (null) every one asked for (lib/records/favourites). */
  artists: (source: string | null) => void;
  /** The hearts of artists heard of by id, those named or (null) all (lib/records/favourites). */
  artistHearts: (named: { source: string; id: string }[] | null) => void;
  /** The playlists' hearts, where they were asked for (lib/playlists/playlistHearts). */
  playlists: () => void;
};
const again: Partial<AskAgain> = {};
/** An owner says how its kind's hearts are asked for again. */
export function provideHeartAsks(part: Partial<AskAgain>) {
  Object.assign(again, part);
}

// A favourite changed anywhere: every heart of it shows it at once.
on<{ source: string; kind: string; items: string[]; on: boolean }>('favourite', (c) => {
  for (const id of c.items) {
    if (c.kind === 'playlist') playlistFavs[id] = c.on;
    else if (c.kind === 'song' || c.kind === 'album') favs[k(c.source, id)] = c.on;
    // An artist's, by their id (LVA.2); the by-name list asked again where it was asked.
    else if (c.kind === 'artist') artistHearts[k(c.source, id)] = c.on;
    if (c.kind === 'album') {
      if (c.on) albumLists[c.source]?.add(id);
      else albumLists[c.source]?.delete(id);
    }
  }
  if (c.kind === 'artist') again.artists?.(c.source);
});

/** What the change log names of the hearts (lib/core/changeLog favouriteOf), or (null) all. */
type Named = Exclude<ReturnType<typeof favouriteOf>, null>[] | null;

/** The tracks whose hearts are asked for again, by server: those the log names, or (all) every heart heard but an album's. */
function tracksAgain(named: Named) {
  const heard = named
    ? named.flatMap((x) => (x.what === 'track' ? [x] : []))
    : Object.keys(favs)
        .map(partsOf)
        .filter((x) => !albumLists[x.source]?.has(x.id));
  const tracks: Record<string, string[]> = {};
  for (const { source, id } of heard) (tracks[source] ??= []).push(id);
  return tracks;
}

// Hearts changed elsewhere while this page was away (decision 0087, lib/changes): those the log names asked for again;
// every list known where it says all.
on<{ area: string; ids?: string[] | null }>('changed', ({ area, ids }) => {
  if (area !== 'favourites') return;
  const named: Named = ids ? ids.map(favouriteOf).filter((x) => x !== null) : null;
  const some = (what: string) => !named || named.some((x) => x.what === what);
  for (const [source, list] of Object.entries(tracksAgain(named))) again.tracks?.(source, list);
  if (some('album')) for (const source of Object.keys(albumLists)) again.albums?.(source);
  if (some('artist')) {
    again.artists?.(null);
    again.artistHearts?.(named && named.flatMap((x) => (x.what === 'artist' ? [x] : [])));
  }
  if (some('playlist')) again.playlists?.();
});
