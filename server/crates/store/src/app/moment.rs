//! Home's moment (the owner, 2026-10-23): what to play now, from the weather Home Assistant tells and the time of day,
//! named "Music for a Rainy Evening". Plain rules, not learned ("a lot more rudimentary"): the energy follows the time
//! of day (the sun's height, else the clock), calm at night and lively by day; the mood follows the weather, happy in
//! the sun, sad and relaxed in the rain; rain and great heat ("a lot more mellowness") calm it down. Home shows a few albums near it and a radio inside it
//! (`like:now`, `crates::Value::Moment`).

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use cratarr_rules::crates::Target;

/// The weather as Home Assistant tells it (the cratarr-ha integration, on each change).
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct Weather {
    /// Its weather entity's state: "sunny", "clear-night", "partlycloudy", "cloudy", "fog", "rainy", "pouring",
    /// "lightning", "lightning-rainy", "snowy", "snowy-rainy", "hail", "windy", "windy-variant", "exceptional".
    #[serde(default)]
    pub condition: Option<String>,
    /// Cloud cover (%).
    #[serde(default)]
    pub cloud: Option<f64>,
    /// °C.
    #[serde(default)]
    pub temperature: Option<f64>,
    /// The sun's height above the horizon (degrees).
    #[serde(default)]
    pub sun: Option<f64>,
    /// Where it is: seconds east of UTC (for the time of day's name).
    #[serde(default)]
    pub tz: Option<i64>,
    /// When it was told (epoch s).
    #[serde(default)]
    pub at: i64,
}

/// The weather last told, and the last clock offset any page gave: the time of day of what asks for no account, and of an
/// account whose own page gave none, when Home Assistant gave none.
pub static TOLD: Mutex<Option<Weather>> = Mutex::new(None);
pub static PAGE_TZ: Mutex<Option<i64>> = Mutex::new(None);
/// Each account's own page's last clock offset, by account id: its `like:now` and Home's moment go by it.
pub static ACCOUNT_TZ: Mutex<BTreeMap<String, i64>> = Mutex::new(BTreeMap::new());

/// How long what Home Assistant told holds when it tells nothing new (it tells each change, and every half hour).
pub const STALE: i64 = 3 * 3600;

pub fn tell(mut w: Weather, now: i64) {
    w.at = now;
    *TOLD.lock().unwrap_or_else(|e| e.into_inner()) = Some(w);
}

/// A moment: its name ("Music for a Rainy Evening") and what it asks of the music.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Moment {
    pub name: String,
    pub target: Target,
    /// The sky Home paints behind it: "sunny", "clear", "fewclouds", "cloudy", "foggy", "rainy", "stormy", "snowy",
    /// "windy", "hot", or "plain" without the weather; `dark` after sunset (by the clock without the sun's height).
    pub sky: &'static str,
    pub dark: bool,
}

/// How calm the night is and how lively midday (on the library's energy scale).
pub const NIGHT: f64 = 0.15;
pub const MIDDAY: f64 = 0.85;
/// The sun's height where the day's energy starts rising, and where it is full (a winter noon here, ~15°, is not).
pub const SUN_LOW: f64 = -12.0;
pub const SUN_HIGH: f64 = 30.0;
/// From this heat on (°C), each degree calms it this much, at most `HEAT_MOST`; and makes it this much more relaxed.
pub const HEAT_FROM: f64 = 26.0;
pub const HEAT_CALM: f64 = 0.04;
pub const HEAT_MOST: f64 = 0.35;
pub const HEAT_RELAXED: f64 = 0.08;
/// From this heat on (°C) the moment is named for it.
pub const HOT: f64 = 28.0;
/// What rain or snow takes off the energy.
pub const WET_CALM: f64 = 0.1;
