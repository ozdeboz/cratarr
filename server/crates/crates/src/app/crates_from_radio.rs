//! What the crates read of an account's Radio settings and plays, moved down from radio.rs (and the panel's genre count from
//! playing.rs) so the collections name nothing of playing (SP3-U): an account's Similar by and More music choice, what Radio
//! leaves for later. Radio and playing re-export them where they used them.

use cratarr_domain::ids::AccountId;
use std::collections::HashMap;
use std::time::Duration;

use anyhow::Result;
use rusqlite::{Connection, params};
use cratarr_base::app::crates_from_radio::more_music_in;
use cratarr_index::index_data::IndexData;

/// The most genres the panel shows on top of an album or a crate.
pub const GENRES_SHOWN: usize = 5;

/// Played within this long: left out while there is enough else (the owner, 2026-10-16).
const RECENT: Duration = Duration::from_secs(7 * 24 * 3600);

/// Songs played within seven days as one's own, with when (epoch seconds): what was heard while following another
/// is not kept from the radio (the owner, 2026-10-30).
pub fn recent_plays(userdata: &Connection, owner: &str) -> Result<HashMap<String, i64>> {
    let since = cratarr_core::app::moment::now_secs() - RECENT.as_secs() as i64;
    let mut st = userdata.prepare("SELECT item, own_date FROM annotation WHERE user = ?1 AND kind = 'song' AND own_date >= ?2")?;
    let rows = st.query_map(params![owner, since], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What Radio leaves for later of `user`'s, as `ready` reads it: nothing while its play history is off.
pub(super) fn recent_of(userdata: &cratarr_store::userdata::UserData, user: &str) -> Result<HashMap<String, i64>> {
    if userdata.tracking(&AccountId::from_raw(user) /* I2: crates next */) { recent_plays(&*userdata.reader_apart()?, user) } else { Ok(HashMap::new()) }
}

/// The folders of the libraries `user` lets Radio and Autoplay choose from; none: every one.
pub(super) fn folders_of(library: &cratarr_index::serve::library::Library, userdata: &cratarr_store::userdata::UserData, user: &str) -> Option<Vec<i64>> {
    let (_, settings) = userdata.settings_of(&AccountId::from_raw(user) /* I2: crates next */).ok()?;
    let libraries = more_music_in(&settings).0?;
    // Each by its folder (CU17: a library is its folder's id for life), never its key read as a path.
    Some(library.roots().into_iter().map(|(f, _)| f.number()).filter(|f| libraries.iter().any(|l| cratarr_rules::crates::own_folder(l) == Some(*f))).collect())
}
