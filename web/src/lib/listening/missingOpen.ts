// A record not had opened from Discover's list (lib/listening/DiscoveryList): by its references, its record made first where
// none holds it (lib/library/albums openNotHad, with lib/records/missingOpenable). Handed down as App.svelte starts, so the list
// opens it without reaching up to the library.
import type { MissingAlbum } from '../core/api';

type Open = (m: MissingAlbum) => Promise<void>;
let open: Open | null = null;

/** App.svelte, as it starts: the library's opening of a record not had. */
export function provideMissingOpen(f: Open) {
  open = f;
}

/** A record not had opened, as App.svelte handed it down. */
export function openMissing(m: MissingAlbum): Promise<void> {
  if (!open) throw new Error('A record not had opened before App.svelte handed its opening down');
  return open(m);
}
