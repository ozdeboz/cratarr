// The tracks' hearts on lists' rows (Finamp's, decision 0023): which tracks are favourites, as last asked in one request per
// list, and the long-press that flips one. Shared by the queue sheet and the playlist view; the hearts are core's (lib/core/hearts).
import { getFavorites, setTrackFavorite } from './calls';
import { isFavorite, provideHeartAsks, setFavorite } from '../core/hearts.svelte';
import { toast } from '../core/toast.svelte';

/** Asks which of these tracks are favourites; the hearts stay as they were when the server cannot tell. */
export async function loadFavorites(source: string, ids: string[]) {
  if (!ids.length) return;
  try {
    const found = await getFavorites(source, ids);
    for (const [id, on] of Object.entries(found)) setFavorite(source, id, on);
  } catch {
    /* as they were */
  }
}

/** The long-press on a row's heart: a favourite or not (a heavy tick, as Finamp's). */
export async function flipFavorite(source: string, id: string) {
  navigator.vibrate?.(25);
  // A server's track in its mode (decision 0098): its star there.
  if (source.startsWith('server:')) {
    const { serverStar } = await import('../core/serverMode.svelte');
    return serverStar(source, 'track', id, !isFavorite(source, id)).catch((e) => toast.fail(e, "The favourite didn't change"));
  }
  try {
    const s = await setTrackFavorite(source, id, !isFavorite(source, id));
    if (s.favorite !== null) setFavorite(source, id, s.favorite);
  } catch (e) {
    toast.fail(e, "The favourite didn't change");
  }
}

// Tracks' hearts changed while this page was away: asked for again.
provideHeartAsks({ tracks: (source, ids) => void loadFavorites(source, ids) });
