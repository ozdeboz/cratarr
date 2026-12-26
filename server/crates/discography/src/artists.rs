//! The records' artists (SE2): an artist given, their number (C55), the one holding a name as an alias. Every statement made as the
//! records; the catalogue's code calls into it.

use cratarr_domain::ids::ArtistId;
use anyhow::Result;
use rusqlite::{Connection, params};
use cratarr_store::artists::number;

/// A new artist of a name, keyed by it (identity's key), with their number (C55).
pub fn give_artist(db: &Connection, name: &str, born: i64) -> Result<i64> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let key = cratarr_domain::identity::artist_key(name);
    db.prepare_cached("INSERT INTO artists (born, name, key) VALUES (?1, ?2, ?3)")?.execute(params![born, name, key])?;
    let artist = db.last_insert_rowid();
    number(db, ArtistId::from_raw(artist), &key)?;
    Ok(artist)
}

/// The one live artist holding `key` as an alias (T-DC3-6: a bare name no artist's shown name has); none where none or several do.
pub fn alias_holder(db: &Connection, key: &str) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let holders: Vec<i64> = db
        .prepare_cached("SELECT DISTINCT r.artist FROM artist_relations r JOIN artists a ON a.id = r.artist WHERE r.kind = 'alias' AND r.ref = 'name:' || ?1 AND a.merged_into IS NULL")?
        .query_map([key], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(match holders.as_slice() {
        [one] => Some(*one),
        _ => None,
    })
}
