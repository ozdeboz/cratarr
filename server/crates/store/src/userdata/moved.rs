//! What user data names by a track id that has gone, moved to the id that took its place (decision 0101: one id per track of
//! a record, so an id never splits between copies). One place for it, as two come here: a copy taking a record's tracks at a
//! build (`Serve::built_now`: mostly fresh ids nothing names, but a retired id can come back with its plays), and every pair
//! at once at the first start of 0.16.
//!
//! A table's rows that meet under one key fold by that table's rule: read, group, fold, delete, insert, as `UPDATE OR IGNORE`
//! would lose what clashes. Safe to repeat: once moved, a row names no old id. The first start moves the artists and the albums
//! by the same rules (`walk`).
use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::Result;
use rusqlite::types::Value;
use rusqlite::{Transaction, params, params_from_iter};
use super::Annotation;
use crate::moved::{Report, Table};
use cratarr_domain::ids::served as ids;

/// A table's row: its values, in the order of `Columns`.
pub type Row = Vec<Value>;

/// A table's columns, for a rule to find its fields by name.
pub struct Columns(pub Vec<String>);

impl Columns {
    pub(super) fn at(&self, name: &str) -> usize {
        self.0.iter().position(|c| c == name).unwrap_or_else(|| panic!("no column {name}"))
    }
}

/// A row's number in a column, none where it holds none.
pub(super) fn int(row: &[Value], at: usize) -> Option<i64> {
    match row[at] {
        Value::Integer(v) => Some(v),
        _ => None,
    }
}

fn number(v: Option<i64>) -> Value {
    v.map_or(Value::Null, Value::Integer)
}

/// How rows of a table that meet under one key become one: `into` is the winner's own where it had one, else the first met.
pub type Merge = fn(&Columns, &mut Row, &Row);

/// `into` takes `field` where it holds nothing: a row's own says what it is, and only an empty one takes another's.
fn or_else(c: &Columns, into: &mut Row, from: &Row, field: &str) {
    let at = c.at(field);
    if into[at] == Value::Null {
        into[at] = from[at].clone();
    }
}

/// `combine`'s annotations: plays added up, the later dates, the better rating, the first star. The pid is the winner's.
pub fn annotations(c: &Columns, into: &mut Row, from: &Row) {
    let (count, date, own, own_date, rating, starred, at) =
        (c.at("play_count"), c.at("play_date"), c.at("own_count"), c.at("own_date"), c.at("rating"), c.at("starred"), c.at("starred_at"));
    let read = |r: &Row| Annotation {
        play_count: int(r, count).unwrap_or(0).max(0) as u32,
        play_date: int(r, date),
        own_count: int(r, own).unwrap_or(0).max(0) as u32,
        own_date: int(r, own_date),
        rating: int(r, rating).unwrap_or(0).clamp(0, 5) as u8,
        starred_at: (int(r, starred).unwrap_or(0) != 0).then(|| int(r, at).unwrap_or(0)),
    };
    let both = read(into).combined(&read(from));
    into[count] = Value::Integer(both.play_count.into());
    into[date] = number(both.play_date);
    into[own] = Value::Integer(both.own_count.into());
    into[own_date] = number(both.own_date);
    into[rating] = Value::Integer(both.rating.into());
    into[starred] = Value::Integer(both.starred_at.is_some().into());
    into[at] = number(both.starred_at);
    or_else(c, into, from, "pid");
}

/// What an import brought in, as an annotation's: plays added up, the later date, a star on either, the better rating. The
/// server's item and the pid are the winner's.
pub fn imports(c: &Columns, into: &mut Row, from: &Row) {
    let sum = |into: &mut Row, field: &str| {
        let at = c.at(field);
        into[at] = Value::Integer(int(into, at).unwrap_or(0) + int(from, at).unwrap_or(0));
    };
    let most = |into: &mut Row, field: &str| {
        let at = c.at(field);
        into[at] = number(int(into, at).max(int(from, at)));
    };
    sum(into, "plays");
    most(into, "played");
    most(into, "starred");
    most(into, "rating");
    most(into, "at");
    or_else(c, into, from, "server_item");
    or_else(c, into, from, "pid");
}

/// The row with the later `field` stands, whole, under the winner's key.
pub(super) fn later(c: &Columns, into: &mut Row, from: &Row, field: &str, key: &str) {
    let (at, key) = (c.at(field), c.at(key));
    if int(from, at) > int(into, at) {
        let winner = into[key].clone();
        *into = from.clone();
        into[key] = winner;
    }
}

/// `later` by when a bookmark changed.
pub fn bookmarks(c: &Columns, into: &mut Row, from: &Row) {
    later(c, into, from, "changed", "item");
}

/// `later` by when a track's words were set.
pub fn words(c: &Columns, into: &mut Row, from: &Row) {
    later(c, into, from, "at", "track");
}

/// `later` by when a source said a subject's word, or was last asked of it.
pub(super) fn said(c: &Columns, into: &mut Row, from: &Row) {
    later(c, into, from, "at", "subject");
}

/// The last change of an item: the later of the two.
pub fn last_change(c: &Columns, into: &mut Row, from: &Row) {
    let at = c.at("at");
    into[at] = number(int(into, at).max(int(from, at)));
}

/// The ids moved, as stored, in a table a statement can join: one pass over a table with no index on them.
pub fn hold(tx: &Transaction, moved: &HashMap<String, String>) -> Result<()> {
    tx.execute_batch("CREATE TEMP TABLE IF NOT EXISTS moved_ids (old TEXT PRIMARY KEY, id TEXT NOT NULL) WITHOUT ROWID; DELETE FROM temp.moved_ids;")?;
    let mut st = tx.prepare_cached("INSERT INTO temp.moved_ids (old, id) VALUES (?1, ?2)")?;
    for (old, id) in moved {
        st.execute(params![old, id])?;
    }
    Ok(())
}

/// Rows of `table` whose `key` names a moved id, `only` saying which of them name such ids at all, fold onto what it moved to.
/// How many moved. Each table's `moved` is as that table stores the id.
pub fn fold(tx: &Transaction, table: &str, key: &str, only: &str, moved: &HashMap<String, String>, merge: Merge) -> Result<u64> {
    fold_pairs(tx, table, key, only, &in_order(moved), merge)
}

/// A map as a list, by its old ids: the same each time.
pub(super) fn in_order(moved: &HashMap<String, String>) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = moved.iter().map(|(old, new)| (old.clone(), new.clone())).collect();
    pairs.sort();
    pairs
}

/// `fold` by a list: rows meet in its order, so the first pair's is the first met, and an old id on two pairs goes to both, whole.
fn fold_pairs(tx: &Transaction, table: &str, key: &str, only: &str, pairs: &[(String, String)], mut merge: impl FnMut(&Columns, &mut Row, &Row)) -> Result<u64> {
    hold(tx, &pairs.iter().cloned().collect())?;
    // SE2 (Q1): the table's rows written as its owner's (`change_at`, the served's), as `walk`'s.
    let _owner = cratarr_core::db::owned::acting_for(table);
    let info: Vec<(String, bool)> = {
        let mut st = tx.prepare("SELECT name, pk > 0 FROM pragma_table_info(?1) ORDER BY cid")?;
        st.query_map([table], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?
    };
    let columns = Columns(info.iter().map(|(name, _)| name.clone()).collect());
    let names = columns.0.join(", ");
    let keys: Vec<usize> = info.iter().enumerate().filter(|(_, (_, pk))| *pk).map(|(i, _)| i).collect();
    let at_key = keys.iter().enumerate().map(|(n, i)| format!("{} = ?{}", columns.0[*i], n + 1)).collect::<Vec<_>>().join(" AND ");
    let row_of = |r: &rusqlite::Row<'_>| (0..columns.0.len()).map(|i| r.get::<_, Value>(i)).collect::<rusqlite::Result<Row>>();
    let rows: Vec<Row> = {
        let mut st = tx.prepare(&format!("SELECT {names} FROM {table} WHERE {only} AND {key} IN (SELECT old FROM temp.moved_ids)"))?;
        st.query_map([], row_of)?.collect::<rusqlite::Result<_>>()?
    };
    let key_at = columns.at(key);
    let values = |row: &Row| keys.iter().map(|i| row[*i].clone()).collect::<Vec<_>>();
    let mut del = tx.prepare(&format!("DELETE FROM {table} WHERE {at_key}"))?;
    let mut own = tx.prepare(&format!("SELECT {names} FROM {table} WHERE {at_key}"))?;
    let mut held: HashMap<&str, Vec<&Row>> = HashMap::new();
    for row in &rows {
        // A row leaves only once it is known where it goes.
        if let Value::Text(old) = &row[key_at] {
            del.execute(params_from_iter(values(row)))?;
            held.entry(old).or_default().push(row);
        }
    }
    let mut met: BTreeMap<String, Row> = BTreeMap::new();
    for (old, to) in pairs {
        for row in held.get(old.as_str()).into_iter().flatten() {
            let mut row = (*row).clone();
            row[key_at] = Value::Text(to.clone());
            let at = format!("{:?}", values(&row));
            if let Some(into) = met.get_mut(&at) {
                merge(&columns, into, &row);
                continue;
            }
            // The winner's own row first: the fold keeps what is its own.
            let mine = own.query_map(params_from_iter(values(&row)), row_of)?.next().transpose()?;
            met.insert(
                at,
                match mine {
                    Some(mut into) => {
                        merge(&columns, &mut into, &row);
                        into
                    }
                    None => row,
                },
            );
        }
    }
    let marks = vec!["?"; columns.0.len()].join(", ");
    let mut put = tx.prepare(&format!("INSERT OR REPLACE INTO {table} ({names}) VALUES ({marks})"))?;
    for row in met.values() {
        put.execute(params_from_iter(row.iter()))?;
    }
    Ok(rows.len() as u64)
}

/// Where a table holds ids of one kind: what the report calls it, which rows they are, how they say the id, and what becomes
/// of two rows that meet.
#[derive(Clone, Copy)]
pub struct Place {
    pub name: &'static str,
    pub table: &'static str,
    /// The column that names the id.
    pub key: &'static str,
    /// Which of the table's rows hold such ids at all.
    pub only: &'static str,
    /// What comes before the id in `key`.
    pub prefix: &'static str,
    pub merge: Merge,
    /// What two rows can say differently where one goes with its row: the report counts those (`Report::differed`). A row
    /// that says nothing there loses nothing.
    pub differs: &'static [&'static str],
}

/// A place's rows fold by `pairs`, in their order, and the report says what came of each. An id for life has moved already: a
/// folder run on this build wrote under it. One no pair names stays as it is, and is counted.
pub fn walk(tx: &Transaction, place: &Place, pairs: &[(String, String)], report: &mut Report) -> Result<()> {
    let Place { name, table, key, only, prefix, merge, differs } = *place;
    // SE2 (Q1): each table's rows written as its owner's.
    let _owner = cratarr_core::db::owned::acting_for(table);
    let found: Vec<String> = tx.prepare(&format!("SELECT {key} FROM {table} WHERE {only} ORDER BY {key}"))?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let olds: HashSet<&str> = pairs.iter().map(|(old, _)| old.as_str()).collect();
    let (mut moved, mut unmatched) = (0, Vec::new());
    for id in &found {
        let id = id.strip_prefix(prefix).unwrap_or(id);
        if olds.contains(id) || ids::for_life(id) {
            moved += 1;
        } else {
            unmatched.push(id.to_string());
        }
    }
    let stored: Vec<(String, String)> = pairs.iter().map(|(old, new)| (format!("{prefix}{old}"), format!("{prefix}{new}"))).collect();
    let (mut merged, mut differed) = (0, Vec::new());
    fold_pairs(tx, table, key, only, &stored, |c, into, from| {
        merged += 1;
        merge(c, into, from);
        let lost = |field: &&str| {
            let at = c.at(field);
            from[at] != Value::Null && from[at] != into[at]
        };
        if let (true, Value::Text(id)) = (differs.iter().any(lost), &from[c.at(key)]) {
            differed.push(id.strip_prefix(prefix).unwrap_or(id).to_string());
        }
    })?;
    let after: i64 = tx.query_row(&format!("SELECT count(*) FROM {table} WHERE {only}"), [], |r| r.get(0))?;
    report.tables.push(Table { name: name.to_string(), before: found.len() as u64, after: after as u64, moved, merged });
    report.unmatched(name, unmatched);
    if !differs.is_empty() {
        report.differed(name, differed);
    }
    Ok(())
}

/// A column with no key to meet under: every row names what its id moved to, in one pass.
pub fn plain(tx: &Transaction, table: &str, column: &str) -> Result<u64> {
    // SE2 (Q1): as its owner's, as `fold_pairs`'.
    let _owner = cratarr_core::db::owned::acting_for(table);
    let sql = format!("UPDATE {table} SET {column} = (SELECT id FROM temp.moved_ids WHERE old = {table}.{column}) WHERE {column} IN (SELECT old FROM temp.moved_ids)");
    Ok(tx.execute(&sql, [])? as u64)
}
