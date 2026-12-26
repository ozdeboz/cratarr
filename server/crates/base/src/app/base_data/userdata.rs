//! What the trait's methods from `store`'s `userdata` read of their own file, as it held it.
use anyhow::Result;
use rusqlite::{Connection, params};
use cratarr_store::userdata::now;
/// One part of the 0.16 first start's migration report (decision 0101: rehearsed on staging, the report compared with
/// production's copy), written in the caller's transaction where it has one, last in it. Every part reads alike: a common
/// core, `tables` (`[{name, before, after}]`, each table's rows) and `unmatched` (`[{what, count, sample}]`, what found no
/// match, with up to ten samples), the part's own fields beside them. Written again, a part replaces itself.
pub fn put_migration_part(conn: &Connection, part: &str, report: &serde_json::Value) -> Result<()> {
    // SE2: the base's tables written here, made as the base.
    let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
    conn.execute(
        "INSERT OR REPLACE INTO migration_report (part, at, report) VALUES (?1, ?2, ?3)",
        params![part, now(), report.to_string()],
    )?;
    Ok(())
}
