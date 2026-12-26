// The crates as the player reads them (decision 0024), handed down by crates as App.svelte starts
// (lib/crates/crates.svelte's cratesForPlaying), so the player reads a crate without reaching up to its owner: one by its id
// (play's crate as its panel shows it), the one a queue came from by the queue's name (the Queue sheet's chip), whether the
// list is read yet, a read of it, and the players' Exclude entries for the track playing (their hearts).
import type { Crate } from '../core/api';
import type { TrackMenuProps } from '../ui/slots';

export type PlayingCrates = {
  byId: (id: string) => Crate | undefined;
  /** The crate a queue came from, by its name: none for a playlist of the same name. */
  byName: (name: string | null) => string | null;
  known: () => boolean;
  load: () => Promise<void>;
  /** The track playing's Excludes, as the track sheet's feel step takes them. */
  outs: () => NonNullable<TrackMenuProps['feelOuts']>;
};
let given: PlayingCrates | null = null;

/** App.svelte, as it starts: crates' own. */
export function provideCrates(c: PlayingCrates) {
  given = c;
}

/** The crates, as crates handed them down. */
export function playingCrates(): PlayingCrates {
  if (!given) throw new Error('The crates read before App.svelte handed them down');
  return given;
}
