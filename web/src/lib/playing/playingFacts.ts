// A track's facts as the player shows them, its row's short and the cover's overview in full (the owner, 2026-12-16: they
// are the library's, by meaning; lib/library/trackFacts works them out), handed down by library as App.svelte starts
// (trackFacts' factsForPlaying), so the player reads them without reaching up to their owner.
import type { TrackInfo } from '../core/api';
import type { FactId } from '../core/facts';
import type { Heard } from './waveforms.svelte';

/** A fact as it shows: in full (the overview), short (the player's row), and a bar's fill where it is one. */
export type Fact = { full: string; short: string; meter?: number };
/** Every fact known of a track: its file's details (read once asked for), with what the device heard of the stream where
 *  the server leaves it out (`heard`), and what the player says (`info`); only what is known. */
export type PlayingFacts = (source: string, id: string, info: TrackInfo | null, heard?: Heard | null) => Partial<Record<FactId, Fact>>;
let given: PlayingFacts | null = null;

/** App.svelte, as it starts: the library's own. */
export function provideFacts(f: PlayingFacts) {
  given = f;
}

/** A track's facts, as the library handed them down. */
export function trackFactsOf(source: string, id: string, info: TrackInfo | null, heard: Heard | null = null): Partial<Record<FactId, Fact>> {
  if (!given) throw new Error("A track's facts read before App.svelte handed them down");
  return given(source, id, info, heard);
}
