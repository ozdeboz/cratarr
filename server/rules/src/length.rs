//! A copy's length, judged by its sound (the owner, 2026-12-26: "If the 10s is silence we know what to do best"): of a copy that
//! runs shorter or longer than the list it is held to by more than the one length rule lets pass (`cratarr-assign`'s `fit`), and by
//! [`FURTHEST_MS`] at most. Whoever heard the file hands in how loud it is, a window at a time.
//!
//! - **A shorter copy** passes where its sound ends by itself: it falls into silence, or stops with the quiet of its own recording
//!   behind it, and the copy still holds that silence. One that breaks off at level is refused, zeros put behind the break or not.
//! - **A longer copy** passes where what it has more is silence: behind its sound, or before it where that is digital silence. A
//!   quiet start is the recording's own, never surplus.
//! - **Silence** is measured against the copy too ([`UNDER_DB`]): a quiet recording that breaks off never ends in silence.

/// One window's length: `levels` holds one level per this long.
pub const WINDOW_MS: i64 = 100;
/// The furthest a length may be off and still be judged by the sound: as far as MusicBrainz trusts a track time.
pub const FURTHEST_MS: i64 = 10_000;
/// The level of a window that holds nothing (dBFS): what a caller gives for digital silence, and never less.
pub const NOTHING_DB: f32 = -120.0;

/// Silence is at or below this (dBFS), as the hearing of clicks has it, and this far below the copy's own loudness (dB).
const SILENT_DB: f64 = -55.0;
const UNDER_DB: f64 = 40.0;
/// At or below this (dBFS) is silence someone put there, zeros or next to it: no recorded room is so quiet. Before a copy's sound
/// only that is surplus, and behind it only that can hide a break.
const DIGITAL_DB: f64 = -90.0;
/// With such silence behind it, a sound fell into it where, a whole window before its last, it is less than this above silence (dB);
/// more, and it broke off.
const FALL_DB: f64 = 15.0;

/// How loud the whole is (dBFS): the mean of its windows' powers.
fn loudness(levels: &[f32]) -> f64 {
    let power: f64 = levels.iter().map(|&l| 10f64.powf(f64::from(l) / 10.0)).sum();
    10.0 * (power / levels.len().max(1) as f64).log10()
}

/// Whether a copy of `copy_ms`, held to a track of `list_ms` and further off it than `slack_ms`, is that track by its sound:
/// `levels`, each window's (dBFS, [`WINDOW_MS`]).
pub fn by_its_sound(list_ms: i64, copy_ms: i64, slack_ms: i64, levels: &[f32]) -> bool {
    if list_ms < 0 || copy_ms < 0 || list_ms.abs_diff(copy_ms) > FURTHEST_MS.unsigned_abs() {
        return false;
    }
    let silent = SILENT_DB.min(loudness(levels) - UNDER_DB);
    let heard = |at: usize| f64::from(levels[at]);
    let Some(last) = (0..levels.len()).rfind(|&at| heard(at) > silent) else { return false };
    let before = (0..last).take_while(|&at| heard(at) <= DIGITAL_DB).count();
    let behind = levels.len() - 1 - last;
    let sound_ms = copy_ms - (before + behind) as i64 * WINDOW_MS;
    if sound_ms > list_ms + slack_ms {
        return false;
    }
    // All of the track's time is sound: what is left over is silence. Else its end has to be one: the window next to its last tells,
    // on both sides, as its last holds the end itself and the one behind it a lossy copy's ringing.
    let ends = || behind > 0 && last > 0 && (heard(last - 1) < silent + FALL_DB || (behind > 1 && heard(last + 2) > DIGITAL_DB));
    sound_ms >= list_ms - slack_ms || ends()
}
