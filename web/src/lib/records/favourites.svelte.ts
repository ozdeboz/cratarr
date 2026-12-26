// The artists' hearts: a server's whole list by name (the Library's Artists, Favourites only), and those of artists by their id,
// which every heart of one artist shows (SCENARIOS-DC3 LVA.2), kept in core with the other kinds' (lib/core/hearts).
import { getFavoriteArtists, setArtistFavorite } from './calls';
import { artistFavorite } from '../playing/calls';
import { artistHeartOf, artistHeartsHeard, keepArtistHeart, provideHeartAsks } from '../core/hearts.svelte';
/** The hearts of artists by id, said in core (lib/core/hearts); the artist's menus read them here. */
export { artistHeartOf, keepArtistHeart };

// Artists' hearts: a server's whole list at once, by name (the Library's Artists, Favourites only; the owner,
// 2026-10-28: the filter whole on every view). Not known (not asked, or the server cannot tell): null.
const artistLists = $state<Record<string, Set<string> | null>>({});
const artistAsks: Record<string, Promise<boolean>> = {};
const artistKey = (name: string) => name.toLocaleLowerCase();
/** Whether a server's favourite artists have been asked for (answered or not). */
export const artistFavoritesKnown = (source: string) => source === 'device' || source in artistLists;
export const isFavoriteArtist = (source: string, name: string) => !!artistLists[source]?.has(artistKey(name));
/** Asks for a server's favourite artists, once at a time; false when it cannot tell. */
export function loadArtistFavorites(source: string): Promise<boolean> {
  if (source === 'device') return Promise.resolve(false);
  artistAsks[source] ??= getFavoriteArtists(source)
    .then((list) => ((artistLists[source] = new Set(list.map(artistKey))), true))
    .catch(() => ((artistLists[source] = null), false))
    .finally(() => delete artistAsks[source]);
  return artistAsks[source];
}

/** An artist's heart set: on the server (by their id where it is known, W10), then in the list here (a Favourites only filter
 *  follows it at once), and by their id for every heart of them. */
export async function setArtistHeart(source: string, name: string, on: boolean, id?: string | null) {
  const r = await setArtistFavorite(source, id ?? name, on);
  keepArtistHeart(source, id, r.favorite);
  const l = artistLists[source];
  if (l) {
    const now = new Set(l);
    if (r.favorite) now.add(artistKey(name));
    else now.delete(artistKey(name));
    artistLists[source] = now;
  }
  return r;
}

/** The hearts of artists by id read again, those the change log names or every one heard (all). */
function readArtistHearts(named: { source: string; id: string }[] | null) {
  for (const { source, id } of artistHeartsHeard(named))
    artistFavorite(source, id).then(
      (r) => keepArtistHeart(source, id, r.favorite),
      () => {},
    );
}

// Artists' hearts changed elsewhere: the lists by name asked again where they were asked, and those by id read again.
provideHeartAsks({
  artists: (source) => {
    if (source === null) for (const s of Object.keys(artistLists)) void loadArtistFavorites(s);
    else if (source in artistLists) void loadArtistFavorites(source);
  },
  artistHearts: readArtistHearts,
});
