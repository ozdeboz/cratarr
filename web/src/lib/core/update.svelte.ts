// A new Cratarr goes live while a page is open: the page still runs the code it loaded (the tablet's page ran preview 45
// an hour after 47 was live, 2026-10-17). It looks now and then whether the build it runs is still the one served, and
// when it is not, reloads itself at a moment nothing is lost.
//
// In the app the music is not the page's: the app's own player plays it and goes on through a reload, so music playing
// does not hold the reload there (it did, and the salon tablet, playing all day, ran 63's page under 64 until it was
// reloaded by hand: its visuals were not shared, 2026-10-18). In a browser (and the desktop app) the page plays the music
// itself, so there it reloads where a track ends and the next starts, Cratarr told first where it goes on, which gives the
// queue back playing (0.19.9: it waited until the music was paused, and played on the old build for hours). Either way it
// waits while something is being typed, for half a minute after a touch or a key; the visuals, where they are open, open
// again after it. What the player and the visuals say comes from main.ts, as core reaches neither (APP-5).

import { inApp } from './app.svelte';
import { pageGoes } from './account';
import { reloadDue, stepOnce } from './updateMoment';

/** What the owners above say, handed in by main.ts (lib/playing, lib/visuals): `playsHere`, the music plays in this page itself;
 *  `playing`, it plays now; `onCrossing`, each time the stream goes on to the next track by itself; `leave`, Cratarr told where
 *  the music goes on, before a reload at a track change; `beforeReload`, what keeps through the reload (the visuals open again
 *  after it). */
type Reloading = {
  playsHere: () => boolean;
  playing: () => boolean;
  onCrossing: (at: () => void) => void;
  leave: () => Promise<void>;
  beforeReload: () => void;
};

/** This page's build: its entry script's name (`main-<hash>.js`, the build's input named `main` since the guest page
 *  came, 0.9.19; looking for `index-` it found none, and no page looked for a new build since, 2026-11-04); none in
 *  development. */
const own =
  typeof document === 'undefined'
    ? null
    : ([...document.querySelectorAll<HTMLScriptElement>('script[type=module][src]')].map((s) => s.src.split('/').pop() ?? '').find((n) => n.startsWith('main-')) ?? null);

/** How often it looks, at most. */
const EVERY = 5 * 60_000;
/** The build this tab last reloaded for (sessionStorage): reloaded once for a build, not again if it still is not it. */
const TRIED = 'cratarr-update-tried';

let looked = 0;
let served: string | null = null;
let touched = 0;

async function look(now = false) {
  if (!own || (!now && Date.now() - looked < EVERY)) return;
  looked = Date.now();
  try {
    const page = await (await fetch('/', { cache: 'no-store' })).text();
    served = page.match(/assets\/(main-[\w-]+\.js)/)?.[1] ?? null;
  } catch {
    // Out of reach: the next look.
  }
}

const session = {
  get: (k: string) => {
    try {
      return sessionStorage.getItem(k);
    } catch {
      return null;
    }
  },
  set: (k: string, v: string) => {
    try {
      sessionStorage.setItem(k, v);
    } catch {
      /* not kept: this tab may reload for the same build once more */
    }
  },
};

/** Something is being typed: a field has the focus. */
function typing() {
  const a = document.activeElement;
  return a instanceof HTMLInputElement || a instanceof HTMLTextAreaElement || (a instanceof HTMLElement && a.isContentEditable);
}

/** Looks, and reloads when it is time (lib/core/updateMoment): nothing typed, nobody at it, and music this page plays itself
 *  only at a track change (`atBoundary`, 0.19.9), Cratarr told first where it goes on, so it gives the queue back playing. */
async function tick(hold: Reloading, now = false, atBoundary = false) {
  await stepOnce(atBoundary, {
    look: () => look(now),
    due: () =>
      !!served &&
      reloadDue({
        served,
        own,
        tried: session.get(TRIED),
        playsHere: !inApp && hold.playsHere(),
        playing: hold.playing(),
        atBoundary,
        touchedAgoS: (Date.now() - touched) / 1000,
        typing: typing(),
      }),
    mark: () => {
      if (served) session.set(TRIED, served);
      hold.beforeReload();
    },
    leave: hold.leave,
    reload: () => {
      pageGoes();
      location.reload();
    },
  });
}

/** Starts looking (main.ts, with what the player and the visuals say): every minute, at each track change where this page plays
 *  the music itself, and at once when the page comes back into view or online. */
export function watchForUpdates(hold: Reloading) {
  if (!own) return;
  for (const kind of ['pointerdown', 'keydown', 'wheel'] as const) addEventListener(kind, () => (touched = Date.now()), { capture: true, passive: true });
  setInterval(() => void tick(hold), 60_000);
  // Music this page plays itself: where a track ends and the next starts (0.19.9, the owner: "Reload between tracks").
  hold.onCrossing(() => void tick(hold, false, true));
  document.addEventListener('visibilitychange', () => void tick(hold, document.visibilityState === 'visible'));
  addEventListener('online', () => void tick(hold, true));
}
