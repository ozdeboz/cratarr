// A playlist made or gone (each undone or redone too, decision 0026), told to what keeps it by its id: the panel, Select's ticks,
// Insights (lib/playlists/follow listens). Said wherever a playlist is made or deleted, by any owner: the queue's Save as playlist
// (lib/playing/QueuePlaylistSheet) as the playlists' own pages. Sets the listeners join, as lib/core/deviceIndex's whenReadsMove.

/** Told when a playlist came (back): made, or its deletion undone. */
export const whenPlaylistCame = new Set<(id: string) => void>();
/** Told when a playlist went: deleted, or its making undone. */
export const whenPlaylistWent = new Set<(id: string) => void>();

/** A playlist came (back). */
export function playlistCame(id: string) {
  for (const f of whenPlaylistCame) f(id);
}

/** A playlist went. */
export function playlistWent(id: string) {
  for (const f of whenPlaylistWent) f(id);
}
