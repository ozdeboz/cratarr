// Add to playlist for several tracks at once (an album's menu, an artist's): which playlists hold them, from each
// track's state (there is no call for several tracks at once). Adding them to one (lib/playlists/addToPlaylist) and the
// steps (lib/playlists/PlaylistsStep) are playlists'; they take this as ui/slots' ToPlaylist.
import { type Playlist, type TrackStateView } from '../core/api';
import { trackState } from '../playing/calls';
import { toast } from '../core/toast.svelte';
import type { ToPlaylist, ToPlaylistStep } from '../ui/slots';

export type { ToPlaylistStep };

export class TracksToPlaylist implements ToPlaylist {
  states = $state<Record<string, TrackStateView>>({});
  /** The playlist they are going into: one at a time. */
  adding = $state<string | null>(null);
  /** The playlist that holds some already, while the sheet asks. */
  again = $state<{ p: Playlist; already: number; of: number } | null>(null);
  // Asked for already (answered or on its way), outside the state, so an answer does not ask again for the others.
  readonly #asked = new Set<string>();
  #failed = false;

  /** `whole`: what they are, for the sheet's words ("this album"). */
  readonly source: () => string;
  readonly ids: () => string[];
  readonly whole: string;
  constructor(source: () => string, ids: () => string[], whole: string) {
    this.source = source;
    this.ids = ids;
    this.whole = whole;
  }

  /** Asks for these tracks' states (their playlists). */
  ask = (list: string[]) => {
    for (const id of list) {
      if (this.#asked.has(id)) continue;
      this.#asked.add(id);
      trackState(this.source(), id).then(
        (v) => (this.states[id] = v),
        (e) => {
          // Asked again the next time the playlists show; one line for the lot, not one per track.
          this.#asked.delete(id);
          if (this.#failed) return;
          this.#failed = true;
          toast.fail(e, `The playlists of ${this.whole} couldn't be loaded`);
        },
      );
    }
  };

  /** The first track's state: whether they can go in a playlist (in Music) and which playlists there are. */
  get first(): TrackStateView | null {
    const id = this.ids()[0];
    return id ? (this.states[id] ?? null) : null;
  }
  get addable() {
    return !!this.first?.addable;
  }
  get playlists() {
    return this.first?.playlists ?? [];
  }
  /** Every track's state is known (until then no playlist is marked as holding them). */
  get known() {
    const ids = this.ids();
    return ids.length > 0 && ids.every((id) => this.states[id]);
  }
  member = (id: string, p: Playlist) => !!this.states[id]?.playlists.find((x) => x.id === p.id)?.member;
  /** The playlist holds every one of them that can go in one. */
  holds = (p: Playlist) => this.known && this.ids().every((id) => !this.states[id].addable || this.member(id, p));
}
