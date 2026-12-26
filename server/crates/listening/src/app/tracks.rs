//! Cratarr's own tracks as a list's rows carry them: each with the asking account's plays, when it last played it and its heart
//! (offline listening's rows). The Library page's Tracks list (`/api/library/tracks`, 0.9.4) went with LK9 (SCENARIOS-DC1b: no page
//! asked it once PK10's probe went).

use cratarr_domain::ids::AccountId;
use std::collections::HashSet;

use anyhow::Result;

use cratarr_index::serve::read::TrackRow;
use crate::app::listening_data::UserDataAnnotations;

/// The account's plays, when it last played and its favourites, on the rows. Blocking.
pub fn of_account(userdata: &cratarr_store::userdata::UserData, user: &str, rows: &mut [TrackRow]) -> Result<()> {
    let used = userdata.used(&AccountId::from_raw(user) /* I2: app next */, cratarr_store::userdata::parts::annotations::Kind::Song)?;
    let starred: HashSet<String> = userdata.starred(&AccountId::from_raw(user) /* I2: app next */, cratarr_store::userdata::parts::annotations::Kind::Song)?.into_iter().collect();
    for r in rows {
        let u = used.get(&r.id);
        r.plays = u.map_or(0, |a| a.play_count);
        r.last_played = u.and_then(|a| a.play_date);
        r.favorite = starred.contains(&r.id);
    }
    Ok(())
}
