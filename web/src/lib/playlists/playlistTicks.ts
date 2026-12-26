// A playlist tick's toast and its Undo (SCENARIOS-DC1b TK5; decision 0026), handed to core as App.svelte starts
// (lib/core/playlistTick): a tick from a track's sheet, the player or live's waiting taps, and the outbox's replay of a tick
// made away from Cratarr, whose answer brings its token.
import { whenAnswered } from '../core/later.svelte';
import { provideTickSaid } from '../core/playlistTick';
import { withUndo } from '../ui/undo.svelte';
import { replayedTick, tickWords } from './playlistUndo';

/** Starts the ticks' toasts: a tick's said with its Undo, and a replayed tick's when the outbox sends it (TK5). */
export function startTicks() {
  provideTickSaid((playlist, member, undo) => withUndo(tickWords(playlist, member), [undo]));
  whenAnswered.add((path, answer) => {
    const tick = replayedTick(path, answer);
    if (tick) withUndo(tick.text, [tick.undo]);
  });
}
