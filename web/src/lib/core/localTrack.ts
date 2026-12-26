// A track in the page's queue, as the player plays it and every list hands it over (lib/playing/localPlayer, decision 0022;
// decision 0033's entries and lanes). A type alone, so what only names a track loads no player.
import type { QueueLane } from '../generated/QueueLane';

export type LocalTrack = {
  /** Its entry in a player's queue (decision 0033), once Cratarr or the app has given it one. */
  entry?: string;
  /** `next` and `last`: added by hand (Play next's, Add to queue's: each its own, SCENARIOS-PB), not part of the album
   *  or playlist that plays (decision 0033's lanes). `radio`: Radio's inserts, right after the own track they are like (and
   *  its hand-added run);
   *  `autoplay`: Autoplay's, after everything (decision 0036, amended). */
  lane?: QueueLane;
  /** Its place in the album or playlist as it was played, before any shuffle: turning shuffle off orders by it. */
  n?: number;
  source: string;
  id: string;
  name: string;
  artist: string | null;
  album: string | null;
  album_id: string | null;
  /** Its record's type, kept from the row it was queued from (GOTO.4 (a)): its Go to names it. */
  album_type?: string | null;
  album_secondary?: string[];
  /** False for a track no playlist line can name (outside every library Cratarr sees). */
  addable?: boolean;
  /** Its length (s), where the list it came from said: the queue's lengths and when it ends. */
  duration_secs?: number | null;
  /** Who asked for it, a queue request accepted (0.10). */
  asked_by?: string;
  /** Play from: the library it is heard from, whatever would play it otherwise. It lives on the queue's tracks and nowhere
   *  else, so nothing outlasts that queue, and a track added to it names none. */
  from?: string;
};
