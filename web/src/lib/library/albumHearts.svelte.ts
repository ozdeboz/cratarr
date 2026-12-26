// The albums' hearts (an album's star, the one Subsonic apps give it): a server's whole list at once, asked for here; the hearts
// are core's (lib/core/hearts), in the same map as the tracks'.
import { getFavoriteAlbums } from './calls';
import { albumsSaid, albumsShown, provideHeartAsks } from '../core/hearts.svelte';

const albumAsks: Record<string, Promise<boolean>> = {};

/** Asks for a server's favourite albums (one request at a time per server); `ids`: albums to say about either way.
 *  False when the server cannot tell; the hearts stay as they were. */
export function loadAlbumFavorites(source: string, ids: string[] = []): Promise<boolean> {
  // The device's own music (local mode, decision 0052) has no hearts.
  if (source === 'device') return Promise.resolve(false);
  albumAsks[source] ??= getFavoriteAlbums(source)
    .then((list) => {
      albumsSaid(source, list);
      return true;
    })
    .catch(() => false)
    .finally(() => {
      delete albumAsks[source];
    });
  return albumAsks[source].then((ok) => {
    if (ok) albumsShown(source, ids);
    return ok;
  });
}

// Albums' hearts changed while this page was away: each server's list asked for again.
provideHeartAsks({ albums: (source) => void loadAlbumFavorites(source) });
