// What each part of Settings resets, declared once (the owner, 2026-11-02: "the section reset and the panel reset
// disagree with what is default"): its preferences, each in its section. The part's Reset in the top right glass puts
// back all of a part's (lib/settings/reset offerReset), a section's Reset only its section's (lib/ui/OrderReset),
// the sheets that show a section outside Settings too (the player's extra details, its bands, the tape), so no reset
// keeps an idea of a default of its own. The player's own (its details, its gestures, its bands, the tape) are playing's
// (lib/playing/playerResets).
import { appInfo, inApp, setDevice } from '../core/app.svelte';
import { pref, type ResetItem } from '../core/reset.svelte';
import { tapeItems } from '../playing/playerResets';

/** Content: Home's sections, and the music profiles. */
export const HOME = 'Home';
export const PROFILES = 'Music profiles';
export const contentItems = (): ResetItem[] => [
  pref('homeParts', "Home's sections", undefined, HOME),
  pref('homeCrates', 'Your crates on Home', undefined, HOME),
  pref('profile', 'Music profiles', undefined, PROFILES),
  pref('profileOpen', 'Music profiles open', undefined, PROFILES),
  pref('profileFoldAt', 'Music profiles folded', undefined, PROFILES),
  pref('profileRows', "Music profiles' rows", undefined, PROFILES),
];

/** This device: Stay ready (the app's), and the tape: its mechanics and each motion (lib/playing/playerResets). */
export const deviceItems = (): ResetItem[] => [
  ...(inApp ? [{ name: 'Stay ready', now: () => !!appInfo.stayReady, def: false, set: (v: boolean) => setDevice({ stayReady: v }) }] : []),
  ...tapeItems(),
  pref('momentWeather', 'Weather for the moment crate'),
];
