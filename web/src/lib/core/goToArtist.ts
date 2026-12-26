// Go to artist, for every opener from the player up (its artist chip, the track and album menus, an album's page): the
// artist's panel, over what the panel views. Said in core, so the player opens it without reaching up to the library.
import { artistSource } from './artistIds';
import { player } from './live.svelte';
import { leavePlayer } from './navStep.svelte';
import { artistSubject, viewOver } from './panel.svelte';

/** Go to artist: the artist's panel (decided 2026-10-16, as Symfonium's), over what the panel views (back returns to
 *  it). From the full-screen player, which closes, or it would cover the panel. By their id where it is known, else by
 *  name, and the server says who that is (W10, lib/records/artistIds): something on Bandcamp or from Discover opens Cratarr's page. */
export function goToArtist(source: string, nameOrId: string) {
  // The player over the page closes once the artist shows (lib/core/navStep), or it would cover them.
  if (player.full) leavePlayer();
  viewOver(artistSubject(artistSource(source), nameOrId));
}
