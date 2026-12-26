//! Home's moment (the owner, 2026-10-23): what to play now, from the weather Home Assistant tells and the time of day,
//! named "Music for a Rainy Evening". Plain rules, not learned ("a lot more rudimentary"): the energy follows the time
//! of day (the sun's height, else the clock), calm at night and lively by day; the mood follows the weather, happy in
//! the sun, sad and relaxed in the rain; rain and great heat ("a lot more mellowness") calm it down. Home shows a few albums near it and a radio inside it
//! (`like:now`, `crates::Value::Moment`).
use cratarr_store::app::moment::TOLD;
use cratarr_store::app::moment::Weather;

/// The weather last told, however long ago (Connections shows when Home Assistant last told it).
pub fn last_told() -> Option<Weather> {
    TOLD.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
