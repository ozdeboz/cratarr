// The forms of audio this browser's stream takes, and the form a lossless track is asked in here: the local player
// streams by them (lib/playing/localPlayer, which steps a track a form down on its own when it fails), and the
// offline copies ask the same (lib/core/offline).
import { inApp } from './app.svelte';
import { isPhone } from './device';
import { prefs } from './prefs.svelte';

export const MP4 = 'audio/mp4; codecs="flac"';
export const OPUS = 'audio/mp4; codecs="opus"';
/** AAC in MP4: asked of the browser for the log only (Cratarr makes no AAC: its encoder's licence; ALAC and MP3 instead). */
export const AAC = 'audio/mp4; codecs="mp4a.40.2"';
export const MPEG = 'audio/mpeg';

// The stream this browser offers: MediaSource, or on iPhone and iPad (Safari 17.1 on) only ManagedMediaSource, which
// works the same but lets the browser say when to fetch (startstreaming, endstreaming) and drop buffered audio itself
// (bufferedchange). Neither: the local player is not offered.
export const Managed = typeof window === 'undefined' ? undefined : (window as unknown as { ManagedMediaSource?: typeof MediaSource }).ManagedMediaSource;
export const Source = Managed ?? (typeof MediaSource === 'undefined' ? undefined : MediaSource);
/** Whether this browser can play here at all (FLAC or MP3 in its stream), or the app plays for it. */
export const canPlayHere = inApp || (!!Source && (Source.isTypeSupported(MP4) || Source.isTypeSupported(MPEG)));
/** Lossless tracks come as Opus: on a phone that plays it, unless it keeps lossless (Settings › This browser). About a
 *  sixth of the data, and far less for the phone to fetch and hold. */
const asOpus = () => isPhone && !prefs.phoneLossless && !!Source?.isTypeSupported(OPUS);
/** The forms a lossless track can be asked in, the browser's best first (the owner, 2026-10-26: bet on the shape, the
 *  browser picks): Opus first on a phone that keeps no lossless (above); the original where FLAC in MP4 is taken; Opus;
 *  ALAC in MP4; MP3 (?as=alac, ?as=mp3, made for iOS, whose player takes neither FLAC nor Opus in MP4). A lossy
 *  track comes as it is whatever is asked. */
export type Form = 'original' | 'opus' | 'alac' | 'mp3';
export const ALAC = 'audio/mp4; codecs="alac"';
export function losslessForms(): Form[] {
  if (!Source) return ['original'];
  const out: Form[] = [];
  if (asOpus()) out.push('opus');
  if (Source.isTypeSupported(MP4)) out.push('original');
  if (Source.isTypeSupported(OPUS) && !out.includes('opus')) out.push('opus');
  if (Source.isTypeSupported(ALAC)) out.push('alac');
  if (Source.isTypeSupported(MPEG)) out.push('mp3');
  return out.length ? out : ['original'];
}
/** The form a lossless track is asked in here, null for the original (lib/core/offline asks the same). */
export function losslessAs(): Exclude<Form, 'original'> | null {
  const f = losslessForms()[0];
  return f === 'original' ? null : f;
}
/** The smaller copy this browser plays: Opus where taken; null where not. */
export const playsSmaller = (): 'opus' | null => (Source?.isTypeSupported(OPUS) ? 'opus' : null);
