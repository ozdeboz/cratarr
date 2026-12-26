//! Home's moment (the owner, 2026-10-23): what to play now, from the weather Home Assistant tells and the time of day,
//! named "Music for a Rainy Evening". Plain rules, not learned ("a lot more rudimentary"): the energy follows the time
//! of day (the sun's height, else the clock), calm at night and lively by day; the mood follows the weather, happy in
//! the sun, sad and relaxed in the rain; rain and great heat ("a lot more mellowness") calm it down. Home shows a few albums near it and a radio inside it
//! (`like:now`, `crates::Value::Moment`).

/// The time a proof runs at (`radio::proof`), when not 0: two runs compared must not differ for when they ran.
#[cfg(any(test, feature = "test-utils"))]
pub static PINNED: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

pub fn now_secs() -> i64 {
    #[cfg(any(test, feature = "test-utils"))]
    if let pinned @ 1.. = PINNED.load(std::sync::atomic::Ordering::Relaxed) {
        return pinned;
    }
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
