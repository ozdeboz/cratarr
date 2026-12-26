// The visuals' snapshot library as Settings' visuals group lists it for "Start with" (lib/settings/VisualsAutoGroup): the saved
// snapshots, then the examples (lib/visuals/library libraryOf). The visuals' own, handed down as App.svelte starts: that library
// reads the examples, which pull in the whole visuals engine, so it stays with the visuals.
import type { VisualsSnapshot } from '../core/api';

type Library = (saved: readonly VisualsSnapshot[]) => readonly { id: string; label: string }[];
let given: Library | null = null;

/** App.svelte, as it starts: the visuals' own. */
export function provideSnapshotLibrary(f: Library) {
  given = f;
}

/** The library for these saved snapshots, as the visuals handed it down. */
export function snapshotLibrary(saved: readonly VisualsSnapshot[]) {
  if (!given) throw new Error('The snapshot library read before App.svelte handed it down');
  return given(saved);
}
