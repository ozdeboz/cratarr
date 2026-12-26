//! What the trait's methods from `store`'s `catalogue::records` read of their own file, as it held it.
use cratarr_domain::ids::ArtistId;
use cratarr_domain::ids::FolderKey;
use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

use cratarr_domain::facts::RefTrack;
use cratarr_domain::ids::served as ids;

/// A record a list names (an artist's discography's row, a label's), before it has an id: what it is at its source and what
/// that source says it is elsewhere, and what a record not had shows (0100).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listing {
    pub title: String,
    pub artist: String,
    pub year: Option<i32>,
    pub kind: Option<String>,
    pub released: Option<String>,
    pub genres: Vec<String>,
    pub cover: Option<String>,
    pub refs: Vec<cratarr_catalogue::catalogue::identity::Ref>,
    pub says: Vec<cratarr_catalogue::catalogue::identity::Ref>,
}

/// `Catalogue::keep_listing` in the caller's transaction, found at `at`. A record it makes, and one it finds that no artist is
/// credited on (Z3), is credited to `artist`. Each record it finds or makes is seen at `seen` (RT01), never earlier than it was,
/// Bandcamp's listings too (Z4); none for a list read before 0.17 (0.17's step), whose clock starts at the first forgetting.
/// An artist's own list (`artist`: their page's three lists, the monthly re-read, 0.17's step's discographies): a row no reference
/// finds joins the live record of theirs of its names that is one album with it (F2, `one_album_with`), looked up in this
/// transaction, so two lists read at once make one record. A list with no artist (a label's page, Beyond: Q33) joins by names a
/// record the house has alone (F11.2, `had_by_names_in`), never a record not had (F2.8).
pub(super) fn keep_listing_in(tx: &Connection, artist: Option<ArtistId>, list: &[Listing], how: &str, at: i64, seen: Option<i64>) -> Result<Vec<i64>> {
    keep_rows_in(tx, artist, list, how, at, seen, Some(0))
}

/// `keep_listing_in`; `joins`: whether a row joins the record of its names (F2, F11.2), with how many rows of its list outside `list`
/// share its names (RG5: an open's, `Catalogue::keep_opened`); none: never (a Want's record, `request_record_in`, is found its own way).
pub fn keep_rows_in(tx: &Connection, artist: Option<ArtistId>, list: &[Listing], how: &str, at: i64, seen: Option<i64>, joins: Option<usize>) -> Result<Vec<i64>> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    use cratarr_domain::identity::title_key;
    let mut out = Vec::with_capacity(list.len());
    // Each row's title's key, and the artist's live records by theirs: read once, in this transaction, where a row needs them, and
    // kept as rows make or credit records.
    let keys: Vec<String> = match artist {
        Some(_) if joins.is_some() => list.iter().map(|l| title_key(&l.title)).collect(),
        _ => Vec::new(),
    };
    let mut theirs: Option<std::collections::HashMap<String, Vec<i64>>> = None;
    let mut names: FoldedNames = None;
    // F11.2, RG5 (X8 across the whole list): the rows of a list with no artist of its own, judged together for the records the house
    // has of their names (`had_by_names_in`), with the rows of their list outside `list`; read once, before any row is kept (a row kept
    // here is credited to no artist, so none changes what another joins).
    let had_named: Vec<Option<(i64, i64)>> = match (artist, joins) {
        (None, Some(outside)) => {
            let rows: Vec<(&[cratarr_catalogue::catalogue::identity::Ref], &str, &str, Option<&str>)> = list.iter().map(|l| (&l.refs[..], l.artist.as_str(), l.title.as_str(), l.kind.as_deref())).collect();
            had_by_names_in(tx, &rows, outside, &mut names)?
        }
        _ => Vec::new(),
    };
    for (i, l) in list.iter().enumerate() {
        let mut by_names = false;
        let mut found = found_by_reference(tx, l)?;
        // A listing with no link to another source (`says`) and, as every listing, no tracks is found by its references or
        // not at all: `same_listing` has nothing else to go by, so the scan of every record of its name is skipped (R10).
        if found.is_none() && !l.says.is_empty() {
            found = found_by_listing(tx, l)?;
        }
        // A row of the artist's own list: the record of theirs of its names that is one album with it (F2), each other row of the
        // list of its names an album of its own (X8).
        if found.is_none()
            && let (Some(artist), Some(key)) = (artist, keys.get(i))
            && !key.is_empty()
        {
            if theirs.is_none() {
                theirs = Some(records_by_key_in(tx, artist)?);
            }
            let named = theirs.as_ref().and_then(|t| t.get(key)).map_or(&[][..], Vec::as_slice);
            let others = list.iter().zip(&keys).enumerate().filter(|(j, (o, k))| *j != i && *k == key && o.refs != l.refs).count();
            let mine: Vec<(String, String, String)> = l.refs.iter().map(|r| (r.source.clone(), r.kind.clone(), r.value.clone())).collect();
            found = one_album_in(tx, named, (0, Some(l.title.as_str())), &mine, Class::said(l.kind.as_deref()), others, &mut names)?;
            by_names = found.is_some();
        }
        // F11.2: a row of a list with no artist (a label's page, Beyond: opened) that no reference finds joins the record the house has
        // of its artist and title that it is one album with (`had_by_names_in`), as an artist's own list joins one; a record not had
        // never so (F2.8).
        let mut joined_artist = None;
        if found.is_none()
            && let Some(Some((had, of))) = had_named.get(i)
        {
            found = Some(*had);
            by_names = true;
            joined_artist = Some(*of);
        }
        // Joined to a had record by its names (F2.9), a row keeps a record of its own, which answers as the had one, its references
        // on it, until a type the had record is had by contradicts the row's kind (F2.9-hand, `give_back_joins_in`): nothing else of
        // the had record changes (OQ-F2c).
        let to_had = match found {
            Some(t) if by_names && live_had(tx, t)? => Some(t),
            _ => None,
        };
        let record = match found {
            Some(r) if to_had.is_none() => r,
            _ => {
                let genres = (!l.genres.is_empty()).then(|| l.genres.join(&GENRES_APART.to_string()));
                tx.prepare_cached("INSERT INTO records (born, title, artist, year, kind, released, genres, cover) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)")?
                    .execute(params![at, l.title, l.artist, l.year, l.kind, l.released, genres, l.cover])?;
                tx.last_insert_rowid()
            }
        };
        if let (Some(into), Some(artist)) = (to_had, artist.or(joined_artist.map(ArtistId::from_raw))) {
            for r in &l.refs {
                put_reference(tx, &ids::record(into), r, how, at, false)?;
            }
            let brought: Vec<(&str, &str, &str)> = l.refs.iter().map(|r| (r.source.as_str(), r.kind.as_str(), r.value.as_str())).collect();
            tx.prepare_cached("UPDATE records SET merged_into = ?2 WHERE id = ?1")?.execute(params![record, into])?;
            tx.prepare_cached("INSERT OR REPLACE INTO joined_by_names (record, artist, refs) VALUES (?1, ?2, ?3)")?.execute(params![record, artist.number(), serde_json::to_string(&brought)?])?;
            out.push(record);
            continue;
        }
        // Credited to the artist whose list it is: a record made now, and one found that no artist is credited on yet (Z3: opened
        // from a label's page or Beyond, `keep_listing(None, …)`). A credit by reference, never by a name; one credited stays so.
        if let Some(artist) = artist {
            let credited = tx
                .prepare_cached(
                    "INSERT INTO record_artists (record, artist, position, how) SELECT ?1, ?2, 0, 'listing' WHERE NOT EXISTS (SELECT 1 FROM record_artists WHERE record = ?1)",
                )?
                .execute(params![record, artist.number()])?;
            if credited > 0 {
                crate::records::mains_changed(tx, record)?;
            }
            // Made or credited now: theirs, which a later row of the list may join.
            if credited > 0
                && let Some(index) = theirs.as_mut()
            {
                let title = match found {
                    None => l.title.clone(),
                    Some(_) => tx.prepare_cached("SELECT COALESCE(title, '') FROM records WHERE id = ?1")?.query_row([record], |r| r.get::<_, String>(0))?,
                };
                index.entry(title_key(&title)).or_default().push(record);
            }
        }
        for r in &l.refs {
            put_reference(tx, &ids::record(record), r, how, at, false)?;
        }
        // Seen by the list that names it, Bandcamp's too (Z4, the owner's rule: an artist page's reads refresh what they show),
        // though it lists only its search box's first answers (O4); a listing with no reference (a Want's) as well.
        if let Some(seen) = seen {
            tx.prepare_cached(SEEN)?.execute(params![record, seen])?;
        }
        out.push(record);
    }
    Ok(out)
}

/// RG3 (PA3): the rows joined to the had record `into` by their names alone whose references name another of a kind `named` holds
/// (what the files or the hand name now: (source, kind, value)), given back (`give_back_where`): two release groups never sit on one
/// record, and the album it is not reads missing again. In the caller's transaction.
pub fn give_back_others_in(tx: &Connection, into: i64, named: &[(String, String, String)], at: i64) -> Result<()> {
    give_back_where(tx, into, at, |brought, _| brought.iter().any(|(s, k, v)| named.iter().any(|(ns, nk, nv)| ns == s && nk == k && !nv.eq_ignore_ascii_case(v))))
}

/// The rows joined to the had record `into` by their names alone (`joined_by_names`) that `give` takes (by the references each brought
/// and its kind), given back: each answers as itself again, credited to its list's artist, holding the references it brought, which
/// leave `into` where they are still the join's alone (found `link`). A join that brought a reference `into` now holds by its files or
/// the hand is no join by names alone any more (RG3): it stays, and that reference with it, so no second record holds it. In the
/// caller's transaction.
pub fn give_back_where(tx: &Connection, into: i64, at: i64, give: impl Fn(&[(String, String, String)], Option<&str>) -> bool) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let joined: Vec<(i64, i64, String, Option<String>)> = {
        let mut st = tx.prepare_cached("SELECT j.record, j.artist, j.refs, r.kind FROM joined_by_names j JOIN records r ON r.id = j.record WHERE r.merged_into = ?1 ORDER BY j.record")?;
        st.query_map([into], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?
    };
    if joined.is_empty() {
        return Ok(());
    }
    let sure: std::collections::HashSet<(String, String, String)> = {
        let mut st = tx.prepare_cached("SELECT source, kind, lower(value) FROM \"references\" WHERE subject = ?1 AND how IN ('files', 'hand')")?;
        st.query_map([ids::record(into)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?
    };
    for (record, artist, brought, kind) in joined {
        let brought: Vec<(String, String, String)> = serde_json::from_str(&brought)?;
        if !give(&brought, kind.as_deref()) || brought.iter().any(|(s, k, v)| sure.contains(&(s.clone(), k.clone(), v.to_lowercase()))) {
            continue;
        }
        for (source, kind, value) in &brought {
            tx.prepare_cached("DELETE FROM \"references\" WHERE subject = ?1 AND source = ?2 AND kind = ?3 AND value = ?4 AND how = 'link'")?
                .execute(params![ids::record(into), source, kind, value])?;
        }
        tx.prepare_cached("UPDATE records SET merged_into = NULL WHERE id = ?1")?.execute([record])?;
        if tx.prepare_cached("INSERT OR IGNORE INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'listing')")?.execute(params![record, artist])? > 0 {
            crate::records::mains_changed(tx, record)?;
        }
        for (source, kind, value) in &brought {
            put_reference(tx, &ids::record(record), &cratarr_catalogue::catalogue::identity::Ref::new(source, kind, value), "link", at, false)?;
        }
        tx.prepare_cached("DELETE FROM joined_by_names WHERE record = ?1")?.execute([record])?;
    }
    Ok(())
}

/// F2.9-hand (the owner: "Your hand wins"): the rows of artists' own lists joined to the had record `into` by their names alone
/// (`joined_by_names`) whose kind the type it is had by now (`typed`) contradicts (`Class::single`), given back (`give_back_where`). A
/// row of no kind, or an EP's, is never given back. In the caller's transaction.
pub(crate) fn give_back_joins_in(tx: &Connection, into: i64, typed: &str, at: i64) -> Result<()> {
    let now = Class::built(typed).single();
    give_back_where(tx, into, at, |_, kind| matches!((Class::said(kind).single(), now), (Some(a), Some(b)) if a != b))
}

/// The live records `artist` is credited on (at any place), by their title's key (`identity::title_key`), oldest first: what a row
/// of their own list may join (F2). In the caller's transaction.
fn records_by_key_in(tx: &Connection, artist: ArtistId) -> Result<std::collections::HashMap<String, Vec<i64>>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    use cratarr_domain::identity::title_key;
    let mut st = tx.prepare_cached(
        "SELECT DISTINCT r.id, COALESCE(r.title, '') FROM record_artists a JOIN records r ON r.id = a.record
         WHERE a.artist = ?1 AND r.merged_into IS NULL AND r.retired_at IS NULL ORDER BY r.id",
    )?;
    let mut out: std::collections::HashMap<String, Vec<i64>> = std::collections::HashMap::new();
    for row in st.query_map([artist.number()], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (id, title) = row?;
        let key = title_key(&title);
        if !key.is_empty() {
            out.entry(key).or_default().push(id);
        }
    }
    Ok(out)
}

/// RG5 (X8 across the whole list): the rows of `label`'s kept lists (`label_rows`) that are other albums of `row`'s names: of one of its
/// references' source and kind, naming another value there, of its artist's name and its title's key, each once. In the caller's
/// transaction.
pub fn label_others_in(tx: &Connection, label: i64, row: &Listing) -> Result<usize> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    use cratarr_domain::identity::title_key;
    let (who, key) = (cratarr_domain::identity::artist_key(&row.artist), title_key(&row.title));
    if who.is_empty() || key.is_empty() {
        return Ok(0);
    }
    let mut st = tx.prepare_cached("SELECT source, ref_kind, ref_value, artist, title FROM label_rows WHERE label = ?1")?;
    let listed: Vec<(String, String, String, String, String)> = st.query_map([label], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<rusqlite::Result<_>>()?;
    // F15.2: a release the memory gives the row's master is the row's album, not another.
    let mine = album_refs(tx, &row.refs)?;
    let mut others: std::collections::BTreeSet<(String, String, String)> = std::collections::BTreeSet::new();
    for (s, k, v, artist, title) in listed {
        if !(row.refs.iter().any(|r| r.source == s && r.kind == k)
            && !row.refs.iter().any(|r| r.source == s && r.kind == k && r.value.eq_ignore_ascii_case(&v))
            && cratarr_domain::identity::artist_key(&artist) == who
            && title_key(&title) == key)
        {
            continue;
        }
        let theirs = album_refs(tx, &[cratarr_catalogue::catalogue::identity::Ref::new(&s, &k, &v)])?;
        if theirs.iter().any(|t| mine.iter().any(|m| m.source == t.source && m.kind == t.kind && m.value.eq_ignore_ascii_case(&t.value))) {
            continue;
        }
        others.insert((s, k, v.to_ascii_lowercase()));
    }
    Ok(others.len())
}

/// Which of `named` (live records of one artist and one title's key, oldest first) a list's row or a record holding `mine`, of the
/// kind class `class`, is one album with (F2, `one_album_with`), each read as the had rule reads it: `r` the record, among them, or
/// 0 for a row, which is none of them; `others` the other rows of its list of that key. One gone since it was read (retired,
/// merged) is none. A record not had that the had rule holds by its names (U2, RF1: one of no kind beside an owned single) is that
/// had album's: one of another kind class than the album's, or that the album's references contradict, joins none of it (an album
/// of a name is never joined to the owned single's record of it). `names`, the live records by their names, read once for every
/// call that passes it. In the caller's transaction.
/// RG1 (the owner, 2026-11-18: "When the type agrees"): `asker` is `r` with its title (a row's; none: the record's own), which a had
/// record's title may differ from by "EP" or "LP" only where the had record's class agrees (`type_agrees`), as a record not had that a
/// had one holds by its names is judged by that one.
fn one_album_in(tx: &Connection, named: &[i64], asker: (i64, Option<&str>), mine: &[(String, String, String)], class: Class, others: usize, names: &mut FoldedNames) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    if named.is_empty() {
        return Ok(None);
    }
    let r = asker.0;
    let sql = format!("SELECT id, COALESCE(title, '') FROM records WHERE id IN ({}) AND merged_into IS NULL AND retired_at IS NULL ORDER BY id", id_list(named));
    let titled: Vec<(i64, String)> = tx.prepare(&sql)?.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let live: Vec<i64> = titled.iter().map(|(id, _)| *id).collect();
    let titles: std::collections::HashMap<i64, String> = titled.into_iter().collect();
    let title = asker.1.map(str::to_string).or_else(|| titles.get(&r).cloned()).unwrap_or_default();
    let (refs, had, none) = (refs_of(tx, &live)?, live_had_of(tx, &live)?, Vec::new());
    let classes = classes_of(tx, &live, &had)?;
    let counted: Vec<Counted> =
        live.iter().map(|id| (*id, refs.get(id).unwrap_or(&none).as_slice(), had.contains(id), classes.get(id).copied().unwrap_or(Class::Either))).collect();
    let not_had: Vec<i64> = live.iter().copied().filter(|id| !had.contains(id)).collect();
    let held: std::collections::HashMap<i64, i64> = holders_in(tx, &not_had, names)?.into_iter().filter(|(c, h)| c != h).collect();
    let holders: Vec<i64> = held.values().copied().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let (theirs, their_classes) = (refs_of(tx, &holders)?, classes_of(tx, &holders, &holders.iter().copied().collect())?);
    // RG1: a had record of a title that differs from `title` by "EP" or "LP", and a record not had that a had one holds by its names,
    // only where that had record's class agrees.
    let typed = |c: &Counted| {
        let named = titles.get(&c.0).map_or("", String::as_str);
        match held.get(&c.0) {
            _ if c.2 => type_agrees(&title, named, c.3),
            Some(h) => type_agrees(&title, named, their_classes.get(h).copied().unwrap_or(Class::Unknown)),
            None => true,
        }
    };
    let takes = |c: &Counted| {
        typed(c)
            && held.get(&c.0).is_none_or(|h| {
                let holder = their_classes.get(h).copied().unwrap_or(Class::Either);
                !matches!((class.single(), holder.single()), (Some(a), Some(b)) if a != b) && !contradicts(mine, theirs.get(h).map_or(&[][..], Vec::as_slice))
            })
    };
    Ok(one_album_with(&counted, r, mine, class, others, takes))
}

/// F11.2 (the owner's word: an outside album never shows beside a record the house has): the live had record each of these rows of a
/// list with no artist of its own (Beyond's, a label's: its references, its artist's name, its title, its kind) is one album with,
/// as an artist's own list joins one (F2, `one_album_in`): of the live records credited to the one artist of its artist's name
/// (`ids::artist_key`; RG4, C55: where the owner set two of a name apart, through none) whose title has its title's key
/// (`identity::title_key`), under X8 (a name several albums share, two had untagged copies among them, joins nothing), of its kind
/// class, of a title its type agrees with (RG1), holding nothing that contradicts it; with the artist it is credited to there. A record
/// not had is never joined so (F2.8: 0100's "two albums of one name stay two"). The rows are judged together (RG5, X8 across the whole
/// list): each other row of one source's kind, one artist's name and one title's key that names something else is an album of its
/// own, as an artist's own list counts its rows, and `outside` more (the rows of its list an open does not hold). `names` as
/// `one_album_in` takes it. In the caller's transaction, or on a reader for display.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
pub(super) fn had_by_names_in(db: &Connection, rows: &[(&[cratarr_catalogue::catalogue::identity::Ref], &str, &str, Option<&str>)], outside: usize, names: &mut FoldedNames) -> Result<Vec<Option<(i64, i64)>>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    use cratarr_domain::identity::title_key;
    let mut theirs: std::collections::HashMap<String, Vec<(i64, i64, String)>> = std::collections::HashMap::new();
    // Each row's artist's name, its title's key, and the source's kind it is named by (its first reference's).
    let keyed: Vec<(String, String, Option<(&str, &str)>)> =
        rows.iter().map(|(refs, artist, title, _)| (cratarr_domain::identity::artist_key(artist), title_key(title), refs.first().map(|r| (r.source.as_str(), r.kind.as_str())))).collect();
    // F15.2: rows of one master count as one album.
    let albums: Vec<Vec<cratarr_catalogue::catalogue::identity::Ref>> = rows.iter().map(|(refs, ..)| album_refs(db, refs)).collect::<Result<_>>()?;
    let mut out = Vec::with_capacity(rows.len());
    for (i, (refs, _, title, kind)) in rows.iter().enumerate() {
        let (who, key, by) = &keyed[i];
        if who.is_empty() || key.is_empty() {
            out.push(None);
            continue;
        }
        if !theirs.contains_key(who) {
            // RG4 (C55): through the one artist of the name alone; where the owner set two of a name apart, through none.
            let artists: Vec<ArtistId> = db.prepare_cached("SELECT id FROM artists WHERE key = ?1")?.query_map([who], |r| r.get(0).map(ArtistId::from_raw))?.collect::<rusqlite::Result<_>>()?;
            let found: Vec<(i64, i64, String)> = match artists[..] {
                [one] => db
                    .prepare_cached(
                        "SELECT a.artist, r.id, COALESCE(r.title, '') FROM record_artists a JOIN records r ON r.id = a.record
                         WHERE a.artist = ?1 AND r.merged_into IS NULL AND r.retired_at IS NULL ORDER BY r.id",
                    )?
                    .query_map([one.number()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .collect::<rusqlite::Result<_>>()?,
                _ => Vec::new(),
            };
            theirs.insert(who.clone(), found);
        }
        let of_key: Vec<(i64, i64)> = theirs.get(who).into_iter().flatten().filter(|(.., t)| title_key(t) == *key).map(|(a, r, _)| (*a, *r)).collect();
        let mut named: Vec<i64> = of_key.iter().map(|(_, r)| *r).collect();
        named.dedup();
        let others = outside + keyed.iter().zip(&albums).enumerate().filter(|(j, ((w, k, b), o))| *j != i && w == who && k == key && b == by && **o != albums[i]).count();
        let mine: Vec<(String, String, String)> = refs.iter().map(|r| (r.source.clone(), r.kind.clone(), r.value.clone())).collect();
        let joined = match one_album_in(db, &named, (0, Some(*title)), &mine, Class::said(*kind), others, names)? {
            Some(r) if live_had(db, r)? => of_key.iter().find(|(_, x)| *x == r).map(|(a, _)| (r, *a)),
            _ => None,
        };
        out.push(joined);
    }
    Ok(out)
}

/// The record a listing's references name: one a release or an album page names first, else the oldest of its release group
/// or master (G1: any of them is it, for a list that names the group), each as merged now.
pub(super) fn found_by_reference(tx: &Connection, l: &Listing) -> Result<Option<i64>> {
    let mut refs: Vec<&cratarr_catalogue::catalogue::identity::Ref> = l.refs.iter().collect();
    refs.sort_by_key(|r| !ONE_SUBJECT.contains(&r.kind.as_str()));
    for r in refs {
        let mut holders: Vec<i64> = Vec::new();
        for subject in subjects_in(tx, r)? {
            if let Some(id) = ids::record_number(&subject)
                && let Some(record) = crate::records::merged_end(tx, id)?
            {
                holders.push(record);
            }
        }
        if let Some(record) = holders.into_iter().min() {
            return Ok(Some(record));
        }
    }
    // F15.2: a Discogs master or release no record holds, found through the release memory: the live record not had of that master
    // (holding it, or a release the memory gives it). Never a had record (Q8: editions stay two).
    for r in l.refs.iter().filter(|r| r.source == "discogs") {
        let master = match r.kind.as_str() {
            "master" => Some(r.value.clone()),
            "release" => master_of_release(tx, &r.value)?,
            _ => None,
        };
        if let Some(master) = master
            && let Some(record) = master_record_in(tx, &master, 0)?
        {
            return Ok(Some(record));
        }
    }
    Ok(None)
}

/// The master the release memory gives a Discogs release (F15), where a read of it named one.
pub(super) fn master_of_release(db: &Connection, release: &str) -> Result<Option<String>> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let Ok(release) = release.parse::<i64>() else { return Ok(None) };
    let master: Option<i64> = db.prepare_cached("SELECT master FROM discogs_masters WHERE release = ?1")?.query_row([release], |r| r.get(0)).optional()?;
    Ok(master.map(|m| m.to_string()))
}

/// The oldest live record not had of a Discogs master (F15), but `except`: holding it, or a release the memory gives it. Asked once
/// for every Discogs master an artist's list rows name that no record holds (`missing_everywhere`'s loop, 0.18): ?1 the master,
/// ?2 `except`. Its candidates first, by id (0.18.1): the records the master's references name and those its releases' references
/// name (the memory, `discogs_masters`, read first: a few rows); never every record read. Then the same tests as before, as they were.
pub(super) const MASTER_RECORD: &str = "SELECT r.id FROM records r
         WHERE r.id IN (SELECT CAST(substr(f.subject, 4) AS INTEGER) FROM \"references\" f WHERE f.source = 'discogs' AND f.kind = 'master' AND f.value = ?1
             UNION SELECT CAST(substr(f.subject, 4) AS INTEGER) FROM discogs_masters m CROSS JOIN \"references\" f
               ON f.source = 'discogs' AND f.kind = 'release' AND CAST(f.value AS INTEGER) = m.release WHERE m.master = CAST(?1 AS INTEGER))
           AND r.merged_into IS NULL AND r.retired_at IS NULL AND r.id <> ?2
           AND NOT EXISTS (SELECT 1 FROM tracks t WHERE t.record = r.id AND t.retired_at IS NULL)
           AND (EXISTS (SELECT 1 FROM \"references\" f WHERE f.subject = 'al-' || r.id AND f.source = 'discogs' AND f.kind = 'master' AND f.value = ?1)
             OR EXISTS (SELECT 1 FROM \"references\" f JOIN discogs_masters m ON m.release = CAST(f.value AS INTEGER)
                        WHERE f.subject = 'al-' || r.id AND f.source = 'discogs' AND f.kind = 'release' AND m.master = CAST(?1 AS INTEGER)))
         ORDER BY r.id LIMIT 1";

/// The oldest live record not had of a Discogs master (F15), but `except`: holding it, or a release the memory gives it.
pub(super) fn master_record_in(db: &Connection, master: &str, except: i64) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut st = db.prepare_cached(MASTER_RECORD)?;
    Ok(st.query_row(params![master, except], |r| r.get(0)).optional()?)
}

/// A row's references as one album is told by them (F15.2): a Discogs release the memory gives a master stands for that master, so
/// two rows of one master are one album, never two of one name (X8).
fn album_refs(db: &Connection, refs: &[cratarr_catalogue::catalogue::identity::Ref]) -> Result<Vec<cratarr_catalogue::catalogue::identity::Ref>> {
    let mut out = Vec::with_capacity(refs.len());
    for r in refs {
        match (r.source.as_str(), r.kind.as_str()) {
            ("discogs", "release") => match master_of_release(db, &r.value)? {
                Some(m) => out.push(cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", &m)),
                None => out.push(r.clone()),
            },
            _ => out.push(r.clone()),
        }
    }
    Ok(out)
}

/// The record of a listing's name that `identity::same_listing` says it is, a link of one to the other's deciding, as a name
/// alone never does: the oldest where several are.
fn found_by_listing(tx: &Connection, l: &Listing) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    use cratarr_catalogue::catalogue::identity::Known;
    use cratarr_domain::identity::fold;
    use crate::catalogue::identity::same_listing;
    let (artist, title) = (fold(&l.artist), fold(&l.title));
    let known = |refs: Vec<cratarr_catalogue::catalogue::identity::Ref>, says: Vec<cratarr_catalogue::catalogue::identity::Ref>| Known { refs, says, artist: artist.clone(), title: title.clone(), tracks: Vec::new() };
    let listing = known(l.refs.clone(), l.says.clone());
    let named: Vec<i64> = {
        let mut st = tx.prepare_cached("SELECT id, COALESCE(artist, ''), COALESCE(title, '') FROM records WHERE merged_into IS NULL ORDER BY id")?;
        let rows: Vec<(i64, String, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        rows.into_iter().filter(|(_, a, t)| fold(a) == artist && fold(t) == title).map(|(id, ..)| id).collect()
    };
    for record in named {
        let refs: Vec<cratarr_catalogue::catalogue::identity::Ref> = {
            let mut st = tx.prepare_cached("SELECT source, kind, value FROM \"references\" WHERE subject = ?1")?;
            st.query_map([ids::record(record)], |r| Ok(cratarr_catalogue::catalogue::identity::Ref { source: r.get(0)?, kind: r.get(1)?, value: r.get(2)? }))?.collect::<rusqlite::Result<_>>()?
        };
        if same_listing(&listing, &known(refs, Vec::new())) {
            return Ok(Some(record));
        }
    }
    Ok(None)
}

/// `from` merged into `into` in the caller's transaction (G3): its references go to `into`, but where `into` holds one already,
/// kept the surer way, and confirmed where either was; its lists where `into` has none from that source; its count where `into`
/// has none, and its checks; its artists (after `into`'s) and labels; the facts `into` lacks. `from` answers through
/// `merged_into` from then on, and so does every record merged into it before. A record with copies keeps its id, and two with
/// copies are one only by their files: the record pass's, refused here. Each is followed to where it was merged first (R9), a
/// retired record takes no merge (it holds no release or page), and a reference `into` cannot take stops the merge: nothing of
/// `from` is lost on the way.
pub fn merge_records_in(tx: &Connection, from: i64, into: i64) -> Result<()> {
    // SE2: the records' tables written here, made as the records; the catalogue's rows in it as the catalogue.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let (from, into) = (crate::records::merged_end(tx, from)?.context("no such record")?, crate::records::merged_end(tx, into)?.context("no such record")?);
    if from == into {
        return Ok(());
    }
    anyhow::ensure!(!had(tx, from)?, "a record with copies keeps its id: merge the other into it, and two with copies are one only by their files");
    anyhow::ensure!(!retired(tx, &ids::record(into))?, "a retired record takes no merge: it holds no release or page");
    let (subject, target) = (ids::record(from), ids::record(into));
    let refs: Vec<(cratarr_catalogue::catalogue::identity::Ref, String, i64, bool)> = {
        let mut st = tx.prepare("SELECT source, kind, value, how, at, confirmed FROM \"references\" WHERE subject = ?1")?;
        st.query_map([&subject], |r| Ok((cratarr_catalogue::catalogue::identity::Ref { source: r.get(0)?, kind: r.get(1)?, value: r.get(2)? }, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<rusqlite::Result<_>>()?
    };
    tx.execute("DELETE FROM \"references\" WHERE subject = ?1", [&subject])?;
    for (r, how, at, confirmed) in &refs {
        match put_reference(tx, &target, r, how, *at, false)? {
            Put::Kept(_) => {}
            refused => anyhow::bail!("{} cannot take {} from {subject} ({refused:?})", target, named(&subject, r)),
        }
        if *confirmed {
            tx.execute("UPDATE \"references\" SET confirmed = 1 WHERE subject = ?1 AND source = ?2 AND kind = ?3 AND value = ?4", params![target, r.source, r.kind, r.value])?;
        }
    }
    // One list per reference (VR41, FA16; OQ-VR-5 (b)): each moves; where both hold one reference's, the later `at` stays, whichever
    // way the merge runs. Two releases' lists of one source are two rows, both kept. The facts move the same way.
    tx.execute(
        "INSERT INTO reference_tracks (record, source, kind, value, tracks, at) SELECT ?2, source, kind, value, tracks, at FROM reference_tracks WHERE record = ?1 AND true
         ON CONFLICT (record, source, kind, value) DO UPDATE SET tracks = excluded.tracks, at = excluded.at WHERE excluded.at > reference_tracks.at",
        params![from, into],
    )?;
    tx.execute("DELETE FROM reference_tracks WHERE record = ?1", [from])?;
    super::facts::merge_in(tx, from, into)?;
    super::credits::merge_in(tx, from, into)?;
    // Its kept cover: the later pick stays, the other a candidate (T-COU-20).
    super::covers::merge_in(tx, from, into)?;
    // What was placed for it, and the edition it was linked to, follow it (WM.9 (b)).
    {
        // SE2: what was placed is the catalogue's.
        let _catalogue = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        tx.execute("UPDATE placements SET record = ?2 WHERE record = ?1", params![from, into])?;
    }
    tx.execute("UPDATE edition_links SET of = ?2 WHERE of = ?1", params![from, into])?;
    tx.execute("DELETE FROM edition_links WHERE record = ?1 OR record = of", [from])?;
    // A hand's pick alone is carried (VR10, M7): a count 0.17 worked out never becomes `into`'s.
    tx.execute(
        "UPDATE records SET
           counting_ref = CASE WHEN counted_by_hand = 0 AND (SELECT counted_by_hand FROM records WHERE id = ?1) = 1
                               THEN (SELECT counting_ref FROM records WHERE id = ?1) ELSE counting_ref END,
           counting = CASE WHEN counted_by_hand = 0 AND (SELECT counted_by_hand FROM records WHERE id = ?1) = 1
                           THEN (SELECT counting FROM records WHERE id = ?1) ELSE counting END,
           counted_by_hand = max(counted_by_hand, (SELECT counted_by_hand FROM records WHERE id = ?1)),
           checked_by_hand = max(checked_by_hand, (SELECT checked_by_hand FROM records WHERE id = ?1)),
           title = COALESCE(title, (SELECT title FROM records WHERE id = ?1)), artist = COALESCE(artist, (SELECT artist FROM records WHERE id = ?1)),
           year = COALESCE(year, (SELECT year FROM records WHERE id = ?1)), kind = COALESCE(kind, (SELECT kind FROM records WHERE id = ?1)),
           released = COALESCE(released, (SELECT released FROM records WHERE id = ?1)), genres = COALESCE(genres, (SELECT genres FROM records WHERE id = ?1)),
           cover = COALESCE(cover, (SELECT cover FROM records WHERE id = ?1))
         WHERE id = ?2",
        params![from, into],
    )?;
    let after: i64 = tx.query_row("SELECT COALESCE(max(position) + 1, 0) FROM record_artists WHERE record = ?1", [into], |r| r.get(0))?;
    tx.execute("INSERT OR IGNORE INTO record_artists (record, artist, position, how) SELECT ?2, artist, position + ?3, how FROM record_artists WHERE record = ?1", params![from, into, after])?;
    tx.execute("DELETE FROM record_artists WHERE record = ?1", [from])?;
    crate::records::mains_changed(tx, from)?;
    crate::records::mains_changed(tx, into)?;
    tx.execute("INSERT OR IGNORE INTO record_labels (record, label, catno, how) SELECT ?2, label, catno, how FROM record_labels WHERE record = ?1", params![from, into])?;
    tx.execute("DELETE FROM record_labels WHERE record = ?1", [from])?;
    tx.execute("UPDATE records SET merged_into = ?2 WHERE id = ?1 OR merged_into = ?1", params![from, into])?;
    Ok(())
}

/// SCENARIOS-DC3 MATCH.13 (the owner, 2026-11-22): a record not had and the record had of one MusicBrainz release group are one record,
/// at once, in the caller's transaction: where `record` is had, every live record not had holding one of its release groups merges
/// into it (`merge_records_in`: the had record keeps its id, the other's references, lists, credits and placements follow; the user
/// data follows the merge as it is logged); where `record` is not had and one had record holds one of its release groups, it merges
/// into that one. Never two had records (F11.1's `join_had` is the files' way), never where two release groups or two masters say
/// two (0100, `artist_rows::two_albums`), never by a name (only a release group both hold), never a record the hand set (a hand reference or a
/// hand credit). A merge its references refuse is left undone, said in the log. The record `record` is now.
pub(crate) fn join_not_had_in(tx: &Connection, record: i64) -> Result<i64> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let Some(record) = crate::records::merged_end(tx, record)? else { return Ok(record) };
    let groups = |r: i64| -> Result<Vec<String>> {
        Ok(refs_in(tx, &ids::record(r))?.into_iter().filter(|(s, k, _)| s == "musicbrainz" && k == "release-group").map(|(.., v)| v).collect())
    };
    // The live records holding one of these groups, each once, as merged now.
    let holders = |of: &[String]| -> Result<Vec<i64>> {
        let mut out: Vec<i64> = Vec::new();
        for g in of {
            for subject in subjects_in(tx, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", g))? {
                if let Some(r) = ids::record_number(&subject).map(|r| crate::records::merged_end(tx, r)).transpose()?.flatten()
                    && r != record
                    && !out.contains(&r)
                    && !retired(tx, &ids::record(r))?
                {
                    out.push(r);
                }
            }
        }
        Ok(out)
    };
    let by_hand = |r: i64| -> Result<bool> {
        Ok(tx
            .prepare_cached("SELECT EXISTS (SELECT 1 FROM \"references\" WHERE subject = ?1 AND how = 'hand') OR EXISTS (SELECT 1 FROM record_credit_hand WHERE record = ?2)")?
            .query_row(params![ids::record(r), r], |row| row.get(0))?)
    };
    let one = |from: i64, into: i64| -> Result<bool> {
        if by_hand(from)? || cratarr_domain::artist_rows::two_albums(&refs_in(tx, &ids::record(into))?, &refs_in(tx, &ids::record(from))?) {
            return Ok(false);
        }
        tx.execute_batch("SAVEPOINT match13")?;
        match merge_records_in(tx, from, into) {
            Ok(()) => {
                tx.execute_batch("RELEASE match13")?;
                Ok(true)
            }
            Err(e) => {
                tx.execute_batch("ROLLBACK TO match13; RELEASE match13")?;
                tracing::info!(target: "library", from, into, reason = %format!("{e:#}"), "a record not had of a had record's release group: not joined");
                Ok(false)
            }
        }
    };
    let mine = groups(record)?;
    if mine.is_empty() {
        return Ok(record);
    }
    if had(tx, record)? {
        for other in holders(&mine)? {
            if !had(tx, other)? {
                one(other, record)?;
            }
        }
        return Ok(record);
    }
    let had_ones: Vec<i64> = holders(&mine)?.into_iter().filter(|r| had(tx, *r).unwrap_or(false)).collect();
    if let [into] = had_ones.as_slice()
        && one(record, *into)?
    {
        return Ok(*into);
    }
    Ok(record)
}

/// The kinds a source gives to one subject alone (G1): what `references_one` holds unique.
const ONE_SUBJECT: [&str; 4] = ["release", "album", "artist", "label"];

pub use cratarr_catalogue::catalogue::identity::Ref;

/// What is kept beside a reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceRow {
    /// When it was first found.
    pub at: i64,
    /// `files`, `link`, `search` or `hand`.
    pub how: String,
    pub confirmed: bool,
    /// An artist's or a label's listing at this source, read last.
    pub read_at: Option<i64>,
}

/// A file of a record as `Catalogue::went_of` reads it (U7, T8): its catalogue folder, and when it came there, went (`gone_at`), or
/// went into a trash (its token's time); for a track retired since, where its last file lay and when that went, as kept then; for a
/// record retired as its tracks moved on to other records (RF4), each folder their files lay in, gone when they moved on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Went {
    pub folder: FolderKey,
    pub came: Option<i64>,
    pub gone: Option<i64>,
    pub trashed: Option<i64>,
}

/// A record as requests and lists read it (`Catalogue::requested`, R16; `Catalogue::missing_of`, C53a): its row, its MusicBrainz
/// release groups (in value order), its Bandcamp album page, every reference it holds, and the record that holds its files where
/// it is had (R13).
#[derive(Debug, Clone, PartialEq)]
pub struct Requested {
    pub row: RecordRow,
    pub groups: Vec<String>,
    pub bandcamp: Option<String>,
    /// (source, kind, value).
    pub refs: Vec<(String, String, String)>,
    pub holder: Option<i64>,
    /// Read for requests alone (`Catalogue::requested`, W4): what its holder holds of it, as `holding_in` gives it.
    pub copies: Vec<(i64, usize)>,
    pub present: usize,
    pub list: Option<usize>,
    /// Read for requests alone: its credited artists' names, in order (Soulseek's and Lidarr's rungs, F54.4 (5)).
    pub artists: Vec<String>,
}

/// What references name here (`Catalogue::by_reference`, C57): a record never by a name; for a row no record holds, the had record
/// its names point at (Z6), for display alone.
#[derive(Debug, Clone, Default)]
pub struct ByReference {
    /// Each album reference's record as merged now, in their order; none where no record holds it.
    pub records: Vec<Option<i64>>,
    /// Those records, read as the lists read them, by id.
    pub read: std::collections::HashMap<i64, Requested>,
    /// Each artist reference's artist, and whether the library has albums by them, in their order; none where no artist holds it.
    pub artists: Vec<Option<(i64, bool)>>,
    /// Each album reference no record holds: the live had record holding it through its names (`held_by_names_in`, Z6), in their
    /// order; none where a record holds it, or its names hold nothing.
    pub named: Vec<Option<i64>>,
}

/// A record as it stands, had or not.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordRow {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub year: Option<i32>,
    pub kind: Option<String>,
    /// Its first release date as a source writes it, for a record not had: no file says it.
    pub released: Option<String>,
    pub genres: Vec<String>,
    /// A picture's address where no reference makes one.
    pub cover: Option<String>,
    /// The source whose tracklist counts, and whether that was chosen by hand.
    pub counting: Option<String>,
    pub counted_by_hand: bool,
    /// 0.14's "Checked by hand": its own facts are its reference.
    pub checked_by_hand: bool,
    /// The record it became where two proved one (G3); C47 follows it.
    pub merged_into: Option<i64>,
    pub retired_at: Option<i64>,
    /// Whether a track of it is there: a record not had has none.
    pub had: bool,
}

/// Genres as a column holds them: one string, joined by U+001F, as the tags' several values are.
const GENRES_APART: char = '\u{1f}';

/// How sure a way of finding a reference is: found again a surer way, the way is kept.
fn sureness(how: &str) -> u8 {
    match how {
        "hand" => 3,
        "files" => 2,
        // A release read through a group or master that is no guess, and a group a request was asked with by its id: no name
        // search (VR8, H1, RV-2).
        "link" | "group" | "asked" => 1,
        _ => 0,
    }
}

/// A record's row as `records` holds it: what `row_of` reads, in its order.
const RECORD_COLUMNS: &str = "id, COALESCE(title, ''), COALESCE(artist, ''), year, kind, released, genres, cover, counting, counted_by_hand, checked_by_hand, merged_into, retired_at,
   EXISTS (SELECT 1 FROM tracks t WHERE t.record = records.id AND t.retired_at IS NULL AND (EXISTS (SELECT 1 FROM files f WHERE f.track = t.id AND f.folder >= 0 AND f.gone_at IS NULL AND f.trashed IS NULL) OR NOT EXISTS (SELECT 1 FROM files f WHERE f.track = t.id)))";

fn row_of(r: &rusqlite::Row) -> rusqlite::Result<RecordRow> {
    let genres: Option<String> = r.get(6)?;
    Ok(RecordRow {
        id: r.get(0)?,
        title: r.get(1)?,
        artist: r.get(2)?,
        year: r.get(3)?,
        kind: r.get(4)?,
        released: r.get(5)?,
        genres: genres.map(|g| g.split(GENRES_APART).filter(|g| !g.is_empty()).map(str::to_string).collect()).unwrap_or_default(),
        cover: r.get(7)?,
        counting: r.get(8)?,
        counted_by_hand: r.get(9)?,
        checked_by_hand: r.get(10)?,
        merged_into: r.get(11)?,
        retired_at: r.get(12)?,
        had: r.get(13)?,
    })
}

pub(super) fn record_in(db: &Connection, id: i64) -> Result<Option<RecordRow>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    Ok(db.prepare_cached(&format!("SELECT {RECORD_COLUMNS} FROM records WHERE id = ?1"))?.query_row([id], row_of).optional()?)
}

/// A MusicBrainz id's shape: what a tag must hold to name a release.
pub fn is_mbid(id: &str) -> bool {
    id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// What a record's files name at MusicBrainz, of one kind (a release, a release group), each file by its first value: the
/// value most of them name, the lower where as many name two, folded to lower case; none where no file names one. The one
/// rule for what an album's files name: the record pass's (`files_named`, `files_references`), 0.17's step's, and the identity
/// an album is held by (`serve::library::album_copies`).
pub fn most_named<'a>(values: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for value in values {
        let value = value.trim().to_lowercase();
        if !value.is_empty() {
            *counts.entry(value).or_default() += 1;
        }
    }
    counts.into_iter().max_by(|(a, x), (b, y)| x.cmp(y).then(b.cmp(a))).map(|(value, _)| value)
}

/// Each record's copy that counts in a pass (`records[i]` is `albums[i]`'s): the first by kind, then the largest, then the first
/// listed, as `assign` keeps the record with (CR18). What its files name and credit is the record's: an Incoming copy nobody
/// has checked does not decide.
pub fn first_ranked<'a>(albums: &'a [cratarr_catalogue::catalogue_ext::served::AlbumCopy], records: &[Option<i64>]) -> std::collections::BTreeMap<i64, &'a cratarr_catalogue::catalogue_ext::served::AlbumCopy> {
    // A copy whose every file Cratarr placed, as placed, speaks for no one (T-COU-1): any other first.
    let key = |i: usize, a: &cratarr_catalogue::catalogue_ext::served::AlbumCopy| (!a.silent, a.rank, a.tracks.len(), std::cmp::Reverse(i));
    let mut first: std::collections::BTreeMap<i64, (usize, &cratarr_catalogue::catalogue_ext::served::AlbumCopy)> = std::collections::BTreeMap::new();
    for (i, (a, record)) in albums.iter().zip(records).enumerate() {
        let Some(record) = record else { continue };
        if first.get(record).is_none_or(|&(j, b)| key(i, a) > key(j, b)) {
            first.insert(*record, (i, a));
        }
    }
    first.into_iter().map(|(record, (_, a))| (record, a)).collect()
}

/// A record's MusicBrainz list once its files name another release than the one it was read for (R8, R17): gone, unless the count was chosen by
/// hand from it, and the count worked out again from the lists left and the files (`identity::counting`), unless chosen by
/// hand. With no files to hold a list against, nothing counts.
pub fn let_go_list(tx: &Connection, record: i64, files: &[cratarr_catalogue::catalogue::identity::Listed]) -> Result<()> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let (counting, by_hand): (Option<String>, bool) = tx.query_row("SELECT counting, counted_by_hand FROM records WHERE id = ?1", [record], |r| Ok((r.get(0)?, r.get(1)?)))?;
    if by_hand && counting.as_deref() == Some("musicbrainz") {
        return Ok(());
    }
    // The list of a release the record no longer holds goes (VR23 (c)); another release's stays while the record holds it, and a
    // list 0.17 kept unkeyed (its MusicBrainz list, read for the release the files named) goes with the files' change. Nothing is
    // counted (VR10).
    let _ = files;
    tx.execute(
        "DELETE FROM reference_tracks WHERE record = ?1 AND source = 'musicbrainz' AND (kind = '' OR (kind = 'release' AND NOT EXISTS
           (SELECT 1 FROM \"references\" r WHERE r.subject = 'al-' || ?1 AND r.source = 'musicbrainz' AND r.kind = 'release' AND r.value = reference_tracks.value)))",
        [record],
    )?;
    Ok(())
}

/// What the records of a pass name at MusicBrainz now, each by its first-ranked copy (`first_ranked`: its release and release
/// group, `most_named` of that copy's files), kept as their `files` references in the record pass's transaction: a release or a
/// release group they named before and name no more is let go of (a retag), a release with its list and count (`let_go_list`),
/// and one they name now kept. Those kept already are left as they are, so a pass over a library as it was writes nothing; one
/// a search found becomes the files'. In the records' order: where one release's files make two records (G1, a bonus track,
/// another master), the older record keeps the release and the newer only the group, until a certain match or a link pasted
/// says which it is.
pub fn files_references(tx: &Connection, albums: &[cratarr_catalogue::catalogue_ext::served::AlbumCopy], records: &[Option<i64>], at: i64) -> Result<()> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let first = first_ranked(albums, records);
    let named: Vec<(i64, &str, String)> = first
        .iter()
        .flat_map(|(record, a)| [("release", a.facts.release.clone()), ("release-group", a.group.clone())].into_iter().filter_map(move |(kind, v)| Some((*record, kind, v.filter(|v| is_mbid(v))?))))
        .collect();
    let now: std::collections::HashSet<(String, &str, &str)> = named.iter().map(|(record, kind, value)| (ids::record(*record), *kind, value.as_str())).collect();
    let held: Vec<(String, String, String)> = {
        let mut st = tx.prepare_cached("SELECT subject, kind, value FROM \"references\" WHERE source = 'musicbrainz' AND kind IN ('release', 'release-group') AND how = 'files'")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?
    };
    for (subject, kind, value) in &held {
        let Some((record, a)) = ids::record_number(subject).and_then(|record| Some((record, *first.get(&record)?))) else { continue };
        // Let go of on a retag only (R17, F8): the copy that counts names another of its kind. One that names none (the copy that
        // named it missing for a build, an untagged Incoming copy ranked first meanwhile) leaves it, and its list, as they are.
        let named_now = if kind == "release" { a.facts.release.as_deref() } else { a.group.as_deref() };
        let names_other = named_now.is_some_and(|v| is_mbid(v) && !v.eq_ignore_ascii_case(value));
        if names_other && !now.contains(&(subject.clone(), kind.as_str(), value.as_str())) {
            tx.prepare_cached("DELETE FROM \"references\" WHERE subject = ?1 AND source = 'musicbrainz' AND kind = ?2 AND value = ?3")?.execute(params![subject, kind, value])?;
            if kind == "release" {
                let_go_list(tx, record, &a.facts.tracks)?;
            }
        }
    }
    let known: std::collections::HashSet<(String, String, String)> = {
        let mut st = tx.prepare_cached("SELECT subject, kind, value FROM \"references\" WHERE source = 'musicbrainz' AND kind IN ('release', 'release-group') AND how IN ('files', 'hand')")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?
    };
    // RG3: what the files name of the records a row joined by its names alone, for `give_back_others_in` below.
    let joined: std::collections::HashSet<i64> = {
        let mut st = tx.prepare_cached("SELECT DISTINCT r.merged_into FROM joined_by_names j JOIN records r ON r.id = j.record WHERE r.merged_into IS NOT NULL")?;
        st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
    };
    let mut naming: std::collections::BTreeMap<i64, Vec<(String, String, String)>> = std::collections::BTreeMap::new();
    for (record, kind, value) in named.iter().filter(|(record, ..)| joined.contains(record)) {
        naming.entry(*record).or_default().push(("musicbrainz".to_string(), kind.to_string(), value.clone()));
    }
    let mut grouped: Vec<i64> = Vec::new();
    for (record, kind, value) in named {
        let subject = ids::record(record);
        if !known.contains(&(subject.clone(), kind.to_string(), value.clone())) {
            put_reference(tx, &subject, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", kind, &value), "files", at, false)?;
        }
        if kind == "release-group" {
            grouped.push(record);
        }
    }
    // MATCH.13: a record not had of a release group these files name is the had record's, at once.
    for record in grouped {
        join_not_had_in(tx, record)?;
    }
    // RG3 (PA3): where the files name a release or a release group, a row joined to the record by its names alone that names another
    // of that kind is given back: two release groups never sit on one record, and the album it is not reads missing again.
    for (record, named) in naming {
        give_back_others_in(tx, record, &named, at)?;
    }
    Ok(())
}

/// Who each album's files credit and what labels they name, kept for its record in the record pass's transaction (C46): the
/// album artists in order (`record_artists`), each artist's MusicBrainz id as a `files` reference where the files give one
/// id for each, and the labels with their catalogue numbers (`record_labels`). A record of several copies goes by its
/// first-ranked copy (`first_ranked`, R8). What a record holds already is left alone, so a pass over a library as it was writes
/// nothing; what its files say now takes the place of what they said before: its title and artist too (R14, F6), as a request's
/// record and the had rule read them.
#[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
pub fn record_credits(tx: &Connection, albums: &[cratarr_catalogue::catalogue_ext::served::AlbumCopy], records: &[Option<i64>], at: i64) -> Result<Vec<String>> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let first = first_ranked(albums, records);
    // WM.5 (b): a copy whose files name no album (none, or a site's stamp: the one tag rule) says nothing of its record's title,
    // and the next copy in the owner's order that names it speaks.
    let named_copies: Vec<Option<i64>> = albums.iter().zip(records).map(|(a, r)| r.filter(|_| !a.facts.title.is_empty())).collect();
    let titled = first_ranked(albums, &named_copies);
    // DC3a (NAMES.20, F54, CRED.25): each record's credit, worked out once from its deciding copy's files and its sources' credits.
    let mut credits: std::collections::BTreeMap<i64, cratarr_domain::credited::RecordCredit> = std::collections::BTreeMap::new();
    for (record, a) in &first {
        if !a.silent {
            credits.insert(*record, credit_of(tx, *record, a)?);
        }
    }
    // R1 (A2.1, A2.2): an artist the credit gives a MusicBrainz id for is the artist who holds it (`artist_of_files_id`); one it gives
    // none for, the first artist of the name (C55), as before. The names most credits pair with each id in this pass (R6).
    let mbid_of = |e: &cratarr_domain::credits::Entry| e.person.as_ref().filter(|p| p.source == "musicbrainz").map(|p| p.id.trim().to_lowercase()).filter(|id| is_mbid(id));
    let mut paired: std::collections::BTreeMap<String, std::collections::BTreeMap<String, usize>> = std::collections::BTreeMap::new();
    for c in credits.values() {
        for e in c.mains() {
            if let Some(id) = mbid_of(e) {
                *paired.entry(id).or_default().entry(e.name.clone()).or_default() += 1;
            }
        }
    }
    let names: std::collections::BTreeSet<String> = credits.values().flat_map(|c| c.mains().filter(|e| mbid_of(e).is_none()).map(|e| e.name.clone())).collect();
    let artists = super::artists::artists_in(tx, &names, at)?;
    let mut by_id: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    let mut apart: Vec<String> = Vec::new();
    // A2.4: a label is keyed by its bare name, and a files' value naming two labels is two.
    let label_names: std::collections::BTreeSet<String> = first.values().flat_map(|a| a.labels.iter().flat_map(|(l, _)| super::labels::apart(l))).collect();
    let labels = super::labels::labels_in(tx, &label_names, at)?;
    // The build's own rows (`files`) alone: a list's (`listing`, a merge's) are no build's to replace (R9).
    let held_artists = grouped(tx, "SELECT record, artist FROM record_artists WHERE how = 'files' ORDER BY record, position")?;
    let held_labels: std::collections::HashMap<i64, Vec<(i64, String)>> = {
        let mut st = tx.prepare("SELECT record, label, catno FROM record_labels WHERE how = 'files' ORDER BY record, label, catno")?;
        let mut out: std::collections::HashMap<i64, Vec<(i64, String)>> = std::collections::HashMap::new();
        for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))? {
            let (record, label, catno) = row?;
            out.entry(record).or_default().push((label, catno));
        }
        out
    };
    // The artists a credit went from here (Z10), noted at the end where it was their last.
    let mut uncredited: std::collections::BTreeSet<i64> = std::collections::BTreeSet::new();
    for (record, a) in first {
        // A copy of files Cratarr placed, as placed, alone: no source of its record's credits or labels (T-COU-1, COU.2).
        if a.silent {
            continue;
        }
        // Its names change on a retag only (R28, N11), as its list is let go of (R17): the copy that counts must rank at least as
        // high as the one that named it last (`named_rank`). A build without that copy (its library parked or out of reach, an
        // Incoming copy ranked first meanwhile) leaves them; a retag of it shows, as does a better copy (a Keep into Music).
        tx.prepare_cached(
            "UPDATE records SET title = ?2, artist = ?3, named_rank = ?4
             WHERE id = ?1 AND ?2 <> '' AND ?4 >= COALESCE(named_rank, 0) AND (title IS NOT ?2 OR artist IS NOT ?3 OR named_rank IS NOT ?4)",
        )?
        .execute(params![record, titled.get(&record).map_or("", |t| t.title.as_str()), a.artist, a.rank])?;
        let Some(credit) = credits.get(&record) else { continue };
        // Its main artists by id, each with the phrase printed after it (CRED.27), and the entries it prints that are no main artist:
        // its own featuring, the text a placeholder keeps whole (`record_credit_extra`).
        let mut ids: Vec<i64> = Vec::new();
        let mut phrases: Vec<Option<String>> = Vec::new();
        // NAMES.2 (T-NAMES-1): what the deciding copy's files call each, its key, and how many of them say it; and whether they pair
        // it with an id (MATCH.12: a record credited so is never offered a hand's change).
        let mut spelled: Vec<(String, String)> = Vec::new();
        let mut by_ids: Vec<bool> = Vec::new();
        for e in credit.mains() {
            let key = cratarr_domain::identity::artist_key(&e.name);
            let id = match mbid_of(e) {
                Some(mbid) => match by_id.get(&mbid) {
                    Some(artist) => Some(*artist),
                    None => {
                        let named = paired.get(&mbid).and_then(|names| names.iter().max_by(|(a, x), (b, y)| x.cmp(y).then(b.cmp(a)))).map_or(e.name.as_str(), |(n, _)| n.as_str());
                        let artist = artist_of_files_id(tx, &mbid, named, at, &mut apart)?;
                        by_id.insert(mbid.clone(), artist);
                        Some(artist)
                    }
                },
                // T-COU-2 (NAMES.25 (e)): the absence of an id is no evidence. A credit by id (a source's reference, the hand's) of an
                // artist of this name stays while the files name that name with no id (by its shown name, or by the spelling its files
                // credited it with: a renamed artist keeps its records, NAMES.6); else the first artist of the name (C55).
                None => {
                    let held: Option<i64> = tx
                        .prepare_cached(
                            "SELECT ra.artist FROM record_artists ra JOIN artists a ON a.id = ra.artist WHERE ra.record = ?1 AND (a.key = ?2 OR ra.spelled_key = ?2) ORDER BY ra.position LIMIT 1",
                        )?
                        .query_row(params![record, key], |r| r.get(0))
                        .optional()?;
                    held.or_else(|| artists.get(&key).copied())
                }
            };
            if let Some(id) = id
                && !ids.contains(&id)
            {
                ids.push(id);
                phrases.push(e.phrase.clone());
                spelled.push((e.name.clone(), key));
                by_ids.push(mbid_of(e).is_some());
            }
        }
        let extras = extras_of(tx, credit, ids.len())?;
        tx.prepare_cached("UPDATE records SET credit_by = ?2 WHERE id = ?1 AND credit_by IS NOT ?2")?.execute(params![record, credit.by.join(",")])?;
        // MATCH.11, MATCH.12 (F2.9-hand): a record whose credit the hand set keeps the hand's mains, read before the files; what its files
        // credit is kept beside them for its Reset, and their own featuring follows the hand's main standing for the spelling it came
        // after (the extras rule: the pass writes them).
        if let Some(hand) = crate::credit_hand::hand_in(tx, record)? {
            let files: Vec<(i64, Option<String>, String, String, bool)> =
                ids.iter().zip(&phrases).zip(&spelled).zip(&by_ids).map(|(((a, p), (n, k)), b)| (*a, p.clone(), n.clone(), k.clone(), *b)).collect();
            crate::credit_hand::keep_files_credit(tx, record, &files)?;
            let followed: Vec<Extra> = extras
                .into_iter()
                .filter_map(|mut x| {
                    let key = &spelled.get(usize::try_from(x.after).ok()?)?.1;
                    x.after = hand.mains.iter().rposition(|m| &m.replaces == key)? as i64;
                    Some(x)
                })
                .collect();
            keep_extras(tx, record, &followed)?;
        } else {
            credit_files_in(tx, record, (&ids, &phrases, &spelled, &by_ids), &held_artists, &mut uncredited, a)?;
            keep_extras(tx, record, &extras)?;
        }
        let mut named: Vec<(i64, String)> = a
            .labels
            .iter()
            .flat_map(|(name, catno)| super::labels::apart(name).into_iter().map(move |n| (n, catno)))
            .filter_map(|(name, catno)| Some((*labels.get(&cratarr_domain::identity::bare_key(&name))?, catno.clone())))
            .collect();
        named.sort();
        named.dedup();
        for (label, _) in &named {
            tx.prepare_cached("DELETE FROM record_labels WHERE record = ?1 AND label = ?2 AND how = 'listing'")?.execute(params![record, label])?;
        }
        if held_labels.get(&record).map_or(&[][..], Vec::as_slice) != named.as_slice() {
            tx.prepare_cached("DELETE FROM record_labels WHERE record = ?1 AND how = 'files'")?.execute([record])?;
            for (label, catno) in &named {
                tx.prepare_cached("INSERT INTO record_labels (record, label, catno, how) VALUES (?1, ?2, ?3, 'files') ON CONFLICT (record, label, catno) DO UPDATE SET how = 'files'")?
                    .execute(params![record, label, catno])?;
            }
        }
    }
    for artist in uncredited {
        tx.prepare_cached(LAST_CREDIT_WENT)?.execute(params![artist, at])?;
    }
    // NAMES.1: each artist's name from what names it now, its files' among them.
    super::artists::names_again(tx)?;
    Ok(apart)
}

/// An entry a record's credit prints that is no main artist (`record_credit_extra`), the record pass's alone: its own featuring (a
/// single's "A feat. B": an artist here by the id it is credited by, else the one live artist of its name, else a Listed name with
/// its source's id, `source:id`), or the text a placeholder keeps whole (`printed`: the whole credit prints as it, T-DC3-31). Each
/// after the main artist at position `after`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extra {
    pub after: i64,
    pub role: String,
    pub artist: Option<ArtistId>,
    pub name: String,
    pub reference: Option<String>,
    pub phrase: Option<String>,
}

/// A record's credit worked out (`cratarr_domain::credited`, NAMES.20): its deciding copy's files (a copy made apart from files: its
/// album artists as given) and the credits its sources kept for the record's releases (CRED.24's lists, a guess's never).
fn credit_of(tx: &Connection, record: i64, a: &cratarr_catalogue::catalogue_ext::served::AlbumCopy) -> Result<cratarr_domain::credited::RecordCredit> {
    use cratarr_domain::credited::{FilesCredit, RecordSaid, credited_artists};
    let (album, tracks) = if a.album_credit.is_none() && a.track_credits.is_empty() {
        let line = if a.artist.trim().is_empty() { cratarr_rules::names::credit_text(&a.artists.iter().map(|n| (n.as_str(), None)).collect::<Vec<_>>()) } else { a.artist.clone() };
        (Some(FilesCredit { line, names: a.artists.clone(), ids: a.artist_ids.clone(), title: None }), Vec::new())
    } else {
        (a.album_credit.clone(), a.track_credits.clone())
    };
    Ok(credited_artists(&RecordSaid { album, tracks, sources: release_credits(tx, record)?, whole: a.keep.clone() }))
}

/// Each source's credit of a record's release as an ordered list (CRED.24): the rows a source kept on every track with the words
/// `artist` and `featuring`, a guess's never; the sources in the order asked.
fn release_credits(tx: &Connection, record: i64) -> Result<Vec<cratarr_domain::credited::SourceCredit>> {
    use cratarr_domain::credits::{Entry, ListRole, Listed};
    let mut by: std::collections::BTreeMap<(usize, String, String), Vec<Entry>> = std::collections::BTreeMap::new();
    for k in super::credits::credits_in(tx, record)? {
        if k.guess || !k.row.track.is_empty() || !matches!(k.row.word.as_str(), "artist" | "featuring") {
            continue;
        }
        let role = if k.row.word == "featuring" { ListRole::Featuring } else { ListRole::Main };
        let person = k.row.person.clone().map(|id| Listed { source: k.source.clone(), id });
        by.entry((cratarr_domain::facts::asked_at(&k.source), k.source.clone(), k.of.clone())).or_default().push(Entry { name: k.row.name, person, role, phrase: k.row.phrase });
    }
    Ok(by.into_iter().map(|((_, source, _), entries)| cratarr_domain::credited::SourceCredit { source, entries }).collect())
}

/// A record's mains as its files credit them, in the record pass's transaction (`record_credits`), where the hand set none: `ids` in
/// order with their phrases, what the files call each and whether they pair it with an id; `held` the files' rows before. Each
/// artist a credit went from is noted in `uncredited`.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
fn credit_files_in(
    tx: &Connection,
    record: i64,
    (ids, phrases, spelled, by_ids): (&[i64], &[Option<String>], &[(String, String)], &[bool]),
    held: &std::collections::HashMap<i64, Vec<i64>>,
    uncredited: &mut std::collections::BTreeSet<i64>,
    a: &cratarr_catalogue::catalogue_ext::served::AlbumCopy,
) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    // Credited as its files say once it holds them (R17, F7): the artists a listing credited it (a request's names, a
    // discography's) give way wherever the files credit one; a listing's row of a label gives way to the files' own row of
    // that label. A label the files do not name stays, as a merge brought it (R9).
    if !ids.is_empty() {
        let mut gone = tx.prepare_cached("DELETE FROM record_artists WHERE record = ?1 AND how = 'listing' RETURNING artist")?;
        for artist in gone.query_map([record], |r| r.get::<_, i64>(0))? {
            uncredited.insert(artist?);
        }
    }
    if held.get(&record).map_or(&[][..], Vec::as_slice) != ids {
        tx.prepare_cached("DELETE FROM record_artists WHERE record = ?1 AND how = 'files'")?.execute([record])?;
        uncredited.extend(held.get(&record).into_iter().flatten());
        for (position, (artist, phrase)) in ids.iter().zip(phrases).enumerate() {
            tx.prepare_cached(
                "INSERT INTO record_artists (record, artist, position, how, phrase) VALUES (?1, ?2, ?3, 'files', ?4)
                 ON CONFLICT (record, artist) DO UPDATE SET position = excluded.position, how = 'files', phrase = excluded.phrase",
            )?
            .execute(params![record, artist, position as i64, phrase])?;
        }
    } else {
        for (artist, phrase) in ids.iter().zip(phrases) {
            tx.prepare_cached("UPDATE record_artists SET phrase = ?3 WHERE record = ?1 AND artist = ?2 AND phrase IS NOT ?3")?.execute(params![record, artist, phrase])?;
        }
    }
    // What its files call each artist (NAMES.2), kept beside the credit, whichever way it was written; and whether they pair it
    // with an id (MATCH.12).
    for ((artist, (name, key)), by_id) in ids.iter().zip(spelled).zip(by_ids) {
        tx.prepare_cached(
            "UPDATE record_artists SET spelled = ?3, spelled_key = ?4, files = ?5, folder = ?6, rank = ?7, by_id = ?8 WHERE record = ?1 AND artist = ?2
             AND (spelled IS NOT ?3 OR spelled_key IS NOT ?4 OR files IS NOT ?5 OR folder IS NOT ?6 OR rank IS NOT ?7 OR by_id IS NOT ?8)",
        )?
        .execute(params![record, artist, name, key, a.tracks.len() as i64, a.folder.number(), i64::from(a.rank), i64::from(*by_id)])?;
    }
    Ok(())
}

/// The entries a record's worked-out credit prints that are no main artist, each after the main artist it follows (`mains`: how
/// many it holds).
fn extras_of(tx: &Connection, credit: &cratarr_domain::credited::RecordCredit, mains: usize) -> Result<Vec<Extra>> {
    let mut out = Vec::new();
    let mut seen = 0i64;
    let last = mains.saturating_sub(1) as i64;
    for e in &credit.entries {
        if e.role == cratarr_domain::credits::ListRole::Main {
            seen += 1;
            continue;
        }
        // T-CRED-4: the artist here who holds its id; else the one live artist of its name (never one among namesakes); else Listed.
        let held = match &e.person {
            Some(p) => subjects_in(tx, &cratarr_catalogue::catalogue::identity::Ref::new(&p.source, "artist", &p.id))?.iter().find_map(|s| ids::artist_number(s)),
            None => None,
        };
        let artist = match held {
            Some(a) => Some(a),
            None => one_live_artist_in(tx, &e.name)?,
        };
        out.push(Extra {
            after: (seen - 1).clamp(0, last),
            role: "featuring".into(),
            artist: artist.map(ArtistId::from_raw),
            name: e.name.clone(),
            reference: e.person.as_ref().map(|p| format!("{}:{}", p.source, p.id)),
            phrase: e.phrase.clone(),
        });
    }
    if let Some(text) = &credit.text {
        out.push(Extra { after: 0, role: "printed".into(), artist: None, name: text.clone(), reference: None, phrase: None });
    }
    Ok(out)
}

/// A record's extras as kept, in order.
pub(super) fn extras_in(tx: &Connection, record: i64) -> Result<Vec<Extra>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut st = tx.prepare_cached("SELECT after, role, artist, name, ref, phrase FROM record_credit_extra WHERE record = ?1 ORDER BY n")?;
    let rows = st.query_map([record], |r| Ok(Extra { after: r.get(0)?, role: r.get(1)?, artist: r.get::<_, Option<i64>>(2)?.map(ArtistId::from_raw), name: r.get(3)?, reference: r.get(4)?, phrase: r.get(5)? }))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Its extras written where they differ, so a pass over a record as it was writes nothing.
fn keep_extras(tx: &Connection, record: i64, extras: &[Extra]) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    if extras_in(tx, record)? == extras {
        return Ok(());
    }
    tx.prepare_cached("DELETE FROM record_credit_extra WHERE record = ?1")?.execute([record])?;
    for (n, x) in extras.iter().enumerate() {
        tx.prepare_cached("INSERT INTO record_credit_extra (record, n, after, role, artist, name, ref, phrase) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)")?
            .execute(params![record, n as i64, x.after, x.role, x.artist.map(ArtistId::number), x.name, x.reference, x.phrase])?;
    }
    Ok(())
}

/// An album's artists the files give a MusicBrainz id for, each with it (lower case), where they give as many ids as artists (R6's
/// pairing).

/// R1 (A2.1, A2.2): the artist an album artist the files give MusicBrainz id `id` for is, in the record pass's transaction: the artist
/// who holds it, however they came by it; else the one live artist of `name` (the name most files pair with it, R6) who holds no
/// MusicBrainz id, given it (`files`); else an artist of their own holding it, the name's next number (C55), listed in `apart` where
/// another of the name was there already (the first of a name is no artist apart). Never a second MusicBrainz id on one artist, and
/// never an id moved by a name.
fn artist_of_files_id(tx: &Connection, id: &str, name: &str, at: i64, apart: &mut Vec<String>) -> Result<i64> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let r = cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", id);
    for subject in subjects_in(tx, &r)? {
        if let Some(artist) = ids::artist_number(&subject)
            && tx.prepare_cached("SELECT 1 FROM artists WHERE id = ?1")?.exists([artist])?
        {
            // Theirs, now as their files' (surer than a search's).
            put_reference(tx, &subject, &r, "files", at, false)?;
            return Ok(artist);
        }
    }
    let key = cratarr_domain::identity::artist_key(name);
    let named: Vec<(i64, bool)> = tx
        .prepare_cached(
            "SELECT a.id, EXISTS (SELECT 1 FROM \"references\" f WHERE f.subject = 'ar-' || a.id AND f.source = 'musicbrainz' AND f.kind = 'artist')
             FROM artists a WHERE a.key = ?1 AND NOT EXISTS (SELECT 1 FROM forgotten g WHERE g.subject = 'ar-' || a.id) ORDER BY a.id",
        )?
        .query_map([&key], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let artist = match named.as_slice() {
        [(only, false)] => *only,
        [] => crate::artists::give_artist(tx, name, at)?,
        _ => {
            let made = crate::artists::give_artist(tx, name, at)?;
            apart.push(format!("{} {name}: musicbrainz {id}", ids::artist(made)));
            made
        }
    };
    put_reference(tx, &ids::artist(artist), &r, "files", at, false)?;
    Ok(artist)
}

/// A two-column query's second column by its first, in the query's order.
pub(super) fn grouped(tx: &Connection, sql: &str) -> Result<std::collections::HashMap<i64, Vec<i64>>> {
    let mut st = tx.prepare(sql)?;
    let mut out: std::collections::HashMap<i64, Vec<i64>> = std::collections::HashMap::new();
    for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (a, b) = row?;
        out.entry(a).or_default().push(b);
    }
    Ok(out)
}

/// What a reference write did: kept, with the subjects it was taken from (none, mostly); or refused, as another holds it
/// alone, or as a retired record holds no such reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Put {
    Kept(Vec<String>),
    Held,
    Retired,
}

impl Put {
    pub fn kept(&self) -> bool {
        matches!(self, Put::Kept(_))
    }
}

/// The Discogs masters a read names (`Catalogue::learn_from_read`): each kept for the release read, whatever the record; for a
/// record not had (`had_now` false), each as `master_read_in` takes it. The record the read is now. In the caller's transaction.
pub fn masters_read_in(tx: &Connection, mut record: i64, read: &cratarr_catalogue::catalogue::identity::Ref, also: &[cratarr_catalogue::catalogue::identity::Ref], had_now: bool, at: i64) -> Result<i64> {
    for m in also.iter().filter(|r| r.source == "discogs" && r.kind == "master") {
        if read.source == "discogs"
            && read.kind == "release"
            && let (Ok(release), Ok(master)) = (read.value.parse::<i64>(), m.value.parse::<i64>())
        {
            tx.prepare_cached("INSERT OR REPLACE INTO discogs_masters (release, master, at) VALUES (?1, ?2, ?3)")?.execute(params![release, master, at])?;
        }
        if !had_now {
            record = master_read_in(tx, record, m, at)?;
        }
    }
    Ok(record)
}

/// One Discogs master a read names, for a record not had: a record holding another master keeps it (said in the log); else the
/// newer of two records of the master joins the older, unless they hold two release groups (said), and the record holds the
/// master. The record the read is now. In the caller's transaction.
fn master_read_in(tx: &Connection, record: i64, m: &cratarr_catalogue::catalogue::identity::Ref, at: i64) -> Result<i64> {
    let mine = refs_in(tx, &ids::record(record))?;
    if let Some((.., held)) = mine.iter().find(|(s, k, v)| s == "discogs" && k == "master" && *v != m.value) {
        tracing::info!(target: "library", record, holds = %held, read = %m.value, "a record's Discogs release names another master than it holds: kept as it was");
        return Ok(record);
    }
    join_master_in(tx, record, &mine, m, at)
}

/// `master_read_in`'s join, the record holding no other master (`mine`, its references): the newer of two records of master `m`
/// joins the older, unless they hold two release groups (said in the log), and the record holds the master. The record the read
/// is now. In the caller's transaction.
fn join_master_in(tx: &Connection, record: i64, mine: &[(String, String, String)], m: &cratarr_catalogue::catalogue::identity::Ref, at: i64) -> Result<i64> {
    match master_record_in(tx, &m.value, record)? {
        Some(other) if cratarr_domain::artist_rows::two_albums(mine, &refs_in(tx, &ids::record(other))?) => {
            tracing::info!(target: "library", record, other, master = %m.value, "two records of one master hold two release groups: both as they are");
            Ok(record)
        }
        Some(other) => {
            let (older, newer) = (other.min(record), other.max(record));
            merge_records_in(tx, newer, older)?;
            put_reference(tx, &ids::record(older), m, "link", at, false)?;
            Ok(older)
        }
        None => {
            put_reference(tx, &ids::record(record), m, "link", at, false)?;
            Ok(record)
        }
    }
}

/// F14.5: the release's Bandcamp page (MusicBrainz's link), for a record not had: kept on the record; a record not had holding it
/// alone is this one, the newer into the older; a had record holding it keeps it (said in the log), nothing joined. The record the
/// read is now. In the caller's transaction.
pub fn pages_read_in(tx: &Connection, mut record: i64, also: &[cratarr_catalogue::catalogue::identity::Ref], at: i64) -> Result<i64> {
    for p in also.iter().filter(|r| r.source == "bandcamp" && r.kind == "album") {
        record = page_read_in(tx, record, p, at)?;
    }
    Ok(record)
}

/// One Bandcamp page of `pages_read_in`, as it says. The record the read is now. In the caller's transaction.
fn page_read_in(tx: &Connection, record: i64, p: &cratarr_catalogue::catalogue::identity::Ref, at: i64) -> Result<i64> {
    match page_holder_in(tx, p)? {
        None => {
            put_reference(tx, &ids::record(record), p, "link", at, false)?;
            Ok(record)
        }
        Some(h) if h == record => Ok(record),
        Some(h) => page_held_in(tx, record, h, p),
    }
}

/// The record holding Bandcamp page `p`, followed to where it was joined, if any holds it.
fn page_holder_in(tx: &Connection, p: &cratarr_catalogue::catalogue::identity::Ref) -> Result<Option<i64>> {
    Ok(subjects_in(tx, p)?.iter().filter_map(|s| ids::record_number(s)).find_map(|h| crate::records::merged_end(tx, h).ok().flatten()))
}

/// A page another record `h` holds (`page_read_in`): a had record keeps it, as does another album (each said in the log);
/// else the newer of the two joins the older. The record the read is now. In the caller's transaction.
fn page_held_in(tx: &Connection, record: i64, h: i64, p: &cratarr_catalogue::catalogue::identity::Ref) -> Result<i64> {
    if had(tx, h)? {
        tracing::info!(target: "library", record, holder = h, page = %p.value, "a release's Bandcamp page is a had record's: nothing joined");
        return Ok(record);
    }
    if cratarr_domain::artist_rows::two_albums(&refs_in(tx, &ids::record(record))?, &refs_in(tx, &ids::record(h))?) {
        tracing::info!(target: "library", record, holder = h, page = %p.value, "a release's Bandcamp page is another album's: nothing joined");
        return Ok(record);
    }
    let (older, newer) = (h.min(record), h.max(record));
    merge_records_in(tx, newer, older)?;
    Ok(older)
}

/// RLB.2 (b): the release's Discogs release (MusicBrainz's link), for a record not had: kept on it where it holds none and no other
/// record holds it; the same read reads it, its labels with its list. In the caller's transaction.
pub fn release_read_in(tx: &Connection, record: i64, also: &[cratarr_catalogue::catalogue::identity::Ref], at: i64) -> Result<()> {
    for d in also.iter().filter(|r| r.source == "discogs" && r.kind == "release") {
        let other = subjects_in(tx, d)?.iter().filter_map(|s| ids::record_number(s)).any(|h| crate::records::merged_end(tx, h).ok().flatten().is_some_and(|h| h != record));
        let holds = refs_in(tx, &ids::record(record))?.iter().any(|(s, k, _)| s == "discogs" && k == "release");
        if !other && !holds {
            put_reference(tx, &ids::record(record), d, "link", at, false)?;
        }
    }
    Ok(())
}

/// F18.2: a record not had credited by the release its page read, where nobody is credited on it yet: each of the release's artists,
/// in its order, the artist holding their reference; else (where the name may decide) the one live artist of the name holding none of
/// that source's ids, credited and given no id (M1: only the name says who they are, and an id goes by an id path alone, MusicBrainz's
/// link or its holder); else one made holding it (`artists::by_reference_in`, `link`). One credited keeps its credit; a credit the
/// release contradicts (an artist of it holding another id at that source) is said in the log, nothing moved. In the caller's
/// transaction.
pub fn credit_release_in(tx: &Connection, record: i64, artists: &[(cratarr_catalogue::catalogue::identity::Ref, String, bool)], at: i64) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let credited: Vec<i64> = tx.prepare_cached("SELECT artist FROM record_artists WHERE record = ?1 ORDER BY position")?.query_map([record], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    if !credited.is_empty() {
        for artist in credited {
            for (r, ..) in artists {
                let theirs: Vec<String> = tx
                    .prepare_cached("SELECT value FROM \"references\" WHERE subject = ?1 AND source = ?2 AND kind = 'artist'")?
                    .query_map(params![ids::artist(artist), r.source], |row| row.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
                if !theirs.is_empty() && !artists.iter().any(|(a, ..)| a.source == r.source && theirs.contains(&a.value)) {
                    tracing::info!(target: "library", record, artist, "a record's credit and the release its list was read from name two artists: kept as it is");
                }
            }
        }
        return Ok(());
    }
    for (position, (r, name, by_name)) in artists.iter().enumerate() {
        if name.trim().is_empty() {
            continue;
        }
        let artist = match super::artists::opening_in(tx, r, name.trim())? {
            super::artists::Opening::Held(artist) => artist,
            super::artists::Opening::Decides(only) if *by_name => only,
            _ => super::artists::by_reference_in(tx, r, name.trim(), "link", false, at)?,
        };
        if tx.prepare_cached("INSERT OR IGNORE INTO record_artists (record, artist, position, how) VALUES (?1, ?2, ?3, 'listing')")?.execute(params![record, artist, position as i64])? > 0 {
            crate::records::mains_changed(tx, record)?;
        }
    }
    Ok(())
}

/// Whether two artists are of one name (one key, C55: "Rone" and "Rone (2)"): a `search` id one holds never goes to the other by
/// a name match (A2.1.3). Not artists, never.
fn one_name(tx: &Connection, a: &str, b: &str) -> Result<bool> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let (Some(a), Some(b)) = (ids::artist_number(a), ids::artist_number(b)) else { return Ok(false) };
    Ok(tx.prepare_cached("SELECT 1 FROM artists x JOIN artists y ON y.key = x.key WHERE x.id = ?1 AND y.id = ?2")?.exists(params![a, b])?)
}

/// Whether a subject is a record retired or merged into another: it keeps its choices and its groups and masters, and holds no
/// release, album page, artist or label, which name what is there now.
pub fn retired(tx: &Connection, subject: &str) -> Result<bool> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let Some(id) = ids::record_number(subject) else { return Ok(false) };
    let gone: Option<bool> = tx.prepare_cached("SELECT retired_at IS NOT NULL OR merged_into IS NOT NULL FROM records WHERE id = ?1")?.query_row([id], |r| r.get(0)).optional()?;
    Ok(gone.unwrap_or(false))
}

/// `set_reference` in the caller's transaction, found at `at`. One a subject holds alone (a release, an album page, an artist, a
/// label): a retired record is given none, and one it held goes to whoever names it now; held by another, it is taken by hand,
/// or where `takes` (a certain match), and never from a hand by anything else: a link pasted names what it names. An artist's id
/// held by `search` alone, by an artist credited on no had record (one opened from Beyond, Z2, or from a card, G7), gives way to
/// the files', and to the monthly read's (`search`, T7) for an artist credited on a had record; the records that artist's lists
/// made (credited `listing`) go with it to the taker (U4): an artist with nothing of their own is merged into them, left with
/// nothing, and forgotten a day later (Z10).
pub fn put_reference(tx: &Connection, subject: &str, r: &cratarr_catalogue::catalogue::identity::Ref, how: &str, at: i64, takes: bool) -> Result<Put> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut taken = Vec::new();
    if ONE_SUBJECT.contains(&r.kind.as_str()) {
        if retired(tx, subject)? {
            return Ok(Put::Retired);
        }
        let holders: Vec<(String, String)> = {
            let mut st = tx.prepare_cached("SELECT subject, how FROM \"references\" WHERE source = ?1 AND kind = ?2 AND value = ?3 AND subject <> ?4 ORDER BY subject")?;
            st.query_map(params![r.source, r.kind, r.value, subject], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<rusqlite::Result<_>>()?
        };
        // Decided over every holder before any lets go: a refusal leaves each where it was, though the caller commits. (The
        // schema holds one holder, `references_one`; the rule stands without counting on it.)
        let mut giving = Vec::new();
        for (holder, held_how) in &holders {
            // The monthly read takes only for an artist with a had record (T7): two of a name with none never pass it back and forth.
            // RB10 (MATCH.7, T-DC3-16): a `search` id gives way only to the files and to MusicBrainz's monthly read; another source's
            // id found by a name search (Discogs', Bandcamp's) never takes one another artist holds, nor the records its list made.
            let gives_way = r.kind == "artist"
                && held_how == "search"
                && (how == "files" || (how == "search" && r.source == "musicbrainz" && !credited_on_none_had(tx, subject)? && !one_name(tx, subject, holder)?))
                && credited_on_none_had(tx, holder)?;
            if !retired(tx, holder)? && ((held_how == "hand" && how != "hand") || (!takes && how != "hand" && !gives_way)) {
                return Ok(Put::Held);
            }
            if gives_way {
                giving.push(holder.clone());
            }
        }
        for (holder, _) in holders {
            tx.prepare_cached("DELETE FROM \"references\" WHERE source = ?1 AND kind = ?2 AND value = ?3 AND subject = ?4")?.execute(params![r.source, r.kind, r.value, holder])?;
            // The records its lists made go with the id (U4): read by it, they are the taker's to list, and its page and Discover's
            // missing list show them. One the taker is credited on already keeps that credit alone.
            if giving.contains(&holder)
                && let (Some(from), Some(to)) = (ids::artist_number(&holder), ids::artist_number(subject))
            {
                // Re-keyed in place, positions kept: a record's extras may stay; one whose credit the taker held already loses a
                // main, and its extras with it.
                tx.prepare_cached("UPDATE OR IGNORE record_artists SET artist = ?2 WHERE artist = ?1 AND how = 'listing'")?.execute(params![from, to])?;
                let left: Vec<i64> =
                    tx.prepare_cached("DELETE FROM record_artists WHERE artist = ?1 AND how = 'listing' RETURNING record")?.query_map([from], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
                for record in left {
                    crate::records::mains_changed(tx, record)?;
                }
                tx.prepare_cached(LAST_CREDIT_WENT)?.execute(params![from, at])?;
            }
            taken.push(holder);
        }
    }
    let had: Option<String> = tx
        .prepare_cached("SELECT how FROM \"references\" WHERE source = ?1 AND kind = ?2 AND value = ?3 AND subject = ?4")?
        .query_row(params![r.source, r.kind, r.value, subject], |r| r.get(0))
        .optional()?;
    match had {
        None => {
            tx.prepare_cached("INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?.execute(params![subject, r.source, r.kind, r.value, at, how])?;
        }
        Some(was) if sureness(how) > sureness(&was) => {
            tx.prepare_cached("UPDATE \"references\" SET how = ?5 WHERE source = ?1 AND kind = ?2 AND value = ?3 AND subject = ?4")?.execute(params![r.source, r.kind, r.value, subject, how])?;
        }
        Some(_) => {}
    }
    Ok(Put::Kept(taken))
}

/// Every reference of `subject` only a search found let go of, whatever its source: how many.
pub fn let_go_hits(tx: &Connection, subject: &str) -> Result<usize> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    Ok(tx.execute("DELETE FROM \"references\" WHERE subject = ?1 AND how = 'search'", [subject])?)
}

/// Whether an artist (`ar-<n>`) is credited on no live record that holds live tracks (Z2): their id held by `search` alone gives
/// way to the files' (`put_reference`).
fn credited_on_none_had(tx: &Connection, subject: &str) -> Result<bool> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let Some(artist) = ids::artist_number(subject) else { return Ok(false) };
    let credited: bool = tx
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM record_artists a JOIN records r ON r.id = a.record WHERE a.artist = ?1 AND r.merged_into IS NULL AND r.retired_at IS NULL
               AND EXISTS (SELECT 1 FROM tracks t WHERE t.record = r.id AND t.retired_at IS NULL))",
        )?
        .query_row([artist], |row| row.get(0))?;
    Ok(!credited)
}

pub fn subjects_in(db: &Connection, r: &cratarr_catalogue::catalogue::identity::Ref) -> Result<Vec<String>> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut st = db.prepare_cached("SELECT subject FROM \"references\" WHERE source = ?1 AND kind = ?2 AND value = ?3 ORDER BY subject")?;
    let rows = st.query_map(params![r.source, r.kind, r.value], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The references that say two records are two where both hold one source's same kind with no value in common, whatever their
/// names say.
const IDENTIFYING: [(&str, &str); 5] = [("musicbrainz", "release-group"), ("musicbrainz", "release"), ("discogs", "master"), ("discogs", "release"), ("bandcamp", "album")];

/// Records by their folded artist and title, read once for all a caller asks after: the live ones, had or not (`holders_in`, Y1:
/// which are had it asks of the few it needs); the records not had, once a record pass (`wanted_record`).
pub type FoldedNames = Option<std::collections::HashMap<(String, String), Vec<i64>>>;

/// Ids as a query holds them: numbers alone, so the text is safe.
pub(super) fn id_list(ids: &[i64]) -> String {
    ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

/// Values as a query holds them, each quoted.
pub(super) fn quoted_list(values: impl IntoIterator<Item = String>) -> String {
    values.into_iter().map(|v| format!("'{}'", v.replace('\'', "''"))).collect::<Vec<_>>().join(",")
}

/// Which of these records are live and hold live tracks, in one query.
pub(super) fn live_had_of(db: &Connection, records: &[i64]) -> Result<std::collections::HashSet<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    if records.is_empty() {
        return Ok(std::collections::HashSet::new());
    }
    let sql = format!(
        "SELECT r.id FROM records r WHERE r.id IN ({}) AND r.merged_into IS NULL AND r.retired_at IS NULL
         AND EXISTS (SELECT 1 FROM tracks t WHERE t.record = r.id AND t.retired_at IS NULL AND (EXISTS (SELECT 1 FROM files f WHERE f.track = t.id AND f.folder >= 0 AND f.gone_at IS NULL AND f.trashed IS NULL) OR NOT EXISTS (SELECT 1 FROM files f WHERE f.track = t.id)))",
        id_list(records)
    );
    let mut st = db.prepare(&sql)?;
    let rows = st.query_map([], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// These records' references, by record, as (source, kind, value) in their order, in one query.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
pub(super) fn refs_of(db: &Connection, records: &[i64]) -> Result<std::collections::HashMap<i64, Vec<(String, String, String)>>> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut out: std::collections::HashMap<i64, Vec<(String, String, String)>> = std::collections::HashMap::new();
    if records.is_empty() {
        return Ok(out);
    }
    let sql = format!("SELECT subject, source, kind, value FROM \"references\" WHERE subject IN ({}) ORDER BY subject, source, kind, value", quoted_list(records.iter().map(|id| ids::record(*id))));
    let mut st = db.prepare(&sql)?;
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))? {
        let (subject, source, kind, value) = row?;
        if let Some(id) = ids::record_number(&subject) {
            out.entry(id).or_default().push((source, kind, value));
        }
    }
    Ok(out)
}

/// `Catalogue::requested` on the caller's connection.
pub(super) fn requested_in(db: &Connection, records: &[i64]) -> Result<std::collections::HashMap<i64, Requested>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut ends: Vec<(i64, i64)> = Vec::new();
    for &id in records {
        if let Some(end) = crate::records::merged_end(db, id)? {
            ends.push((id, end));
        }
    }
    let wanted: Vec<i64> = ends.iter().map(|(_, end)| *end).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let mut names = None;
    let mut by_id: std::collections::HashMap<i64, Requested> = read_records_in(db, &wanted, &mut names)?.into_iter().map(|q| (q.row.id, q)).collect();
    // What each holder holds of it (W4): partly, in Incoming alone, or whole in a library.
    for q in by_id.values_mut() {
        if let Some(holder) = q.holder {
            (q.copies, q.present, q.list) = holding_in(db, q.row.id, holder)?;
        }
    }
    // Its credited artists' names, in one query (F54.4 (5)).
    if !wanted.is_empty() {
        let mut st = db.prepare(&format!("SELECT ra.record, a.name FROM record_artists ra JOIN artists a ON a.id = ra.artist WHERE ra.record IN ({}) ORDER BY ra.record, ra.position", id_list(&wanted)))?;
        for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (record, name) = row?;
            if let Some(q) = by_id.get_mut(&record) {
                q.artists.push(name);
            }
        }
    }
    Ok(ends.into_iter().filter_map(|(id, end)| Some((id, by_id.get(&end)?.clone()))).collect())
}

/// `Catalogue::went_of` on the caller's connection: the holding's copies read their `went` by it too (`holding::copies_in`).
pub fn went_in(db: &Connection, records: &[i64]) -> Result<std::collections::HashMap<i64, Vec<Went>>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut out: std::collections::HashMap<i64, Vec<Went>> = std::collections::HashMap::new();
    if records.is_empty() {
        return Ok(out);
    }
    let ids = id_list(records);
    let mut st = db.prepare(&format!("SELECT t.record, f.folder, f.came, f.gone_at, f.trashed FROM files f JOIN tracks t ON t.id = f.track WHERE t.record IN ({ids})"))?;
    for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, Option<i64>>(3)?, r.get::<_, Option<String>>(4)?)))? {
        let (record, folder, came, gone, token) = row?;
        // A trash token begins with its time (`trash::token`).
        let trashed = token.map(|t| t.split('/').next().and_then(|t| t.parse().ok()).unwrap_or(0));
        out.entry(record).or_default().push(Went { folder: FolderKey::of_row(folder), came, gone, trashed });
    }
    let mut st = db.prepare(&format!(
        "SELECT record, was_folder, COALESCE(was_gone, retired_at) FROM tracks WHERE record IN ({ids}) AND retired_at IS NOT NULL AND was_folder IS NOT NULL"
    ))?;
    for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))? {
        let (record, folder, at) = row?;
        out.entry(record).or_default().push(Went { folder: FolderKey::of_row(folder), came: None, gone: Some(at), trashed: None });
    }
    let mut st = db.prepare(&format!(
        "SELECT r.id, j.value, r.was_gone FROM records r, json_each(r.was_folders) j WHERE r.id IN ({ids}) AND r.retired_at IS NOT NULL AND r.was_gone IS NOT NULL"
    ))?;
    for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))? {
        let (record, folder, at) = row?;
        out.entry(record).or_default().push(Went { folder: FolderKey::of_row(folder), came: None, gone: Some(at), trashed: None });
    }
    Ok(out)
}

/// Whether a record is live (neither merged nor retired) and holds live tracks.
pub fn live_had(db: &Connection, record: i64) -> Result<bool> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut st = db.prepare_cached(
        "SELECT r.merged_into IS NULL AND r.retired_at IS NULL AND EXISTS (SELECT 1 FROM tracks t WHERE t.record = r.id AND t.retired_at IS NULL AND (EXISTS (SELECT 1 FROM files f WHERE f.track = t.id AND f.folder >= 0 AND f.gone_at IS NULL AND f.trashed IS NULL) OR NOT EXISTS (SELECT 1 FROM files f WHERE f.track = t.id))) FROM records r WHERE r.id = ?1",
    )?;
    Ok(st.query_row([record], |r| r.get(0)).optional()?.unwrap_or(false))
}

/// A subject's references: (source, kind, value).
pub fn refs_in(db: &Connection, subject: &str) -> Result<Vec<(String, String, String)>> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut st = db.prepare_cached("SELECT source, kind, value FROM \"references\" WHERE subject = ?1")?;
    let rows = st.query_map([subject], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Whether two records' references say they are two (`IDENTIFYING`): both hold one source's same kind, with no value in common.
pub fn contradicts(mine: &[(String, String, String)], theirs: &[(String, String, String)]) -> bool {
    IDENTIFYING.iter().any(|(source, kind)| differ(mine, theirs, source, kind))
}

/// Whether both hold references of `source`'s `kind`, with no value in common.
fn differ(mine: &[(String, String, String)], theirs: &[(String, String, String)], source: &str, kind: &str) -> bool {
    fn values<'r>(refs: &'r [(String, String, String)], source: &str, kind: &str) -> Vec<&'r str> {
        refs.iter().filter(|(s, k, _)| s == source && k == kind).map(|(.., v)| v.as_str()).collect()
    }
    let (a, b) = (values(mine, source, kind), values(theirs, source, kind));
    !a.is_empty() && !b.is_empty() && !a.iter().any(|v| b.contains(v))
}

/// Whether a record of a name is an album of it as `albums_of` counts them (V3): had, or holding a MusicBrainz release or release
/// group. One not had holding neither (a Bandcamp or Discogs list's, a request's, a clash's) is none of its own: nothing tells it
/// apart from the others of its name, so it is never what makes a name several albums. Pure.
fn an_album(refs: &[(String, String, String)], had: bool) -> bool {
    had || refs.iter().any(|(s, k, _)| s == "musicbrainz" && (k == "release-group" || k == "release"))
}

/// RG1 (the owner, 2026-11-18: "When the type agrees"): whether a title `mine` may name the had record titled `theirs`, of the class
/// `class` (`classes_of`: the type its album was built with, a type set by hand among them, else the release type rule's): the words of
/// a type the two titles hold ("EP", "LP": `identity::type_named`) the same, or each that one holds and the other does not agreeing
/// with that class, "EP" an EP's or a single's, "LP" an album's. "Kite EP" names an EP "Kite", never an album "Kite"; "Kite LP" an album
/// "Kite", never an EP. Between records not had the words are left out alone (`identity::title_key`). Pure.
pub fn type_agrees(mine: &str, theirs: &str, class: Class) -> bool {
    let words = |t: &str| -> std::collections::BTreeSet<&'static str> { t.split(|c: char| !c.is_alphanumeric()).filter_map(cratarr_domain::identity::type_named).collect() };
    words(mine).symmetric_difference(&words(theirs)).all(|w| match *w {
        "ep" => matches!(class, Class::Ep | Class::Single),
        _ => class == Class::Album,
    })
}

/// What a record is as the had rule counts the albums of its name (U2, T10; RF1: one class for "had"). A had record is what its
/// album was built as; a record not had, what its list says, of the owner's rule only an album kind set apart from a single.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// A had record by the type its album was built with (RF1, `records.typed`: set by hand, an incomplete album's whole release, the
    /// rule), else, until a build typed it, by its own files with the rule (T10, `library::type_by_files`): a single.
    Single,
    /// The same, an EP.
    Ep,
    /// The same, any other type: an album, a broadcast.
    Album,
    /// A had record no build typed whose files the rule cannot place (a short one whose lengths are not read): of the class asked,
    /// either where the name holds an album of the other class too (`Albums::unsure`).
    Unknown,
    /// A record not had of kind album: set apart from a single by the rule.
    SaidAlbum,
    /// A record not had of kind single: one song in versions, an EP at most (the rule's point 5), so a single's or an EP's.
    SaidSingle,
    /// A record not had of no kind (a list that says none, a request's), of kind EP (MusicBrainz's EP covers a 2-track 12") or of
    /// any other: of either class.
    Either,
}

impl Class {
    /// A had record's, by the type its album was built with.
    pub fn built(kind: &str) -> Self {
        match kind.trim().to_ascii_lowercase().as_str() {
            "single" => Self::Single,
            "ep" => Self::Ep,
            _ => Self::Album,
        }
    }

    /// A record not had, by the kind its list says.
    pub fn said(kind: Option<&str>) -> Self {
        match kind.map(|k| k.trim().to_ascii_lowercase()).as_deref() {
            Some("album") => Self::SaidAlbum,
            Some("single") => Self::SaidSingle,
            _ => Self::Either,
        }
    }

    /// Its kind class (U2): a single's or not; none where it may be either.
    pub fn single(self) -> Option<bool> {
        match self {
            Self::Single | Self::SaidSingle => Some(true),
            Self::Ep | Self::Album | Self::SaidAlbum => Some(false),
            Self::Unknown | Self::Either => None,
        }
    }

    /// The kind classes a record not had of this class is held in by its names (RF1), in order: an album kind an album's alone; a
    /// single kind a single's, then an EP's (point 5); any other an album's, then a single's.
    fn asked(self) -> &'static [bool] {
        match self {
            Self::SaidAlbum => &[false],
            Self::SaidSingle => &[true, false],
            _ => &[false, true],
        }
    }

    /// Whether a record not had of this class may be held by a had one of class `holder`: a single kind never by an album (point 5:
    /// a Single said is an EP at most, however long).
    fn admits(self, holder: Class) -> bool {
        !(self == Self::SaidSingle && holder == Self::Album)
    }
}

/// A record as `albums_of` counts it: its id, its references, whether it is had, and its class (`classes_of`).
pub(super) type Counted<'r> = (i64, &'r [(String, String, String)], bool, Class);

/// The albums of one name as a record of one kind class counts them (`albums_of`).
#[derive(Debug, Default, PartialEq)]
pub(super) struct Albums {
    /// Each album's records.
    pub(super) of: Vec<Vec<i64>>,
    /// Which of them (by place in `of`) say no kind where the name holds an album of the other class too: either class's, so
    /// each counts as two (`apart`).
    pub(super) unsure: Vec<usize>,
}

impl Albums {
    /// How many albums of the name are not `r`'s own, one that may be of either class as two. No record's id is 0: `apart(0)`
    /// counts them all.
    pub(super) fn apart(&self, r: i64) -> usize {
        self.of.iter().enumerate().filter(|(_, a)| !a.contains(&r)).map(|(i, _)| if self.unsure.contains(&i) { 2 } else { 1 }).sum()
    }

    /// The records of `h`'s album; none where `h` is in none (another class's, or no album of its own).
    fn with(&self, h: i64) -> &[i64] {
        self.of.iter().find(|a| a.contains(&h)).map_or(&[], Vec::as_slice)
    }
}

/// Records of one name as albums (X8, X9, V3, U2), as a record of the kind class `single` counts them:
/// - records holding one MusicBrainz release group or release are one album, its copies or editions; a had record holding
///   neither, one of its own (Y1: two untagged copies are two albums); one not had holding neither (a Bandcamp or Discogs list's,
///   a request's) none of its own (`an_album`, V3), left out;
/// - of one kind class (U2): an album its records' classes say is a single is no other album of an album's name, nor an album a
///   single's. A had record is what its album was built as (RF1, `classes_of`); a record not had of no kind or of kind EP may be
///   either, of the class asked whatever the name holds (RF1). An album of a had record no build typed and the rule cannot place
///   (its lengths not read yet) is of the class asked, but where the name holds an album of the other class too it may be either
///   (`unsure`);
/// - of two albums left, one had and one not, the one not had is the had one's where no record of it contradicts a had record of
///   it (U2): the had record already holds it by its names, as the had rule's names clause has it, so a list's record of the
///   name beside it is one album's, not a third. `contradicts` so says two only between a had record and one not had, never
///   between two had ones; a name holding three albums (Orbital's two self-titled albums beside an untagged copy) joins none.
///
/// Pure.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
pub(super) fn albums_of(records: &[Counted], single: bool) -> Albums {
    let mut albums: Vec<(std::collections::BTreeSet<(String, String)>, Vec<usize>)> = Vec::new();
    for (i, (_, refs, had, _)) in records.iter().enumerate() {
        if !an_album(refs, *had) {
            continue;
        }
        let mine: std::collections::BTreeSet<(String, String)> =
            refs.iter().filter(|(s, k, _)| s == "musicbrainz" && (k == "release-group" || k == "release")).map(|(_, k, v)| (k.clone(), v.to_ascii_lowercase())).collect();
        let (same, apart): (Vec<_>, Vec<_>) = albums.into_iter().partition(|(held, _)| !mine.is_disjoint(held));
        albums = apart;
        albums.push(same.into_iter().fold((mine, vec![i]), |(mut held, mut members), (theirs, of)| {
            held.extend(theirs);
            members.extend(of);
            (held, members)
        }));
    }
    // Each album's class as its records' classes say: none said, none known, either where only records not had say none (RF1);
    // both, the class asked.
    let class = |members: &[usize]| -> (Option<bool>, bool) {
        let known: Vec<bool> = members.iter().filter_map(|&i| records[i].3.single()).collect();
        let unknown = members.iter().any(|&i| records[i].3 == Class::Unknown);
        match (known.iter().any(|s| *s), known.iter().any(|s| !*s)) {
            (false, false) => (None, unknown),
            (true, false) => (Some(true), false),
            (false, true) => (Some(false), false),
            (true, true) => (Some(single), false),
        }
    };
    let classes: Vec<(Option<bool>, bool)> = albums.iter().map(|(_, m)| class(m)).collect();
    let other = classes.iter().any(|(c, _)| *c == Some(!single));
    let mut kept: Vec<(Vec<usize>, bool)> =
        albums.into_iter().zip(classes).filter(|(_, (c, _))| *c != Some(!single)).map(|((_, m), (_, unknown))| (m, other && unknown)).collect();
    let had_in = |members: &[usize]| members.iter().any(|&i| records[i].2);
    if let [(a, false), (b, false)] = &kept[..]
        && had_in(a) != had_in(b)
    {
        let (held, wanted) = if had_in(a) { (a, b) } else { (b, a) };
        if wanted.iter().all(|&w| held.iter().filter(|&&h| records[h].2).all(|&h| !contradicts(records[w].1, records[h].1))) {
            kept = vec![(held.iter().chain(wanted).copied().collect(), false)];
        }
    }
    Albums {
        unsure: kept.iter().enumerate().filter(|(_, (_, unsure))| *unsure).map(|(i, _)| i).collect(),
        of: kept.into_iter().map(|(members, _)| members.into_iter().map(|i| records[i].0).collect()).collect(),
    }
}

/// Each of these records' class (RF1, `Class`), `had` those of them that are (`live_had_of`): a had record by the type its album
/// was built with (`records.typed`, `Catalogue::keep_types`), whatever a list says of it; one no build typed yet by its own files,
/// with the release type rule itself (T10, `library::type_by_files`): its title, and its live tracks' lengths as their files read
/// them, unknown where the rule cannot place it (a short one whose lengths are not read yet). A record not had by the kind its list
/// says. In two queries.
pub fn classes_of(db: &Connection, records: &[i64], had: &std::collections::HashSet<i64>) -> Result<std::collections::HashMap<i64, Class>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    if records.is_empty() {
        return Ok(std::collections::HashMap::new());
    }
    let mut st = db.prepare(&format!("SELECT id, kind, typed, COALESCE(title, '') FROM records WHERE id IN ({})", id_list(records)))?;
    let rows: Vec<(i64, Option<String>, Option<String>, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
    let lengths = lengths_of(db, &rows.iter().filter(|(id, _, typed, _)| had.contains(id) && typed.is_none()).map(|(id, ..)| *id).collect::<Vec<_>>())?;
    Ok(rows
        .into_iter()
        .map(|(id, kind, typed, title)| {
            let class = match (had.contains(&id), typed) {
                (true, Some(t)) => Class::built(&t),
                (true, None) => lengths
                    .get(&id)
                    .and_then(|(titles, l)| crate::serve::library::type_by_files(&title, &titles.iter().map(String::as_str).collect::<Vec<_>>(), l))
                    .map_or(Class::Unknown, |t| Class::built(&t)),
                (false, _) => Class::said(kind.as_deref()),
            };
            (id, class)
        })
        .collect())
}

/// One name's albums as a row or a record of the kind class `class` counts them (X8, F2), and how many there are besides `r`'s own:
/// those of its class, as the had rule counts them (`albums_of`); for one of either class (no kind said, an EP's), those of both
/// classes, an album of one and an album of the other that share a record being one. Pure.
fn albums_for(counted: &[Counted], r: i64, class: Class) -> (Albums, usize) {
    if let Some(single) = class.single() {
        let albums = albums_of(counted, single);
        let apart = albums.apart(r);
        return (albums, apart);
    }
    let mut of: Vec<Vec<i64>> = Vec::new();
    for album in albums_of(counted, false).of.into_iter().chain(albums_of(counted, true).of) {
        let (same, rest): (Vec<Vec<i64>>, Vec<Vec<i64>>) = of.into_iter().partition(|o| o.iter().any(|m| album.contains(m)));
        let mut one: Vec<i64> = same.into_iter().flatten().chain(album).collect();
        one.sort_unstable();
        one.dedup();
        of = rest;
        of.push(one);
    }
    let albums = Albums { of, unsure: Vec::new() };
    let apart = albums.apart(r);
    (albums, apart)
}

/// Which of one name's records (`counted`: one artist's live records of one title's key, `r` among them, or 0 for a list's row, which
/// is none of them) a row or a record holding `mine`, of the kind class `class`, is one album with (F2): none where the name is
/// several albums besides `r`'s own (X8, `albums_for`), each of `others` (the other rows of its list of that name) one more; else
/// the oldest that `takes` takes, had first, of its kind class (U2: one of no kind, or an EP's, of either), holding no identifying
/// reference that contradicts `mine`, nor holding a record of its album that does (U2). Pure.
fn one_album_with(counted: &[Counted], r: i64, mine: &[(String, String, String)], class: Class, others: usize, takes: impl Fn(&Counted) -> bool) -> Option<i64> {
    let (albums, apart) = albums_for(counted, r, class);
    if apart + others > 1 {
        return None;
    }
    let agrees = |c: &Counted| !contradicts(mine, c.1) && albums.with(c.0).iter().all(|m| *m == r || counted.iter().find(|o| o.0 == *m).is_none_or(|o| !contradicts(mine, o.1)));
    counted
        .iter()
        .filter(|c| c.0 != r && !matches!((class.single(), c.3.single()), (Some(a), Some(b)) if a != b) && agrees(c) && takes(c))
        .min_by_key(|c| (!c.2, c.0))
        .map(|c| c.0)
}

/// By which rule two records of one name are told to be two albums.
#[derive(Clone, Copy)]
enum Rule {
    /// A request's: another edition is another record (`contradicts`; R26, N8).
    Edition,
    /// A list's, for display (the owner, 2026-12-25): only two release groups or two masters (`artist_rows::two_albums`), so two pressings
    /// are one album.
    Album,
}

impl Rule {
    /// Whether these references say two.
    fn two(self, a: &[(String, String, String)], b: &[(String, String, String)]) -> bool {
        match self {
            Rule::Edition => contradicts(a, b),
            Rule::Album => cratarr_domain::artist_rows::two_albums(a, b),
        }
    }

    /// One name's albums (`albums_of`); by `Album`, those whose records are all known somewhere (each holds an identifying reference)
    /// and that no reference says are two, one. A copy no source knows stays an album of its own (Y1). Pure.
    fn albums(self, counted: &[Counted], single: bool) -> Albums {
        let albums = albums_of(counted, single);
        if matches!(self, Rule::Edition) {
            return albums;
        }
        let refs = |id: &i64| counted.iter().find(|c| c.0 == *id).map_or(&[][..], |c| c.1);
        let known = |id: &i64| refs(id).iter().any(|(s, k, _)| IDENTIFYING.contains(&(s.as_str(), k.as_str())));
        let one = |a: &[i64], b: &[i64]| a.iter().chain(b).all(known) && a.iter().all(|x| b.iter().all(|y| !self.two(refs(x), refs(y))));
        let mut kept: Vec<(Vec<i64>, bool)> = Vec::new();
        for (i, album) in albums.of.into_iter().enumerate() {
            let unsure = albums.unsure.contains(&i);
            match kept.iter_mut().find(|(k, u)| *u == unsure && one(k, &album)) {
                Some((k, _)) => k.extend(album),
                None => kept.push((album, unsure)),
            }
        }
        Albums { unsure: kept.iter().enumerate().filter(|(_, (_, unsure))| *unsure).map(|(i, _)| i).collect(), of: kept.into_iter().map(|(k, _)| k).collect() }
    }
}

/// The had record of one name's records (`counted`, `r` among them; or no record's 0 for a list's row standing in) that holds `r` by
/// its names (U2, RF1): in the first kind class `r` is held in (`Class::asked`) where the name is no several albums besides its own
/// (`albums_of`), the oldest had record there that may hold it (`Class::admits`) whose album holds no record that contradicts it.
/// None where no class holds it. `rule`: a request's or a list's. Pure.
fn held_by_names(counted: &[Counted], r: i64, asker: Class, rule: Rule) -> Option<i64> {
    let mine = counted.iter().find(|c| c.0 == r).map_or(&[][..], |c| c.1);
    for &single in asker.asked() {
        let albums = rule.albums(counted, single);
        if albums.apart(r) > 1 {
            continue;
        }
        // Held where nothing of the holder's album contradicts it: the had record, and a record its names joined to it (U2).
        let agrees = |h: i64| albums.with(h).iter().all(|m| *m == r || counted.iter().find(|c| c.0 == *m).is_none_or(|c| !rule.two(mine, c.1)));
        if let Some(h) = counted.iter().filter(|c| c.0 != r && c.2 && asker.admits(c.3)).map(|c| c.0).find(|h| !albums.with(*h).is_empty() && agrees(*h)) {
            return Some(h);
        }
    }
    None
}

/// The live tracks of these records where the record is live and had (each track as `live_had_of` has one hold its record), each
/// its length as its files read it (none not read yet), by record, in one query.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
fn lengths_of(db: &Connection, records: &[i64]) -> Result<std::collections::HashMap<i64, (Vec<String>, Vec<Option<u64>>)>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut out: std::collections::HashMap<i64, (Vec<String>, Vec<Option<u64>>)> = std::collections::HashMap::new();
    if records.is_empty() {
        return Ok(out);
    }
    let sql = format!(
        "SELECT t.record, (SELECT max(f.duration_ms) FROM files f WHERE f.track = t.id AND f.trashed IS NULL AND f.duration_ms > 0),
                COALESCE((SELECT g.value FROM tags g JOIN files f ON f.folder = g.folder AND f.rel = g.rel
                          WHERE f.track = t.id AND f.trashed IS NULL AND g.name = 'title' ORDER BY g.n LIMIT 1), '')
         FROM tracks t JOIN records r ON r.id = t.record
         WHERE t.record IN ({}) AND r.merged_into IS NULL AND r.retired_at IS NULL AND t.retired_at IS NULL
           AND (EXISTS (SELECT 1 FROM files f WHERE f.track = t.id AND f.folder >= 0 AND f.gone_at IS NULL AND f.trashed IS NULL) OR NOT EXISTS (SELECT 1 FROM files f WHERE f.track = t.id))",
        id_list(records)
    );
    let mut st = db.prepare(&sql)?;
    for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?, r.get::<_, String>(2)?)))? {
        let (record, ms, title) = row?;
        let e = out.entry(record).or_default();
        e.0.push(title);
        e.1.push(ms.map(|m| m.max(0) as u64));
    }
    Ok(out)
}

/// Which record holds each record's files (R13, the one rule for "had": a request's record's, an artist's list's, C53a), each
/// record a merge's end; those had alone are in the answer, by record. The record itself where it holds live tracks; else the
/// oldest live, had record that holds its MusicBrainz release or release group (an album that arrived as a record of its own,
/// its group known since by its tags, a match or Lidarr); else the oldest live, had record of its artist with its title, both
/// folded, where no reference contradicts (`contradicts`), neither the holder's nor that of a record its album holds by names
/// (U2). Never by a name that is several albums' besides the record's own, records counted as X9 counts them (`albums_of`),
/// those not had only where they hold a MusicBrainz reference (`an_album`, V3), of its kind class, one not had the one had album
/// of the name holds by names in that album (U2), nor for a record made for a clash of names
/// (`shared_name_records`): which album the name means, nothing says, so a request of it stays Wanted (Y1). A retired record is
/// had the same way: by a live record of its group or of its names. For a whole list at once, in a few queries whatever its
/// length (C53a: an artist's page of hundreds of records asks once, not once a record); `names`, the live records by their
/// names, had or not, read once for every call that passes it.
fn holders_in(db: &Connection, records: &[i64], names: &mut FoldedNames) -> Result<std::collections::HashMap<i64, i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    use cratarr_domain::identity::fold;
    let mut out: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    let had = live_had_of(db, records)?;
    let rest: Vec<i64> = records.iter().copied().filter(|r| !had.contains(r)).collect();
    out.extend(had.into_iter().map(|r| (r, r)));
    if rest.is_empty() {
        return Ok(out);
    }
    let own = refs_of(db, &rest)?;
    let none: Vec<(String, String, String)> = Vec::new();
    let own_of = |r: i64| own.get(&r).unwrap_or(&none);
    // By a MusicBrainz release or release group a live, had record holds: the oldest of them.
    let values: std::collections::BTreeSet<String> = own.values().flatten().filter(|(s, k, _)| s == "musicbrainz" && (k == "release" || k == "release-group")).map(|(.., v)| v.clone()).collect();
    let mut holding: std::collections::HashMap<(String, String), Vec<i64>> = std::collections::HashMap::new();
    if !values.is_empty() {
        let sql = format!("SELECT subject, kind, value FROM \"references\" WHERE source = 'musicbrainz' AND kind IN ('release', 'release-group') AND value IN ({})", quoted_list(values));
        let rows: Vec<(String, String, String)> = db.prepare(&sql)?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        let mut ends: std::collections::HashMap<i64, Option<i64>> = std::collections::HashMap::new();
        for (subject, kind, value) in rows {
            let Some(id) = ids::record_number(&subject) else { continue };
            let end = match ends.get(&id) {
                Some(end) => *end,
                None => {
                    let end = crate::records::merged_end(db, id)?;
                    ends.insert(id, end);
                    end
                }
            };
            if let Some(end) = end {
                holding.entry((kind, value)).or_default().push(end);
            }
        }
    }
    let candidates: Vec<i64> = holding.values().flatten().copied().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let live = live_had_of(db, &candidates)?;
    // A holder whose identifying references contradict the record's is another record (R26, N8): the standard edition, naming its
    // release, does not hold the files of the deluxe one asked for, though both hold their release group.
    let theirs_by_ref = refs_of(db, &candidates)?;
    let mut by_names: Vec<i64> = Vec::new();
    for &r in &rest {
        let agrees = |h: &i64| !contradicts(own_of(r), theirs_by_ref.get(h).map_or(&none[..], Vec::as_slice));
        let held = own_of(r).iter().filter(|(s, ..)| s == "musicbrainz").filter_map(|(_, k, v)| holding.get(&(k.clone(), v.clone()))).flatten().copied().filter(|h| *h != r && live.contains(h) && agrees(h)).min();
        match held {
            Some(h) => {
                out.insert(r, h);
            }
            None => by_names.push(r),
        }
    }
    // By its artist and title, folded, where nothing contradicts: the oldest had. Never a record made for a clash of names (X9, Y1),
    // as merged now: a merge points at its end (`merge_records_in`).
    if by_names.is_empty() {
        return Ok(out);
    }
    let named: Vec<(i64, String, String, bool)> = db
        .prepare(&format!(
            "SELECT r.id, COALESCE(r.artist, ''), COALESCE(r.title, ''), r.id IN (SELECT COALESCE(m.merged_into, m.id) FROM shared_name_records s JOIN records m ON m.id = s.record)
             FROM records r WHERE r.id IN ({})",
            id_list(&by_names)
        ))?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if names.is_none() {
        let mut st = db.prepare_cached("SELECT id, COALESCE(artist, ''), COALESCE(title, '') FROM records WHERE merged_into IS NULL AND retired_at IS NULL ORDER BY id")?;
        let mut by_name: std::collections::HashMap<(String, String), Vec<i64>> = std::collections::HashMap::new();
        for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
            let (id, artist, title) = row?;
            by_name.entry((fold(&artist), fold(&title))).or_default().push(id);
        }
        *names = Some(by_name);
    }
    let Some(index) = names.as_ref() else { return Ok(out) };
    let keyed: Vec<(i64, (String, String))> =
        named.into_iter().filter(|(.., clashed)| !*clashed).map(|(id, artist, title, _)| (id, (fold(&artist), fold(&title)))).filter(|(_, (_, title))| !title.is_empty()).collect();
    // Every live record of those names, had or not: which are albums apart (X9), and which are had.
    let others: Vec<i64> = keyed.iter().filter_map(|(_, key)| index.get(key)).flatten().copied().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let theirs = refs_of(db, &others)?;
    let theirs_of = |h: i64| theirs.get(&h).map_or(&none[..], Vec::as_slice);
    let had_ones = live_had_of(db, &others)?;
    let classes = classes_of(db, &others.iter().copied().chain(keyed.iter().map(|(r, _)| *r)).collect::<Vec<_>>(), &had_ones)?;
    let class_of = |h: i64| classes.get(&h).copied().unwrap_or(Class::Either);
    for (r, key) in keyed {
        let same = index.get(&key).map(Vec::as_slice).unwrap_or_default();
        // Its name's albums of a kind class, its own among them (X9, U2): two besides its own, and its names cannot say which it is.
        // One not had that nothing tells apart is none (V3); one the had album holds by names is that album's (U2).
        let counted: Vec<Counted> =
            std::iter::once((r, own_of(r).as_slice(), false, class_of(r))).chain(same.iter().filter(|h| **h != r).map(|h| (*h, theirs_of(*h), had_ones.contains(h), class_of(*h)))).collect();
        if let Some(h) = held_by_names(&counted, r, class_of(r), Rule::Edition) {
            out.insert(r, h);
        }
    }
    Ok(out)
}

/// An artist's live records by their titles, whoever else they credit: what a row of the artist's own list is held by beside the records
/// of their name (`held_by_names_in`), so a record of "A & B" is found from B's page.
#[derive(Debug, Default)]
pub(super) struct Titled {
    /// By the title folded, as every name here is compared (`identity::fold`).
    folded: std::collections::HashMap<String, Vec<i64>>,
    /// By the title however it is spelled (`identity::alike_key`): "&" as "and", accents one, a leading "The" off.
    alike: std::collections::HashMap<String, Vec<i64>>,
    /// By the title without its deluxe or expanded edition's words, in any spelling (`identity::without_edition`): an edition and its
    /// regular one together.
    regular: std::collections::HashMap<String, Vec<i64>>,
}

/// A title's key without its deluxe or expanded edition's words (`Titled::regular`).
fn regular_key(title: &str) -> String {
    cratarr_domain::identity::alike_key(&cratarr_domain::identity::without_edition(title))
}

/// An artist's records by title (`Titled`). Read once a page.
pub(super) fn titled_of(db: &Connection, artist: ArtistId) -> Result<Titled> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut st = db.prepare_cached(
        "SELECT r.id, COALESCE(r.title, '') FROM record_artists a JOIN records r ON r.id = a.record WHERE a.artist = ?1 AND r.merged_into IS NULL AND r.retired_at IS NULL ORDER BY r.id",
    )?;
    let mut titled = Titled::default();
    for row in st.query_map([artist.number()], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (id, title) = row?;
        titled.folded.entry(cratarr_domain::identity::fold(&title)).or_default().push(id);
        titled.alike.entry(cratarr_domain::identity::alike_key(&title)).or_default().push(id);
        titled.regular.entry(regular_key(&title)).or_default().push(id);
    }
    Ok(titled)
}

/// What `held_by_names_in` is asked of: the record it is (`ROW` for a list's row), its references, its artist and its title.
pub(super) type Asked<'a> = (i64, Vec<(String, String, String)>, &'a str, &'a str);

/// A list's row standing among its name's records as one of its own would: no record's id is 0.
pub(super) const ROW: i64 = 0;

/// The live had record each of these list rows, or records not had, is held by through its names, as the had
/// rule's names clause holds a record (`holders_in`): the oldest of its folded artist and title holding no reference that
/// contradicts the row's, nor does a record its album holds by names (U2), never where the name is several albums' besides the
/// row's own (Y1), albums of either class counted for a row (RF1: it says no kind), a record's by its own. For display alone (Z6: Beyond's
/// `have`): nothing is made or tied. `credited`, the records of the one artist the rows are of, by title (`titled_of`): each stands
/// among its title's records though its artist line names another too, and in any spelling of the title (`Titled`); none where the rows are
/// of many. Two records are told apart as a list tells two albums (`Rule::Album`). `names`, the live records by their names, read once for every call that passes it. In the rows' order.
pub(super) fn held_by_names_in(
    db: &Connection,
    rows: &[Asked<'_>],
    credited: &Titled,
    names: &mut FoldedNames,
) -> Result<Vec<Option<i64>>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    use cratarr_domain::identity::fold;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    if names.is_none() {
        let mut st = db.prepare_cached("SELECT id, COALESCE(artist, ''), COALESCE(title, '') FROM records WHERE merged_into IS NULL AND retired_at IS NULL ORDER BY id")?;
        let mut by_name: std::collections::HashMap<(String, String), Vec<i64>> = std::collections::HashMap::new();
        for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
            let (id, artist, title) = row?;
            by_name.entry((fold(&artist), fold(&title))).or_default().push(id);
        }
        *names = Some(by_name);
    }
    let Some(index) = names.as_ref() else { return Ok(vec![None; rows.len()]) };
    // Every other live record a row's names may mean: those of its artist's name and title, and those of its title that credit the one
    // artist; where none of those holds it, theirs of its title in another spelling too, then theirs of its regular, deluxe or expanded
    // edition. Each step holds the ones before.
    let named: Vec<Vec<std::collections::BTreeSet<i64>>> = rows
        .iter()
        .map(|(r, _, artist, title)| {
            let key = (fold(artist), fold(title));
            if key.1.is_empty() {
                return Vec::new();
            }
            let steps = [
                index.get(&key).into_iter().chain(credited.folded.get(&key.1)).flatten().copied().collect::<Vec<i64>>(),
                credited.alike.get(&cratarr_domain::identity::alike_key(title)).cloned().unwrap_or_default(),
                credited.regular.get(&regular_key(title)).cloned().unwrap_or_default(),
            ];
            let mut named: Vec<std::collections::BTreeSet<i64>> = Vec::new();
            for step in steps {
                let mut of = named.last().cloned().unwrap_or_default();
                of.extend(step.into_iter().filter(|h| h != r));
                named.push(of);
            }
            named.dedup();
            named
        })
        .collect();
    let others: Vec<i64> = named.iter().flatten().flatten().copied().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let theirs = refs_of(db, &others)?;
    let none: Vec<(String, String, String)> = Vec::new();
    let theirs_of = |h: i64| theirs.get(&h).map_or(&none[..], Vec::as_slice);
    let had = live_had_of(db, &others)?;
    let classes = classes_of(db, &others.iter().copied().chain(rows.iter().map(|(r, ..)| *r)).collect::<Vec<_>>(), &had)?;
    let class_of = |r: i64| classes.get(&r).copied().unwrap_or(Class::Either);
    let held_in = |(r, own, ..): &Asked<'_>, of: &std::collections::BTreeSet<i64>| {
        let counted: Vec<Counted> =
            std::iter::once((*r, own.as_slice(), false, class_of(*r))).chain(of.iter().map(|h| (*h, theirs_of(*h), had.contains(h), class_of(*h)))).collect();
        held_by_names(&counted, *r, class_of(*r), Rule::Album)
    };
    Ok(rows
        .iter()
        .zip(&named)
        .map(|(row, steps)| steps.iter().find_map(|of| held_in(row, of)))
        .collect())
}

/// Which of these records not had an artist's page leaves out: those the house has by their names as the page tells two albums
/// (`two_albums`; the owner, 2026-12-25), in another pressing than a request of them would take. Never one made for a clash of names
/// (`shared_name_records`: which album its name means, nothing says), nor one whose Bandcamp page is another than the had record's with
/// other tracks on it (`other_tracks`).
pub(super) fn had_as_listed(db: &Connection, asked: &[Asked<'_>], credited: &Titled, names: &mut FoldedNames) -> Result<std::collections::HashSet<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let held = held_by_names_in(db, asked, credited, names)?;
    let mut clashed = db.prepare_cached("SELECT 1 FROM shared_name_records s JOIN records m ON m.id = s.record WHERE COALESCE(m.merged_into, m.id) = ?1")?;
    let mut out = std::collections::HashSet::new();
    for ((record, own, _, title), holder) in asked.iter().zip(held) {
        let Some(holder) = holder else { continue };
        if !clashed.exists([record])? && !other_tracks(db, (*record, own.as_slice(), title), holder)? {
            out.insert(*record);
        }
    }
    Ok(out)
}

/// Whether a record's Bandcamp page is another than `holder`'s and gives other tracks (the owner, 2026-12-25: two pages are one album
/// "unless tracks differ"): both keep a list that is no guess, and no two of those agree (`facts::agree`). None is read for this. Never
/// of an edition and its regular one, which are one whatever their tracks (the owner, 2026-12-21): the two titles are one's spellings.
fn other_tracks(db: &Connection, (record, own, title): (i64, &[(String, String, String)], &str), holder: i64) -> Result<bool> {
    use cratarr_domain::identity::alike_key;
    let theirs: String = db.prepare_cached("SELECT COALESCE(title, '') FROM records WHERE id = ?1")?.query_row([holder], |r| r.get(0))?;
    if alike_key(title) != alike_key(&theirs) {
        return Ok(false);
    }
    if !differ(own, &refs_in(db, &ids::record(holder))?, "bandcamp", "album") {
        return Ok(false);
    }
    let sure = |r: i64| -> Result<Vec<cratarr_domain::facts::List>> { Ok(super::lists::lists_in(db, r)?.into_iter().filter(|l| !l.guessed && !l.tracks.is_empty()).collect()) };
    let (ours, theirs) = (sure(record)?, sure(holder)?);
    Ok(!ours.is_empty() && !theirs.is_empty() && !ours.iter().any(|a| theirs.iter().any(|b| cratarr_domain::facts::agree(&a.tracks, &b.tracks))))
}

/// Records as the pages read them (R16, C53a), on the caller's connection: their rows, their references (a MusicBrainz release
/// group, a Bandcamp album page among them) in one query each, and who holds each one's files (`holders_in`). In id order.
pub(super) fn read_records_in(db: &Connection, records: &[i64], names: &mut FoldedNames) -> Result<Vec<Requested>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    if records.is_empty() {
        return Ok(Vec::new());
    }
    let rows: Vec<RecordRow> = db.prepare(&format!("SELECT {RECORD_COLUMNS} FROM records WHERE id IN ({}) ORDER BY id", id_list(records)))?.query_map([], row_of)?.collect::<rusqlite::Result<_>>()?;
    let mut refs = refs_of(db, records)?;
    let holders = holders_in(db, records, names)?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let own = refs.remove(&row.id).unwrap_or_default();
            let groups = own.iter().filter(|(s, k, _)| s == "musicbrainz" && k == "release-group").map(|(.., v)| v.clone()).collect();
            let bandcamp = own.iter().find(|(s, k, _)| s == "bandcamp" && k == "album").map(|(.., v)| v.clone());
            Requested { holder: holders.get(&row.id).copied(), groups, bandcamp, refs: own, row, copies: Vec::new(), present: 0, list: None, artists: Vec::new() }
        })
        .collect())
}

/// What a record's holder holds of it, for its requests and fetchers (W4): the holder's present tracks in each catalogue folder (a
/// file of the track there, outside the trash: a copy in that library), all of them (a track no file holds counting as its own, as
/// the had rule has it), and how many tracks a whole copy holds: the record's counting list's, else its holder's, else the
/// MusicBrainz list kept for its holder (the release its files name, where no list counts: an album short of it). None: no list,
/// and any copy is whole.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
pub(super) fn holding_in(db: &Connection, record: i64, holder: i64) -> Result<(Vec<(i64, usize)>, usize, Option<usize>)> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let copies: Vec<(i64, usize)> = db
        .prepare_cached(
            "SELECT f.folder, count(DISTINCT t.id) FROM tracks t JOIN files f ON f.track = t.id
             WHERE t.record = ?1 AND t.retired_at IS NULL AND f.folder >= 0 AND f.gone_at IS NULL AND f.trashed IS NULL GROUP BY f.folder ORDER BY f.folder",
        )?
        .query_map([holder], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as usize)))?
        .collect::<rusqlite::Result<_>>()?;
    let present: i64 = db
        .prepare_cached(concat!(
            "SELECT count(*) FROM tracks t WHERE t.record = ?1 AND t.retired_at IS NULL AND ",
            "(EXISTS (SELECT 1 FROM files f WHERE f.track = t.id AND f.folder >= 0 AND f.gone_at IS NULL AND f.trashed IS NULL) OR NOT EXISTS (SELECT 1 FROM files f WHERE f.track = t.id))"
        ))?
        .query_row([holder], |r| r.get(0))?;
    let listed = |id: i64, source: &str| -> Result<Option<usize>> {
        let tracks: Option<String> = db.prepare_cached("SELECT tracks FROM reference_tracks WHERE record = ?1 AND source = ?2")?.query_row(params![id, source], |r| r.get(0)).optional()?;
        Ok(tracks.and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(&t).ok()).map(|l| l.len()).filter(|n| *n > 0))
    };
    let counted = |id: i64| -> Result<Option<usize>> {
        let source: Option<String> = db.prepare_cached("SELECT counting FROM records WHERE id = ?1")?.query_row([id], |r| r.get(0)).optional()?.flatten();
        match source {
            Some(source) => listed(id, &source),
            None => Ok(None),
        }
    };
    let list = match counted(record)? {
        Some(n) => Some(n),
        None => match counted(holder)? {
            Some(n) => Some(n),
            None => listed(holder, "musicbrainz")?,
        },
    };
    Ok((copies, present as usize, list))
}

/// Records not had as one list shows them (C53a, `rows` one artist's): a retired one gives way to a live record of its release
/// group (OQ16: that one is the group's record now); of the rest, an album once, by its title folded, where nothing contradicts:
/// a list naming it again (Bandcamp's album beside MusicBrainz's release group, with no link between the two) is no second row.
/// The live first, then the older.
pub(super) fn once_each(db: &Connection, mut rows: Vec<Requested>) -> Result<Vec<Requested>> {
    use cratarr_domain::identity::fold;
    rows.sort_by_key(|q| (q.row.retired_at.is_some(), q.row.id));
    let mut kept: Vec<Requested> = Vec::new();
    for q in rows {
        if q.row.retired_at.is_some() && live_holds_group(db, &q)? {
            continue;
        }
        let title = fold(&q.row.title);
        if !title.is_empty() && kept.iter().any(|k| fold(&k.row.title) == title && !contradicts(&k.refs, &q.refs)) {
            continue;
        }
        kept.push(q);
    }
    Ok(kept)
}

/// Whether a live record other than this one holds one of its MusicBrainz release groups.
fn live_holds_group(db: &Connection, q: &Requested) -> Result<bool> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    for g in &q.groups {
        for subject in subjects_in(db, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", g))? {
            if let Some(id) = ids::record_number(&subject)
                && let Some(id) = crate::records::merged_end(db, id)?
                && id != q.row.id
                && db.prepare_cached("SELECT retired_at IS NULL FROM records WHERE id = ?1")?.query_row([id], |r| r.get::<_, bool>(0))?
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The record a release group names where a request asks for it (R13, F2): its oldest live, had holder; else its oldest live
/// one; a retired one only where no live record holds it (OQ16: a retired record stays its group's record not had).
/// The live record that holds a Bandcamp album page (W1), merges followed: a page is one record's alone (`put_reference`).
pub(super) fn page_record_in(db: &Connection, page: &str) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    for subject in subjects_in(db, &cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", page))? {
        if let Some(id) = ids::record_number(&subject)
            && let Some(id) = crate::records::merged_end(db, id)?
            && db.prepare_cached("SELECT retired_at IS NULL FROM records WHERE id = ?1")?.query_row([id], |r| r.get::<_, bool>(0))?
        {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

pub(super) fn group_record_in(tx: &Connection, group: &cratarr_catalogue::catalogue::identity::Ref) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut holders: Vec<(bool, bool, i64)> = Vec::new();
    for subject in subjects_in(tx, group)? {
        if let Some(id) = ids::record_number(&subject)
            && let Some(id) = crate::records::merged_end(tx, id)?
        {
            let retired: bool = tx.prepare_cached("SELECT retired_at IS NOT NULL FROM records WHERE id = ?1")?.query_row([id], |r| r.get(0))?;
            holders.push((retired, !live_had(tx, id)?, id));
        }
    }
    Ok(holders.into_iter().min().map(|(.., id)| id))
}

/// What an album asked for is (C49a): its release group, its names (as `bandcamp::label_release` sorts a label's out), the label
/// that named it so, its year and cover, and a Bandcamp album page where one was found for it by its names.
#[derive(Debug, Clone, Default)]
pub struct Wanted {
    pub group: Option<String>,
    pub artist: String,
    /// Its credit split as the record pass splits a file's (W6: the library's rules), the first its artist; none, the credit whole.
    pub artists: Vec<String>,
    pub title: String,
    pub label: Option<String>,
    pub year: Option<i32>,
    pub cover: Option<String>,
    pub page: Option<String>,
    /// Its page is known by a link (SCENARIOS-LOOKUPS LK.P3: a Want's page Discover's search did not find by a name), kept as one;
    /// else a page 0.16 found by a search, kept as a guess.
    pub page_link: bool,
}

/// The record an album asked for is, in the caller's transaction (C49a): the record its release group names (`group_record_in`:
/// the oldest live one, had first; a retired one only where no live record holds it, OQ16), else the live record that holds its
/// Bandcamp page (W1, merges followed), else the live record had of its names
/// as the import matcher finds an album (R14), else, with no group, the oldest live record not had of its names nothing contradicts,
/// else a new record not had, credited to its artist (`listing`). Its label, where a label named it, credited too (`listing`);
/// its Bandcamp album page, where one was found for it (by its names, or by its release group, R19), a reference (`search`), so
/// Soulseek can judge by Bandcamp's list (C51b). A request with a release group takes a record by its names only where nothing
/// the record holds contradicts that group (R21, N1): "Album (Remixes)" asked by its group is not the owned "Album", nor another
/// self-titled album. A name several live albums of the artist share, had or not had (X8: Orbital's two self-titled albums, Peter
/// Gabriel's four), finds none by its names: the request takes its own record. Records holding one MusicBrainz release group or
/// release are one album's copies or editions, no clash (X9); a later request by those names alone takes the record made for the
/// first, so two askers share one. A request by its names alone (no group) that its exact names find no record not had of takes the
/// one of its title's key (OQ-F2b (a), `identity::title_key`: "EP" and "LP" left out) that is one album with it, as an artist's own
/// list joins one (F2); a had record by its exact names (B1), else by its title's key where the words of a type ("EP", "LP") its title
/// and the had record's differ by agree with that record's class (RG1, the owner: "When the type agrees"; `type_agrees`), X8
/// permitting. What it came to (`RequestRecord`).
#[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
pub fn request_record_in(tx: &Connection, w: &Wanted, at: i64) -> Result<RequestRecord> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    use cratarr_domain::identity::{fold, title_key};
    let group = w.group.as_deref().map(str::to_ascii_lowercase).filter(|g| is_mbid(g)).map(|g| cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", &g));
    let by_group = match &group {
        Some(g) => group_record_in(tx, g)?,
        None => None,
    };
    // Else the live record that holds its Bandcamp page (W1): the page a card knows names the record its list showed.
    let by_page = match (by_group, w.page.as_deref()) {
        (None, Some(page)) => page_record_in(tx, page)?,
        _ => None,
    };
    // What it was asked by, which a record found by its names must not say is another's (R21, W2): its release group and its
    // Bandcamp page.
    let asked: Vec<(String, String, String)> =
        group.iter().map(|g| (g.source.clone(), g.kind.clone(), g.value.clone())).chain(w.page.iter().map(|p| ("bandcamp".to_string(), "album".to_string(), p.clone()))).collect();
    let agrees = |record: i64| -> Result<bool> { Ok(asked.is_empty() || !contradicts(&asked, &refs_in(tx, &ids::record(record))?)) };
    // Had by its names (W2, B1): the had rule's own, its artist and title folded alike (`identity::fold`, which keeps what is in
    // brackets), never loosely: "Tide Tables (Remixes)" is not the owned "Tide Tables". Never by a title alone, whoever's it is
    // (R14). Of one name, the oldest that nothing it was asked by contradicts.
    let by_names = || -> Result<Option<i64>> {
        let (artist, title) = (fold(&w.artist), fold(&w.title));
        if title.is_empty() {
            return Ok(None);
        }
        let mut st = tx.prepare_cached(
            "SELECT r.id, COALESCE(r.artist, ''), COALESCE(r.title, '') FROM records r
             WHERE r.merged_into IS NULL AND r.retired_at IS NULL AND EXISTS (SELECT 1 FROM tracks t WHERE t.record = r.id AND t.retired_at IS NULL AND (EXISTS (SELECT 1 FROM files f WHERE f.track = t.id AND f.folder >= 0 AND f.gone_at IS NULL AND f.trashed IS NULL) OR NOT EXISTS (SELECT 1 FROM files f WHERE f.track = t.id)))
             ORDER BY r.id",
        )?;
        let rows: Vec<(i64, String, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        let theirs: Vec<(i64, String)> = rows.into_iter().filter(|(_, a, _)| fold(a) == artist).map(|(id, _, t)| (id, t)).collect();
        for (id, _) in theirs.iter().filter(|(_, t)| fold(t) == title) {
            if agrees(*id)? {
                return Ok(Some(*id));
            }
        }
        // RG1 (the owner, 2026-11-18: "When the type agrees"): else one of its title's key whose title differs from its own by "EP" or
        // "LP" where that record's class agrees (`type_agrees`: "Kite EP" a had EP "Kite", "Kite LP" a had album "Kite"), that nothing
        // it was asked by contradicts, where those are one album (X8: several, none).
        let key = title_key(&w.title);
        if key.is_empty() {
            return Ok(None);
        }
        let keyed: Vec<(i64, String)> = theirs.into_iter().filter(|(_, t)| title_key(t) == key).collect();
        let keyed_ids: Vec<i64> = keyed.iter().map(|(id, _)| *id).collect();
        let classes = classes_of(tx, &keyed_ids, &keyed_ids.iter().copied().collect())?;
        let class = |id: &i64| classes.get(id).copied().unwrap_or(Class::Unknown);
        let mut agreeing = Vec::new();
        for (id, t) in &keyed {
            if type_agrees(&w.title, t, class(id)) && agrees(*id)? {
                agreeing.push(*id);
            }
        }
        let (refs, none) = (refs_of(tx, &agreeing)?, Vec::new());
        let counted: Vec<Counted> = agreeing.iter().map(|id| (*id, refs.get(id).unwrap_or(&none).as_slice(), true, class(id))).collect();
        Ok(if albums_for(&counted, 0, Class::Either).1 > 1 { None } else { agreeing.first().copied() })
    };
    // With no release group, the oldest live record not had of its names (folded) that nothing contradicts (R14, F3): what
    // another request of the album made, so two requests of one album share its record, at the step and after.
    let not_had_by_names = || -> Result<Option<i64>> {
        let (artist, title) = (fold(&w.artist), fold(&w.title));
        if title.is_empty() {
            return Ok(None);
        }
        let mut st = tx.prepare_cached(
            "SELECT r.id, COALESCE(r.artist, ''), COALESCE(r.title, '') FROM records r
             WHERE r.merged_into IS NULL AND r.retired_at IS NULL AND NOT EXISTS (SELECT 1 FROM tracks t WHERE t.record = r.id AND t.retired_at IS NULL AND (EXISTS (SELECT 1 FROM files f WHERE f.track = t.id AND f.folder >= 0 AND f.gone_at IS NULL AND f.trashed IS NULL) OR NOT EXISTS (SELECT 1 FROM files f WHERE f.track = t.id)))
             ORDER BY r.id",
        )?;
        let rows: Vec<(i64, String, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        let mine: Vec<(String, String, String)> = w.page.iter().map(|p| ("bandcamp".to_string(), "album".to_string(), p.clone())).collect();
        for (id, ..) in rows.into_iter().filter(|(_, a, t)| fold(a) == artist && fold(t) == title) {
            if !contradicts(&mine, &refs_in(tx, &ids::record(id))?) {
                return Ok(Some(id));
            }
        }
        Ok(None)
    };
    // OQ-F2b (a): none of its exact names, the oldest live record not had of its artist's name and its title's key that is one album
    // with it as an artist's own list joins one (F2, `one_album_with`: never where the name is several albums, X8; of either kind
    // class, as a Want says no kind), that nothing it was asked by contradicts, and that the had rule does not hold (`holders_in`): a
    // had record is found by `by_names` alone (B1, RG1's type agreeing), so none is had through a looser name either.
    let not_had_by_key = || -> Result<Option<i64>> {
        let (artist, key) = (fold(&w.artist), title_key(&w.title));
        if key.is_empty() {
            return Ok(None);
        }
        let named: Vec<i64> = {
            let mut st = tx.prepare_cached("SELECT id, COALESCE(artist, ''), COALESCE(title, '') FROM records WHERE merged_into IS NULL AND retired_at IS NULL ORDER BY id")?;
            let rows: Vec<(i64, String, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
            rows.into_iter().filter(|(_, a, t)| fold(a) == artist && title_key(t) == key).map(|(id, ..)| id).collect()
        };
        if named.is_empty() {
            return Ok(None);
        }
        let (refs, had, none) = (refs_of(tx, &named)?, live_had_of(tx, &named)?, Vec::new());
        let classes = classes_of(tx, &named, &had)?;
        let held = holders_in(tx, &named.iter().copied().filter(|id| !had.contains(id)).collect::<Vec<_>>(), &mut None)?;
        let counted: Vec<Counted> =
            named.iter().map(|id| (*id, refs.get(id).unwrap_or(&none).as_slice(), had.contains(id), classes.get(id).copied().unwrap_or(Class::Either))).collect();
        let mine: Vec<(String, String, String)> = w.page.iter().map(|p| ("bandcamp".to_string(), "album".to_string(), p.clone())).collect();
        Ok(one_album_with(&counted, 0, &mine, Class::Either, 0, |c| !c.2 && !held.contains_key(&c.0)))
    };
    // Its names several live albums of the artist share, had or not had (X8): exact folded names cannot say which. Records holding
    // one MusicBrainz release group or release are one album, its copies or editions (X9, `albums_of`, as the had rule counts them,
    // Y1); a had record holding neither, one of its own; one not had holding neither (a list's, a request's), none (V3); one not
    // had that the one had album holds by names, that album's; of an album's kind class, as a Want says no kind (U2).
    let shared_names = || -> Result<bool> {
        if fold(&w.title).is_empty() {
            return Ok(false);
        }
        // By the names each record keeps (Y12), not a fold of every live record.
        let named = live_named_in(tx, &names_of(&w.artist, &w.title))?;
        if named.len() < 2 {
            return Ok(false);
        }
        let (refs, had, none) = (refs_of(tx, &named)?, live_had_of(tx, &named)?, Vec::new());
        let classes = classes_of(tx, &named, &had)?;
        let counted: Vec<Counted> =
            named.iter().map(|id| (*id, refs.get(id).unwrap_or(&none).as_slice(), had.contains(id), classes.get(id).copied().unwrap_or(Class::Either))).collect();
        Ok(albums_of(&counted, false).apart(0) > 1)
    };
    let shared = by_group.or(by_page).is_none() && shared_names()?;
    // A request by its names alone whose names clash takes the record made for the first such request, while it is live (X9): two
    // accounts asking for "Orbital" share one record, not one each. One asked by its group or page takes its own, as X8 has it.
    let alone = group.is_none() && w.page.is_none();
    let names_key = names_of(&w.artist, &w.title);
    // Which, and whether it is an owned record found by its names, onto which nothing it was asked by is written (W2, B2).
    let (found, by_names, owned) = match by_group.or(by_page) {
        Some(record) => (Some(record), false, false),
        None if shared => (if alone { made_for_names_in(tx, &names_key)? } else { None }, false, false),
        None => match by_names()? {
            Some(record) => (Some(record), true, true),
            None if group.is_none() => {
                let record = match not_had_by_names()? {
                    Some(record) => Some(record),
                    None => not_had_by_key()?,
                };
                (record, record.is_some(), false)
            }
            None => (None, false, false),
        },
    };
    let (record, made) = match found {
        Some(record) => (record, false),
        None => {
            // Credited as the record pass credits its files (W6): each artist its credit names, split by the library's rules, the first
            // its artist; a credit not split, whole.
            let names: Vec<String> = if w.artists.is_empty() { vec![w.artist.trim().to_string()] } else { w.artists.iter().map(|a| a.trim().to_string()).collect() };
            let names: Vec<String> = names.into_iter().filter(|n| !n.is_empty()).collect();
            let credited = super::artists::artists_in(tx, &names.iter().cloned().collect(), at)?;
            let artist = names.first().map(|n| ArtistId::from_raw(credited[&cratarr_domain::identity::artist_key(n)]));
            let listing = Listing { title: w.title.clone(), artist: w.artist.clone(), year: w.year, cover: w.cover.clone(), refs: group.clone().into_iter().collect(), ..Listing::default() };
            let record = keep_rows_in(tx, artist, &[listing], "link", at, Some(at), None)?[0];
            for (position, name) in names.iter().enumerate().skip(1) {
                if tx.prepare_cached("INSERT OR IGNORE INTO record_artists (record, artist, position, how) VALUES (?1, ?2, ?3, 'listing')")?.execute(params![record, credited[&cratarr_domain::identity::artist_key(name)], position as i64])? > 0 {
                    crate::records::mains_changed(tx, record)?;
                }
            }
            // The first request by these names alone to meet their clash: the next takes this record (X9).
            if shared && alone {
                tx.prepare_cached("INSERT OR REPLACE INTO shared_name_records (names, record) VALUES (?1, ?2)")?.execute(params![names_key, record])?;
            }
            (record, true)
        }
    };
    if let Some(label) = w.label.as_deref().map(str::trim).filter(|l| !l.is_empty()) {
        let id = super::labels::labels_in(tx, &std::collections::BTreeSet::from([label.to_string()]), at)?[&cratarr_domain::identity::bare_key(label)];
        tx.prepare_cached("INSERT OR IGNORE INTO record_labels (record, label, catno, how) VALUES (?1, ?2, '', 'listing')")?.execute(params![record, id])?;
    }
    // Never onto an owned record found by its names (W2, B2): the page there would make another album had.
    if let Some(page) = w.page.as_deref()
        && !owned
    {
        let (r, subject) = (cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", page), ids::record(record));
        let how = if w.page_link { "link" } else { "search" };
        if !subjects_in(tx, &r)?.contains(&subject) {
            put_reference(tx, &subject, &r, how, at, false)?;
        }
    }
    Ok(RequestRecord { record, made, by_names, shared })
}

/// A record's names as the clash of names compares them (X8, X9), and as its row keeps them (`records.names`, Y12): its artist and
/// title, each folded (`identity::fold`), as `artist|title`.
pub(super) fn names_of(artist: &str, title: &str) -> String {
    use cratarr_domain::identity::fold;
    format!("{}|{}", fold(artist), fold(title))
}

/// The live records of `names` (`names_of`), oldest first, by the names each row keeps (Y12: an index, where X8's clash folded every
/// live record at each Want); a row not folded since it was made or renamed (`names` NULL) folded first. In the caller's transaction.
pub(super) fn live_named_in(tx: &Connection, names: &str) -> Result<Vec<i64>> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let unfolded: Vec<(i64, String, String)> = tx
        .prepare_cached("SELECT id, COALESCE(artist, ''), COALESCE(title, '') FROM records WHERE names IS NULL")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut keep = tx.prepare_cached("UPDATE records SET names = ?2 WHERE id = ?1")?;
    for (id, artist, title) in unfolded {
        keep.execute(params![id, names_of(&artist, &title)])?;
    }
    let mut st = tx.prepare_cached("SELECT id FROM records WHERE names = ?1 AND merged_into IS NULL AND retired_at IS NULL ORDER BY id")?;
    Ok(st.query_map([names], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
}

/// The record made for the first request by `names` alone that met a clash of names (X9), as merged now; none where it is retired
/// or gone.
fn made_for_names_in(tx: &Connection, names: &str) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let Some(record) = tx.prepare_cached("SELECT record FROM shared_name_records WHERE names = ?1")?.query_row([names], |r| r.get::<_, i64>(0)).optional()? else {
        return Ok(None);
    };
    let Some(end) = crate::records::merged_end(tx, record)? else { return Ok(None) };
    let retired: Option<i64> = tx.prepare_cached("SELECT retired_at FROM records WHERE id = ?1")?.query_row([end], |r| r.get(0))?;
    Ok(retired.is_none().then_some(end))
}

/// What `request_record_in` came to: the record, whether it was made now, whether it was found by its names (R21), and whether
/// its names were shared by several records, so none was taken by them (X8). Production reads the record; the rest pins how it
/// was found, for the tests.
pub struct RequestRecord {
    pub record: i64,
    pub made: bool,
    pub by_names: bool,
    pub shared: bool,
}

/// The album a file that names none is shown as (the served library's): no title, as a stamp is none (WM.3, WM.15).
pub const UNKNOWN_ALBUM: &str = "[Unknown Album]";

/// How long a folder expected for a record waits for its album (`expect_record`).
use cratarr_rules::holding::EXPECTED_SECS;
use cratarr_catalogue::catalogue_ext::records::first_copy_in;
use cratarr_catalogue::catalogue_ext::records::had;
use cratarr_catalogue::catalogue_ext::records::one_live_artist_in;
use crate::discography_catalogue::CatalogueRecordRows;

/// The folders expected for records (C50), by (folder, the album's folder in it), those older than `EXPECTED_SECS` let go of
/// first, in the record pass's transaction. An album's is [`expected_of`].
pub fn expected_in(tx: &Connection, now: i64) -> Result<std::collections::HashMap<(i64, String), i64>> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    tx.execute("DELETE FROM expected WHERE at < ?1", [now - EXPECTED_SECS])?;
    let mut st = tx.prepare_cached("SELECT folder, dir, record FROM expected")?;
    let rows = st.query_map([], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The copies Cratarr placed (COU.18), by (catalogue folder, placing folder): the record each was placed for, followed through
/// merges. In the record pass's transaction. An album's is [`expected_of`] over these.
pub fn placed_in(tx: &Connection) -> Result<std::collections::HashMap<(i64, String), i64>> {
    let mut st = tx.prepare_cached("SELECT folder, path, record FROM placements WHERE track IS NULL AND number IS NULL")?;
    let rows: Vec<((i64, String), i64)> = st.query_map([], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut out = std::collections::HashMap::new();
    for (at, record) in rows {
        if let Some(record) = crate::records::merged_end(tx, record)? {
            out.insert(at, record);
        }
    }
    Ok(out)
}

/// The expectation an album's files are under (C51b, F9): its folder's expected directory, the files' own or any above them, so
/// the discs of a download (`CD1`, `CD2`) join the record expected for the download's folder. The first file's first. The
/// folder's own root is never one: a fetcher places a record in a directory of its own.
pub fn expected_of(expected: &std::collections::HashMap<(i64, String), i64>, files: &[(i64, String)]) -> Option<((i64, String), i64)> {
    files.iter().find_map(|(folder, rel)| {
        let mut dir = cratarr_domain::dir_of(rel);
        while !dir.is_empty() {
            if let Some((key, record)) = expected.get_key_value(&(*folder, dir.to_string())) {
                return Some((key.clone(), *record));
            }
            dir = cratarr_domain::dir_of(dir);
        }
        None
    })
}

/// The record not had a new album is (C50), where it is one, held in turn: the record expected in its folder (a fetcher placed
/// it there for it, `expect_record`), else a record not had its files' release or release group names, else one of its names
/// whose kept tracklist agrees with its files (`identity::agrees`: names alone never join two records). Merges are followed, and
/// the oldest is taken where several are. Never a retired record: under OQ16 a retired record stays its group's record not
/// had, but an album that arrives is new tracks, and makes a record of its own, as before 0.17.
pub fn wanted_record(tx: &Connection, a: &cratarr_catalogue::catalogue_ext::served::AlbumCopy, expected: Option<i64>, not_had: &mut FoldedNames) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    use cratarr_catalogue::catalogue::identity::agrees;
    use cratarr_domain::identity::fold;
    // A record that can take an album's tracks: live, not retired, with none of its own.
    let open = |record: i64| -> Result<Option<i64>> {
        let Some(id) = crate::records::merged_end(tx, record)? else { return Ok(None) };
        let free: bool = tx.query_row(
            "SELECT r.retired_at IS NULL AND NOT EXISTS (SELECT 1 FROM tracks t WHERE t.record = r.id AND t.retired_at IS NULL AND (EXISTS (SELECT 1 FROM files f WHERE f.track = t.id AND f.folder >= 0 AND f.gone_at IS NULL AND f.trashed IS NULL) OR NOT EXISTS (SELECT 1 FROM files f WHERE f.track = t.id))) FROM records r WHERE r.id = ?1",
            [id],
            |r| r.get(0),
        )?;
        Ok(free.then_some(id))
    };
    if let Some(record) = expected
        && let Some(id) = open(record)?
    {
        return Ok(Some(id));
    }
    for (kind, value) in [("release", a.facts.release.as_deref()), ("release-group", a.group.as_deref())] {
        let Some(value) = value.filter(|v| is_mbid(v)) else { continue };
        let mut found: Vec<i64> = Vec::new();
        for subject in subjects_in(tx, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", kind, value))? {
            if let Some(record) = ids::record_number(&subject)
                && let Some(id) = open(record)?
            {
                found.push(id);
            }
        }
        if let Some(id) = found.into_iter().min() {
            return Ok(Some(id));
        }
    }
    // The records not had by their folded names, read once a pass (R16, F17); one an album took meanwhile is no longer open.
    if not_had.is_none() {
        let mut st = tx.prepare_cached(
            "SELECT r.id, COALESCE(r.artist, ''), COALESCE(r.title, '') FROM records r
             WHERE r.merged_into IS NULL AND r.retired_at IS NULL AND NOT EXISTS (SELECT 1 FROM tracks t WHERE t.record = r.id) ORDER BY r.id",
        )?;
        let mut by_name: std::collections::HashMap<(String, String), Vec<i64>> = std::collections::HashMap::new();
        for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
            let (id, artist, title) = row?;
            by_name.entry((fold(&artist), fold(&title))).or_default().push(id);
        }
        *not_had = Some(by_name);
    }
    // WM.15 (a), T-WM-4: an album whose files name no album (none, or a site's stamp) is judged by its artist and its tracks alone.
    let named: Vec<i64> = if a.facts.title.is_empty() {
        let unknown = fold(cratarr_index::serve::library::UNKNOWN_ARTIST);
        let mut ids: Vec<i64> = if a.facts.artist.is_empty() || a.facts.artist == unknown {
            Vec::new()
        } else {
            not_had.iter().flat_map(|n| n.iter()).filter(|((artist, _), _)| *artist == a.facts.artist).flat_map(|(_, ids)| ids.iter().copied()).collect()
        };
        ids.sort_unstable();
        ids
    } else {
        not_had.as_ref().and_then(|n| n.get(&(a.facts.artist.clone(), a.facts.title.clone()))).cloned().unwrap_or_default()
    };
    for id in named {
        if open(id)? != Some(id) {
            continue;
        }
        let lists: Vec<String> = {
            let mut st = tx.prepare_cached("SELECT tracks FROM reference_tracks WHERE record = ?1 ORDER BY source")?;
            st.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
        };
        if lists.iter().filter_map(|l| serde_json::from_str::<Vec<RefTrack>>(l).ok()).any(|l| agrees(&l, &a.facts.tracks)) {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// The words that join two artists in one credit ("A & B", "A feat. B"), lower case: a credit with one is no one artist's
/// name (0.17's step gives such a credit no artist's id). Never a splitter: a credit splits by F54's rule alone (`credit_parts`).
pub const JOINS: [&str; 11] = [" & ", ", ", " feat. ", " feat ", " featuring ", " ft. ", " ft ", " with ", " x ", " vs. ", " vs "];

/// A reference as the report names it: "<subject> <source>:<kind>:<value>".
fn named(subject: &str, r: &cratarr_catalogue::catalogue::identity::Ref) -> String {
    format!("{subject} {}:{}:{}", r.source, r.kind, r.value)
}

/// The artists a record is credited on; where it is credited on none (a second directory of one album in one library: the build
/// credits an album's first record alone, FA18), the one artist whose name's key is its artist's name's, as a file's name with no id
/// credits one; none where no artist or several have that key (same-name artists, an id each). In the caller's transaction.
pub fn credited_or_named(tx: &Connection, record: i64) -> Result<Vec<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let credited: Vec<i64> =
        tx.prepare_cached("SELECT artist FROM record_artists WHERE record = ?1 ORDER BY position")?.query_map([record], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    if !credited.is_empty() {
        return Ok(credited);
    }
    let name: String = tx.prepare_cached("SELECT COALESCE(artist, '') FROM records WHERE id = ?1")?.query_row([record], |r| r.get(0)).optional()?.unwrap_or_default();
    let key = cratarr_domain::identity::artist_key(&name);
    if key.is_empty() {
        return Ok(Vec::new());
    }
    let named: Vec<i64> = tx.prepare_cached("SELECT id FROM artists WHERE key = ?1 LIMIT 2")?.query_map([key], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(if named.len() == 1 { named } else { Vec::new() })
}

/// Two had records' copies (`first_copy_in`: the main library's record's there, `main`; the other's, kept in Incoming alone) paired
/// one for one for the join (PAIR01.19 as amended 2026-11-21; VR01's C13, RV-20): the one pairing for identity, `assign`, with X3's
/// title rule both ways deciding each pair (another title, or a version word one side says and the other lacks, is `Fit::No`); a
/// length within the slack costs its difference, and one past it, or unknown, pairs by its title alone, never refused: identity is
/// not wholeness (the holding still judges by lengths). A place only breaks ties: a file with no number joins by its title. Every
/// track of each a pair, none left over; each pair as (`from`'s track, `into`'s track). None where they do not. Replace's carry-over
/// of play history stays `incoming::pair`'s. In the caller's transaction.
pub fn joined_tracks_in(tx: &Connection, into: i64, from: i64, main: i64, kinds: &[(i64, cratarr_domain::settings::LibraryKind)]) -> Result<Option<Vec<(i64, i64)>>> {
    use cratarr_domain::identity::titled_as;
    use cratarr_assign::{Fit, Side, assign, fit};
    let in_main = |folder: FolderKey| cratarr_domain::serve::library::kind_in(kinds, folder).0 == cratarr_domain::settings::LibraryKind::Main;
    // The record that stays is read by its main library's copy where it has one (FA18: a main library with itself too).
    let main_in_main = first_copy_in(tx, main, &in_main)?.is_some();
    let copy = |r: i64| first_copy_in(tx, r, &|folder: FolderKey| r != main || !main_in_main || in_main(folder));
    let (Some(old), Some(new)) = (copy(into)?, copy(from)?) else { return Ok(None) };
    if old.is_empty() || old.len() != new.len() {
        return Ok(None);
    }
    let ms = |f: &cratarr_domain::incoming::TrackFacts| f.duration_ms.and_then(|ms| i64::try_from(ms).ok());
    let keys = |copy: &[(i64, cratarr_domain::incoming::TrackFacts)]| copy.iter().map(|(track, _)| format!("{track:012}")).collect::<Vec<_>>();
    let (old_keys, new_keys) = (keys(&old), keys(&new));
    fn sides<'k>(copy: &[(i64, cratarr_domain::incoming::TrackFacts)], keys: &'k [String]) -> Vec<Side<'k>> {
        copy.iter()
            .zip(keys)
            .map(|((_, f), key)| Side { disc: Some(f.disc.unwrap_or(1)), number: f.number, key, length_ms: f.duration_ms.and_then(|ms| i64::try_from(ms).ok()) })
            .collect()
    }
    let (tracks, files) = (sides(&old, &old_keys), sides(&new, &new_keys));
    // Each file's titles: its own, else its name's (WM.25); a file with neither pairs with nothing here (T-WM-7: without a placement or
    // ids, no join by lengths alone).
    let titles = |f: &cratarr_domain::incoming::TrackFacts| -> Vec<String> { if f.title.is_empty() { f.named.clone() } else { vec![f.title.clone()] } };
    let pairs = assign(&tracks, &files, |t, f| {
        let (a, b) = (titles(&old[t].1), titles(&new[f].1));
        if !a.iter().any(|a| b.iter().any(|b| titled_as(a, b) && titled_as(b, a))) {
            return Fit::No;
        }
        match fit(ms(&old[t].1), ms(&new[f].1)) {
            Fit::No => Fit::ByTitleAlone,
            near => near,
        }
    });
    if pairs.len() != old.len() {
        return Ok(None);
    }
    Ok(Some(pairs.iter().map(|&(o, n)| (new[n].0, old[o].0)).collect()))
}

/// How long a record not had is kept that no list showed and nobody opened (RT01, the owner's six months).
pub(super) const KEPT_UNSEEN: i64 = 183 * 86_400;
/// When the forgetting first ran (`meta`): the clock of a record not seen since 0.17, so nothing from before goes until six
/// months after the first pass.
pub(super) const RETENTION_FROM: &str = "retention_from";
/// A record seen at `?2`, never earlier than it was seen before (RT01).
pub(super) const SEEN: &str = "UPDATE records SET seen_at = max(COALESCE(seen_at, 0), ?2) WHERE id = ?1";
/// A record opened at `?2`, never earlier than it was opened before (RT01): its page (C54), a Want (Z5).
pub const OPENED: &str = "UPDATE records SET opened_at = max(COALESCE(opened_at, 0), ?2) WHERE id = ?1";
/// A record not had that nothing keeps (RT01), as `n`: no track, ever, and nothing pointing at it: no merge either way, not
/// retired ("Was in Music until…"), no count or check chosen by hand, no reference pasted by hand nor confirmed, no folder
/// expected for it, no link from before 0.16, no request's shared name (X9). A request's and a Soulseek item's are left out by
/// the caller (`protected`).
pub(super) const UNKEPT: &str = "n.merged_into IS NULL
       AND n.id NOT IN (SELECT merged_into FROM records WHERE merged_into IS NOT NULL)
       AND n.retired_at IS NULL
       AND n.counted_by_hand = 0 AND n.checked_by_hand = 0
       AND NOT EXISTS (SELECT 1 FROM tracks t WHERE t.record = n.id)
       AND NOT EXISTS (SELECT 1 FROM \"references\" f WHERE f.subject = 'al-' || n.id AND f.how = 'hand')
       AND NOT EXISTS (SELECT 1 FROM \"references\" c WHERE c.subject = 'al-' || n.id AND c.confirmed = 1)
       AND n.id NOT IN (SELECT record FROM expected)
       AND n.id NOT IN (SELECT record FROM album_moved)
       AND n.id NOT IN (SELECT record FROM shared_name_records)";
/// The records the forgetting takes of those nothing keeps (`UNKEPT`, RT01), `?1` the first pass (`RETENTION_FROM`), `?2` six
/// months ago: neither seen nor opened since `?2`. One never seen (from before 0.17, or kept by 0.17's step from its lists) counts
/// from when it was made or from the first pass, the later.
pub(super) const FORGETTABLE: &str = "COALESCE(n.seen_at, max(n.born, ?1)) < ?2
       AND COALESCE(n.opened_at, 0) < ?2";
/// How long the kept lists of a record not had that nothing keeps stay unopened (RT01b): read again when they are asked for.
pub(super) const LISTS_KEPT: i64 = 30 * 86_400;
/// The kept lists the forgetting lets go of (RT01b), `?1` thirty days ago: each read before then, of a record nothing keeps
/// (`UNKEPT`) not opened since.
pub(super) const LISTS_FORGETTABLE: &str = "k.at < ?1 AND COALESCE(n.opened_at, 0) < ?1";
/// How long an artist is left with nothing before they are forgotten (RT01b), from when they were given their id or, later, when
/// their last credit went (Z10, `artists_bare`): a build or a heart may be about to credit one just named, and an Undo of a retag
/// to credit one again.
pub(super) const ARTIST_NEW: i64 = 86_400;
/// The artists the forgetting takes (RT01b), `?1` a day ago: credited on no record, named by no reference by hand nor
/// confirmed, holding no id a stored credit names (T-CRED-10: a credit naming an artist by id keeps it), no id from before 0.16
/// went to them, given theirs, and their last credit gone (Z10), at `?1` or before. One a track
/// credits, or the user data or a store names, is the caller's (`forget_quiet_artists`'s `protected`).
pub(super) const ARTISTS_FORGETTABLE: &str = "SELECT a.id FROM artists a
     WHERE max(a.born, COALESCE((SELECT b.since FROM artists_bare b WHERE b.artist = a.id), 0)) <= ?1
       AND NOT EXISTS (SELECT 1 FROM record_artists ra WHERE ra.artist = a.id)
       AND NOT EXISTS (SELECT 1 FROM \"references\" f WHERE f.subject = 'ar-' || a.id AND f.how = 'hand')
       AND NOT EXISTS (SELECT 1 FROM \"references\" c WHERE c.subject = 'ar-' || a.id AND c.confirmed = 1)
       AND NOT EXISTS (SELECT 1 FROM \"references\" r JOIN credits k ON k.source = r.source AND k.person = r.value AND k.guess = 0
                        WHERE r.subject = 'ar-' || a.id AND r.kind = 'artist')
       AND a.id NOT IN (SELECT id FROM artist_moved)
       AND a.merged_into IS NULL
       AND NOT EXISTS (SELECT 1 FROM artist_relations x WHERE x.ref = 'ar-' || a.id)
       AND NOT EXISTS (SELECT 1 FROM record_credit_files k WHERE k.artist = a.id)
       AND NOT EXISTS (SELECT 1 FROM record_credit_hand h WHERE h.artist = a.id)
       AND NOT EXISTS (SELECT 1 FROM artist_rows w WHERE w.artist = a.id)
     ORDER BY a.id";

/// A record forgotten at `now` in the caller's transaction (RT01; the 0.18 step's part `rows`): its references, credits, label ties,
/// kept lists, facts and cover with it, a tombstone (`forgotten`, `al-<n>`) left; its id never given again. The artists whose credit
/// went with it.
pub(super) fn forget_record_in(tx: &Connection, record: i64, now: i64) -> Result<Vec<i64>> {
    // SE2: the records' tables written here, made as the records; the catalogue's rows in it as the catalogue.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let subject = ids::record(record);
    tx.prepare_cached("DELETE FROM \"references\" WHERE subject = ?1")?.execute([&subject])?;
    let mut uncredited = Vec::new();
    {
        let mut credits = tx.prepare_cached("DELETE FROM record_artists WHERE record = ?1 RETURNING artist")?;
        for artist in credits.query_map([record], |r| r.get::<_, i64>(0))? {
            uncredited.push(artist?);
        }
    }
    crate::records::mains_changed(tx, record)?;
    for table in ["record_labels", "reference_tracks", "lists_to_read", "facts"] {
        tx.prepare_cached(&format!("DELETE FROM {table} WHERE record = ?1"))?.execute([record])?;
    }
    // Its kept cover and candidates with it (RT01, COU.11).
    super::covers::forget_in(tx, record)?;
    tx.prepare_cached("DELETE FROM records WHERE id = ?1")?.execute([record])?;
    {
        // SE2: the tombstone is the catalogue's.
        let _catalogue = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        tx.prepare_cached(FORGOTTEN)?.execute(params![subject, now])?;
    }
    Ok(uncredited)
}

/// These artists forgotten at `now` in the caller's transaction (RT01b): each with their references and what was read of them, a
/// tombstone (`forgotten`, `ar-<n>`) left; their id never given again.
pub(super) fn forget_artists_in(tx: &Connection, gone: &[i64], now: i64) -> Result<()> {
    // SE2: the records' tables written here, made as the records; the catalogue's rows in it as the catalogue.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    for &artist in gone {
        let subject = ids::artist(artist);
        tx.prepare_cached("DELETE FROM \"references\" WHERE subject = ?1")?.execute([&subject])?;
        tx.prepare_cached("DELETE FROM list_reread WHERE artist = ?1")?.execute([artist])?;
        tx.prepare_cached("DELETE FROM artists_bare WHERE artist = ?1")?.execute([artist])?;
        tx.prepare_cached("DELETE FROM artist_said WHERE artist = ?1")?.execute([artist])?;
        super::artist_rows::forget_artist_in(tx, ArtistId::from_raw(artist))?;
        tx.prepare_cached("DELETE FROM artists WHERE id = ?1")?.execute([artist])?;
        {
            // SE2: the tombstone is the catalogue's.
            let _catalogue = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
            tx.prepare_cached(FORGOTTEN)?.execute(params![subject, now])?;
        }
    }
    Ok(())
}
/// An artist's last credit gone at `?2` (Z10), where no record credits them now: their day's grace counts from then.
pub(super) const LAST_CREDIT_WENT: &str =
    "INSERT OR REPLACE INTO artists_bare (artist, since) SELECT ?1, ?2 WHERE NOT EXISTS (SELECT 1 FROM record_artists WHERE artist = ?1)";
/// A subject forgotten at `?2`, its tombstone (RT01).
pub(super) const FORGOTTEN: &str = "INSERT OR REPLACE INTO forgotten (subject, at) VALUES (?1, ?2)";
/// The artists with albums here: each credited first on a live record that holds live tracks. Discover's missing list is theirs
/// (C53b), and the paced re-read comes to them (RT01c), but for those with no list of their own (`library_artists_in`, Z1).
pub(super) const LIBRARY_ARTISTS: &str = "SELECT b.artist FROM record_artists b JOIN records h ON h.id = b.record
    WHERE b.position = 0 AND h.merged_into IS NULL AND h.retired_at IS NULL AND EXISTS (SELECT 1 FROM tracks u WHERE u.record = h.id AND u.retired_at IS NULL)";
/// The lists the paced re-read reads, in its order (RT01c): Bandcamp's is read only when a page is opened.
pub(super) const REREAD_SOURCES: [&str; 2] = ["musicbrainz", "discogs"];
/// How long a library artist's list stays read before the paced re-read comes to it again (RT01c): a month, as a page's.
pub(super) const REREAD_EVERY: i64 = 30 * 86_400;
/// A day's re-read comes to one in this many of the library's artists, rounded up (RT01c): each once a month, spread over it.
pub(super) const REREAD_DAYS: usize = 30;
/// MusicBrainz's "Various Artists" and "[unknown]": no list of their own (Z1).
pub const LISTLESS_MBIDS: [&str; 2] = ["89ad4ac3-39f7-470e-963a-56509c546377", "125ec42a-7229-4250-afc5-e057484327fe"];

/// The artists with albums here (`LIBRARY_ARTISTS`) but those with no list of their own (`listless`, Z1), in id order: whom the
/// paced re-read comes to (RT01c) and whose records not had Discover's missing list lists (C53b).
pub(super) fn library_artists_in(db: &Connection) -> Result<Vec<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let named: Vec<(i64, String)> = db
        .prepare_cached(&format!("SELECT DISTINCT l.artist, COALESCE(a.name, '') FROM ({LIBRARY_ARTISTS}) l LEFT JOIN artists a ON a.id = l.artist ORDER BY l.artist"))?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    // Who MusicBrainz knows by an id of no list: a few at most.
    let subjects: Vec<String> = db
        .prepare_cached("SELECT subject FROM \"references\" WHERE source = 'musicbrainz' AND kind = 'artist' AND value IN (?1, ?2)")?
        .query_map(LISTLESS_MBIDS, |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let held: std::collections::HashSet<i64> = subjects.iter().filter_map(|s| ids::artist_number(s)).collect();
    Ok(named.into_iter().filter(|(id, name)| !cratarr_rules::crates::various(name) && !held.contains(id)).map(|(id, _)| id).collect())
}

/// Whose cover.
#[derive(Debug, Clone, PartialEq)]
pub enum Of {
    /// A MusicBrainz release group.
    ReleaseGroup(String),
    /// A Bandcamp album, by its page.
    Bandcamp(String),
}

impl Of {
    /// The album a cover address of Cratarr's own names (`/api/covers/release-group/…`, `/api/cover/bandcamp/…`).
    pub fn of_address(cover: &str) -> Option<Of> {
        if let Some(rg) = cover.strip_prefix("/api/covers/release-group/") {
            return is_mbid(rg).then(|| Of::ReleaseGroup(rg.to_string()));
        }
        let id = cover.strip_prefix(&format!("/api/cover/{}/", cratarr_outside::bandcamp_ids::SOURCE))?;
        cratarr_outside::bandcamp_ids::read_id(id).map(|(page, _)| Of::Bandcamp(page))
    }

    pub fn key(&self) -> String {
        match self {
            Of::ReleaseGroup(rg) => format!("rg:{}", rg.to_ascii_lowercase()),
            Of::Bandcamp(page) => format!("bc:{page}"),
        }
    }
}

/// Whether a Want's cover is one every account may be shown (W6): Cratarr's own, in the exact shapes it makes (O3: a release
/// group's `/api/covers/release-group/<id>`, a Bandcamp album's `/api/cover/bandcamp/<id>`, never a path that climbs out with `..`),
/// or the Cover Art Archive's, Bandcamp's, Spotify's or Discogs' images over https. Any other address is left out. Checked on the
/// way to every record (`record_of_album_paged`) and by 0.17's step for 0.16's Wants, on the records and on the request rows; on
/// the way onto a request row (`asked_of`) and on every view of one (`shown`, Y5).
pub fn cover_kept(cover: &str) -> bool {
    if cover.starts_with('/') {
        // A record's own address (F16.3), exactly: `al-` and its digits.
        let record = cover.strip_prefix(&format!("/api/albums/{}/al-", cratarr_core::source::CRATARR)).and_then(|r| r.strip_suffix("/cover"));
        return Of::of_address(cover).is_some() || record.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    }
    let Ok(u) = reqwest::Url::parse(cover) else { return false };
    let host = u.host_str().unwrap_or_default().to_ascii_lowercase();
    u.scheme() == "https" && ["coverartarchive.org", "archive.org", "bcbits.com", "scdn.co", "discogs.com"].iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

/// The record an album asked for by its names is (C49a): its names as a label's own account gives them sorted out first (S12,
/// `bandcamp::label_release`: a Want from a label's Bandcamp page, "Artist - Title (Label)" by the label, is the artist's
/// "Title", the label credited), then the record of its release group, else a record had of its names, else a new record not
/// had (`Catalogue::record_for_request`). Blocking.
pub fn record_of_album(cat: &cratarr_store::catalogue::Catalogue, release_group: Option<&str>, artist: &str, album: &str, year: Option<i32>, cover: Option<String>) -> Result<i64> {
    record_of_album_paged(cat, release_group, cratarr_outside::bandcamp_ids::label_release(artist, album, None), Vec::new(), year, cover, None)
}

/// `record_of_album`, its names sorted out by the caller, its Bandcamp album page given (R22): kept on the record as a reference
/// (`search`), so a record only Bandcamp lists is judged by Bandcamp's list.
pub fn record_of_album_paged(cat: &cratarr_store::catalogue::Catalogue, release_group: Option<&str>, named: cratarr_outside::bandcamp_ids::Named, artists: Vec<String>, year: Option<i32>, cover: Option<String>, page: Option<String>) -> Result<i64> {
    // Every way to a record checks its cover (O3).
    let cover = cover.filter(|c| cover_kept(c));
    // A Want's page is one the request sends, Discover's searched pages left out by the caller (LK.P3): by a link.
    let page_link = page.is_some();
    let wanted = Wanted { group: release_group.map(str::to_string), artist: named.artist, artists, title: named.title, label: named.label, year, cover, page, page_link };
    cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &wanted))
}

/// A data folder as 0.18.12 leaves it (FX18, `tests/fixtures/0.18`): FX01's made-up records, after 0.17's step and 0.18's
/// parts ran on the 0.18.12 image, every mark set, as 0.20's upgrade opens it (SRV-9). Its catalogue and user data and
/// `soulseek.json`. No library is behind it: nothing reads a file.
#[cfg(any(test, feature = "test-utils"))]
pub fn data_0_18(data: &std::path::Path) -> Result<()> {
    std::fs::create_dir_all(data)?;
    for (file, sql) in [("catalogue.sqlite", include_str!("../../../../tests/fixtures/0.18/catalogue.sql")), ("userdata.sqlite", include_str!("../../../../tests/fixtures/0.18/userdata.sql"))] {
        rusqlite::Connection::open(data.join(file))?.execute_batch(&format!("BEGIN;\n{sql}\nCOMMIT;"))?;
    }
    std::fs::write(data.join("soulseek.json"), include_str!("../../../../tests/fixtures/0.18/soulseek.json"))?;
    Ok(())
}
