//! The person's preferences on their account (decision 0101 point 14): pinned items, libraries switched off, filters,
//! Home's header picture, crate drafts and Radio's last choice, followed from device to device. Per preference the
//! latest change wins, the whole value; offline a device works from its cached copy. Only the libraries switched off
//! mean anything to the server (which copy plays); the others are the page's, kept and handed back.

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS preference (
  account TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, changed INTEGER NOT NULL,
  PRIMARY KEY (account, key)) WITHOUT ROWID;
";

/// Its tables made: its owner's start on the user data file (`open_steps`).
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::schema_step!("creating the preferences' table", SCHEMA);
