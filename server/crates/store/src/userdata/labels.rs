//! A label put out everywhere by an account (SCENARIOS-DC3 LBL.7, LBL.8; decision 0083's way, as an artist's): kept by the label's id for
//! life (`la-<n>`) with when, never by a name; and what a hand join of two labels moves of each account's (MATCH.8 (e)): its heart and
//! its Out entry, as the domain's `label::joined` says, with what its Undo needs to put them back.
use cratarr_domain::ids::AccountId;
use anyhow::Result;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};


/// The labels excluded everywhere: their start on the user data file (`open_steps`).
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::db::step::Step { name: "keeping the labels excluded everywhere", run: start };

/// The table, empty in a user data file from before it (0.17 kept no label's Out: LBL.8 (d)). Safe to repeat.
pub(super) fn start(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS excluded_label (
           user TEXT NOT NULL, label TEXT NOT NULL, at INTEGER NOT NULL,
           PRIMARY KEY (user, label)) WITHOUT ROWID;",
    )?;
    Ok(())
}

/// A label on an account's everywhere list: its id (`la-<n>`) and since when (epoch s).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExcludedLabel {
    pub label: String,
    pub at: i64,
}

/// What a label join moved of one account's: its heart and its Out entry on each label before (`cratarr_domain::label::Kept`), and
/// what it left on the remaining one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LabelUserJoined {
    pub from: String,
    pub into: String,
    /// (account, what it kept of `from`, of `into`, what the join left on `into`).
    pub accounts: Vec<(AccountId, Kept, Kept, Kept)>,
}

/// One account's of one label, as the domain reads it (its heart's stamp, its Out entry's).
pub type Kept = cratarr_domain::label::Kept;
