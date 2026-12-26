//! What the crates read of an account's Radio settings and plays, moved down from radio.rs (and the panel's genre count from
//! playing.rs) so the collections name nothing of playing (SP3-U): an account's Similar by and More music choice, what Radio
//! leaves for later. Radio and playing re-export them where they used them.

use cratarr_domain::ids::AccountId;

use cratarr_rules::similarity::Signal;
use cratarr_index::index_data::IndexData;

/// An account's own "Similar by" (its settings' `similar_by`: signal names, the first counting most), when it set one;
/// names not known are left out. A player Cratarr drives (Play On, with nobody asking) takes its account's.
pub fn similar_by_of(userdata: &cratarr_store::userdata::UserData, user: &str) -> Option<Vec<Signal>> {
    let (_, settings) = userdata.settings_of(&AccountId::from_raw(user) /* I2: crates next */).ok()?;
    similar_by_in(&settings)
}

/// An account's More music choice (0.9.5, its settings' `more_music`): the libraries Radio and Autoplay choose from
/// (by Cratarr's library ids, its folders; none: all) and whether Discover's Bandcamp suggestions join them.
pub fn more_music_of(userdata: &cratarr_store::userdata::UserData, user: &str) -> (Option<Vec<String>>, bool) {
    match userdata.settings_of(&AccountId::from_raw(user) /* I2: crates next */).ok() {
        Some((_, settings)) => more_music_in(&settings),
        None => (None, false),
    }
}

pub fn more_music_in(settings: &serde_json::Value) -> (Option<Vec<String>>, bool) {
    let m = &settings["more_music"];
    (m["libraries"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()), m["bandcamp"].as_bool().unwrap_or(false))
}

/// "Similar by" as an account's settings hold it; none set, or none known: none.
pub fn similar_by_in(settings: &serde_json::Value) -> Option<Vec<Signal>> {
    let names = settings.get("similar_by")?.as_array()?.clone();
    Some(names.into_iter().filter_map(|n| serde_json::from_value(n).ok()).collect()).filter(|v: &Vec<Signal>| !v.is_empty())
}
