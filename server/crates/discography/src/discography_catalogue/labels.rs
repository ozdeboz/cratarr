//! What the trait's methods from `store`'s `catalogue::labels` read of their own file, as it held it.
use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use rusqlite::{Connection, params};

use super::records::Requested;
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_domain::ids::served as ids;

/// A label as a view names it (LBL.5): its name, its number among the labels of its bare key, and whether another label has that key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedLabel {
    pub id: i64,
    pub name: String,
    pub number: Option<i64>,
    pub namesakes: bool,
}

/// A label as search counts it (LBL.3): its name, its key and number, how many records are tied to it, and how many of them are in the
/// viewer's set (held there, or not had at all: a record not had is every set's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelInSet {
    pub id: i64,
    pub name: String,
    pub key: String,
    pub number: Option<i64>,
    pub tied: usize,
    pub in_set: usize,
}

/// A label an answer a record's open's job read names (RLB.1-.3): its reference at that source, its name (Discogs' namesake mark off,
/// said by `namesake`) and the record's catalogue number there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadLabel {
    pub reference: Ref,
    pub name: String,
    pub catno: Option<String>,
    pub namesake: bool,
}

use cratarr_domain::{identity::bare_key, identity::COMPANY};
use cratarr_store::catalogue::labels::number;

/// How long a label's rows from a source are kept, and its list there counts as read (C56: thirty days, like Bandcamp finds): the
/// domain's `LIST_FRESH`, by which an open decides a list is due.
pub const ROWS_KEPT: i64 = cratarr_domain::label::LIST_FRESH;

/// A row of a label's list at a source (C56), as read and kept: its reference there, what the source says of it, and its
/// catalogue number ('' none).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LabelListed {
    pub reference: Ref,
    pub title: String,
    pub artist: String,
    pub year: Option<i32>,
    pub catno: String,
    pub kind: Option<String>,
    pub cover: Option<String>,
    /// What else its source says of it (A2.3, F18.1): the album's references at other sources (MusicBrainz's link to a Discogs
    /// release), and its artist's reference there (MusicBrainz's credit), kind `artist`.
    pub also: Vec<Ref>,
}

/// A row's `also` as kept: JSON [[source, kind, value], ...], '' none.
pub(super) fn also_text(also: &[Ref]) -> String {
    if also.is_empty() {
        return String::new();
    }
    serde_json::to_string(&also.iter().map(|r| [r.source.as_str(), r.kind.as_str(), r.value.as_str()]).collect::<Vec<_>>()).unwrap_or_default()
}

/// A row's `also` read back.
pub(super) fn also_of(text: &str) -> Vec<Ref> {
    serde_json::from_str::<Vec<[String; 3]>>(text).map(|v| v.into_iter().map(|[s, k, v]| Ref { source: s, kind: k, value: v }).collect()).unwrap_or_default()
}

/// How far a label's list at a source was read (C56): when its first hundred was, and where the next starts (none: its end).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LabelRead {
    pub at: i64,
    pub next: Option<i64>,
}

/// A label as its page reads it from the catalogue (C56), on one reader.
#[derive(Debug, Clone)]
pub struct LabelKept {
    pub label: LabelRow,
    /// The records tied to it (`record_labels`), each as merged now, with its catalogue number there ('' none), in the records'
    /// order.
    pub tied: Vec<(i64, String)>,
    /// Its sources' kept rows, each with the record its reference names now (`records::found_by_reference`, as a row opened
    /// finds it), else the record the house has of its names that an open of it joins (F11.2, `records::had_by_names_in`); none: no
    /// record yet.
    pub rows: Vec<(LabelListed, Option<i64>)>,
    /// Every record above, read as the lists read records (`Requested`: the one had rule's holder), by id.
    pub records: HashMap<i64, Requested>,
    /// Where its list at each source stands, by source.
    pub reads: HashMap<String, LabelRead>,
    /// What each source knows it by.
    pub refs: Vec<Ref>,
}

/// A kept row's columns, as `listed_of` reads them.
pub(super) const ROW_COLUMNS: &str = "source, ref_kind, ref_value, title, artist, year, catno, kind, cover, also";

pub(super) fn listed_of(r: &rusqlite::Row) -> rusqlite::Result<LabelListed> {
    Ok(LabelListed {
        reference: Ref { source: r.get(0)?, kind: r.get(1)?, value: r.get(2)? },
        title: r.get(3)?,
        artist: r.get(4)?,
        year: r.get(5)?,
        catno: r.get(6)?,
        kind: r.get(7)?,
        cover: r.get(8)?,
        also: also_of(&r.get::<_, String>(9)?),
    })
}

/// A label as kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelRow {
    pub id: i64,
    pub name: String,
}

/// What makes two names one label (A2.4): its bare name (`bare_key`).
pub(super) fn key(name: &str) -> String {
    bare_key(name)
}

/// A files' label value as the labels it names (A2.4.2), as the artists' are taken apart: split at ",", ";" and "/", each part
/// trimmed; a part that is a company word alone ("Inc.", "Ltd") belongs to the one before it and is dropped; never split at "&"
/// ("Simon & Schuster Audio" is one). Pure.
pub fn apart(value: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in value.split([',', ';', '/']) {
        let part = part.trim();
        if part.is_empty() || (!out.is_empty() && COMPANY.contains(&part.to_lowercase().trim_end_matches('.'))) {
            continue;
        }
        out.push(part.to_string());
    }
    out
}

pub(super) fn label_by_key(db: &Connection, key: &str) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    Ok(db.prepare_cached("SELECT min(id) FROM labels WHERE key = ?1 AND merged_into IS NULL")?.query_row([key], |r| r.get(0))?)
}

pub fn give_label(db: &Connection, key: &str, name: &str, born: i64) -> Result<i64> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    db.prepare_cached("INSERT INTO labels (born, name, key) VALUES (?1, ?2, ?3)")?.execute(params![born, name, key])?;
    let id = db.last_insert_rowid();
    // LBL.5: numbered as it is made.
    number(db, id, key)?;
    Ok(id)
}

/// These names' labels by key, in the caller's transaction, each new one given its id in the names' order. Blocking.
pub(super) fn labels_in(tx: &Connection, names: &BTreeSet<String>, born: i64) -> Result<HashMap<String, i64>> {
    let mut known = HashMap::new();
    for name in names {
        let key = key(name);
        if known.contains_key(&key) {
            continue;
        }
        let id = match label_by_key(tx, &key)? {
            Some(id) => id,
            None => give_label(tx, &key, name, born)?,
        };
        known.insert(key, id);
    }
    Ok(known)
}

/// The label a label's reference names (F9): the label kept that holds it; none where none does. Blocking.
pub(super) fn holding_in(db: &Connection, r: &Ref) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let subjects: Vec<String> = db
        .prepare_cached("SELECT subject FROM \"references\" WHERE source = ?1 AND kind = ?2 AND value = ?3 ORDER BY subject")?
        .query_map(params![r.source, r.kind, r.value], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in subjects.iter().filter_map(|s| ids::label_number(s)) {
        if db.prepare_cached("SELECT 1 FROM labels WHERE id = ?1")?.exists([id])? {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// The one label of a name (X8: exactly one has it; none where none, or several, do). Blocking.
pub(super) fn one_of_name_in(db: &Connection, name: &str) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let of_name: Vec<i64> = db.prepare_cached("SELECT id FROM labels WHERE key = ?1 AND merged_into IS NULL ORDER BY id LIMIT 2")?.query_map([key(name.trim())], |row| row.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(match of_name[..] {
        [one] => Some(one),
        _ => None,
    })
}

/// The labels of a name's bare key, two at most (X8 asks for one alone), each with whether it holds a reference of `r`'s source and
/// kind already: what the domain's `tie` reads (RLB.1-.3). Blocking.
pub(super) fn labels_of_name_in(db: &Connection, name: &str, r: &Ref) -> Result<Vec<(i64, bool)>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let of_name: Vec<i64> = db.prepare_cached("SELECT id FROM labels WHERE key = ?1 AND merged_into IS NULL ORDER BY id LIMIT 2")?.query_map([key(name.trim())], |row| row.get(0))?.collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::new();
    for id in of_name {
        let holds = db.prepare_cached("SELECT 1 FROM \"references\" WHERE subject = ?1 AND source = ?2 AND kind = ?3")?.exists(params![ids::label(id), r.source, r.kind])?;
        out.push((id, holds));
    }
    Ok(out)
}

/// The label a reference no label holds joins when it is opened (PB3, the review of preview 1's fixes): the one label of its name
/// (X8), where it holds none of that source's references (one holding another id there is another label). Blocking.
pub(super) fn joined_by_name_in(db: &Connection, r: &Ref, name: &str) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let Some(one) = one_of_name_in(db, name)? else { return Ok(None) };
    let holds = db.prepare_cached("SELECT 1 FROM \"references\" WHERE subject = ?1 AND source = ?2 AND kind = ?3")?.exists(params![ids::label(one), r.source, r.kind])?;
    Ok((!holds).then_some(one))
}
