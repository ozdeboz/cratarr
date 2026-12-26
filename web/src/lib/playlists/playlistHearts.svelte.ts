// The playlists' hearts (Finamp's, decision 0023), asked for once and set one or several at a time; the hearts are core's
// (lib/core/hearts), a change shown at once.
import { missingCall } from '../core/api';
import { trackSteps } from '../core/progress.svelte';
import { isPlaylistFavorite, playlistHeartsSaid, provideHeartAsks, setPlaylistHeart } from '../core/hearts.svelte';
import { prefs } from '../core/prefs.svelte';
import { toast } from '../core/toast.svelte';
import { Said } from '../core/said';
import { batchFavorite, getPlaylistFavorites, setPlaylistFavorite } from './calls';

let playlistFavsAsked = false;

export async function loadPlaylistFavorites() {
  if (playlistFavsAsked) return;
  playlistFavsAsked = true;
  try {
    playlistHeartsSaid(await getPlaylistFavorites(prefs.source || undefined));
  } catch {
    playlistFavsAsked = false;
  }
}

/** Several playlists at once (the selection's ⋮): all favourites, or none. */
export async function setPlaylistFavorites(names: string[], on: boolean) {
  const was = names.map((n) => [n, isPlaylistFavorite(n)] as const);
  for (const n of names) setPlaylistHeart(n, on);
  navigator.vibrate?.(8);
  try {
    const changing = was.filter(([, before]) => before !== on);
    // One call where the server has it (0.9.4); else one by one.
    try {
      const r = await batchFavorite(changing.map(([n]) => n), on, prefs.source || undefined);
      if (r.failed.length) throw new Said(r.failed[0].error);
      return;
    } catch (e) {
      if (!missingCall(e)) throw e;
    }
    await trackSteps(changing.length, async (done) => {
      for (const [n] of changing) {
        await setPlaylistFavorite(n, on, prefs.source || undefined);
        done();
      }
    });
  } catch (e) {
    for (const [n, before] of was) setPlaylistHeart(n, before);
    toast.fail(e, "The favourites didn't change");
  }
}

// Playlists' hearts changed while this page was away: asked for again where they were asked for.
provideHeartAsks({
  playlists: () => {
    if (!playlistFavsAsked) return;
    playlistFavsAsked = false;
    void loadPlaylistFavorites();
  },
});
