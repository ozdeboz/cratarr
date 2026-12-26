//! What the trait's methods from `store`'s `userdata::preferences` read of their own file, as it held it.

/// The libraries switched off, as `source/library` (the page's `without` keys).
pub const HIDDEN_LIBRARIES: &str = "hidden_libraries";

/// Basic or Advanced in Settings (CU22): a yes or a no, one per account.
pub const SETTINGS_ADVANCED: &str = "settings_advanced";

/// What a Play that replaces the queue does with the tracks added by hand still to come (SCENARIOS-PB PB.9): `ask` (the
/// sheet), `keep` or `clear`, one per account, as Settings' Player part sets it. The page's alone: where no sheet can show,
/// the server keeps them whatever it says (PB.10).
pub const ADDED_ON_PLAY: &str = "added_on_play";

/// The preferences an account keeps; any other key is refused.
pub const KEYS: [&str; 8] = [HIDDEN_LIBRARIES, "pinned", "filters", "home_picture", "crate_drafts", "radio_last", SETTINGS_ADVANCED, ADDED_ON_PLAY];

/// The version of What's New this account last saw (UC02), written by the server alone (`POST /api/whats-new/seen`): not among
/// `KEYS`, so a device's preference never sets it.
pub const WHATS_NEW_SEEN: &str = "whats_new_seen";

/// The largest value kept, as JSON (a crate draft is the largest, far below it).
pub const MOST_BYTES: usize = 256 * 1024;

/// A preference as kept: its value, and when it was changed (epoch ms).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
pub struct Preference {
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "unknown"))]
    pub value: serde_json::Value,
    pub changed: i64,
}

/// The person's preferences on their account (TYPED-CONTRACT-T1 rank 17; decision 0101 point 14): the keys it holds.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct PreferencesView {
    pub values: std::collections::BTreeMap<String, Preference>,
}

/// Why a preference is refused before it is looked at: an unknown key, a value of the wrong shape, too big.
pub fn refusal(key: &str, value: &serde_json::Value) -> Option<String> {
    if !KEYS.contains(&key) {
        return Some(format!("{key} is not a preference"));
    }
    if key == SETTINGS_ADVANCED && !value.is_boolean() {
        return Some("Basic or Advanced is a yes or a no".into());
    }
    if key == ADDED_ON_PLAY && !matches!(value.as_str(), Some("ask" | "keep" | "clear")) {
        return Some("What a Play does with the tracks added is Ask, Keep or Clear".into());
    }
    if key == HIDDEN_LIBRARIES && !value.as_array().is_some_and(|a| a.iter().all(serde_json::Value::is_string)) {
        return Some("The libraries switched off are a list of names".into());
    }
    (value.to_string().len() > MOST_BYTES).then(|| format!("A preference holds at most {} KB", MOST_BYTES / 1024))
}
