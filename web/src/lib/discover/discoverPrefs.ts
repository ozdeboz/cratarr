// Discover's part of the preferences (lib/core/prefs prefsPart; B1, the owner 2026-12-15: a field whose type is placed above
// core is its owner's): the mode Discover shows, each account's own (lib/core/prefs PERSONAL).
import { prefsPart } from '../core/prefs.svelte';
import { isDiscoverMode, isSpotifyView, type DiscoverMode } from './discoverModes';

export const discoverPrefs = prefsPart(
  'discover',
  () => ({
    /** What Discover shows (the picker beside back, lib/discover/DiscoverPicker; the owner, 2026-10-29): Fresh, Alike, Gaps or New
     *  artists, or one of the account's Spotify lists (decision 0073, lib/spotify; the Library's before). The Library is
     *  its records alone (the owner, 2026-10-29: its Artists and Tracks went). */
    discoverMode: 'fresh' as DiscoverMode,
  }),
  (saved, p) => {
    if (isDiscoverMode(saved.discoverMode)) p.discoverMode = saved.discoverMode;
    // A Spotify list left on in the Library before it moved: on in Discover.
    else if (isSpotifyView(saved.libraryView)) p.discoverMode = saved.libraryView;
  },
);
