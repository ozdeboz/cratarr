//! What the trait's methods from `store`'s `catalogue::covers` read of their own file, as it held it.
use cratarr_domain::ids::AccountId;
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};


/// How a cover was chosen.
pub const HAND: &str = "hand";
pub const KEPT: &str = "kept";
pub const CARRIED: &str = "017";
pub const FIRST: &str = "first";

/// A record's cover as the store keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cover {
    pub bytes: Vec<u8>,
    pub mime: String,
    pub source: String,
    pub who: Option<AccountId>,
    pub at: i64,
    pub how: String,
    pub run: Option<i64>,
    pub change: Option<i64>,
}

impl Cover {
    /// Its stamp: its bytes' print and when, so a pick of the same picture again still moves every surface on.
    pub fn print(&self) -> String {
        use md5::Digest;
        let hash = md5::Md5::digest(&self.bytes);
        format!("c{:x}{:x}", u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]), self.at)
    }

    /// Whether it is a choice (the hand's, Replace's kept, a 0.17 pick): above the files. A service's first answer is below them.
    pub fn chosen(&self) -> bool {
        self.how != FIRST
    }
}

pub(super) fn read(db: &Connection, record: i64) -> Result<Option<Cover>> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    Ok(db
        .prepare_cached("SELECT bytes, mime, source, who, at, how, run, change FROM record_covers WHERE record = ?1")?
        .query_row([record], |r| Ok(Cover { bytes: r.get(0)?, mime: r.get(1)?, source: r.get(2)?, who: r.get::<_, Option<String>>(3)?.map(AccountId::from_raw), at: r.get(4)?, how: r.get(5)?, run: r.get(6)?, change: r.get(7)? }))
        .optional()?)
}

/// `Catalogue::keep_cover` in the caller's transaction.
pub(super) fn keep_in(tx: &Connection, record: i64, cover: &Cover) -> Result<Option<Cover>> {
    // SE2: the records' tables written here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let before = read(tx, record)?;
    tx.prepare_cached(
        "INSERT INTO record_covers (record, bytes, mime, source, who, at, how, run, change) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT (record) DO UPDATE SET bytes = excluded.bytes, mime = excluded.mime, source = excluded.source, who = excluded.who,
           at = excluded.at, how = excluded.how, run = excluded.run, change = excluded.change",
    )?
    .execute(params![record, cover.bytes, cover.mime, cover.source, cover.who.as_ref().map(AccountId::as_str), cover.at, cover.how, cover.run, cover.change])?;
    Ok(before)
}

/// T-COU-20: a merged record's pick onto the record it went into: the later of the two stays (a choice above a service's first),
/// the other kept as a candidate of `into`. None left on `from`. In the caller's transaction.
pub(super) fn merge_in(tx: &Connection, from: i64, into: i64) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let Some(theirs) = read(tx, from)? else { return Ok(()) };
    tx.execute("DELETE FROM record_covers WHERE record = ?1", [from])?;
    let candidate = |c: &Cover| set_aside_in(tx, into, c);
    match read(tx, into)? {
        Some(ours) if cratarr_domain::picture::later(&ours.how, ours.at, &theirs.how, theirs.at) => candidate(&theirs)?,
        Some(ours) => {
            candidate(&ours)?;
            keep_in(tx, into, &theirs)?;
        }
        None => {
            keep_in(tx, into, &theirs)?;
        }
    }
    tx.execute("UPDATE cover_candidates SET record = ?2 WHERE record = ?1", params![from, into])?;
    Ok(())
}

/// A cover set aside (a merge's other pick, a pick an Undo may put back), kept as a candidate of `record`. In the caller's
/// transaction.
pub fn set_aside_in(tx: &Connection, record: i64, c: &Cover) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    tx.prepare_cached("INSERT OR REPLACE INTO cover_candidates (record, bytes, mime, source, who, at, how) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")?
        .execute(params![record, c.bytes, c.mime, c.source, c.who.as_ref().map(AccountId::as_str), c.at, c.how])?;
    Ok(())
}

/// RT01: a forgotten record's pictures go with it. In the caller's transaction.
pub(super) fn forget_in(tx: &Connection, record: i64) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    tx.prepare_cached("DELETE FROM record_covers WHERE record = ?1")?.execute([record])?;
    tx.prepare_cached("DELETE FROM cover_candidates WHERE record = ?1")?.execute([record])?;
    Ok(())
}

/// Every record's cover stamp, for the build (`Credits::pictures`): what the served `albums.cover` names and the change print reads.
pub(super) fn prints_in(db: &Connection) -> Result<std::collections::HashMap<i64, (String, bool)>> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut st = db.prepare("SELECT record, bytes, mime, source, who, at, how, run, change FROM record_covers")?;
    let rows = st.query_map([], |r| {
        Ok((r.get::<_, i64>(0)?, Cover { bytes: r.get(1)?, mime: r.get(2)?, source: r.get(3)?, who: r.get::<_, Option<String>>(4)?.map(AccountId::from_raw), at: r.get(5)?, how: r.get(6)?, run: r.get(7)?, change: r.get(8)? }))
    })?;
    let mut out = std::collections::HashMap::new();
    for row in rows {
        let (record, c) = row?;
        out.insert(record, (c.print(), c.chosen()));
    }
    Ok(out)
}
