//! Scrobbling from the device or through the server (0.15, decision 0091): each account's choice, the plays of other
//! servers' tracks a device hands the server to send, and the keys going once the server has sent what it held.
//!
//! The choice is the account's setting `scrobble` (`device` or `server`). Never set, it is `server` for an account that
//! has a service connected on the server (so no one's scrobbling stops unannounced) and `device` for any other (the
//! private choice, the start). Under `device` nothing new is queued for the account; what was queued is sent, and each
//! service's keys go once its part of the queue is empty (`keys_sent`).
use anyhow::Result;
use rusqlite::Connection;

pub const SCHEMA: &str = "
-- Other servers' plays a device handed over (decision 0091), by the device's id for each, per account, and when they
-- came (epoch s): a play sent again is queued once.
CREATE TABLE IF NOT EXISTS scrobble_seen (
  user TEXT NOT NULL, id TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (user, id)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS scrobble_seen_at ON scrobble_seen (at);
";

/// The plays devices hand over, those the library does not know queued: their start on the user data file (`open_steps`).
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::db::step::Step { name: "keeping the plays devices hand over", run: start };

fn start(conn: &Connection) -> Result<()> {
    conn.execute_batch(SCHEMA)?;
    anyhow::Context::context(add_named(conn), "queueing plays the library does not know")
}

/// The queue's column for a play the library does not know (`named`: JSON, `Named` without its id and time), added to
/// a queue from before it. Safe to repeat.
pub(super) fn add_named(conn: &Connection) -> Result<()> {
    // SE2: listening's scrobble_queue written and scrobble_target read here, made as listening.
    let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
    let has: bool = conn.prepare("SELECT 1 FROM pragma_table_info('scrobble_queue') WHERE name = 'named'")?.exists([])?;
    if !has {
        conn.execute_batch("ALTER TABLE scrobble_queue ADD COLUMN named TEXT")?;
    }
    Ok(())
}
