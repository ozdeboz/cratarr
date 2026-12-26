//! What the trait's methods from `store`'s `userdata::parts::account` read of their own file, as it held it.

use cratarr_domain::ids::AccountId;
use anyhow::Result;

/// A user's own settings and their version as `c` reads them (`UserData::settings_of`): a write's own transaction, or a reader.
pub(crate) fn settings_in(c: &rusqlite::Connection, user: &AccountId) -> Result<(i64, serde_json::Value)> {
    let kept = crate::preferences::settings_of(c, user.as_str())?;
    Ok(match kept {
        Some((version, s)) => (version, serde_json::from_str(&s).unwrap_or_else(|_| serde_json::json!({}))),
        None => (0, serde_json::json!({})),
    })
}
