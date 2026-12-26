// What the player's own parts reset, declared with the rest (lib/settings/resetItems: Settings' content and this device; the
// owner, 2026-11-02: "the section reset and the panel reset disagree with what is default"): read by Settings' Player and This
// device parts and by the sheets that show a section outside Settings (the player's extra details, its bands, the tape), so no
// reset keeps an idea of a default of its own.
import { BAND_LOOKS } from './bandWaves.svelte';
import { setStartStopNow, startStopNow } from '../core/device.svelte';
import { type BandLookName, type BandTune, MOTION, prefs, startsOf, TAPE, type Motion } from '../core/prefs.svelte';
import { partPref, pref, type ResetItem } from '../core/reset.svelte';
import { playerDefaults, playerPrefs } from './playerPrefs';

/** Player: its extra details, what a Play does with tracks added by hand, its gestures, and each look of its bands
 *  (lib/playing/bandTune: what the user changed kept apart from the look's own defaults, so a look as it came is no change at
 *  all). */
export const DETAILS = 'Details';
const GESTURES = 'Gestures';
export const QUEUE = 'Queue';
/** What a Play does with tracks added by hand still to come (SCENARIOS-PB PB.9), as Settings and Reset name it. */
export const ADDED_ON_PLAY = 'Tracks you added, at a Play';
const VISUALISATION = 'Visualisation';
const LOOKS = BAND_LOOKS.filter((l): l is { value: BandLookName; label: string } => l.value !== 'off');
export const bandItems = (): ResetItem[] =>
  LOOKS.map((l) => ({
    name: l.label,
    now: () => prefs.playerBandsTunes[l.value] ?? {},
    def: {} as Partial<BandTune>,
    set: (v: Partial<BandTune>) => {
      const { [l.value]: _, ...rest } = prefs.playerBandsTunes;
      prefs.playerBandsTunes = Object.keys(v).length ? { ...rest, [l.value]: v } : rest;
    },
    section: VISUALISATION,
  }));
export const playerItems = (): ResetItem[] => [
  pref('playerRow', "The player's details row", undefined, DETAILS),
  partPref(playerPrefs, playerDefaults, 'playerFacts', 'Details shown', undefined, DETAILS),
  partPref(playerPrefs, playerDefaults, 'addedOnPlay', ADDED_ON_PLAY, undefined, QUEUE),
  pref('playerSwipes', 'Gestures', undefined, GESTURES),
  ...bandItems(),
];

/** The tape: its mechanics and each motion (lib/core/device: its owner's copy). */
const TAPE_SECTION = 'Tape';
export const TAPE_NAME = 'The tape';
/** The six motions, in pairs, back then forward (the owner, 2026-10-28): to the start and the end, the seeks, the
 *  holds (lib/playing/TapeItems). */
export const MOTIONS: { m: Motion; name: string; line: string }[] = [
  { m: 'toStart', name: 'Back to start', line: 'Previous' },
  { m: 'toEnd', name: 'Forward to end', line: 'Next' },
  { m: 'seekBack', name: 'Seek back', line: 'The waveform, a swipe on the cover' },
  { m: 'seekFwd', name: 'Seek forward', line: 'The waveform, a swipe on the cover' },
  { m: 'holdBack', name: 'Holding back', line: 'Previous, held' },
  { m: 'holdFwd', name: 'Holding forward', line: 'Next, held' },
];
export const tapeItems = (): ResetItem[] => [
  {
    name: TAPE_NAME,
    now: () => startStopNow().tape,
    def: startsOf(TAPE),
    set: (v: ReturnType<typeof startsOf>) => setStartStopNow({ tape: { ...startStopNow().tape, ...v } }),
    say: (v: Record<string, number>) => (JSON.stringify(v) === JSON.stringify(startsOf(TAPE)) ? 'As it came' : 'As you set it'),
    section: TAPE_SECTION,
  },
  ...MOTIONS.map(({ m, name }) => ({
    name,
    now: () => startStopNow().motions[m],
    def: MOTION[m].start as number,
    set: (v: number) => setStartStopNow({ motions: { ...startStopNow().motions, [m]: v } }),
    section: TAPE_SECTION,
  })),
];
