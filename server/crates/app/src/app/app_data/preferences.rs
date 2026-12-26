//! What the trait's methods from `store`'s `userdata::preferences` read of their own file, as it held it.

use anyhow::Result;

// SE2: the statements on the preferences are the served's, in its library crate.
use cratarr_index::preferences as kept;
use crate::app::app_moved::AppMoved;

/// Each account's filters moved (`Moved::filters`), in the caller's transaction. One that moved is changed `now` (epoch ms): the
/// latest change wins, so a device's copy from before must not win back the old ids. One that did not keep its time.
pub(crate) fn move_filters(conn: &rusqlite::Connection, moved: &cratarr_store::moved::Moved, now: i64) -> Result<cratarr_store::moved::Report> {
    let rows = kept::of_key(conn, "filters")?;
    let (n, mut walk) = (rows.len() as u64, cratarr_store::moved::Walk::default());
    for (account, text) in rows {
        let Ok(mut filters) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        let was = filters.clone();
        moved.filters(&mut filters, &mut walk);
        if filters != was {
            kept::set(conn, &account, "filters", &filters.to_string(), now)?;
        }
    }
    let mut report = cratarr_store::moved::Report::default();
    report.walked("preference: filters", n, walk);
    Ok(report)
}
