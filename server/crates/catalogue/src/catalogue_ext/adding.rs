//! What the trait's methods from `store`'s `catalogue::adding` read of their own file, as it held it.
use cratarr_domain::ids::FolderKey;
use anyhow::Result;
use cratarr_domain::facts::RefTrack;
use rusqlite::{Connection, OptionalExtension, params};


/// The value most of `values` give, a tie to the first given.
pub fn most(values: impl Iterator<Item = String>) -> Option<String> {
    let mut counted: Vec<(String, usize)> = Vec::new();
    for v in values {
        match counted.iter_mut().find(|(x, _)| *x == v) {
            Some((_, n)) => *n += 1,
            None => counted.push((v, 1)),
        }
    }
    let top = counted.iter().map(|(_, n)| *n).max()?;
    counted.into_iter().find(|(_, n)| *n == top).map(|(v, _)| v)
}

/// The record a copy's files hold tracks of: the one most of them do.
pub fn record_of(db: &Connection, folder: FolderKey, rels: &[String]) -> Result<Option<i64>> {
    let mut st = db.prepare_cached("SELECT t.record FROM files f JOIN tracks t ON t.id = f.track WHERE f.folder = ?1 AND f.rel = ?2 AND t.retired_at IS NULL")?;
    let mut records = Vec::new();
    for rel in rels {
        if let Some(Some(r)) = st.query_row(params![folder.number(), rel], |r| r.get::<_, Option<i64>>(0)).optional()? {
            records.push(r.to_string());
        }
    }
    Ok(most(records.into_iter()).and_then(|r| r.parse().ok()))
}

/// What names a record's files, beside the files' own.
pub struct RecordNames {
    pub credit: Option<String>,
    pub title: Option<String>,
    pub year: Option<i32>,
    pub lists: Vec<Vec<RefTrack>>,
}
