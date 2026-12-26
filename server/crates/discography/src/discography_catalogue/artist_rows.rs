//! What the trait's methods from `store`'s `catalogue::artist_rows` read of their own file, as it held it.
use cratarr_domain::ids::ArtistId;
use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use super::records::{Listing, ReferenceRow, Requested};
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_domain::ids::served as ids;
use cratarr_domain::artist_rows as rules;

/// How long a row stays after its list last named it (RT01: six months, as a record not had nobody saw).
pub const ROWS_KEPT: i64 = super::records::KEPT_UNSEEN;

/// The rows a part of `forget_quiet_rows` lets go of (H3): small enough that a part is well inside a turn.
pub(super) const FORGET_SLICE: i64 = 500;

/// A row of an artist's list, as kept.
#[derive(Debug, Clone, PartialEq)]
pub struct ArtistRow {
    pub artist: ArtistId,
    /// Its reference at its list's source.
    pub reference: Ref,
    pub title: String,
    pub year: Option<i32>,
    pub kind: Option<String>,
    pub released: Option<String>,
    pub genres: Vec<String>,
    pub cover: Option<String>,
    /// Its other references, and what its source says it is elsewhere.
    pub also: Vec<Ref>,
    pub at: i64,
}

impl ArtistRow {
    /// Every reference it names, its own first.
    pub fn refs(&self) -> Vec<Ref> {
        std::iter::once(self.reference.clone()).chain(self.also.iter().cloned()).collect()
    }
}

/// What "Not in your library" lists: a record not had, or a row no record holds.
#[derive(Debug, Clone, PartialEq)]
pub enum NotHad {
    Record(Requested),
    Row(ArtistRow),
}

impl NotHad {
    /// Its title, as the list shows it.
    pub fn title(&self) -> &str {
        match self {
            NotHad::Record(q) => &q.row.title,
            NotHad::Row(r) => &r.title,
        }
    }

    /// The record it is, where one holds it.
    pub fn record(&self) -> Option<i64> {
        match self {
            NotHad::Record(q) => Some(q.row.id),
            NotHad::Row(_) => None,
        }
    }
}

fn key(r: &Ref) -> rules::Key {
    (r.source.clone(), r.kind.clone(), r.value.clone())
}

fn also_text(also: &[Ref]) -> Result<String> {
    if also.is_empty() {
        return Ok(String::new());
    }
    Ok(serde_json::to_string(&also.iter().map(|r| [r.source.as_str(), r.kind.as_str(), r.value.as_str()]).collect::<Vec<_>>())?)
}

fn also_of(text: &str) -> Vec<Ref> {
    if text.is_empty() {
        return Vec::new();
    }
    serde_json::from_str::<Vec<[String; 3]>>(text).unwrap_or_default().into_iter().map(|[s, k, v]| Ref::new(&s, &k, &v)).collect()
}

/// Genres as a column holds them (as `records.genres`).
const GENRES_APART: char = '\u{1f}';

const ROW_COLUMNS: &str = "artist, source, ref_kind, ref_value, title, year, kind, released, genres, cover, also, at";

fn row_of(r: &rusqlite::Row<'_>) -> rusqlite::Result<ArtistRow> {
    let genres: Option<String> = r.get(8)?;
    let also: String = r.get(10)?;
    Ok(ArtistRow {
        artist: ArtistId::from_raw(r.get(0)?),
        reference: Ref { source: r.get(1)?, kind: r.get(2)?, value: r.get(3)? },
        title: r.get(4)?,
        year: r.get(5)?,
        kind: r.get(6)?,
        released: r.get(7)?,
        genres: genres.map(|g| g.split(GENRES_APART).map(str::to_string).collect()).unwrap_or_default(),
        cover: r.get(9)?,
        also: also_of(&also),
        at: r.get(11)?,
    })
}

/// An artist's rows, by source in the lists' order (MusicBrainz, Discogs, Bandcamp: the first of an album's rows names it, as the
/// records these rows replace were named before 3a-5), then by reference.
pub fn rows_in(db: &Connection, artist: ArtistId) -> Result<Vec<ArtistRow>> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut st = db.prepare_cached(&format!("SELECT {ROW_COLUMNS} FROM artist_rows WHERE artist = ?1
         ORDER BY CASE source WHEN 'musicbrainz' THEN 0 WHEN 'discogs' THEN 1 WHEN 'bandcamp' THEN 2 ELSE 3 END, source, ref_kind, ref_value"))?;
    Ok(st.query_map([artist.number()], row_of)?.collect::<rusqlite::Result<_>>()?)
}

/// A list's row as kept at `source` (`rules::row_of`): none where it names no reference there.
fn kept_of(artist: ArtistId, source: &str, l: &Listing, at: i64) -> Option<ArtistRow> {
    let refs: Vec<rules::Key> = l.refs.iter().map(key).collect();
    let says: Vec<rules::Key> = l.says.iter().map(key).collect();
    let (main, also) = rules::row_of(source, &refs, &says)?;
    Some(ArtistRow {
        artist,
        reference: Ref::new(&main.0, &main.1, &main.2),
        title: l.title.clone(),
        year: l.year,
        kind: l.kind.clone(),
        released: l.released.clone(),
        genres: l.genres.clone(),
        cover: l.cover.clone(),
        also: also.iter().map(|(s, k, v)| Ref::new(s, k, v)).collect(),
        at,
    })
}

/// A row written as kept, in the caller's transaction.
fn put_row_in(tx: &Connection, r: &ArtistRow) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let genres = (!r.genres.is_empty()).then(|| r.genres.join(&GENRES_APART.to_string()));
    tx.prepare_cached(&format!("INSERT INTO artist_rows ({ROW_COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"))?.execute(params![
        r.artist.number(),
        r.reference.source,
        r.reference.kind,
        r.reference.value,
        r.title,
        r.year,
        r.kind,
        r.released,
        genres,
        r.cover,
        also_text(&r.also)?,
        r.at
    ])?;
    Ok(())
}

/// The records `refs` name, seen at `at` (RT01: each list sees what it lists, Bandcamp's too, Z4), never earlier than they were. In
/// the caller's transaction.
fn see_in(tx: &Connection, refs: &[Ref], at: i64) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    for r in refs {
        for subject in super::records::subjects_in(tx, r)? {
            if let Some(record) = ids::record_number(&subject).and_then(|id| crate::records::merged_end(tx, id).ok().flatten()) {
                tx.prepare_cached(super::records::SEEN)?.execute(params![record, at])?;
            }
        }
    }
    Ok(())
}

/// `source`'s list of `artist` kept as their rows at `at`, in the caller's transaction: rows it no longer names gone, rows that
/// changed written anew, the rest only dated (so the change log hears only what changed); a row of no reference at its source left
/// out, a reference listed twice kept once. `whole`: the list is the whole of it (else, another id's list of the artist at the source,
/// MATCH.8 (f), its rows join those kept). The records the rows name seen. How many rows.
pub(super) fn keep_rows_in(tx: &Connection, artist: ArtistId, source: &str, list: &[Listing], whole: bool, at: i64) -> Result<usize> {
    // SE2: the records' tables written here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut new: BTreeMap<rules::Key, ArtistRow> = BTreeMap::new();
    for l in list {
        if let Some(row) = kept_of(artist, source, l, at) {
            new.entry(key(&row.reference)).or_insert(row);
        }
    }
    let old: BTreeMap<rules::Key, ArtistRow> = {
        let mut st = tx.prepare_cached(&format!("SELECT {ROW_COLUMNS} FROM artist_rows WHERE artist = ?1 AND source = ?2"))?;
        st.query_map(params![artist.number(), source], row_of)?.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().map(|r| (key(&r.reference), r)).collect()
    };
    let delete = "DELETE FROM artist_rows WHERE artist = ?1 AND source = ?2 AND ref_kind = ?3 AND ref_value = ?4";
    for (k, _) in old.iter().filter(|(k, _)| whole && !new.contains_key(*k)) {
        tx.prepare_cached(delete)?.execute(params![artist.number(), k.0, k.1, k.2])?;
    }
    for (k, row) in &new {
        match old.get(k) {
            Some(was) if ArtistRow { at, ..was.clone() } == *row => {
                tx.prepare_cached("UPDATE artist_rows SET at = ?5 WHERE artist = ?1 AND source = ?2 AND ref_kind = ?3 AND ref_value = ?4")?.execute(params![artist.number(), k.0, k.1, k.2, at])?;
            }
            Some(_) => {
                tx.prepare_cached(delete)?.execute(params![artist.number(), k.0, k.1, k.2])?;
                put_row_in(tx, row)?;
            }
            None => put_row_in(tx, row)?,
        }
        see_in(tx, &row.refs(), at)?;
    }
    Ok(new.len())
}

/// One row of `artist`'s list at `source` kept at `at` (the Discogs typing pass's: a master typed an album or an EP of theirs), beside
/// the others, in the caller's transaction; the records it names seen.
pub(super) fn keep_row_in(tx: &Connection, artist: ArtistId, source: &str, l: &Listing, at: i64) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let Some(row) = kept_of(artist, source, l, at) else { return Ok(()) };
    tx.prepare_cached("DELETE FROM artist_rows WHERE artist = ?1 AND source = ?2 AND ref_kind = ?3 AND ref_value = ?4")?.execute(params![
        artist.number(),
        row.reference.source,
        row.reference.kind,
        row.reference.value
    ])?;
    put_row_in(tx, &row)?;
    see_in(tx, &row.refs(), at)
}

/// An artist's rows, the ids their lists were found by and their read times gone (RT01b: the artist forgotten), in the caller's
/// transaction.
pub(super) fn forget_artist_in(tx: &Connection, artist: ArtistId) -> Result<()> {
    for table in ["artist_rows", "artist_list_ids", "artist_list_reads"] {
        tx.prepare_cached(&format!("DELETE FROM {table} WHERE artist = ?1"))?.execute([artist.number()])?;
    }
    Ok(())
}

/// The ids `artist`'s lists were found by, as references, and each list's read time on the ids it is read by (its source's: the lists'
/// reads keep them, never the references): what `Catalogue::artist_known` adds to what the references keep. On the caller's connection.
pub(super) fn list_known_in(db: &Connection, artist: ArtistId, refs: &mut Vec<(Ref, ReferenceRow)>) -> Result<()> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let reads: BTreeMap<String, i64> = db.prepare_cached("SELECT source, at FROM artist_list_reads WHERE artist = ?1")?.query_map([artist.number()], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let found: Vec<(Ref, String, i64)> = db
        .prepare_cached("SELECT source, kind, value, how, at FROM artist_list_ids WHERE artist = ?1 ORDER BY source, kind, value")?
        .query_map([artist.number()], |r| Ok((Ref { source: r.get(0)?, kind: r.get(1)?, value: r.get(2)? }, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (r, row) in refs.iter_mut() {
        row.read_at = if r.kind == "artist" { reads.get(&r.source).copied() } else { None };
    }
    for (r, how, at) in found {
        if refs.iter().any(|(held, _)| *held == r) {
            continue;
        }
        let read_at = reads.get(&r.source).copied();
        refs.push((r, ReferenceRow { at, how, confirmed: false, read_at }));
    }
    refs.sort_by(|(a, _), (b, _)| (&a.source, &a.kind, &a.value).cmp(&(&b.source, &b.kind, &b.value)));
    Ok(())
}

/// The records not had of an artist and their rows no record holds, one album one row (`rules::one_list`): `records` the records not
/// had credited to them (`missing_of`'s rule); each row a record holds by a reference is that record's (shown where it is not had and of
/// a kind shown), one the house has by its names or by a record of its title that credits them (`held_by_names_in`, Z6) is had and not
/// shown, any other its own row. Two albums are told there as among the rows themselves (`rules::two_albums`; the owner, 2026-12-25): by
/// two release groups or two masters. A release is one issue of an album, and one album may stand on two Bandcamp pages. A request keeps
/// the stricter `contradicts`: the edition asked for is not held by another (R26, N8). A record not had is judged so last, by its own
/// references and those of the rows placed on it (`had_as_listed`): a row on it goes with it. `names` read once for every call that
/// passes it.
/// On the caller's connection.
#[expect(clippy::excessive_nesting, reason = "over the limit when it was set (decision 0117)")]
pub fn not_had_in(db: &Connection, artist: ArtistId, records: Vec<Requested>, names: &mut super::records::FoldedNames) -> Result<Vec<NotHad>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    use cratarr_domain::identity::title_key;
    let rows: Vec<ArtistRow> = rows_in(db, artist)?.into_iter().filter(|r| rules::shown_kind(r.kind.as_deref())).collect();
    let mut shown: BTreeSet<i64> = records.iter().map(|q| q.row.id).collect();
    if rows.is_empty() && records.is_empty() {
        return Ok(Vec::new());
    }
    // SCENARIOS-CI CI.6: the record holding a row's reference is that row's, credited or not: it joins the records the rows are
    // placed on, so no row goes by its title to another record while one holds its release group.
    let mut records = records;
    for row in &rows {
        let Some(record) = super::records::found_by_reference(db, &Listing { refs: row.refs(), ..Listing::default() })? else { continue };
        if shown.contains(&record) {
            continue;
        }
        let Some(q) = super::records::read_records_in(db, &[record], names)?.into_iter().next() else { continue };
        if q.holder.is_none() && q.row.retired_at.is_none() && rules::shown_kind(q.row.kind.as_deref()) {
            shown.insert(record);
            records.push(q);
        }
    }
    let lower = |refs: &[(String, String, String)]| refs.iter().map(|(s, k, v)| (s.clone(), k.clone(), v.to_ascii_lowercase())).collect::<Vec<_>>();
    let albums_of_records: Vec<rules::Album> = records.iter().map(|q| rules::Album { refs: lower(&q.refs), key: title_key(&q.row.title) }).collect();
    let albums_of_rows: Vec<rules::Album> = rows.iter().map(|r| rules::Album { refs: lower(&r.refs().iter().map(key).collect::<Vec<_>>()), key: title_key(&r.title) }).collect();
    let placed = rules::one_list(&albums_of_records, &albums_of_rows);
    // A record a row is (by a reference, or by its names: F2) shows what the row adds: its album page, its release group (A2.3).
    for (i, p) in placed.iter().enumerate() {
        if let rules::Placed::Record(r) = p {
            let q = &mut records[*r];
            for x in rows[i].refs() {
                match (x.source.as_str(), x.kind.as_str()) {
                    ("bandcamp", "album") if q.bandcamp.is_none() => q.bandcamp = Some(x.value.clone()),
                    ("musicbrainz", "release-group") if q.groups.is_empty() => q.groups.push(x.value.clone()),
                    _ => {}
                }
            }
        }
    }
    let mut out: Vec<NotHad> = records.iter().cloned().map(NotHad::Record).collect();
    // Each row of its own with the references of every row placed on it, and what the rows placed on a record say of it.
    let mut said: BTreeMap<i64, Vec<rules::Key>> = BTreeMap::new();
    let mut groups: BTreeMap<usize, Vec<Ref>> = BTreeMap::new();
    for (i, p) in placed.iter().enumerate() {
        match p {
            rules::Placed::Own => groups.entry(i).or_default().extend(rows[i].refs()),
            rules::Placed::Row(at) => groups.entry(*at).or_default().extend(rows[i].refs()),
            rules::Placed::Record(r) => said.entry(records[*r].row.id).or_default().extend(rows[i].refs().iter().map(key)),
        }
    }
    let name: String = db.prepare_cached("SELECT name FROM artists WHERE id = ?1")?.query_row([artist.number()], |r| r.get(0)).optional()?.unwrap_or_default();
    let credited = super::records::titled_of(db, artist)?;
    for (i, refs) in groups {
        let row = &rows[i];
        let named: Vec<rules::Key> = refs.iter().map(key).collect();
        match super::records::found_by_reference(db, &Listing { refs, ..Listing::default() })? {
            Some(record) => {
                if !shown.insert(record) {
                    continue;
                }
                let Some(q) = super::records::read_records_in(db, &[record], names)?.into_iter().next() else { continue };
                if q.holder.is_none() && q.row.retired_at.is_none() && rules::shown_kind(q.row.kind.as_deref()) {
                    said.entry(record).or_default().extend(named);
                    out.push(NotHad::Record(q));
                }
            }
            None => {
                let held = super::records::held_by_names_in(db, &[(super::records::ROW, row.refs().iter().map(key).collect(), name.as_str(), row.title.as_str())], &credited, names)?;
                if held.first().copied().flatten().is_none() {
                    // One album, one row: it names what every row of its album names, and takes the facts it lacks from them.
                    let mut shown = row.clone();
                    for (j, p) in placed.iter().enumerate() {
                        if *p != rules::Placed::Row(i) {
                            continue;
                        }
                        for r in rows[j].refs() {
                            if !shown.refs().contains(&r) {
                                shown.also.push(r);
                            }
                        }
                        shown.year = shown.year.or(rows[j].year);
                        shown.kind = shown.kind.clone().or(rows[j].kind.clone());
                        shown.cover = shown.cover.clone().or(rows[j].cover.clone());
                    }
                    out.push(NotHad::Row(shown));
                }
            }
        }
    }
    let asked: Vec<super::records::Asked<'_>> = out
        .iter()
        .filter_map(|n| match n {
            NotHad::Record(q) => Some((q.row.id, q.refs.iter().cloned().chain(said.remove(&q.row.id).unwrap_or_default()).collect(), q.row.artist.as_str(), q.row.title.as_str())),
            NotHad::Row(_) => None,
        })
        .collect();
    let had = super::records::had_as_listed(db, &asked, &credited, names)?;
    out.retain(|n| n.record().is_none_or(|r| !had.contains(&r)));
    Ok(out)
}
