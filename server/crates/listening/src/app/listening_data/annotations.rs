//! What the trait's methods from `store`'s `userdata::parts::annotations` read of their own file, as it held it.

use anyhow::Result;
use rusqlite::params;
use cratarr_store::userdata::parts::annotations::Ended;
use cratarr_store::userdata::parts::annotations::ImportKey;
use cratarr_store::userdata::parts::annotations::Imported;
use cratarr_store::userdata::parts::annotations::ImportedRow;
use cratarr_store::userdata::parts::annotations::Logged;

/// A row of the log as read.
pub(super) fn logged(r: &rusqlite::Row) -> rusqlite::Result<Logged> {
    Ok(Logged {
        song: r.get(0)?,
        at: r.get(1)?,
        heard_secs: r.get(2)?,
        length_secs: r.get(3)?,
        ended: Ended::of(&r.get::<_, String>(4)?),
        counted: r.get(5)?,
        context: r.get(6)?,
        followed: r.get::<_, Option<bool>>(7)?.unwrap_or(false),
    })
}

/// An `imported` row's (server_item, plays, played, starred, rating).
pub(super) fn imported_of(r: &rusqlite::Row) -> rusqlite::Result<Imported> {
    Ok(Imported {
        server_item: r.get(0)?,
        plays: r.get::<_, i64>(1)?.max(0) as u32,
        played: r.get(2)?,
        starred: r.get::<_, i64>(3)? != 0,
        rating: r.get::<_, i64>(4)?.clamp(0, 5) as u8,
    })
}

pub(super) fn imported_rows(db: &rusqlite::Connection, key: ImportKey) -> Result<Vec<ImportedRow>> {
    // SE2: listening's imported read here, made as listening.
    let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
    let mut st = db.prepare_cached(
        "SELECT kind, item, plays, starred, rating FROM imported WHERE account = ?1 AND source = ?2 AND server_user = ?3 ORDER BY kind, item",
    )?;
    let rows = st
        .query_map(params![key.account.as_str(), key.source, key.server_user], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)?.max(0), r.get::<_, i64>(3)? != 0, r.get::<_, i64>(4)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}
