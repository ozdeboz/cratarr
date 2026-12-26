// A track ticked into a playlist or out of it says so, with its Undo (SCENARIOS-DC1b TK5; decision 0026): from a track's
// sheet, the player and live's waiting taps. The words and the toast are playlists' (lib/playlists/playlistTicks), handed in
// as App.svelte starts, so the owners below playlists say a tick without reaching up to it.
type Said = (playlist: string, member: boolean, undo: string | null | undefined) => void;
let said: Said | null = null;

/** App.svelte, as it starts: playlists' toast for a tick. */
export function provideTickSaid(f: Said) {
  said = f;
}

/** A tick's toast: the playlist's name, which way (`member`: into it), and the Undo token its answer gave. */
export function sayTick(playlist: string, member: boolean, undo: string | null | undefined) {
  if (!said) throw new Error("A playlist tick's toast before App.svelte handed it in");
  said(playlist, member, undo);
}
