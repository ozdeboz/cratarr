// Before the queue fills itself again, a sheet asks (MORE-9; decision 0033, amended 2026-12-21): where a clear, or the last track to
// come taken out, leaves nothing to come and repeat or Autoplay would fill it. "Stop after this track" turns off what would; "Keep
// going" lets it. Asked every time: no answer is remembered. The sheet is lib/playing/FillSheet, App's one.
import { asksBeforeFilling } from '../wasm/queuePlace';
import { toast } from '../core/toast.svelte';
import { clearUpcoming, local, removeUpcoming, restoreUpcoming, setAutoplay, setRepeat } from './localPlayer.svelte';

/** The question waiting for its answer: what would fill the queue, the way on, and what closing it does. */
export const fillAsk = $state({ value: null as { what: 'Repeat' | 'Autoplay'; choose: (stop: boolean) => void; closed: () => void } | null });

/** `go` once it is known whether what fills the queue stops: at once where nothing would, or tracks are left to come (`toCome`). */
function askFilling(toCome: number, go: (stop: boolean) => void, closed: () => void = () => {}) {
  const what = local.repeat === 'all' ? 'Repeat' : local.autoplay ? 'Autoplay' : null;
  if (!what || !asksBeforeFilling(toCome, true)) return go(false);
  const answered = (then: () => void) => () => {
    fillAsk.value = null;
    then();
  };
  fillAsk.value = { what, choose: (stop) => answered(() => go(stop))(), closed: answered(closed) };
}

/** What would fill the queue again, off; back on by what it gives (an Undo's). */
function stopFilling(): () => void {
  const a = local.autoplay;
  if (local.repeat === 'all') {
    setRepeat('off');
    return () => setRepeat('all');
  }
  if (!a) return () => {};
  setAutoplay('stop');
  return () => setAutoplay(a.mode, { albums: a.albums, restart: a.restart, seed: a.seed, within: a.within });
}

/** Clears what comes next, with its Undo; closed without an answer, nothing is cleared. */
export function clearQueue() {
  askFilling(0, (stop) => {
    const back = stop ? stopFilling() : () => {};
    const removed = clearUpcoming();
    if (!removed.length && !stop) return;
    const undo = () => {
      restoreUpcoming(removed);
      back();
    };
    toast.show({ text: 'Queue cleared.', tone: 'done', act: { label: 'Undo', run: undo } });
  });
}

/** Takes the `i`th track to come out of the queue; closed without an answer, what fills the queue goes on, as it did. */
export function takeOut(i: number) {
  const left = local.queue.length - local.index - 2;
  askFilling(
    left,
    (stop) => {
      if (stop) stopFilling();
      removeUpcoming(i);
    },
    () => removeUpcoming(i),
  );
}
