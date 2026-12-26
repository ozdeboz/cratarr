//! The playlists' coming and going told: in the change log, and to the other accounts.
use cratarr_accounts::serve::users::Users;
use cratarr_domain::ids::{AccountId, PlaylistKey};
use std::sync::Arc;
use cratarr_store::userdata::UserData;
use crate::app::playlists_data::PlaylistsData;

/// A playlist made, renamed, deleted or brought back (its key), as its store tells it after the write (decision 0087,
/// the Library's hook): logged in the change log; one shared that goes (deleted, renamed away), told to the others as gone.
pub fn playlist_named(userdata: &UserData, users: &Users, key: &PlaylistKey, there: bool, shared: bool) {
    if !there && shared {
        playlist_gone_for_others(userdata, users, key);
    }
    if let Err(e) = userdata.file().write_blocking(|ud_tx| userdata.playlist_changed(ud_tx, key, cratarr_index::change_log::Op::of(there), shared)) {
        tracing::warn!("playlist {}: its change not logged: {e:#}", key.as_str());
    }
}

/// A shared playlist (by its key) gone from the others' sight (unshared, deleted): every account but its owner is
/// told it as deleted (decision 0087).
pub fn playlist_gone_for_others(userdata: &UserData, users: &Users, key: &PlaylistKey) {
    // Its owner's account as its row holds it (the going is logged under it), and as the accounts are named: another's by
    // its name, '' the first administrator's.
    let held = userdata.playlist_owner(key).ok().flatten();
    let owner = match held.clone() {
        Some(account) if !account.as_str().is_empty() /* I2: '' = the first administrator */ => Some(account),
        _ => users.owner().map(AccountId::from_raw) /* I2: served next */,
    };
    let others: Vec<String> = users.names().into_iter().filter(|n| Some(n.as_str()) != owner.as_ref().map(AccountId::as_str) /* I2: served next */).collect();
    if let Err(e) = userdata.file().write_blocking(|ud_tx| userdata.playlist_gone_for(ud_tx, key, held.as_ref(), &others)) {
        tracing::warn!("playlist {}: its going not logged for the others: {e:#}", key.as_str());
    }
}

/// What the playlists' coming and going is told to (decision 0087): the change log in `userdata`, for `users` (`playlist_named`),
/// after each write. Without accounts (an app with no server, a test's) nothing is logged, said once a call at debug.
pub fn playlist_hook(userdata: Arc<UserData>, users: Option<Arc<Users>>) -> crate::playlists::Hook {
    crate::playlists::Hook::of(Arc::new(move |key: &PlaylistKey, there: bool, shared: bool| match &users {
        Some(users) => playlist_named(&userdata, users, key, there, shared),
        None => tracing::debug!(target: "library", playlist = key.as_str(), "a playlist's change not logged: there are no accounts"),
    }))
}
