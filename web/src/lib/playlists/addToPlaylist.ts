// Add to playlist for several tracks at once: adding them to one playlist, its card spinning until the last is in (which
// playlists hold them is lib/records/tracksToPlaylist's). A playlist that holds some of them already is asked about first
// (decision 0025, amended 2026-10-16). The steps themselves are lib/playlists/PlaylistsStep's.
import { askIfMany } from '../ui/many.svelte';
import { plural } from '../listening/insights.svelte';
import { type Playlist } from '../core/api';
import { appendNew, appendTracks } from './calls';
import { refresh } from '../core/live.svelte';
import { toast } from '../core/toast.svelte';
import { withUndo } from '../ui/undo.svelte';
import type { ToPlaylist, ToPlaylistStep } from '../ui/slots';

/** A tap on a playlist: asks first when it holds some of them (`step` goes to 'again'), else adds the others. */
export async function addTo(to: ToPlaylist, p: Playlist, step: (s: ToPlaylistStep) => void) {
  if (to.adding || !to.known) return;
  const can = to.ids().filter((id) => to.states[id].addable);
  const already = can.filter((id) => to.member(id, p)).length;
  if (already > 0) {
    to.again = { p, already, of: can.length };
    step('again');
    return;
  }
  // Many ask first (lib/many).
  const n = plural(can.length, 'track');
  askIfMany(can.length, { title: `Add ${n} to ${p.name}?`, label: `Add ${n}`, icon: 'listAdd' }, () => void addOthers(to, p, step));
}

/** Every one again at the playlist's end, those it holds included; many ask first (lib/many). */
export function addAgain(to: ToPlaylist, p: Playlist, done: () => void) {
  if (to.adding) return;
  const count = to.ids().filter((id) => to.states[id].addable).length;
  const n = plural(count, 'track');
  askIfMany(count, { title: `Add ${n} to ${p.name}?`, label: `Add ${n}`, icon: 'listAdd' }, () => void appendAll(to, p, done));
}

async function appendAll(to: ToPlaylist, p: Playlist, done: () => void) {
  if (to.adding) return;
  to.adding = p.id;
  try {
    const r = await appendTracks(
      p.id,
      to.source(),
      to.ids().filter((id) => to.states[id].addable),
    );
    withUndo(`Added ${r.added} ${r.added === 1 ? 'track' : 'tracks'} to ${p.name}.`, [r.undo]);
    done();
    refresh();
  } catch (e) {
    toast.fail(e, 'The tracks were not added');
  } finally {
    to.adding = null;
  }
}

/** Those the playlist does not hold yet, in their order (those not in Music passed): one call (PK10: the only path). */
export async function addOthers(to: ToPlaylist, p: Playlist, step: (s: ToPlaylistStep) => void) {
  if (to.adding) return;
  step('lists');
  to.adding = p.id;
  try {
    const want = to.ids().filter((id) => !(to.states[id] && !to.states[id].addable));
    // Its Undo, as Add again's (TK5).
    const r = await appendNew(p.id, to.source(), want);
    withUndo(`Added ${r.added} ${r.added === 1 ? 'track' : 'tracks'} to ${p.name}.`, [r.undo]);
    // Every one of them is in it now (the call's promise): marked so, without asking each again.
    for (const id of want) {
      const s = to.states[id];
      if (s) to.states[id] = { ...s, playlists: s.playlists.map((x) => (x.id === p.id ? { ...x, member: true } : x)) };
    }
    refresh();
  } catch (e) {
    toast.fail(e, 'Not every track was added');
    refresh();
  } finally {
    to.adding = null;
  }
}
