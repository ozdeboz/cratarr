// The own server's libraries as the player's More music sheet reads them (lib/playing/MoreMusicSheet's From), handed down by
// the library (lib/library/albums librariesForPlaying) as App.svelte starts, so the player reads them without reaching up to
// their owner.
import type { LibraryInfo } from '../core/api';

export type PlayingLibraries = {
  /** The own server's libraries, as the Library's list last read them; null before it was read. */
  own: () => LibraryInfo[] | null;
  /** A read of the list. */
  read: () => Promise<void>;
};
let given: PlayingLibraries | null = null;

/** App.svelte, as it starts: the library's own. */
export function provideLibraries(l: PlayingLibraries) {
  given = l;
}

/** The libraries, as the library handed them down. */
export function playingLibraries(): PlayingLibraries {
  if (!given) throw new Error('The libraries read before App.svelte handed them down');
  return given;
}
