//! A counted play (decision 0022, amended; the owner, 2026-12-12, by question: the scrobble services' standard): a track
//! counts as played once it has been listened to for half its length or four minutes, whichever comes first. Listening is
//! time the track actually played: a seek, forward or back, is never listening, nor is a pause. The page (rules.wasm) and
//! the app (rules-ffi) count by it; shared/rules.json's `plays` holds the rows every build checks against. Times in ms.

/// Four minutes listened count a play, whatever the track's length.
pub const COUNT_MOST_MS: f64 = 240_000.0;

/// What one stretch of playing adds to what was listened: the track's position moved from `from_ms` to `to_ms` while
/// `wall_ms` passed. As far as it moved, never more than the time that passed (a seek forward) and never less than nothing (a
/// seek back, a pause); nothing where either is not known.
pub fn heard_ms(from_ms: f64, to_ms: f64, wall_ms: f64) -> f64 {
    let moved = to_ms - from_ms;
    if moved.is_nan() || wall_ms.is_nan() {
        return 0.0;
    }
    moved.min(wall_ms).max(0.0)
}

/// Whether `listened_ms` counts a play of a track `length_ms` long (None, 0 or less: not known, four minutes then): half of it
/// or four minutes, whichever comes first.
pub fn counts(listened_ms: f64, length_ms: Option<f64>) -> bool {
    let half = length_ms.filter(|l| l.is_finite() && *l > 0.0).map(|l| l / 2.0);
    listened_ms >= half.map_or(COUNT_MOST_MS, |h| h.min(COUNT_MOST_MS))
}
