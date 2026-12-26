//! What the trait's methods from `store`'s `userdata::parts::annotations` read of their own file, as it held it.

use cratarr_domain::ids::AccountId;

/// Whether `user` keeps a play history (`UserData::tracking`), as `c` reads it: a write's own transaction, or a reader.
pub fn tracking_in(c: &rusqlite::Connection, user: &AccountId) -> bool {
    super::account::settings_in(c, user).map_or(true, |(_, s)| s.get("tracking").and_then(serde_json::Value::as_bool) != Some(false))
}
